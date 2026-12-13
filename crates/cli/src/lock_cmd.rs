//! `ops lock`: named advisory locks shared by every worktree of a
//! repository (they live under the common git dir).
//!
//! The lock is `flock(2)` on `<git-common-dir>/ops/locks/<name>.lock`, so the
//! kernel drops it when the holder exits by any means, SIGKILL included. The
//! file holds only the holder's record; a record left with the lock free means
//! the holder died (`status` reports it stale). The file is never unlinked,
//! so every waiter locks the same inode.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{Read as _, Seek as _, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Context as _;

const POLL: Duration = Duration::from_millis(100);

/// Locks held by `ops lock` ancestors, one `<pid> <canonical lock path>` per
/// line, so a nested `ops` skips a lock its parent holds instead of
/// deadlocking. An entry counts only while that pid still holds the lock.
pub const HELD_ENV: &str = "OPS_LOCKS_HELD";

fn held_key(dir: &Path, name: &str) -> String {
    dir.join(format!("{name}.lock")).to_string_lossy().into_owned()
}

fn held_entry(pid: u32, key: &str) -> String {
    format!("{pid} {key}")
}

fn held_with(inherited: Option<&std::ffi::OsStr>, key: &str) -> OsString {
    inherited.filter(|value| !value.is_empty()).map_or_else(
        || OsString::from(key),
        |value| {
            let mut held = value.to_os_string();
            held.push("\n");
            held.push(key);
            held
        },
    )
}

/// Pids `inherited` names as holders of `key`; malformed lines name nobody.
fn inherited_holders(inherited: Option<&std::ffi::OsStr>, key: &str) -> Vec<u32> {
    inherited.map_or_else(Vec::new, |value| {
        value
            .to_string_lossy()
            .split('\n')
            .filter_map(|line| line.split_once(' '))
            .filter(|(_, path)| *path == key)
            .filter_map(|(pid, _)| pid.parse().ok())
            .collect()
    })
}

/// Whether `pid` on this host still holds lock `name` in `dir`.
///
/// # Errors
///
/// The lock cannot be probed.
fn still_held_by(dir: &Path, name: &str, pid: u32) -> anyhow::Result<bool> {
    Ok(matches!(
        probe(dir, name)?,
        LockState::Held(Some(holder)) if holder.pid == pid && holder.host == hostname()
    ))
}

/// Take lock `name` without a timeout, unless an enclosing `ops lock` holds
/// it (see [`HELD_ENV`]): then `None`. No signal is caught; Ctrl-C ends the
/// process and the kernel releases the lock.
///
/// # Errors
///
/// `cwd` is not inside a git repository, or the lock cannot be taken.
pub fn hold_unless_inherited(
    cwd: &Path,
    name: &str,
    command: &[OsString],
) -> anyhow::Result<Option<Guard>> {
    let (common, toplevel) = git_anchors(cwd)?;
    let dir = locks_under(&common)?;
    for pid in inherited_holders(std::env::var_os(HELD_ENV).as_deref(), &held_key(&dir, name)) {
        if still_held_by(&dir, name, pid)? {
            return Ok(None);
        }
    }
    let worktree = if toplevel.as_os_str().is_empty() { cwd.to_path_buf() } else { toplevel };
    let holder = Holder::current(&worktree, command);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("building the lock runtime")?;
    runtime.block_on(async {
        let mut signals = Signals::none();
        let wait = Wait { timeout: None, notice: &mut std::io::stderr(), signals: &mut signals };
        match acquire(&dir, name, &holder, wait).await? {
            Acquired::Held(guard) => Ok(Some(guard)),
            // No signal stream is installed, so the wait cannot end this way.
            Acquired::Signalled(signo) => {
                anyhow::bail!("waiting for lock {name} ended by signal {signo}")
            }
        }
    })
}

/// Common dir and toplevel from one `git rev-parse`; the hook-env scrub in
/// [`ops_backlog::cmd::git::run`] keeps an enclosing git hook from redirecting them.
///
/// # Errors
///
/// `cwd` is not inside a git repository.
fn git_anchors(cwd: &Path) -> anyhow::Result<(PathBuf, PathBuf)> {
    let raw = ops_backlog::cmd::git::run(cwd, ["rev-parse", "--git-common-dir", "--show-toplevel"])
        .map_err(|e| anyhow::anyhow!("ops lock needs a git repository: {e}"))?;
    let mut lines = raw.trim_end_matches(['\n', '\r']).split('\n');
    let common = PathBuf::from(lines.next().unwrap_or_default());
    let toplevel = PathBuf::from(lines.next().unwrap_or_default());
    let common = if common.is_absolute() { common } else { cwd.join(common) };
    Ok((common, toplevel))
}

