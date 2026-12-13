//! Bounded-wait subprocess execution.
//!
//! [`run_with_timeout`] kills the child and returns [`RunError::Timeout`] when the
//! deadline expires, so network-touching cargo subprocesses never hang. Override the
//! default with `OPS_SUBPROCESS_TIMEOUT_SECS` (see [`default_timeout`]).
//!
//! Sync-only: the wait blocks the calling thread, so async callers must use
//! `tokio::task::spawn_blocking`. No signal handlers are installed; a signal that does
//! not reach the child's process group leaves it running until the deadline.

mod cap;
mod drain;
mod spawn;

use std::io;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Duration;
use wait_timeout::ChildExt;

pub use cap::{
    default_timeout, DEFAULT_OUTPUT_BYTE_CAP, FALLBACK_TIMEOUT, MAX_TIMEOUT_SECS, OUTPUT_CAP_ENV,
    TIMEOUT_ENV,
};

pub use spawn::{output_locked, spawn_child_locked, spawn_locked, status_locked};

use cap::output_byte_cap;
use drain::{
    await_drain, collect_drain, drain_after_timeout, instant_after, spawn_drain, DRAIN_GRACE,
};

/// Returned when [`run_with_timeout`] kills a child that outran the deadline.
#[derive(Debug)]
#[non_exhaustive]
pub struct TimeoutError {
    pub label: String,
    pub timeout: Duration,
}

impl std::fmt::Display for TimeoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} timed out after {}s", self.label, self.timeout.as_secs())
    }
}

impl std::error::Error for TimeoutError {}

/// Returned when [`run_with_timeout`] cannot spawn the child process; names the
/// label and program so a bare `os error 2` is self-describing.
#[derive(Debug)]
#[non_exhaustive]
pub struct SpawnError {
    pub label: String,
    pub program: String,
    pub source: io::Error,
}

impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: failed to spawn {}: {}", self.label, self.program, self.source)
    }
}

impl std::error::Error for SpawnError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// Error returned by [`run_with_timeout`]: spawn failed, post-spawn IO failed, or the
/// child outran the deadline.
#[derive(Debug)]
#[non_exhaustive]
pub enum RunError {
    Io(io::Error),
    Spawn(SpawnError),
    Timeout(TimeoutError),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Spawn(e) => write!(f, "{e}"),
            Self::Timeout(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Spawn(e) => Some(e),
            Self::Timeout(e) => Some(e),
        }
    }
}

impl From<io::Error> for RunError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<SpawnError> for RunError {
    fn from(e: SpawnError) -> Self {
        Self::Spawn(e)
    }
}

impl From<TimeoutError> for RunError {
    fn from(e: TimeoutError) -> Self {
        Self::Timeout(e)
    }
}

/// Run `cmd` with stdout/stderr captured, returning its [`Output`]. Kills the child and
/// returns [`RunError::Timeout`] when the deadline expires. Blocking; see the module docs.
///
/// An empty `stdout`/`stderr` always means the child wrote nothing: a drain that panics
/// or fails before its first byte is an error, and a mid-read failure keeps the bytes read.
///
/// # Errors
///
/// - [`RunError::Spawn`] if the child cannot be spawned.
/// - [`RunError::Io`] if waiting fails, a drain thread panics, or a drain fails before
///   capturing any byte.
/// - [`RunError::Timeout`] if the child outruns `timeout`, or exited in time but a
///   surviving descendant kept a pipe open past the drain bound.
pub fn run_with_timeout(
    cmd: &mut Command,
    timeout: Duration,
    label: &str,
) -> Result<Output, RunError> {
    run_with_timeout_inner(cmd, timeout, label, output_byte_cap())
}

/// Render command words as one shell-quoted display line, falling back to a plain
/// space join for words `shlex` refuses (non-UTF-8), so the line is never dropped.
#[must_use]
pub fn shell_join(words: &[String]) -> String {
    shlex::try_join(words.iter().map(String::as_str)).unwrap_or_else(|_| words.join(" "))
}

