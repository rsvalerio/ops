//! Cargo argv guards, exit-status checking, and stderr diagnostics.

use crate::parse::format_stderr_diagnostic;
use crate::subprocess::{
    check_llvm_cov_output, llvm_cov_timeout, CARGO_LLVM_COV_TIMEOUT, LLVM_COV_ARGS,
};
use ops_core::subprocess::default_timeout;
use std::time::Duration;

#[test]
fn success_stderr_diagnostic_returns_some_for_nonempty_stderr() {
    let diag = format_stderr_diagnostic(b"warning: something");
    assert!(diag.is_some());
    assert!(diag.unwrap().contains("warning"), "diagnostic should contain stderr tail");
}

#[test]
fn success_stderr_diagnostic_returns_none_for_empty_stderr() {
    assert!(format_stderr_diagnostic(b"").is_none());
}

#[cfg(unix)]
#[test]
fn check_llvm_cov_output_success() {
    use std::os::unix::process::ExitStatusExt;
    let output = std::process::Output {
        status: std::process::ExitStatus::from_raw(0),
        stdout: b"some output".to_vec(),
        stderr: Vec::new(),
    };
    assert!(check_llvm_cov_output(&output).is_ok());
}

#[cfg(unix)]
#[test]
fn check_llvm_cov_output_failure_includes_stderr_tail() {
    use std::os::unix::process::ExitStatusExt;
    let output = std::process::Output {
        status: std::process::ExitStatus::from_raw(256), // exit code 1
        stdout: Vec::new(),
        stderr: b"error: could not compile\ndetails here\nmore info".to_vec(),
    };
    let err = check_llvm_cov_output(&output).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("cargo llvm-cov"), "got: {msg}");
    assert!(msg.contains("status 1"), "exit code must appear: {msg}");
    assert!(msg.contains("could not compile"), "stderr tail should appear: {msg}");
}

#[cfg(unix)]
#[test]
fn check_llvm_cov_output_failure_empty_stderr() {
    use std::os::unix::process::ExitStatusExt;
    let output = std::process::Output {
        status: std::process::ExitStatus::from_raw(256),
        stdout: Vec::new(),
        stderr: Vec::new(),
    };
    let err = check_llvm_cov_output(&output).unwrap_err();
    assert!(err.to_string().contains("cargo llvm-cov"));
}

/// cargo's own hint for a missing `llvm-cov` names neither the crate nor
/// `llvm-tools-preview`, so the error must carry install commands.
#[cfg(unix)]
#[test]
fn check_llvm_cov_output_missing_subcommand_appends_install_hint() {
    use std::os::unix::process::ExitStatusExt;
    let output = std::process::Output {
        status: std::process::ExitStatus::from_raw(101 << 8),
        stdout: Vec::new(),
        stderr: b"error: no such command: `llvm-cov`\n\nhelp: view all installed \
                  commands with `cargo --list`\nhelp: find a package to install \
                  `llvm-cov` with `cargo search cargo-llvm-cov`"
            .to_vec(),
    };
    let err = check_llvm_cov_output(&output).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("cargo install cargo-llvm-cov"), "install command must appear: {msg}");
    assert!(
        msg.contains("rustup component add llvm-tools-preview"),
        "toolchain component must appear: {msg}"
    );
    assert!(msg.starts_with("cargo llvm-cov exited with status 101"));
}

/// The missing-tool hint would misdirect on ordinary cargo failures.
#[cfg(unix)]
#[test]
fn check_llvm_cov_output_ordinary_failure_has_no_install_hint() {
    use std::os::unix::process::ExitStatusExt;
    let output = std::process::Output {
        status: std::process::ExitStatus::from_raw(101 << 8),
        stdout: Vec::new(),
        stderr: b"error: could not compile `ops`".to_vec(),
    };
    let msg = check_llvm_cov_output(&output).unwrap_err().to_string();
    assert!(
        !msg.contains("cargo install cargo-llvm-cov"),
        "hint must not appear for non-missing-tool failures: {msg}"
    );
}

#[cfg(unix)]
#[test]
fn check_llvm_cov_output_failure_includes_exit_code() {
    use std::os::unix::process::ExitStatusExt;
    let output = std::process::Output {
        status: std::process::ExitStatus::from_raw(101 << 8),
        stdout: Vec::new(),
        stderr: b"thread 'main' panicked".to_vec(),
    };
    let err = check_llvm_cov_output(&output).expect_err("non-zero must fail");
    let msg = err.to_string();
    assert!(msg.contains("status 101"), "exit code must appear: {msg}");
    assert!(msg.contains("panicked"), "stderr tail must remain: {msg}");
}

#[cfg(unix)]
#[test]
fn check_llvm_cov_output_failure_signal_kill_names_the_signal_once() {
    use std::os::unix::process::ExitStatusExt;
    // Raw wait status 9: killed by SIGKILL, so `code()` is `None`.
    let output = std::process::Output {
        status: std::process::ExitStatus::from_raw(9),
        stdout: Vec::new(),
        stderr: b"error: test run interrupted\n".to_vec(),
    };
    let err = check_llvm_cov_output(&output).expect_err("signal must fail");
    let msg = err.to_string();
    assert!(
        msg.starts_with("cargo llvm-cov exited with exit_code = None (terminated by signal): "),
        "signal-kill message must keep the shared prefix and marker: {msg}"
    );
    assert_eq!(
        msg.matches("terminated by signal").count(),
        1,
        "signal termination must be stated once: {msg}"
    );
    assert!(
        msg.contains("test run interrupted"),
        "signal-kill message must keep the stderr tail: {msg}"
    );
}