/// Canonicalized so every worktree of one repository names it the same.
fn locks_under(common: &Path) -> anyhow::Result<PathBuf> {
    let dir = common.join("ops").join("locks");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    std::fs::canonicalize(&dir).with_context(|| format!("resolving {}", dir.display()))
}

/// `<git-common-dir>/ops/locks` for the repository containing `cwd`.
///
/// # Errors
///
/// `cwd` is not inside a git repository, or the directory cannot be created.
pub fn locks_dir(cwd: &Path) -> anyhow::Result<PathBuf> {
    let (common, _) = git_anchors(cwd)?;
    locks_under(&common)
}

/// A lock name becomes a file name: no separators, no leading dot or dash.
///
/// # Errors
///
/// The name is empty, starts with `.` or `-`, or leaves `[A-Za-z0-9._-]`.
pub fn validate_name(name: &str) -> anyhow::Result<()> {
    let valid = !name.is_empty()
        && !name.starts_with(['.', '-'])
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if valid {
        Ok(())
    } else {
        anyhow::bail!(
            "invalid lock name {name:?}: use letters, digits, '.', '_' and '-', \
             not starting with '.' or '-'"
        )
    }
}

fn lock_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.lock"))
}

/// Who holds (or last held) a lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub pid: u32,
    pub host: String,
    pub worktree: String,
    pub command: String,
    /// Seconds since the Unix epoch when the lock was taken.
    pub acquired: u64,
}

impl Holder {
    fn current(worktree: &Path, command: &[OsString]) -> Self {
        Self {
            pid: std::process::id(),
            host: hostname(),
            worktree: worktree.display().to_string(),
            command: command
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(" "),
            acquired: now_secs(),
        }
    }

    /// `key=value` lines; newlines inside a value are flattened so a
    /// command cannot forge extra keys.
    fn render(&self) -> String {
        let clean = |v: &str| v.replace(['\n', '\r'], " ");
        format!(
            "pid={}\nhost={}\nworktree={}\ncommand={}\nacquired={}\n",
            self.pid,
            clean(&self.host),
            clean(&self.worktree),
            clean(&self.command),
            self.acquired
        )
    }

    /// Parse a record; `None` for an empty (released) or unreadable one.
    fn parse(text: &str) -> Option<Self> {
        let mut holder = Self {
            pid: 0,
            host: String::new(),
            worktree: String::new(),
            command: String::new(),
            acquired: 0,
        };
        let mut saw_pid = false;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "pid" => {
                    holder.pid = value.parse().ok()?;
                    saw_pid = true;
                }
                "host" => holder.host = value.to_string(),
                "worktree" => holder.worktree = value.to_string(),
                "command" => holder.command = value.to_string(),
                "acquired" => holder.acquired = value.parse().unwrap_or(0),
                _ => {}
            }
        }
        saw_pid.then_some(holder)
    }
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .or_else(|| std::env::var("HOSTNAME").ok())
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// `12s`, `3m04s`, `2h05m`.
fn format_age(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m{:02}s", secs / 60, secs % 60)
    } else {
        format!("{}h{:02}m", secs / 3600, (secs % 3600) / 60)
    }
}

fn open_lock_file(path: &Path) -> anyhow::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .with_context(|| format!("opening {}", path.display()))
}

fn read_record(file: &mut File) -> Option<Holder> {
    let mut text = String::new();
    file.rewind().ok()?;
    file.read_to_string(&mut text).ok()?;
    Holder::parse(&text)
}

fn write_record(file: &mut File, record: &str) -> std::io::Result<()> {
    file.set_len(0)?;
    file.rewind()?;
    file.write_all(record.as_bytes())?;
    file.sync_data()
}

/// A held lock. Dropping it clears the record and releases the lock.
#[derive(Debug)]
pub struct Guard {
    file: File,
}

