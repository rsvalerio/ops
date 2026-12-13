//! Result types for command execution.

use ops_core::config::CommandId;
use std::sync::OnceLock;
use std::time::Duration;

/// Result of running a single command.
#[derive(Debug, Clone)]
#[must_use = "StepResult carries success/failure, stderr, and timing; discarding it hides command failures"]
#[non_exhaustive]
pub struct StepResult {
    pub id: CommandId,
    pub success: bool,
    pub duration: Duration,
    pub stdout: String,
    pub stderr: String,
    pub message: Option<String>,
}

impl StepResult {
    /// Construct a base `StepResult` with the common field defaults.
    fn new(id: impl Into<CommandId>, success: bool, duration: Duration) -> Self {
        Self {
            id: id.into(),
            success,
            duration,
            stdout: String::new(),
            stderr: String::new(),
            message: None,
        }
    }

    /// Construct a successful `StepResult` with captured stdout.
    ///
    /// Out-of-crate callers cannot use struct literals on a `#[non_exhaustive]` type.
    pub fn success_with_stdout(
        id: impl Into<CommandId>,
        duration: Duration,
        stdout: String,
    ) -> Self {
        Self { stdout, ..Self::new(id, true, duration) }
    }

    /// Construct a failure result for an IO/timeout error (no captured output).
    pub fn failure(id: impl Into<CommandId>, duration: Duration, message: String) -> Self {
        Self { message: Some(message), ..Self::new(id, false, duration) }
    }

    /// Result for a step that never ran because the plan was cancelled.
    ///
    /// `success: false` so plan-success aggregation still fails even if the
    /// originating failure is filtered out of the same result vector. Display
    /// renders it like a skipped step.
    pub fn cancelled(id: impl Into<CommandId>) -> Self {
        Self::new(id, false, Duration::ZERO)
    }

    #[cfg(test)]
    pub fn success(id: &str, duration: Duration) -> Self {
        Self::new(id, true, duration)
    }
}

/// Captured output from a command execution.
/// Invalid UTF-8 bytes are replaced with U+FFFD.
#[derive(Debug)]
#[non_exhaustive]
pub struct CommandOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub status_message: String,
}

/// Per-stream byte cap for captured stdout/stderr.
///
/// The runner streams each pipe and stops buffering at `cap` bytes, draining
/// the rest to a sink so only the count is kept. Override with
/// `OPS_OUTPUT_BYTE_CAP` (a positive `usize`; anything else falls back with
/// a warning).
///
/// In flight the worst case is `OPS_MAX_PARALLEL × 2 × cap`, but each step's
/// capture is retained in its [`StepResult`] until the plan returns, so
/// retained bytes are bounded by plan length, not parallel width:
/// ```text
/// steps × 2 × cap        (not min(steps, OPS_MAX_PARALLEL) × 2 × cap)
/// ```
///
/// Success-path captures stay populated because the fields are `pub` and
/// read by embedders. No global byte semaphore: it would truncate output
/// under parallel pressure, breaking the "first cap bytes are kept" contract.
pub const DEFAULT_OUTPUT_BYTE_CAP: usize = 4 * 1024 * 1024; // 4 MiB / stream

const OUTPUT_CAP_ENV: &str = "OPS_OUTPUT_BYTE_CAP";

/// The env-driven cap, resolved once per process (avoids per-spawn env-lock
/// contention under parallel commands).
static OUTPUT_BYTE_CAP: OnceLock<usize> = OnceLock::new();

/// In-flight capture budget above which the runner warns; 1 GiB keeps the
/// defaults silent. Retained captures scale with plan length and are not
/// covered, since the cap resolves before any plan is known.
const PEAK_CAPTURE_WARN_BYTES: usize = 1024 * 1024 * 1024;

