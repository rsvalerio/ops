//! Bounded-wait `git diff --cached` probe shared by hook crates.

use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// Grace period to drain stderr after the child exits.
const STDERR_DRAIN_GRACE: Duration = Duration::from_millis(500);

/// Most bytes of the child's stderr kept; it is rendered verbatim into the
/// hook's error output, so the excess is read and discarded.
pub const MAX_STDERR_BYTES: u64 = 64 * 1024;

/// Marker appended to captured stderr past [`MAX_STDERR_BYTES`].
pub const STDERR_TRUNCATED_MARKER: &str = "[stderr truncated]";

/// Typed failure for [`has_staged_files_with_timeout`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum HasStagedFilesError {
    /// The probe process could not be started.
    #[error("failed to run `{program} diff --cached`")]
    Spawn {
        /// The program the probe tried to run.
        program: String,
        /// The error the spawn returned.
        #[source]
        source: std::io::Error,
    },
    /// The probe did not exit within `timeout`; it was killed and reaped.
    #[error("`{program} diff --cached` timed out after {timeout:?}")]
    Timeout {
        /// The program the probe ran.
        program: String,
        /// The bounded wait that elapsed.
        timeout: Duration,
    },
    /// The probe exited with a status other than 0 ("nothing staged") or 1
    /// ("staged changes"), such as git's 128 outside a repository.
    #[error("`{program} diff --cached` failed (exit {exit_code:?}): {stderr}")]
    NonZeroExit {
        /// The program the probe ran.
        program: String,
        /// The exit code; `None` when the child was killed by a signal.
        exit_code: Option<i32>,
        /// The child's stderr, lossy UTF-8 and trimmed, capped at
        /// [`MAX_STDERR_BYTES`] and then ending with [`STDERR_TRUNCATED_MARKER`].
        stderr: String,
    },
    /// Waiting on the started probe failed, so its exit status is unknown.
    #[error("failed to wait for `{program} diff --cached`")]
    Io {
        /// The program the probe ran.
        program: String,
        /// The error the wait returned.
        #[source]
        source: std::io::Error,
    },
}

/// Read `env_var` as seconds, clamped to `max_secs` (with a warn) so an env
/// value cannot disable the bounded wait. `None` for unset, zero or unparseable.
pub fn git_timeout_from_env(env_var: &str, max_secs: u64) -> Option<Duration> {
    let Ok(raw) = std::env::var(env_var) else {
        return None;
    };
    match raw.parse::<u64>() {
        Ok(0) | Err(_) => {
            // Debug-format: the raw value must not forge log lines via newlines/ANSI.
            tracing::warn!(
                env = env_var,
                value = ?raw,
                "unparseable or zero value; falling back to default timeout"
            );
            None
        }
        Ok(n) => {
            let clamped = n.min(max_secs);
            if clamped < n {
                tracing::warn!(
                    env = env_var,
                    requested_secs = n,
                    ceiling_secs = max_secs,
                    "clamping to upper bound; bounded execution is the hook's contract"
                );
            }
            Some(Duration::from_secs(clamped))
        }
    }
}

/// Wait up to `timeout` for the stderr drain; empty on timeout or a dead drain thread.
pub fn read_stderr_bounded(
    stderr_rx: &Receiver<Vec<u8>>,
    timeout: Duration,
    program: &str,
) -> Vec<u8> {
    match stderr_rx.recv_timeout(timeout) {
        Ok(bytes) => bytes,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Vec::new(),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            tracing::debug!(
                program = ?program,
                "stderr drain thread disconnected before sending; using empty stderr"
            );
            Vec::new()
        }
    }
}