impl Drop for Guard {
    fn drop(&mut self) {
        // Clear the record first so a reader never sees a live-looking
        // record on a free lock; the lock itself goes with the handle.
        write_record(&mut self.file, "").ok();
        self.file.unlock().ok();
    }
}

/// How [`acquire`] ended.
#[derive(Debug)]
pub enum Acquired {
    /// The lock is held and the holder recorded.
    Held(Guard),
    /// SIGINT or SIGTERM (the number) arrived first; nothing was recorded.
    Signalled(i32),
}

/// How [`acquire`] waits for a held lock.
pub struct Wait<'a> {
    /// `None` waits indefinitely.
    pub timeout: Option<Duration>,
    /// Gets a one-line notice when the lock is held by someone else.
    pub notice: &'a mut (dyn Write + Send),
    /// A signal from these ends the wait.
    pub signals: &'a mut Signals,
}

/// Take the lock `name` in `dir`, waiting as `wait` says.
///
/// # Errors
///
/// The name is invalid, the lock cannot be taken, the timeout elapsed (the
/// error names the holder), or the record cannot be written.
pub async fn acquire(
    dir: &Path,
    name: &str,
    holder: &Holder,
    wait: Wait<'_>,
) -> anyhow::Result<Acquired> {
    let Wait { timeout, notice, signals } = wait;
    validate_name(name)?;
    let path = lock_path(dir, name);
    let mut file = open_lock_file(&path)?;
    if !try_take(&file, &path)? {
        let who = read_record(&mut file).map_or_else(
            || "another process".to_string(),
            |h| format!("pid {} ({})", h.pid, h.command),
        );
        writeln!(notice, "ops lock: waiting for {name}, held by {who}").ok();
        // Polled rather than a blocking `lock()`, so a signal can end the
        // wait without leaving a thread that might still take the lock.
        let deadline = timeout.and_then(|limit| Instant::now().checked_add(limit));
        loop {
            // Checked before sleeping, so `--timeout 0` fails on the first
            // attempt instead of polling once more.
            if deadline.is_some_and(|d| Instant::now() >= d) {
                anyhow::bail!(
                    "timed out after {}s waiting for lock {name}, held by {who}",
                    timeout.unwrap_or_default().as_secs()
                );
            }
            tokio::select! {
                biased;
                signo = signals.recv() => return Ok(Acquired::Signalled(signo)),
                () = tokio::time::sleep(POLL) => {}
            }
            if try_take(&file, &path)? {
                break;
            }
        }
    }
    write_record(&mut file, &holder.render())
        .with_context(|| format!("recording the holder in {}", path.display()))?;
    Ok(Acquired::Held(Guard { file }))
}

/// One non-blocking attempt: `true` once the lock is ours.
fn try_take(file: &File, path: &Path) -> anyhow::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(std::fs::TryLockError::Error(err)) => {
            Err(err).with_context(|| format!("locking {}", path.display()))
        }
    }
}

/// SIGINT and SIGTERM, caught for the whole of `ops lock` so no signal kills
/// `ops` with its record still written.
#[derive(Debug)]
pub struct Signals {
    #[cfg(unix)]
    streams: Option<(tokio::signal::unix::Signal, tokio::signal::unix::Signal)>,
}

impl Signals {
    /// Catch SIGTERM and SIGINT from now on. Must run inside a tokio runtime.
    ///
    /// # Errors
    ///
    /// A handler cannot be installed.
    pub fn install() -> anyhow::Result<Self> {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{signal, SignalKind};
            let term = signal(SignalKind::terminate()).context("installing the SIGTERM handler")?;
            let int = signal(SignalKind::interrupt()).context("installing the SIGINT handler")?;
            Ok(Self { streams: Some((term, int)) })
        }
        #[cfg(not(unix))]
        {
            Ok(Self {})
        }
    }

    /// Catch nothing: [`Self::recv`] never resolves.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            #[cfg(unix)]
            streams: None,
        }
    }

    async fn recv(&mut self) -> i32 {
        #[cfg(unix)]
        if let Some((term, int)) = &mut self.streams {
            return tokio::select! {
                _ = term.recv() => libc::SIGTERM,
                _ = int.recv() => libc::SIGINT,
            };
        }
        std::future::pending().await
    }

    /// A signal that has already arrived, without waiting for one.
    async fn pending(&mut self) -> Option<i32> {
        tokio::select! {
            biased;
            signo = self.recv() => Some(signo),
            () = std::future::ready(()) => None,
        }
    }
}

