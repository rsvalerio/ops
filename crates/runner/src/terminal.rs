//! Terminal echo control for progress display.

use std::io::IsTerminal;

/// RAII guard that disables terminal echo so keystrokes don't corrupt
/// `indicatif` output; restores it on drop. A no-op on non-TTY stderr or termios failure.
///
/// Signals don't run destructors: the CLI's shutdown path (`run_until_signal`)
/// drops this guard before exiting on Ctrl-C. A second signal, `SIGKILL` or an
/// abort skip `Drop` and leave `ECHO` cleared; `reset` is the remedy.
///
/// The termios path can't run under Miri (no FFI shims, no TTY); it is covered
/// by the SAFETY arguments below plus manual PTY testing.
pub struct EchoGuard {
    #[cfg(unix)]
    original: Option<libc::termios>,
}

impl EchoGuard {
    /// Disable echo on stderr's terminal. Returns a guard that restores echo on drop.
    #[expect(
        unsafe_code,
        reason = "tcgetattr/tcsetattr FFI; each block carries its SAFETY comment"
    )]
    pub fn disable_echo() -> Self {
        #[cfg(unix)]
        {
            if !std::io::stderr().is_terminal() {
                return Self { original: None };
            }

            let fd = libc::STDERR_FILENO;
            let mut termios = std::mem::MaybeUninit::<libc::termios>::uninit();

            // SAFETY: `fd` is a valid FD and the pointer is aligned, writable storage
            // owned by this frame; it is only `assume_init`ed on success below.
            let ret = unsafe { libc::tcgetattr(fd, termios.as_mut_ptr()) };
            if ret != 0 {
                tracing::debug!("tcgetattr failed, skipping echo suppression");
                return Self { original: None };
            }

            // SAFETY: `tcgetattr` returned 0, so POSIX guarantees every field was written.
            let original = unsafe { termios.assume_init() };
            let mut modified = original;
            modified.c_lflag &= !libc::ECHO;

            // SAFETY: `modified` is a fully-initialized copy of `original`; `tcsetattr`
            // only reads it. TCSANOW applies without draining output already on screen.
            let ret = unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw const modified) };
            if ret != 0 {
                tracing::debug!("tcsetattr failed, skipping echo suppression");
                return Self { original: None };
            }

            Self { original: Some(original) }
        }

        #[cfg(not(unix))]
        {
            Self {}
        }
    }
}

impl EchoGuard {
    /// True when the guard is a no-op (non-TTY stderr or termios failure).
    #[cfg(test)]
    pub(crate) const fn is_noop(&self) -> bool {
        #[cfg(unix)]
        {
            self.original.is_none()
        }
        #[cfg(not(unix))]
        {
            true
        }
    }
}

impl Drop for EchoGuard {
    #[expect(
        unsafe_code,
        reason = "tcsetattr FFI restoring the saved termios; see the SAFETY comment"
    )]
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            if let Some(ref original) = self.original {
                let fd = libc::STDERR_FILENO;
                // SAFETY: `original` came from a successful `tcgetattr` on this fd and is
                // only read. If stderr was redirected the call fails cleanly; the result
                // is ignored because drop has no recovery channel.
                unsafe {
                    libc::tcsetattr(fd, libc::TCSANOW, original);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Under `cargo test` stderr is a pipe, the only branch reachable without a PTY.
    #[test]
    fn disable_echo_is_noop_when_stderr_is_not_a_tty() {
        if std::io::stderr().is_terminal() {
            return;
        }
        let guard = EchoGuard::disable_echo();
        assert!(guard.is_noop(), "non-TTY stderr should yield a no-op EchoGuard");
        drop(guard);
    }
}