fn run_with_timeout_inner(
    cmd: &mut Command,
    timeout: Duration,
    label: &str,
    cap: usize,
) -> Result<Output, RunError> {
    let deadline = instant_after(timeout);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let mut child = spawn_child_locked(cmd).map_err(|e| {
        RunError::Spawn(SpawnError {
            label: label.to_string(),
            program: cmd.get_program().to_string_lossy().into_owned(),
            source: e,
        })
    })?;

    // Each buffer is capped near `cap`; bytes past it are still read off the pipe so the
    // child never blocks on a full pipe, and drain failures are logged by `collect_drain`.
    let stdout_handle = child.stdout.take().map(|p| spawn_drain(p, cap));
    let stderr_handle = child.stderr.take().map(|p| spawn_drain(p, cap));

    let Some(status) = child.wait_timeout(timeout)? else {
        // Kill so the drains see EOF; a grandchild may still hold inherited pipe ends, so
        // `drain_after_timeout` bounds that wait.
        let _ = child.kill();
        let _ = child.wait();
        drain_after_timeout(stdout_handle, stderr_handle, label);
        return Err(RunError::Timeout(TimeoutError { label: label.to_string(), timeout }));
    };

    // A grandchild left running keeps the pipes open after exit: bound the drain by the
    // remaining deadline, with a short grace so a child exiting at the deadline can flush.
    let drain_until = deadline.max(instant_after(DRAIN_GRACE));
    let stdout_piped = stdout_handle.is_some();
    let stderr_piped = stderr_handle.is_some();
    let stdout_handle = await_drain(stdout_handle, drain_until, label, "stdout", "exited");
    let stderr_handle = await_drain(stderr_handle, drain_until, label, "stderr", "exited");
    if (stdout_piped && stdout_handle.is_none()) || (stderr_piped && stderr_handle.is_none()) {
        return Err(RunError::Timeout(TimeoutError { label: label.to_string(), timeout }));
    }
    let stdout = collect_drain(stdout_handle, label, "stdout")?;
    let stderr = collect_drain(stderr_handle, label, "stderr")?;

    Ok(Output { status, stdout, stderr })
}

/// Run `cargo <args...>` in `working_dir` under [`run_with_timeout`], with
/// `op_default` overridable by `OPS_SUBPROCESS_TIMEOUT_SECS`.
///
/// # Errors
///
/// Returns [`RunError::Spawn`] if the subprocess fails to spawn and
/// [`RunError::Timeout`] if it outruns the (possibly env-overridden) deadline.
pub fn run_cargo(
    args: &[&str],
    working_dir: &Path,
    op_default: Duration,
    label: &str,
) -> Result<Output, RunError> {
    run_cargo_bounded(args, working_dir, default_timeout(op_default), label)
}

/// [`run_cargo`] with a caller-computed ceiling: unlike `op_default`, `timeout` is not
/// raised by `OPS_SUBPROCESS_TIMEOUT_SECS`.
///
/// # Errors
///
/// Returns [`RunError::Spawn`] if the subprocess fails to spawn and
/// [`RunError::Timeout`] if the child outruns `timeout`.
pub fn run_cargo_bounded(
    args: &[&str],
    working_dir: &Path,
    timeout: Duration,
    label: &str,
) -> Result<Output, RunError> {
    run_with_timeout(
        Command::new(resolve_cargo_bin()).args(args).current_dir(working_dir),
        timeout,
        label,
    )
}