/// A lock's state as `status` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockState {
    /// No holder and no leftover record.
    Free,
    /// Held by a live process (the kernel lock is taken). The record may be
    /// `None` for the instant between locking and writing it.
    Held(Option<Holder>),
    /// The lock is free but a holder's record remains: the holder died.
    Stale(Holder),
}

/// Probe one lock without waiting.
///
/// # Errors
///
/// The lock file exists but cannot be opened or probed.
pub fn probe(dir: &Path, name: &str) -> anyhow::Result<LockState> {
    validate_name(name)?;
    let path = lock_path(dir, name);
    if !path.exists() {
        return Ok(LockState::Free);
    }
    let mut file = open_lock_file(&path)?;
    let record = read_record(&mut file);
    // A shared probe conflicts with a holder's exclusive lock but not with
    // another status probe.
    match file.try_lock_shared() {
        Ok(()) => {
            // Re-read under the lock: a holder may have released between
            // the first read and the probe.
            let record = read_record(&mut file);
            file.unlock().ok();
            Ok(record.map_or(LockState::Free, LockState::Stale))
        }
        Err(std::fs::TryLockError::WouldBlock) => Ok(LockState::Held(record)),
        Err(std::fs::TryLockError::Error(err)) => {
            Err(err).with_context(|| format!("probing {}", path.display()))
        }
    }
}

/// Every lock name with a file in `dir`, sorted.
///
/// # Errors
///
/// `dir` cannot be read.
fn lock_names(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".lock").map(str::to_string)
        })
        .filter(|name| validate_name(name).is_ok())
        .collect();
    names.sort();
    Ok(names)
}

fn describe(holder: &Holder) -> String {
    format!(
        "pid {} on {}, worktree {}, age {}, command: {}",
        holder.pid,
        holder.host,
        holder.worktree,
        format_age(now_secs().saturating_sub(holder.acquired)),
        holder.command
    )
}

/// `ops lock status [<name>]`, writer-injectable.
///
/// # Errors
///
/// A name is invalid, or a lock cannot be probed, or writing `out` failed.
pub fn status_to(dir: &Path, name: Option<&str>, out: &mut dyn Write) -> anyhow::Result<()> {
    let names = match name {
        Some(name) => vec![name.to_string()],
        None => lock_names(dir)?,
    };
    if names.is_empty() {
        writeln!(out, "No locks.").context("printing the lock status")?;
    }
    for name in &names {
        let line = match probe(dir, name)? {
            LockState::Free => format!("{name}: free"),
            LockState::Held(Some(holder)) => {
                format!("{name}: held (alive) — {}", describe(&holder))
            }
            LockState::Held(None) => format!("{name}: held (alive) — holder still recording"),
            LockState::Stale(holder) => format!(
                "{name}: stale (holder dead, lock free) — {}; clear with `ops lock break {name}`",
                describe(&holder)
            ),
        };
        writeln!(out, "{line}").context("printing the lock status")?;
    }
    Ok(())
}

/// `ops lock break <name>`: clear a dead holder's record. A live holder's
/// kernel lock goes only with its process, so the error names it.
///
/// # Errors
///
/// The name is invalid, the lock is held, or the record cannot be cleared.
pub fn break_to(dir: &Path, name: &str, out: &mut dyn Write) -> anyhow::Result<()> {
    match probe(dir, name)? {
        LockState::Free => {
            writeln!(out, "{name}: not held, nothing to break").context("printing")?;
        }
        LockState::Held(holder) => {
            let who = holder.map_or_else(|| "a live process".to_string(), |h| describe(&h));
            anyhow::bail!(
                "refusing to break {name}: held by {who} — the holder is alive; stop it \
                 and the lock is released"
            );
        }
        LockState::Stale(holder) => {
            let path = lock_path(dir, name);
            let mut file = open_lock_file(&path)?;
            match file.try_lock() {
                Ok(()) => {
                    write_record(&mut file, "")
                        .with_context(|| format!("clearing {}", path.display()))?;
                    file.unlock().ok();
                    writeln!(out, "{name}: cleared the stale record of {}", describe(&holder))
                        .context("printing")?;
                }
                Err(_) => anyhow::bail!("{name} was taken while breaking it; re-run status"),
            }
        }
    }
    Ok(())
}

