//! Process-group ownership for captured and raw spawns.
//!
//! `kill_on_drop(true)` signals only the direct child, but steps fork
//! (`cargo` → `rustc`, `sh -c` → …), so cancellation must reach the tree.
//! Each captured spawn leads its own group ([`configure_process_group`]) and
//! [`ChildGroup`] tears the group down: `SIGTERM` first so tools can release
//! locks (`.cargo-lock`), then `SIGKILL` after a bounded grace.
//!
//! Raw steps ([`super::exec::exec_command_raw`]) get the same ownership via
//! [`spawn_raw_group_and_wait`], plus a terminal foreground hand-off; see
//! [`raw_foreground`].
//!
//! On non-unix targets every function here is a no-op and `kill_on_drop(true)`
//! (set in [`super::build::build_command_with`]) remains the mechanism.

use std::time::Duration;

/// Grace between `SIGTERM` and `SIGKILL` for a cancelled step's group: long
/// enough for a build to unwind its temp state, short enough not to feel wedged.
pub const GROUP_TERM_GRACE: Duration = Duration::from_secs(2);

/// Make the spawned child its own process-group leader so `killpg` reaches
/// its whole tree. Must be called before `spawn`.
#[cfg(unix)]
pub fn configure_process_group(cmd: &mut tokio::process::Command) {
    // `0`: the child's own pid becomes the group id.
    cmd.process_group(0);
}

/// No-op fallback: see the module docs on non-unix targets.
#[cfg(not(unix))]
pub fn configure_process_group(_cmd: &mut tokio::process::Command) {}

/// An armed handle on a spawned child's process group.
///
/// Dropping it armed tears the group down (`SIGTERM`, then `SIGKILL` after
/// [`GROUP_TERM_GRACE`]), so timeout and `abort_all` drops reach the tree.
/// [`ChildGroup::disarm`] once the child exited and output was drained: any
/// survivor was deliberately backgrounded and is not the runner's to kill.
pub struct ChildGroup {
    #[cfg(unix)]
    pgid: Option<libc::pid_t>,
    armed: bool,
}

impl ChildGroup {
    /// Take ownership of `child`'s process group (its pgid equals its pid). A
    /// `None` pid means the child was already reaped.
    #[cfg(unix)]
    pub fn new(child: &tokio::process::Child) -> Self {
        let pgid = child.id().and_then(|id| libc::pid_t::try_from(id).ok());
        Self { armed: pgid.is_some(), pgid }
    }

    /// Non-unix: nothing to own; `kill_on_drop` is the fallback.
    #[cfg(not(unix))]
    pub fn new(_child: &tokio::process::Child) -> Self {
        Self { armed: false }
    }

    /// Take ownership of a process group by its id, armed for teardown. The raw
    /// path waits with `waitpid(WUNTRACED)`, so it holds a bare pid.
    #[cfg(unix)]
    #[must_use]
    pub const fn from_pgid(pgid: libc::pid_t) -> Self {
        Self { armed: true, pgid: Some(pgid) }
    }

    /// Stop the destructor signalling the group, after a drained completion.
    pub const fn disarm(&mut self) {
        self.armed = false;
    }

    /// Send `signal` to the whole group; `false` if there is none or it is gone.
    #[cfg(unix)]
    #[expect(unsafe_code, reason = "libc::killpg FFI; see the SAFETY comment")]
    fn signal(&self, signal: libc::c_int) -> bool {
        let Some(pgid) = self.pgid else {
            return false;
        };
        // SAFETY: `killpg` has no memory operands. `pgid` is our child's group;
        // the kernel keeps a pid reserved while it is in use as a pgid, so it
        // cannot be recycled while any member survives. A gone group yields
        // `ESRCH`, reported as `false`.
        let ret = unsafe { libc::killpg(pgid, signal) };
        ret == 0
    }

    /// `SIGKILL` the whole group now, skipping the grace: at the post-exit drain
    /// deadline, orphans still holding the pipe would block the step forever.
    #[cfg(unix)]
    pub fn kill_now(&self) -> bool {
        self.signal(libc::SIGKILL)
    }

    /// Non-unix: no group to kill.
    #[cfg(not(unix))]
    pub fn kill_now(&self) -> bool {
        false
    }
}