/// Resolve the cargo binary, honouring `$CARGO` so nested cargo calls stay
/// on the parent toolchain.
#[must_use]
pub fn resolve_cargo_bin() -> std::ffi::OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// Resolve the rustup binary, honouring `$RUSTUP` like [`resolve_cargo_bin`].
#[must_use]
pub fn resolve_rustup_bin() -> std::ffi::OsString {
    std::env::var_os("RUSTUP").unwrap_or_else(|| "rustup".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    mod cargo_bin {
        use super::*;
        use serial_test::serial;

        const CARGO_ENV: &str = "CARGO";

        #[test]
        #[serial]
        fn honours_cargo_env_when_set() {
            unsafe { std::env::set_var(CARGO_ENV, "/opt/toolchain/bin/cargo") };
            let resolved = resolve_cargo_bin();
            unsafe { std::env::remove_var(CARGO_ENV) };
            assert_eq!(resolved, std::ffi::OsString::from("/opt/toolchain/bin/cargo"));
        }

        #[test]
        #[serial]
        fn falls_back_to_literal_cargo_when_unset() {
            unsafe { std::env::remove_var(CARGO_ENV) };
            let resolved = resolve_cargo_bin();
            assert_eq!(resolved, std::ffi::OsString::from("cargo"));
        }

        const RUSTUP_ENV: &str = "RUSTUP";

        #[test]
        #[serial]
        fn rustup_honours_env_when_set() {
            unsafe { std::env::set_var(RUSTUP_ENV, "/opt/toolchain/bin/rustup") };
            let resolved = resolve_rustup_bin();
            unsafe { std::env::remove_var(RUSTUP_ENV) };
            assert_eq!(resolved, std::ffi::OsString::from("/opt/toolchain/bin/rustup"));
        }

        #[test]
        #[serial]
        fn rustup_falls_back_to_literal_when_unset() {
            unsafe { std::env::remove_var(RUSTUP_ENV) };
            let resolved = resolve_rustup_bin();
            assert_eq!(resolved, std::ffi::OsString::from("rustup"));
        }
    }

    #[test]
    fn completes_before_timeout() {
        let out = run_with_timeout(
            Command::new("sh").args(["-c", "printf hello"]),
            Duration::from_secs(5),
            "sh echo",
        )
        .expect("fast command should not time out");
        assert!(out.status.success());
        assert_eq!(out.stdout, b"hello");
    }

    /// A missing binary must surface as `RunError::Spawn` naming label and program.
    #[test]
    fn spawn_failure_includes_label_and_program() {
        let err = run_with_timeout(
            &mut Command::new("ops-nonexistent-binary-task-0925"),
            Duration::from_secs(5),
            "cargo metadata",
        )
        .expect_err("missing binary should fail to spawn");
        let rendered = err.to_string();
        assert!(
            rendered.contains("cargo metadata"),
            "rendered error {rendered:?} should contain caller label"
        );
        assert!(
            rendered.contains("ops-nonexistent-binary-task-0925"),
            "rendered error {rendered:?} should contain program name"
        );
        match err {
            RunError::Spawn(s) => {
                assert_eq!(s.label, "cargo metadata");
                assert_eq!(s.program, "ops-nonexistent-binary-task-0925");
                assert_eq!(s.source.kind(), io::ErrorKind::NotFound);
                let src = std::error::Error::source(&s)
                    .expect("SpawnError::source must expose the io::Error");
                assert!(src.to_string().contains("No such file"));
            }
            other => panic!("expected RunError::Spawn, got {other:?}"),
        }
    }

    #[test]
    fn truncates_output_past_cap() {
        const CAP: usize = 64 * 1024;
        const TOTAL: usize = 256 * 1024;
        let script = format!("head -c {TOTAL} /dev/zero");
        let out = run_with_timeout_inner(
            Command::new("sh").args(["-c", &script]),
            Duration::from_secs(10),
            "sec-33 cap test",
            CAP,
        )
        .expect("child should complete within timeout");
        assert!(out.status.success(), "child exited non-zero: {out:?}");
        assert!(
            out.stdout.len() <= CAP,
            "captured stdout {} exceeded cap {}",
            out.stdout.len(),
            CAP
        );
        assert_eq!(
            out.stdout.len(),
            CAP,
            "expected the buffer to fill exactly to the cap when child output > cap"
        );
    }

    #[test]
    fn fires_timeout_on_hung_subprocess() {
        let err = run_with_timeout(
            Command::new("sh").args(["-c", "sleep 30"]),
            Duration::from_millis(300),
            "sh sleep",
        )
        .expect_err("slow command should time out");
        match err {
            RunError::Timeout(t) => {
                assert_eq!(t.label, "sh sleep");
                assert_eq!(t.timeout, Duration::from_millis(300));
            }
            RunError::Io(e) => panic!("expected timeout, got io error: {e}"),
            RunError::Spawn(e) => panic!("expected timeout, got spawn error: {e}"),
        }
    }

    /// Killing the timed-out child does not close pipe ends a grandchild inherited,
    /// so the post-kill drain must be bounded.
    #[cfg(unix)]
    #[test]
    fn timeout_returns_promptly_when_a_grandchild_holds_the_pipes() {
        let started = std::time::Instant::now();
        let err = run_with_timeout(
            Command::new("sh").args(["-c", "sleep 5 & sleep 5"]),
            Duration::from_millis(300),
            "sh orphan",
        )
        .expect_err("slow command should time out");
        let elapsed = started.elapsed();

        assert!(matches!(err, RunError::Timeout(_)), "expected timeout, got {err:?}");
        assert!(
            elapsed < Duration::from_secs(3),
            "must not wait out the surviving grandchild; elapsed = {elapsed:?}"
        );
    }

    /// The drain is bounded after a clean exit too, not only after a timeout kill.
    #[cfg(unix)]
    #[test]
    fn success_returns_within_timeout_when_a_grandchild_holds_the_pipes() {
        let timeout = Duration::from_millis(300);
        let started = std::time::Instant::now();
        let (logs, result) = crate::test_utils::capture_tracing(tracing::Level::WARN, || {
            run_with_timeout(
                Command::new("sh").args(["-c", "sleep 5 & exit 0"]),
                timeout,
                "sh lingering grandchild",
            )
        });
        let elapsed = started.elapsed();

        assert!(
            elapsed < Duration::from_secs(3),
            "must not wait out the surviving grandchild; elapsed = {elapsed:?}"
        );
        assert!(
            matches!(result, Err(RunError::Timeout(_))),
            "an incomplete capture must surface as a timeout, got {result:?}"
        );
        assert!(logs.contains("sh lingering grandchild"), "warn must name the label: {logs}");
        assert!(logs.contains("stdout"), "warn must name the stream: {logs}");
    }
}