/// `ops lock <name> [--timeout SECS] -- <cmd…>`: hold the lock for the
/// command's lifetime and exit with its status. A SIGINT/SIGTERM before the
/// command starts releases the lock without running it; exit is `128 + signo`.
///
/// # Errors
///
/// No command, no runtime, the lock cannot be taken, or the spawn failed.
pub fn run_locked(
    cwd: &Path,
    name: &str,
    command: &[OsString],
    timeout: Option<Duration>,
) -> anyhow::Result<ExitCode> {
    let Some((program, args)) = command.split_first() else {
        anyhow::bail!("no command given: ops lock <name> -- <command…>");
    };
    let (common, toplevel) = git_anchors(cwd)?;
    let dir = locks_under(&common)?;
    let worktree = if toplevel.as_os_str().is_empty() { cwd.to_path_buf() } else { toplevel };
    let holder = Holder::current(&worktree, command);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("building the lock runtime")?;
    let code = runtime.block_on(async {
        let mut signals = Signals::install()?;
        let wait = Wait { timeout, notice: &mut std::io::stderr(), signals: &mut signals };
        let acquired = acquire(&dir, name, &holder, wait).await?;
        let guard = match acquired {
            Acquired::Held(guard) => guard,
            Acquired::Signalled(signo) => return Ok(crate::shell_exit_code_for_signal(signo)),
        };
        if let Some(signo) = signals.pending().await {
            drop(guard);
            return Ok(crate::shell_exit_code_for_signal(signo));
        }
        let entry = held_entry(holder.pid, &held_key(&dir, name));
        let held = held_with(std::env::var_os(HELD_ENV).as_deref(), &entry);
        let code = run_child(program, args, &held, &mut signals).await?;
        drop(guard);
        anyhow::Ok(code)
    })?;
    Ok(ExitCode::from(code))
}

/// Run the child, forwarding caught signals, and map its end to its own exit
/// code or `128 + signo`.
///
/// # Errors
///
/// The child cannot be spawned or waited for.
async fn run_child(
    program: &OsString,
    args: &[OsString],
    held: &std::ffi::OsStr,
    signals: &mut Signals,
) -> anyhow::Result<u8> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args).env(HELD_ENV, held);
    // Nothing else in this process spawns while the locked command runs, so
    // the lock is uncontended and taking it on the runtime thread is safe.
    #[expect(clippy::disallowed_methods, reason = "the spawn runs under spawn_locked")]
    let mut child = ops_core::subprocess::spawn_locked(|| cmd.spawn())
        .with_context(|| format!("spawning {}", program.to_string_lossy()))?;
    let mut received: Option<i32> = None;
    loop {
        tokio::select! {
            status = child.wait() => {
                let status = status.context("waiting for the locked command")?;
                return Ok(exit_code(status, received));
            }
            signo = signals.recv() => {
                received = Some(signo);
                if !tty_already_delivered(signo) {
                    forward(&child, signo);
                }
            }
        }
    }
}

/// Whether the terminal already delivered `signo` to the child: it shares
/// `ops`'s foreground process group, so forwarding a Ctrl-C would make it two
/// (read as "force abort"). SIGTERM is never tty-generated, so always forwarded.
#[cfg(unix)]
#[expect(unsafe_code, reason = "tcgetpgrp/getpgrp FFI; see the SAFETY comment")]
fn tty_already_delivered(signo: i32) -> bool {
    use std::os::fd::AsRawFd as _;
    if signo != libc::SIGINT {
        return false;
    }
    // No controlling terminal (CI, a daemon, a pipe) means no tty-generated
    // signal: whatever `ops` caught was sent to it, and must be forwarded.
    let Ok(tty) = File::open("/dev/tty") else {
        return false;
    };
    // SAFETY: both calls take plain integers and dereference nothing;
    // `tty` is an open descriptor that outlives the `tcgetpgrp` call.
    let (foreground, ours) = unsafe { (libc::tcgetpgrp(tty.as_raw_fd()), libc::getpgrp()) };
    foreground > 0 && foreground == ours
}

/// No signals are caught off unix, so none was delivered by a terminal.
#[cfg(not(unix))]
const fn tty_already_delivered(_signo: i32) -> bool {
    false
}