impl Drop for ChildGroup {
    #[expect(unsafe_code, reason = "libc::killpg FFI; see the SAFETY comments")]
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        #[cfg(unix)]
        {
            if !self.signal(libc::SIGTERM) {
                return;
            }
            let Some(pgid) = self.pgid else { return };
            // `Drop` cannot await and the runtime may be shutting down, so a
            // detached OS thread carries the delayed `SIGKILL` (cancellation only).
            std::thread::spawn(move || {
                std::thread::sleep(GROUP_TERM_GRACE);
                // SAFETY: `killpg` has no memory operands. The pid reservation
                // does not hold across the sleep (the group may have exited and
                // `pgid` been recycled), so probe with signal 0 and bail on
                // `ESRCH` before escalating.
                if unsafe { libc::killpg(pgid, 0) } != 0 {
                    return;
                }
                // SAFETY: as above. The probe narrows but cannot close the
                // reuse window; that residual race is inherent to signal-by-pid.
                unsafe { libc::killpg(pgid, libc::SIGKILL) };
            });
        }
    }
}

#[cfg(unix)]
pub use raw_foreground::spawn_raw_group_and_wait;

/// The raw-step foreground hand-off.
///
/// A raw child leads its own group so a timeout can tear its tree down, but
/// the tty delivers Ctrl-C / Ctrl-Z only to its *foreground* group, so
/// `classify_terminal` picks one of three treatments before the spawn:
///
/// - **Runner holds the foreground**: the child gets the terminal for the
///   step (claimed in the child before exec and again by the parent, as
///   job-control shells do) and it is taken back on every exit path. A child
///   killed by `SIGINT`/`SIGHUP` has that signal re-raised on the runner; a
///   stopped child stops the runner too and is continued on `fg`/`bg`.
/// - **No controlling terminal** (pipes, CI): own group, nothing to hand over.
/// - **Another group holds the foreground** (`ops … &`): the child stays in
///   the runner's group (an own group would only earn `SIGTTIN`/`SIGTTOU`
///   stops), so a timeout `SIGKILL`s the direct child only.
///
/// Terminal ownership lives in one `RawState` under one lock shared by the
/// wait thread and `RawStepGuard`, so a hand-off and a teardown never
/// interleave; a timeout's teardown reclaims the terminal synchronously, so
/// the next step classifies against a terminal the runner holds.
#[cfg(unix)]
mod raw_foreground {
    use super::{configure_process_group, ChildGroup};
    use std::io;
    use std::process::ExitStatus;
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

    /// How the raw child relates to the controlling terminal; decided pre-spawn.
    #[derive(Clone, Copy)]
    enum TerminalHandoff {
        /// Runner holds the foreground; the fd (0/1/2) is the controlling terminal.
        Foreground(libc::c_int),
        /// No fd among 0/1/2 is a terminal (pipes, CI): own group, nothing to hand.
        NoControllingTty,
        /// Another group holds the foreground (`ops … &`): stay in the runner's
        /// group, since an own group would only collect `SIGTTIN`/`SIGTTOU` stops.
        Background,
    }

    /// Shared by the wait thread and the async side's guard, under one lock.
    struct RawState {
        /// Set by the guard on timeout / run cancellation.
        cancelled: bool,
        /// The live child; taken on reap or teardown, so teardown runs at most once.
        pid: Option<libc::pid_t>,
        /// How the child relates to the terminal; set together with `pid`.
        handoff: TerminalHandoff,
        /// Whether the child's group holds the terminal on the runner's behalf.
        /// While clear (e.g. after `bg`) the terminal is the shell's; never touched.
        holding_terminal: bool,
    }

    impl RawState {
        /// Timeout / cancellation teardown: reclaim the terminal if held, then
        /// signal the child. Runs at most once (it takes `pid`).
        fn teardown(&mut self) {
            let Some(pid) = self.pid.take() else { return };
            if self.holding_terminal {
                if let TerminalHandoff::Foreground(fd) = self.handoff {
                    reclaim_terminal(fd);
                }
                self.holding_terminal = false;
            }
            match self.handoff {
                TerminalHandoff::Background => kill_direct_child(pid),
                // Dropped armed: runs the SIGTERM + delayed-SIGKILL escalation.
                TerminalHandoff::Foreground(_) | TerminalHandoff::NoControllingTty => {
                    drop(ChildGroup::from_pgid(pid));
                }
            }
        }
    }