/// Pure parser for the `OPS_OUTPUT_BYTE_CAP` env value.
///
/// Returns the cap and, for a present-but-unusable input, a fallback message
/// for the caller to warn with; kept apart from the `OnceLock` for testing.
fn parse_output_byte_cap(raw: Option<&str>) -> (usize, Option<String>) {
    let Some(s) = raw else {
        return (DEFAULT_OUTPUT_BYTE_CAP, None);
    };
    match s.parse::<usize>() {
        Ok(n) if n > 0 => (n, None),
        Ok(_) => (
            DEFAULT_OUTPUT_BYTE_CAP,
            Some(format!(
                "{OUTPUT_CAP_ENV}={s:?} is not a positive integer; using default {DEFAULT_OUTPUT_BYTE_CAP}"
            )),
        ),
        Err(e) => (
            DEFAULT_OUTPUT_BYTE_CAP,
            Some(format!(
                "{OUTPUT_CAP_ENV}={s:?} failed to parse as usize (max {max} on this platform: {e}); using default {DEFAULT_OUTPUT_BYTE_CAP}",
                max = usize::MAX
            )),
        ),
    }
}

pub fn output_byte_cap() -> usize {
    *OUTPUT_BYTE_CAP.get_or_init(|| {
        let raw = std::env::var(OUTPUT_CAP_ENV).ok();
        let (cap, warn_msg) = parse_output_byte_cap(raw.as_deref());
        if let Some(msg) = warn_msg {
            // One-shot by construction: we are inside the OnceLock initialiser.
            tracing::warn!(env_var = OUTPUT_CAP_ENV, "{msg}");
        }
        // Use the runner's own clamped `OPS_MAX_PARALLEL` so the warning
        // reflects the real worst case.
        let max_parallel = super::parallel::resolve_max_parallel();
        let peak = cap.saturating_mul(2).saturating_mul(max_parallel);
        if peak > PEAK_CAPTURE_WARN_BYTES {
            tracing::warn!(
                cap_bytes = cap,
                max_parallel,
                worst_case_bytes = peak,
                threshold_bytes = PEAK_CAPTURE_WARN_BYTES,
                "OPS_OUTPUT_BYTE_CAP × 2 streams × OPS_MAX_PARALLEL exceeds 1 GiB; consider lowering one knob"
            );
        }
        cap
    })
}

impl CommandOutput {
    /// Build a `CommandOutput` from streamed pipe reads.
    ///
    /// `stdout` / `stderr` are each stream's head (already capped) and
    /// `*_dropped` the bytes drained past the cap, so RSS never peaks at the
    /// child's full output size.
    pub fn from_streamed(
        status: std::process::ExitStatus,
        stdout: Vec<u8>,
        stdout_dropped: u64,
        stderr: Vec<u8>,
        stderr_dropped: u64,
    ) -> Self {
        let cap = output_byte_cap();
        Self {
            success: status.success(),
            stdout: cap_streamed(stdout, stdout_dropped, cap),
            stderr: cap_streamed(stderr, stderr_dropped, cap),
            status_message: status.to_string(),
        }
    }
}

