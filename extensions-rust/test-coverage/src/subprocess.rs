//! Subprocess driver for `cargo llvm-cov`.

use ops_core::output::format_error_tail;
use ops_core::subprocess::{default_timeout, run_cargo_bounded, RunError};
use std::path::Path;
use std::process::{ExitStatus, Output};
use std::time::{Duration, Instant};

/// Ceiling for the `cargo llvm-cov` wait; overridable via
/// `OPS_SUBPROCESS_TIMEOUT_SECS`. Largest cargo default: it runs every test.
pub const CARGO_LLVM_COV_TIMEOUT: Duration = Duration::from_mins(15);

/// The argv list `cargo llvm-cov` runs with.
///
/// `--no-fail-fast` keeps one failing test from discarding the whole report.
pub const LLVM_COV_ARGS: &[&str] =
    &["llvm-cov", "--workspace", "--no-cfg-coverage", "--tests", "--no-fail-fast", "--json"];

/// [`LLVM_COV_ARGS`] plus `--output-path` pointing at `output_path`.
///
/// The report goes to a file because it outgrows the `OPS_OUTPUT_BYTE_CAP`
/// stdout cap, which would truncate it into unparseable JSON.
pub fn llvm_cov_argv(output_path: &str) -> Vec<&str> {
    let mut args = LLVM_COV_ARGS.to_vec();
    args.extend(["--output-path", output_path]);
    args
}

/// How long the `cargo llvm-cov` subprocess may wait: `min(ceiling, time
/// left on the dispatch deadline)`, since the configurable dispatch budget
/// can sit below the ceiling. An expired deadline yields [`Duration::ZERO`].
#[must_use]
pub fn llvm_cov_timeout(deadline: Option<Instant>) -> Duration {
    let ceiling = default_timeout(CARGO_LLVM_COV_TIMEOUT);
    deadline.map_or(ceiling, |expires_at| {
        ceiling.min(expires_at.saturating_duration_since(Instant::now()))
    })
}

/// Run `cargo llvm-cov` against the workspace, writing the JSON report to
/// `output_path`, with the wait sized by [`llvm_cov_timeout`].
pub fn run_cargo_llvm_cov(
    working_dir: &Path,
    output_path: &str,
    deadline: Option<Instant>,
) -> Result<Output, RunError> {
    run_cargo_bounded(
        &llvm_cov_argv(output_path),
        working_dir,
        llvm_cov_timeout(deadline),
        "cargo llvm-cov",
    )
}

/// Render an `ExitStatus` as the exit marker shared by the soft-fail warn
/// and the hard-fail error, so logs grep the same for either path.
pub fn format_cargo_exit(status: ExitStatus) -> String {
    status.code().map_or_else(
        || "exit_code = None (terminated by signal)".to_string(),
        |code| format!("status {code}"),
    )
}

/// Fail on a non-zero exit, naming the exit code or signal so SIGKILL/OOM
/// kills are distinguishable from a real cargo failure.
pub fn check_llvm_cov_output(output: &Output) -> Result<(), anyhow::Error> {
    if !output.status.success() {
        let tail = format_error_tail(&output.stderr, crate::STDERR_TAIL_LINES);
        let marker = format_cargo_exit(output.status);
        let hint = missing_tool_hint(&output.stderr);
        anyhow::bail!("cargo llvm-cov exited with {marker}: {tail}{hint}");
    }
    Ok(())
}

/// Install hint for a missing `llvm-cov` subcommand; cargo's own hint names
/// neither the crate nor the `llvm-tools-preview` component.
fn missing_tool_hint(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    if text.contains("no such command: `llvm-cov`") {
        "\nhint: coverage data comes from `cargo llvm-cov`, which is not installed. \
         Install with:\n  \
         cargo install cargo-llvm-cov\n  \
         rustup component add llvm-tools-preview"
            .to_string()
    } else {
        String::new()
    }
}