/// Send `signo` to the child, if it is still running.
#[cfg(unix)]
#[expect(unsafe_code, reason = "libc::kill FFI; see the SAFETY comment")]
fn forward(child: &tokio::process::Child, signo: i32) {
    let Some(pid) = child.id().and_then(|pid| libc::pid_t::try_from(pid).ok()) else {
        return;
    };
    // SAFETY: `kill(2)` takes two plain integers and dereferences nothing.
    // `pid` is our own not-yet-reaped child (tokio reaps it only in
    // `wait`, which has not returned), so it cannot name a recycled pid.
    unsafe {
        libc::kill(pid, signo);
    }
}

/// No signals are caught off unix, so there is nothing to forward.
#[cfg(not(unix))]
const fn forward(_child: &tokio::process::Child, _signo: i32) {}

/// The child's exit code; a signal death — the child's own, or `ops`'s
/// forwarded one — maps to the shell's `128 + signo`.
fn exit_code(status: std::process::ExitStatus, received: Option<i32>) -> u8 {
    let by_signal = {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt as _;
            status.signal().or(received)
        }
        #[cfg(not(unix))]
        {
            received
        }
    };
    if let Some(code) = status.code() {
        return u8::try_from(code).unwrap_or(1);
    }
    by_signal.map_or(1, crate::shell_exit_code_for_signal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_locks_accumulate_and_match_whole_keys() {
        let dir = Path::new("/repo/.git/ops/locks");
        let backlog = held_key(dir, "code-review-backlog");
        let merge = held_key(dir, "code-review-merge");
        let outer = held_with(None, &held_entry(10, &backlog));
        assert_eq!(outer, format!("10 {backlog}").as_str());
        let inner = held_with(Some(&outer), &held_entry(11, &merge));
        assert_eq!(inner, format!("10 {backlog}\n11 {merge}").as_str());
        assert_eq!(held_with(Some(std::ffi::OsStr::new("")), "x"), "x");

        assert_eq!(inherited_holders(Some(&inner), &merge), [11]);
        assert_eq!(inherited_holders(Some(&inner), &backlog), [10]);
        let partial = held_key(dir, "code-review");
        assert!(inherited_holders(Some(&inner), &partial).is_empty(), "whole keys only");
        assert!(
            inherited_holders(None, &merge).is_empty(),
            "expected empty: {:?}",
            inherited_holders(None, &merge)
        );
        let bare = held_with(None, &merge);
        assert!(inherited_holders(Some(&bare), &merge).is_empty(), "a line without a pid");
    }

    #[test]
    fn a_held_lock_does_not_cover_the_same_name_in_another_repository() {
        let ours = held_key(Path::new("/a/.git/ops/locks"), "code-review-merge");
        let held = held_with(None, &held_entry(10, &ours));
        let other = held_key(Path::new("/b/.git/ops/locks"), "code-review-merge");
        assert!(
            inherited_holders(Some(&held), &other).is_empty(),
            "expected empty: {:?}",
            inherited_holders(Some(&held), &other)
        );
    }

    #[test]
    fn an_inherited_entry_covers_only_while_its_process_holds_the_lock() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = tmp.path();
        let me = std::process::id();
        let held_by = |pid| still_held_by(dir, "merge", pid).expect("probe");
        assert!(!held_by(me), "never taken");

        let guard = take(dir, "merge").expect("take");
        assert!(held_by(me));
        assert!(!held_by(me + 1), "held by another process");
        drop(guard);
        assert!(!held_by(me), "its holder released it");
    }

    fn holder(pid: u32) -> Holder {
        Holder {
            pid,
            host: hostname(),
            worktree: "/wt".to_string(),
            command: "ops verify".to_string(),
            acquired: now_secs(),
        }
    }

    fn take(dir: &Path, name: &str) -> anyhow::Result<Guard> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        let acquired = runtime.block_on(acquire(
            dir,
            name,
            &holder(std::process::id()),
            Wait {
                timeout: Some(Duration::from_millis(300)),
                notice: &mut std::io::sink(),
                signals: &mut Signals::none(),
            },
        ))?;
        match acquired {
            Acquired::Held(guard) => Ok(guard),
            Acquired::Signalled(signo) => anyhow::bail!("signal {signo} without signal handling"),
        }
    }

    fn status(dir: &Path, name: Option<&str>) -> String {
        let mut out = Vec::new();
        status_to(dir, name, &mut out).expect("status");
        String::from_utf8(out).expect("utf8")
    }

    /// `flock` locks belong to an open file description, so two handles in
    /// one process contend like two processes.
    #[test]
    fn a_held_lock_blocks_a_second_acquirer_until_released() {
        let dir = tempfile::tempdir().expect("tempdir");
        let first = take(dir.path(), "merge").expect("first");
        let err = take(dir.path(), "merge").expect_err("contended");
        assert!(format!("{err:#}").contains("timed out"), "got: {err:#}");
        assert!(format!("{err:#}").contains("ops verify"), "names the holder");
        assert!(matches!(probe(dir.path(), "merge").expect("probe"), LockState::Held(Some(_))));
        let text = status(dir.path(), Some("merge"));
        assert!(text.contains("held (alive)"), "got: {text}");
        assert!(text.contains("worktree /wt"), "got: {text}");
        drop(first);
        take(dir.path(), "merge").expect("free after release");
    }

    /// The runtime clock is paused, so it moves only if `acquire` sleeps.
    #[test]
    fn a_zero_timeout_fails_without_polling() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _first = take(dir.path(), "merge").expect("first");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .expect("runtime");
        let (err, slept) = runtime.block_on(async {
            let started = tokio::time::Instant::now();
            let err = acquire(
                dir.path(),
                "merge",
                &holder(std::process::id()),
                Wait {
                    timeout: Some(Duration::ZERO),
                    notice: &mut std::io::sink(),
                    signals: &mut Signals::none(),
                },
            )
            .await
            .expect_err("contended");
            (err, started.elapsed())
        });
        assert!(format!("{err:#}").contains("timed out"), "got: {err:#}");
        assert_eq!(slept, Duration::ZERO, "slept before failing");
    }

    #[test]
    fn a_dead_holders_record_is_stale_and_does_not_block() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(lock_path(dir.path(), "merge"), holder(u32::MAX - 1).render())
            .expect("seed");
        assert!(matches!(probe(dir.path(), "merge").expect("probe"), LockState::Stale(_)));
        let text = status(dir.path(), None);
        assert!(text.contains("merge: stale"), "got: {text}");

        let mut out = Vec::new();
        break_to(dir.path(), "merge", &mut out).expect("break");
        assert_eq!(probe(dir.path(), "merge").expect("probe"), LockState::Free);

        std::fs::write(lock_path(dir.path(), "merge"), holder(u32::MAX - 1).render())
            .expect("reseed");
        take(dir.path(), "merge").expect("a stale record never blocks");
    }

    #[test]
    fn break_refuses_a_live_holder() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _held = take(dir.path(), "merge").expect("take");
        let err = break_to(dir.path(), "merge", &mut Vec::new()).expect_err("live");
        assert!(format!("{err:#}").contains("refusing"), "got: {err:#}");
    }

    #[test]
    fn release_clears_the_record_and_frees_the_lock() {
        let dir = tempfile::tempdir().expect("tempdir");
        let result: anyhow::Result<()> = (|| {
            let _guard = take(dir.path(), "merge")?;
            anyhow::bail!("the locked step failed")
        })();
        assert!(result.is_err());
        assert_eq!(probe(dir.path(), "merge").expect("probe"), LockState::Free);
        assert_eq!(std::fs::read_to_string(lock_path(dir.path(), "merge")).expect("read"), "");
    }

    #[test]
    fn names_are_restricted_to_a_safe_alphabet() {
        for bad in ["", "../x", "a/b", ".hidden", "-x", "a b"] {
            assert!(validate_name(bad).is_err(), "{bad:?} accepted");
        }
        for good in ["merge", "code-review.backlog", "wave_1"] {
            validate_name(good).expect(good);
        }
    }

    #[test]
    fn record_round_trips_and_flattens_newlines() {
        let mut h = holder(42);
        h.command = "sh -c 'a\npid=1'".to_string();
        let parsed = Holder::parse(&h.render()).expect("parse");
        assert_eq!(parsed.pid, 42);
        assert_eq!(parsed.command, "sh -c 'a pid=1'");
        assert_eq!(Holder::parse(""), None);
    }

    #[test]
    fn age_formats() {
        assert_eq!(format_age(5), "5s");
        assert_eq!(format_age(184), "3m04s");
        assert_eq!(format_age(7500), "2h05m");
    }
}