/// Reads the argv slice rather than grepping source, so refactors cannot
/// make this guard rot silently.
#[test]
fn run_cargo_llvm_cov_arg_list_includes_no_fail_fast() {
    assert!(
        LLVM_COV_ARGS.contains(&"--no-fail-fast"),
        "argv must include --no-fail-fast; current argv: {LLVM_COV_ARGS:?}"
    );
    assert_eq!(
        LLVM_COV_ARGS.last().copied(),
        Some("--json"),
        "--json must be the final flag (downstream parsing depends on JSON mode); \
         current argv: {LLVM_COV_ARGS:?}"
    );
    assert_eq!(LLVM_COV_ARGS.first().copied(), Some("llvm-cov"));
}

#[test]
fn llvm_cov_argv_appends_output_path_after_static_args() {
    let argv = crate::subprocess::llvm_cov_argv("/tmp/report.json");
    assert_eq!(&argv[..LLVM_COV_ARGS.len()], LLVM_COV_ARGS);
    assert_eq!(
        &argv[LLVM_COV_ARGS.len()..],
        &["--output-path", "/tmp/report.json"],
        "report must be written to a file, not stdout (output-cap truncation); argv: {argv:?}"
    );
}

/// The effective ceiling. `OPS_SUBPROCESS_TIMEOUT_SECS` overrides the raw
/// constant and is memoised per process, so resolve it as the code does.
fn ceiling() -> Duration {
    default_timeout(CARGO_LLVM_COV_TIMEOUT)
}

#[test]
fn llvm_cov_timeout_without_a_deadline_is_the_operation_ceiling() {
    assert_eq!(llvm_cov_timeout(None), ceiling());
}

#[test]
fn llvm_cov_timeout_never_exceeds_the_operation_ceiling() {
    let far = std::time::Instant::now() + ceiling() + Duration::from_secs(600);
    assert_eq!(llvm_cov_timeout(Some(far)), ceiling());
}

/// A tightened budget must shorten the wait, not block the full ceiling.
/// The budget derives from the ceiling so it is always strictly below it.
#[test]
fn a_tightened_deadline_shortens_the_subprocess_wait() {
    let budget = tighter_than_ceiling();
    let sized = llvm_cov_timeout(Some(std::time::Instant::now() + budget));
    assert!(sized <= budget, "wait must not outlive the budget: {sized:?} > {budget:?}");
    assert!(
        sized < ceiling(),
        "a {budget:?} budget must shorten the {:?} ceiling, got {sized:?}",
        ceiling()
    );
}

fn tighter_than_ceiling() -> Duration {
    // `checked_div`: the workspace denies `clippy::arithmetic_side_effects`.
    ceiling().checked_div(2).unwrap_or(Duration::ZERO).min(Duration::from_secs(60))
}

#[test]
fn an_expired_deadline_yields_a_zero_wait() {
    let past = std::time::Instant::now()
        .checked_sub(Duration::from_secs(1))
        .expect("an Instant one second in the past");
    assert_eq!(llvm_cov_timeout(Some(past)), Duration::ZERO);
}

/// `Context::deadline` is installed only by `DataRegistry::provide`, so
/// this pins that the provider reads the configured budget.
#[test]
fn a_configured_provider_budget_reaches_the_subprocess_sizing() {
    use ops_extension::{
        Context, DataProvider, DataProviderError, DataProviderSchema, DataRegistry,
    };
    use std::sync::{Arc, Mutex};

    /// Sizes a wait from `ctx.deadline()` the way `collect_coverage` does.
    struct DeadlineProbe(Arc<Mutex<Option<Duration>>>);

    impl DataProvider for DeadlineProbe {
        fn name(&self) -> &'static str {
            "deadline_probe"
        }
        fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
            *self.0.lock().expect("lock") = Some(llvm_cov_timeout(ctx.deadline()));
            Ok(serde_json::Value::Null)
        }
        fn schema(&self) -> DataProviderSchema {
            DataProviderSchema::new("probe", Vec::new())
        }
    }

    let budget = tighter_than_ceiling();
    let observed = Arc::new(Mutex::new(None));
    let mut registry = DataRegistry::new();
    let _ = registry.register("deadline_probe", Box::new(DeadlineProbe(Arc::clone(&observed))));

    let mut ctx =
        Context::test_context(std::path::PathBuf::from("/tmp")).with_provider_budget(Some(budget));
    registry.provide("deadline_probe", &mut ctx).expect("probe dispatch");

    let sized = observed.lock().expect("lock").expect("probe must have run");
    assert!(
        sized <= budget,
        "a {budget:?} provider budget must bound the cargo llvm-cov wait, got {sized:?}"
    );
    assert!(
        sized < ceiling(),
        "the wait must be shortened, not merely reported afterwards: {sized:?}"
    );
}