/// Returns `true` if `git diff --cached --quiet` reports staged changes in
/// `dir`, with a hard upper bound on wall-clock time.
///
/// No `--diff-filter`: deletions, type changes and unmerged paths count too,
/// or a delete-only index would skip the pre-commit gate with exit 0.
///
/// # Single-shot-process only
///
/// The stderr drain thread is fire-and-forget and lives until every holder of
/// the pipe (orphan grandchildren included) exits. Do not call this from a
/// long-lived host: each hung child pins a thread, an FD and a buffer.
///
/// # Errors
///
/// [`HasStagedFilesError`] if `git` cannot be spawned, does not exit within
/// `timeout`, or exits with a status that is neither "staged files" nor
/// "none staged".
pub fn has_staged_files_with_timeout(
    program: &str,
    dir: &Path,
    timeout: Duration,
) -> Result<bool, HasStagedFilesError> {
    let mut child = spawn_diff_cached(program, dir)?;
    let stderr_rx = spawn_stderr_drain(&mut child);
    let status = wait_bounded(&mut child, timeout, program)?;
    let stderr_bytes = read_stderr_bounded(&stderr_rx, STDERR_DRAIN_GRACE, program);
    classify_diff_exit(status, &stderr_bytes, program)
}

/// Spawn `git diff --cached --quiet` in `dir`, stderr piped for the drain.
fn spawn_diff_cached(
    program: &str,
    dir: &Path,
) -> Result<std::process::Child, HasStagedFilesError> {
    use std::process::{Command, Stdio};

    let mut cmd = Command::new(program);
    cmd.current_dir(dir)
        .args(["diff", "--cached", "--quiet"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    ops_core::subprocess::spawn_child_locked(&mut cmd)
        .map_err(|e| HasStagedFilesError::Spawn { program: program.to_string(), source: e })
}

/// Drain the child's stderr on a thread, returning the receiver.
///
/// A channel, not a `JoinHandle`, so an orphaned grandchild holding the pipe
/// cannot stall a `join()`. The impossible `None` arm drops the sender rather
/// than panicking.
fn spawn_stderr_drain(child: &mut std::process::Child) -> Receiver<Vec<u8>> {
    let (stderr_tx, stderr_rx) = std::sync::mpsc::channel::<Vec<u8>>();
    match child.stderr.take() {
        Some(stderr_pipe) => {
            std::thread::spawn(move || {
                let _ = stderr_tx.send(drain_capped(stderr_pipe, MAX_STDERR_BYTES));
            });
        }
        None => drop(stderr_tx),
    }
    stderr_rx
}

/// Read `reader` to EOF, keeping at most `cap` bytes; draining past the cap
/// keeps the child from blocking on a full pipe.
fn drain_capped(mut reader: impl std::io::Read, cap: u64) -> Vec<u8> {
    use std::io::Read as _;

    let mut buf = Vec::new();
    let _ = (&mut reader).take(cap).read_to_end(&mut buf);
    let discarded = std::io::copy(&mut reader, &mut std::io::sink()).unwrap_or(0);
    if discarded > 0 {
        buf.push(b'\n');
        buf.extend_from_slice(STDERR_TRUNCATED_MARKER.as_bytes());
    }
    buf
}

/// Wait for the child with a hard deadline, killing it on timeout.
fn wait_bounded(
    child: &mut std::process::Child,
    timeout: Duration,
    program: &str,
) -> Result<std::process::ExitStatus, HasStagedFilesError> {
    use wait_timeout::ChildExt;

    match child.wait_timeout(timeout) {
        Ok(Some(status)) => Ok(status),
        Ok(None) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(HasStagedFilesError::Timeout { program: program.to_string(), timeout })
        }
        Err(source) => Err(HasStagedFilesError::Io { program: program.to_string(), source }),
    }
}

/// Exit 0 = nothing staged, 1 = staged; anything else (e.g. 128 outside a
/// repo) is an error.
fn classify_diff_exit(
    status: std::process::ExitStatus,
    stderr_bytes: &[u8],
    program: &str,
) -> Result<bool, HasStagedFilesError> {
    match status.code() {
        Some(0) => Ok(false),
        Some(1) => Ok(true),
        _ => {
            let stderr = String::from_utf8_lossy(stderr_bytes).trim().to_string();
            Err(HasStagedFilesError::NonZeroExit {
                program: program.to_string(),
                exit_code: status.code(),
                stderr,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::EnvGuard;

    #[test]
    fn drain_capped_keeps_short_output_whole() {
        assert_eq!(drain_capped(&b"fatal: boom"[..], 64), b"fatal: boom");
    }

    #[test]
    fn drain_capped_truncates_and_marks_output_past_the_cap() {
        let input = [b'x'; 100];
        let kept = drain_capped(&input[..], 10);
        let expected = format!("{}\n{STDERR_TRUNCATED_MARKER}", "x".repeat(10));
        assert_eq!(kept, expected.as_bytes());
    }

    #[test]
    fn drain_capped_output_exactly_at_the_cap_is_not_marked() {
        let input = vec![b'x'; 10];
        assert_eq!(drain_capped(&input[..], 10), input);
    }

    #[test]
    fn read_stderr_bounded_handles_disconnected_sender() {
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        drop(tx);
        let bytes = read_stderr_bounded(&rx, Duration::from_millis(50), "git");
        assert!(bytes.is_empty(), "disconnect must yield empty stderr");
    }

    #[test]
    fn read_stderr_bounded_returns_payload_when_sender_sent() {
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        tx.send(b"boom".to_vec()).unwrap();
        let bytes = read_stderr_bounded(&rx, Duration::from_millis(50), "git");
        assert_eq!(bytes, b"boom");
    }

    const TEST_ENV: &str = "OPS_HOOK_COMMON_GIT_STATE_TEST_TIMEOUT";

    #[test]
    #[serial_test::serial]
    fn git_timeout_from_env_valid_value() {
        let _g = EnvGuard::set(TEST_ENV, "10");
        assert_eq!(git_timeout_from_env(TEST_ENV, 300), Some(Duration::from_secs(10)));
    }

    #[test]
    #[serial_test::serial]
    fn git_timeout_from_env_zero_falls_back() {
        let _g = EnvGuard::set(TEST_ENV, "0");
        assert_eq!(git_timeout_from_env(TEST_ENV, 300), None);
    }

    #[test]
    #[serial_test::serial]
    fn git_timeout_from_env_unparseable_falls_back() {
        let _g = EnvGuard::set(TEST_ENV, "10s");
        assert_eq!(git_timeout_from_env(TEST_ENV, 300), None);
    }

    #[test]
    #[serial_test::serial]
    fn git_timeout_from_env_unset_returns_none() {
        let _g = EnvGuard::remove(TEST_ENV);
        assert_eq!(git_timeout_from_env(TEST_ENV, 300), None);
    }

    #[test]
    #[serial_test::serial]
    fn git_timeout_from_env_clamps_to_ceiling() {
        let _g = EnvGuard::set(TEST_ENV, "999999999");
        assert_eq!(git_timeout_from_env(TEST_ENV, 300), Some(Duration::from_mins(5)));
    }

    /// The unparseable-value warn `?`-formats the raw value so it cannot forge
    /// log lines.
    #[test]
    #[serial_test::serial]
    fn git_timeout_from_env_warn_escapes_control_characters() {
        let _g = EnvGuard::set(TEST_ENV, "10s\nWARN forged log line\u{1b}[31m");

        let logged = ops_core::test_utils::capture_warn(|| {
            assert_eq!(git_timeout_from_env(TEST_ENV, 300), None);
        });

        let value_line = logged
            .lines()
            .find(|l| l.contains("unparseable or zero value"))
            .unwrap_or_else(|| panic!("expected the warn line, got: {logged}"));
        assert!(
            value_line.contains("\\n"),
            "newline must be escaped, not emitted raw: {value_line}"
        );
        assert!(
            !value_line.contains('\u{1b}'),
            "ANSI escape must not reach the terminal: {value_line}"
        );
        assert!(
            !logged.contains("WARN forged log line\n"),
            "the value must not be able to forge a log line: {logged}"
        );
    }
}