    struct RawShared(Mutex<RawState>);

    impl RawShared {
        const fn new() -> Self {
            Self(Mutex::new(RawState {
                cancelled: false,
                pid: None,
                handoff: TerminalHandoff::NoControllingTty,
                holding_terminal: false,
            }))
        }

        fn lock(&self) -> MutexGuard<'_, RawState> {
            // Critical sections are non-panicking syscalls; recovering from poison
            // keeps a panicking sibling from failing an unrelated step.
            self.0.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    /// Armed by the async side for the raw-step future's lifetime; dropping it
    /// armed is the timeout / cancellation teardown. [`Self::disarm`] on normal
    /// completion, as for `ChildGroup`.
    struct RawStepGuard {
        shared: Arc<RawShared>,
        armed: bool,
    }

    impl RawStepGuard {
        const fn disarm(&mut self) {
            self.armed = false;
        }
    }

    impl Drop for RawStepGuard {
        fn drop(&mut self) {
            if !self.armed {
                return;
            }
            let mut state = self.shared.lock();
            state.cancelled = true;
            // No pid yet: the wait thread re-checks `cancelled` after the spawn.
            state.teardown();
        }
    }

    /// Decide how this raw step relates to the controlling terminal: the first
    /// of fds 0/1/2 that is a terminal decides, by its foreground group.
    #[expect(unsafe_code, reason = "tcgetpgrp/getpgrp FFI; see the SAFETY comment")]
    fn classify_terminal() -> TerminalHandoff {
        // SAFETY: getpgrp takes no arguments and only reads kernel state.
        let ours = unsafe { libc::getpgrp() };
        for fd in [libc::STDIN_FILENO, libc::STDOUT_FILENO, libc::STDERR_FILENO] {
            // SAFETY: tcgetpgrp dereferences nothing; a non-tty fd yields -1.
            let fg = unsafe { libc::tcgetpgrp(fd) };
            if fg < 0 {
                continue;
            }
            return if fg == ours {
                TerminalHandoff::Foreground(fd)
            } else {
                TerminalHandoff::Background
            };
        }
        TerminalHandoff::NoControllingTty
    }

    /// A no-op `SIGTTOU` disposition, installed once per process.
    const extern "C" fn sigttou_noop(_signo: libc::c_int) {}