/// Turn a streamed `(head, dropped_after)` pair into the final `String`.
///
/// Uses the same marker shape as `truncate_lossy`.
fn cap_streamed(mut head: Vec<u8>, dropped_after: u64, cap: usize) -> String {
    let from_head_overflow = head.len().saturating_sub(cap);
    if from_head_overflow > 0 {
        head.truncate(cap);
    }
    // Widening usize to u64 is exact on supported targets; `u64::MAX`
    // would keep the drop count from wrapping.
    let total_dropped =
        u64::try_from(from_head_overflow).unwrap_or(u64::MAX).saturating_add(dropped_after);
    // The in-place fast path avoids a copy for valid UTF-8 (the common case).
    let mut out = match String::from_utf8(head) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(&e.into_bytes()).into_owned(),
    };
    if total_dropped == 0 {
        return out;
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    use std::fmt::Write as _;
    let _ = writeln!(&mut out, "[ops] output truncated: dropped {total_dropped} bytes (cap {cap})");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_core::test_utils::make_test_output;

    fn from_output(output: std::process::Output) -> CommandOutput {
        CommandOutput::from_streamed(output.status, output.stdout, 0, output.stderr, 0)
    }

    #[test]
    fn command_output_from_streamed_success() {
        let output = make_test_output(0, b"hello world", b"");
        let cmd_output = from_output(output);
        assert!(cmd_output.success);
        assert_eq!(cmd_output.stdout, "hello world");
        assert!(cmd_output.stderr.is_empty(), "expected empty: {:?}", cmd_output.stderr);
    }

    #[test]
    fn command_output_from_streamed_failure() {
        let output = make_test_output(1, b"", b"error message");
        let cmd_output = from_output(output);
        assert!(!cmd_output.success);
        assert!(cmd_output.stdout.is_empty(), "expected empty: {:?}", cmd_output.stdout);
        assert_eq!(cmd_output.stderr, "error message");
    }

    #[test]
    fn command_output_from_streamed_invalid_utf8() {
        let output = make_test_output(0, b"hello\xffworld", b"test\xfe");
        let cmd_output = from_output(output);
        assert!(cmd_output.stdout.contains("hello"));
        assert!(cmd_output.stdout.contains("world"));
        assert!(cmd_output.stderr.contains("test"));
    }

    #[test]
    fn command_output_status_message() {
        let output = make_test_output(0, b"", b"");
        let cmd_output = from_output(output);
        assert!(
            !cmd_output.status_message.is_empty(),
            "expected non-empty: {:?}",
            cmd_output.status_message
        );
    }

    /// Bytes sunk past the cap are counted in the marker without being held.
    #[test]
    fn from_streamed_marker_reflects_sinked_bytes() {
        let output = make_test_output(0, b"head", b"");
        let cmd_output =
            CommandOutput::from_streamed(output.status, b"head".to_vec(), 9_999, Vec::new(), 0);
        assert!(cmd_output.stdout.starts_with("head"));
        assert!(cmd_output.stdout.contains("dropped 9999 bytes"));
    }

    #[test]
    fn step_result_clone_produces_equal_copy() {
        let original = StepResult {
            id: "test".into(),
            success: true,
            duration: Duration::from_secs(5),
            stdout: "output".to_string(),
            stderr: "err".to_string(),
            message: Some("msg".to_string()),
        };
        let cloned = original.clone();
        assert_eq!(cloned.id, original.id);
        assert_eq!(cloned.success, original.success);
        assert_eq!(cloned.duration, original.duration);
        assert_eq!(cloned.stdout, original.stdout);
        assert_eq!(cloned.stderr, original.stderr);
        assert_eq!(cloned.message, original.message);
    }

    #[test]
    fn step_result_debug_includes_fields() {
        let result = StepResult::failure("debug_cmd", Duration::from_millis(42), "oops".into());
        let debug = format!("{result:?}");
        assert!(debug.contains("debug_cmd"), "Debug should include id");
        assert!(debug.contains("oops"), "Debug should include message");
        assert!(debug.contains("false"), "Debug should include success=false");
    }

    /// Calls `cap_streamed` directly with an explicit cap to avoid racing the
    /// memoized `OPS_OUTPUT_BYTE_CAP`.
    #[test]
    fn cap_streamed_caps_oversized_input() {
        let huge: Vec<u8> = (b'a'..=b'z').cycle().take(1024).collect();
        let truncated = cap_streamed(huge, 0, 32);

        assert!(
            truncated.contains("[ops] output truncated"),
            "expected truncation marker, got: {truncated:?}"
        );
        assert!(truncated.contains("dropped"), "marker should mention dropped byte count");
        assert!(
            truncated.starts_with("abcdefghijklmnopqrstuvwxyzabcdef"),
            "head must be preserved, got prefix: {:?}",
            truncated.get(..40.min(truncated.len())).unwrap_or(&truncated)
        );
    }

    /// `OnceLock` cannot be reset, so verify a later env change is not observed.
    /// The `env_output_cap` key serializes every test that mutates the env or
    /// reads an env-derived memoized value.
    #[test]
    #[serial_test::serial(env_output_cap)]
    fn output_byte_cap_is_memoized_across_calls() {
        let first = output_byte_cap();
        // SAFETY: env mutation is serialized via `serial_test`; nextest also
        // isolates per process.
        let prev = std::env::var(OUTPUT_CAP_ENV).ok();
        unsafe { std::env::set_var(OUTPUT_CAP_ENV, "1") };
        for _ in 0..100 {
            assert_eq!(output_byte_cap(), first, "cap must not change post-init");
        }
        unsafe {
            match prev {
                Some(v) => std::env::set_var(OUTPUT_CAP_ENV, v),
                None => std::env::remove_var(OUTPUT_CAP_ENV),
            }
        }
        let _ = from_output(make_test_output(0, b"x", b"y"));
        assert_eq!(output_byte_cap(), first);
    }

    #[test]
    fn parse_output_byte_cap_warns_on_invalid_inputs() {
        // Unset → silent default.
        let (cap, msg) = parse_output_byte_cap(None);
        assert_eq!(cap, DEFAULT_OUTPUT_BYTE_CAP);
        assert!(msg.is_none());

        // Positive integer → silent override.
        let (cap, msg) = parse_output_byte_cap(Some("12345"));
        assert_eq!(cap, 12345);
        assert!(msg.is_none());

        // Zero → fallback + warning mentioning the value and default.
        let (cap, msg) = parse_output_byte_cap(Some("0"));
        assert_eq!(cap, DEFAULT_OUTPUT_BYTE_CAP);
        let m = msg.expect("zero must produce a warn message");
        assert!(m.contains("\"0\""), "msg must quote offending value: {m}");
        assert!(
            m.contains(&DEFAULT_OUTPUT_BYTE_CAP.to_string()),
            "msg must name fallback bytes: {m}"
        );

        // Garbage → fallback + warning naming the parse error.
        let (cap, msg) = parse_output_byte_cap(Some("foo"));
        assert_eq!(cap, DEFAULT_OUTPUT_BYTE_CAP);
        let m = msg.expect("garbage must produce a warn message");
        assert!(m.contains("\"foo\""), "msg must quote offending value: {m}");
        assert!(m.contains("parse"), "msg must mention parse failure: {m}");

        // Negative → parse error path (usize::from_str rejects '-').
        let (cap, msg) = parse_output_byte_cap(Some("-1"));
        assert_eq!(cap, DEFAULT_OUTPUT_BYTE_CAP);
        assert!(msg.is_some());

        // A value above `usize::MAX` must name the platform ceiling in the warn.
        // Built as u128 to stay portable across 32/64-bit targets.
        let usize_ceiling = u128::try_from(usize::MAX).unwrap_or(u128::MAX);
        let too_big = usize_ceiling.saturating_add(1).to_string();
        let (cap, msg) = parse_output_byte_cap(Some(&too_big));
        assert_eq!(cap, DEFAULT_OUTPUT_BYTE_CAP);
        let m = msg.expect("oversized value must produce a warn message");
        assert!(
            m.contains(&usize::MAX.to_string()),
            "warn must name platform ceiling usize::MAX: {m}"
        );
    }

    #[test]
    fn command_output_under_cap_is_unchanged() {
        let output = make_test_output(0, b"short stdout", b"short stderr");
        let cmd_output = from_output(output);
        assert_eq!(cmd_output.stdout, "short stdout");
        assert_eq!(cmd_output.stderr, "short stderr");
    }

    #[test]
    fn step_result_failure_constructor() {
        let duration = Duration::from_millis(100);
        let result = StepResult::failure("test_cmd", duration, "error occurred".to_string());
        assert_eq!(result.id, "test_cmd");
        assert!(!result.success);
        assert_eq!(result.duration, duration);
        assert!(result.stdout.is_empty(), "expected empty: {:?}", result.stdout);
        assert!(result.stderr.is_empty(), "expected empty: {:?}", result.stderr);
        assert_eq!(result.message, Some("error occurred".to_string()));
    }
}