    /// Neutralise `SIGTTOU` for the whole process, once: a backstop for anything
    /// slipping past [`set_foreground`]'s per-thread mask. A *caught* disposition
    /// is reset by `exec` (unlike `SIG_IGN`), so children never inherit it.
    fn neutralise_sigttou_once() {
        use std::sync::Once;
        static INSTALL: Once = Once::new();
        INSTALL.call_once(|| {
            #[expect(unsafe_code, reason = "libc::signal FFI; see the SAFETY comment")]
            // SAFETY: `signal(2)` only rewrites this process's SIGTTOU
            // disposition, and the empty handler is async-signal-safe. The `as`
            // cast is how a handler is named as the integer `sighandler_t`.
            #[expect(
                clippy::as_conversions,
                reason = "sighandler_t is an integer alias for the handler address"
            )]
            unsafe {
                libc::signal(libc::SIGTTOU, sigttou_noop as *const () as libc::sighandler_t);
            }
        });
    }

    /// Block signals on this thread, restoring the previous mask on drop.
    struct SigMaskGuard {
        previous: libc::sigset_t,
    }

    impl SigMaskGuard {
        #[expect(
            unsafe_code,
            reason = "sigset_t shaping and pthread_sigmask FFI; see the SAFETY comments"
        )]
        fn block(signals: &[libc::c_int]) -> Self {
            unsafe {
                let mut set: libc::sigset_t = std::mem::zeroed();
                // SAFETY: `set` is a zeroed sigset_t owned by this frame; these
                // calls only write through the pointer.
                libc::sigemptyset(&raw mut set);
                for &signo in signals {
                    libc::sigaddset(&raw mut set, signo);
                }
                let mut previous: libc::sigset_t = std::mem::zeroed();
                // SAFETY: both are sigset_t values owned by this frame;
                // pthread_sigmask fully writes `previous` on success.
                libc::pthread_sigmask(libc::SIG_BLOCK, &raw const set, &raw mut previous);
                Self { previous }
            }
        }
    }

    impl Drop for SigMaskGuard {
        #[expect(unsafe_code, reason = "pthread_sigmask FFI; see the SAFETY comment")]
        fn drop(&mut self) {
            // SAFETY: `previous` was written by `block`'s pthread_sigmask.
            unsafe {
                libc::pthread_sigmask(
                    libc::SIG_SETMASK,
                    &raw const self.previous,
                    std::ptr::null_mut(),
                );
            }
        }
    }

    /// Make `pgid` the foreground group of the terminal `fd` refers to;
    /// returns whether it succeeded. `SIGTTOU` is blocked for the call so a
    /// caller in a background group is not refused.
    #[expect(unsafe_code, reason = "tcsetpgrp FFI; see the SAFETY comment")]
    fn set_foreground(fd: libc::c_int, pgid: libc::pid_t) -> bool {
        let _ttou_blocked = SigMaskGuard::block(&[libc::SIGTTOU]);
        // SAFETY: tcsetpgrp only writes the terminal's foreground group; `fd`
        // is our controlling terminal and `pgid` a group in our session.
        unsafe { libc::tcsetpgrp(fd, pgid) == 0 }
    }

    /// Give the terminal back to the runner's own group.
    #[expect(unsafe_code, reason = "getpgrp FFI; see the SAFETY comment")]
    fn reclaim_terminal(fd: libc::c_int) {
        // SAFETY: getpgrp takes no arguments and only reads kernel state.
        let ours = unsafe { libc::getpgrp() };
        if !set_foreground(fd, ours) {
            tracing::warn!(
                error = %io::Error::last_os_error(),
                "could not take the terminal back from the raw step"
            );
        }
    }

    /// `SIGKILL` the background arm's child, which shares the runner's group
    /// so `killpg` cannot single it out.
    #[expect(unsafe_code, reason = "libc::kill FFI; see the SAFETY comment")]
    fn kill_direct_child(pid: libc::pid_t) {
        // SAFETY: kill(2) has no memory operands. `pid` is our unreaped child:
        // the wait thread clears the shared pid under the lock right after
        // reaping, leaving only the residual recycle race of any signal-by-pid.
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
    }

    /// Have the child claim the terminal itself, between fork and exec.
    ///
    /// Otherwise a program reading the terminal at once would stop on
    /// `SIGTTIN` before the parent's claim lands. The parent still repeats the
    /// claim, as job-control shells do, in case the child-side one fails.
    #[expect(
        unsafe_code,
        reason = "pre_exec hook with sigprocmask/tcsetpgrp FFI; see the SAFETY comment"
    )]
    fn claim_terminal_in_child(cmd: &mut tokio::process::Command, fd: libc::c_int) {
        // SAFETY: runs between fork and exec, calling only async-signal-safe
        // functions (sigemptyset, sigaddset, sigprocmask, getpid, tcsetpgrp) on
        // stack values, with no allocation or locks. The prior mask is restored;
        // a failed claim is ignored because the parent's claim follows.
        unsafe {
            cmd.pre_exec(move || {
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&raw mut set);
                libc::sigaddset(&raw mut set, libc::SIGTTOU);
                let mut previous: libc::sigset_t = std::mem::zeroed();
                libc::sigprocmask(libc::SIG_BLOCK, &raw const set, &raw mut previous);
                libc::tcsetpgrp(fd, libc::getpid());
                libc::sigprocmask(libc::SIG_SETMASK, &raw const previous, std::ptr::null_mut());
                Ok(())
            });
        }
    }

    /// Stop this process like a job-control job until `SIGCONT`. `SIGSTOP`, not
    /// `SIGTSTP`: it cannot be blocked or ignored, and POSIX does not discard it
    /// for an orphaned process group.
    #[expect(unsafe_code, reason = "raise FFI; see the SAFETY comment")]
    fn stop_self_until_cont() {
        // SAFETY: raise(2) signals only the calling process.
        unsafe {
            libc::raise(libc::SIGSTOP);
        }
    }

    /// The child's group stopped on the foreground arm: stop with it, continue it
    /// on resume. On Ctrl-Z the runner reclaims the terminal first; after `bg`, a
    /// `SIGTTIN` stop leaves it to the shell. On resume the child gets the
    /// terminal back (if the resume brought it) before it continues.
    #[expect(unsafe_code, reason = "tcgetpgrp/getpgrp/killpg FFI; see the SAFETY comments")]
    fn stop_with_child(shared: &RawShared, pid: libc::pid_t, fd: libc::c_int) {
        {
            let mut state = shared.lock();
            if state.cancelled {
                // A teardown is in flight; its signals end the stop.
                return;
            }
            if state.holding_terminal {
                reclaim_terminal(fd);
                state.holding_terminal = false;
            }
        }
        stop_self_until_cont();
        {
            let mut state = shared.lock();
            if state.cancelled {
                return;
            }
            // SAFETY: getpgrp/tcgetpgrp only read kernel state.
            let resumed_with_terminal = unsafe { libc::tcgetpgrp(fd) == libc::getpgrp() };
            if resumed_with_terminal && set_foreground(fd, pid) {
                state.holding_terminal = true;
            }
        }
        // SAFETY: killpg has no memory operands; `pid` leads our unreaped group
        // (ESRCH if it died is fine). A racing teardown is harmless: SIGCONT
        // only helps its signals reach a stopped group.
        unsafe {
            libc::killpg(pid, libc::SIGCONT);
        }
    }

    /// Wait for `pid` reporting stops as well as exits, running the
    /// job-control stop ([`stop_with_child`]) for the foreground arm.
    #[expect(unsafe_code, reason = "waitpid FFI; see the SAFETY comment")]
    fn wait_with_job_control(
        shared: &RawShared,
        pid: libc::pid_t,
        handoff: TerminalHandoff,
    ) -> io::Result<ExitStatus> {
        use std::os::unix::process::ExitStatusExt;
        loop {
            let mut raw: libc::c_int = 0;
            // SAFETY: waitpid fully writes `raw`, owned by this frame; no one
            // else waits on this child (tokio only reaps children it spawned).
            let waited = unsafe { libc::waitpid(pid, &raw mut raw, libc::WUNTRACED) };
            if waited == -1 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    // Any of the runtime's SIGCHLDs; the wait simply resumes.
                    continue;
                }
                return Err(err);
            }
            if waited != pid {
                // Blocking waitpid returns the pid or -1; ignore anything else.
                continue;
            }
            if libc::WIFSTOPPED(raw) {
                if let TerminalHandoff::Foreground(fd) = handoff {
                    stop_with_child(shared, pid, fd);
                }
                // Other arms have no runner-owned terminal; shell job control reaches them.
                continue;
            }
            if libc::WIFEXITED(raw) || libc::WIFSIGNALED(raw) {
                // `raw` is a complete wait status, as from_raw requires.
                return Ok(ExitStatusExt::from_raw(raw));
            }
            // Without WCONTINUED nothing else is reported; keep waiting.
        }
    }

    /// The blocking side of [`spawn_raw_group_and_wait`]: spawn, hand over the
    /// foreground, wait with job control, reclaim, relay a fatal SIGINT/SIGHUP.
    #[expect(unsafe_code, reason = "libc FFI for the terminal hand-off; see the SAFETY comments")]
    fn spawn_and_wait_blocking(
        shared: &RawShared,
        cmd: &mut tokio::process::Command,
    ) -> io::Result<ExitStatus> {
        use std::os::unix::process::ExitStatusExt;
        neutralise_sigttou_once();
        let handoff = classify_terminal();
        match handoff {
            TerminalHandoff::Foreground(fd) => {
                configure_process_group(cmd);
                claim_terminal_in_child(cmd, fd);
            }
            TerminalHandoff::NoControllingTty => configure_process_group(cmd),
            TerminalHandoff::Background => {}
        }
        let child = match ops_core::subprocess::spawn_child_locked(cmd.as_std_mut()) {
            Ok(child) => child,
            Err(err) => {
                // The child's own claim may have landed before exec failed.
                if let TerminalHandoff::Foreground(fd) = handoff {
                    reclaim_terminal(fd);
                }
                return Err(err);
            }
        };
        let pid = libc::pid_t::try_from(child.id())
            .map_err(|_| io::Error::other("raw child pid does not fit pid_t"))?;
        // A std Child neither reaps nor kills on drop; waitpid below reaps.
        drop(child);
        {
            let mut state = shared.lock();
            state.pid = Some(pid);
            state.handoff = handoff;
            // The child's own claim may already hold the terminal.
            state.holding_terminal = matches!(handoff, TerminalHandoff::Foreground(_));
            if state.cancelled {
                // Cancelled before the guard saw a pid: tear down and reap here.
                state.teardown();
                drop(state);
                // SAFETY: reaping our own child; a null status pointer is allowed.
                unsafe { libc::waitpid(pid, std::ptr::null_mut(), 0) };
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "raw step cancelled before its wait began",
                ));
            }
            if let TerminalHandoff::Foreground(fd) = handoff {
                // Parent half of the hand-off, only if the child's claim has not
                // landed: by then it may have passed the terminal to its own job.
                // SAFETY: getpgrp/tcgetpgrp only read kernel state.
                let still_ours = unsafe { libc::tcgetpgrp(fd) == libc::getpgrp() };
                if still_ours && !set_foreground(fd, pid) {
                    tracing::warn!(
                        error = %io::Error::last_os_error(),
                        "could not hand the terminal to the raw step; \
                         it will stop if it reads the terminal"
                    );
                }
            }
        }
        let waited = wait_with_job_control(shared, pid, handoff);
        let cancelled = {
            let mut state = shared.lock();
            if waited.is_ok() {
                // Reaped: the pid is no longer this process's to signal.
                state.pid = None;
            }
            // Every exit path reclaims before the status escapes; a cancelled
            // step's teardown already did and must not reclaim it again.
            if state.holding_terminal {
                if let TerminalHandoff::Foreground(fd) = handoff {
                    reclaim_terminal(fd);
                }
                state.holding_terminal = false;
            }
            state.cancelled
        };
        let status = waited?;
        // While the child held the foreground, a Ctrl-C's SIGINT or a closed
        // terminal's SIGHUP reached only its group; re-raise on ourselves so the
        // run still ends. A step that catches the signal and exits is not relayed;
        // a `kill -INT`/`-HUP` aimed at the step's pid ends the run too.
        if let Some(signal) = status.signal().filter(|signal| RELAYED_SIGNALS.contains(signal)) {
            if !cancelled && matches!(handoff, TerminalHandoff::Foreground(_)) {
                // SAFETY: kill(2) to ourselves with a RELAYED_SIGNALS member.
                unsafe { libc::kill(libc::getpid(), signal) };
            }
        }
        Ok(status)
    }

    /// Terminal signals to the foreground group that must still reach the
    /// runner. Ctrl-Z is handled by the job-control stop instead.
    const RELAYED_SIGNALS: [libc::c_int; 2] = [libc::SIGINT, libc::SIGHUP];

    /// Spawn a raw step's `cmd` and wait for it, owning the child's whole
    /// process group.
    ///
    /// Dropping the future is the timeout / cancellation path: the terminal
    /// comes back at once and the group gets [`ChildGroup`]'s `SIGTERM` →
    /// grace → `SIGKILL` escalation (direct child only for a background runner).
    ///
    /// # Errors
    ///
    /// Returns the spawn or `waitpid` error. A step killed by a signal is not
    /// an error; it is reported through the returned `ExitStatus`.
    pub async fn spawn_raw_group_and_wait(
        cmd: &mut tokio::process::Command,
    ) -> io::Result<ExitStatus> {
        let mut owned = std::mem::replace(cmd, tokio::process::Command::new(""));
        let shared = Arc::new(RawShared::new());
        let thread_shared = Arc::clone(&shared);
        let join = tokio::task::spawn_blocking(move || {
            let result = spawn_and_wait_blocking(&thread_shared, &mut owned);
            (owned, result)
        });
        let mut guard = RawStepGuard { shared, armed: true };
        match join.await {
            Ok((owned, result)) => {
                *cmd = owned;
                if result.is_ok() {
                    // Reaped: survivors were deliberately backgrounded.
                    guard.disarm();
                }
                result
            }
            Err(join_err) => {
                // Wait thread panicked: the armed guard's Drop tears down and reclaims.
                tracing::error!(
                    error = %join_err,
                    "raw wait thread panicked; converting to step failure"
                );
                Err(io::Error::other("raw wait task failed"))
            }
        }
    }
}
