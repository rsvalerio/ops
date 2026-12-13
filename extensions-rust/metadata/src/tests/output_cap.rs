//! The subprocess capture cap must not be mistaken for a complete document.
//!
//! The drain bounds each stream at `OPS_OUTPUT_BYTE_CAP` and only warns on
//! truncation, so both stdout consumers must refuse a capped buffer.

use super::*;

/// The allocation matches the resolved cap: the only way to drive the real
/// resolved value rather than a reimplementation of it.
#[cfg(unix)]
#[test]
fn capped_cargo_metadata_stdout_is_refused_with_the_cap_named() {
    use std::os::unix::process::ExitStatusExt as _;

    let cap = metadata_output_cap();
    let output = Output {
        status: std::process::ExitStatus::from_raw(0),
        stdout: vec![b'x'; usize::try_from(cap).expect("cap fits usize")],
        stderr: Vec::new(),
    };

    let err = check_metadata_not_capped(&output)
        .expect_err("a capped stdout must be refused, not parsed");
    let msg = err.to_string();
    assert!(msg.contains(&cap.to_string()), "error must name the cap value; got: {msg}");
    assert!(
        msg.contains(ops_core::subprocess::OUTPUT_CAP_ENV),
        "error must name the env var; got: {msg}"
    );
    assert!(msg.contains("truncated"), "error must say the document may be truncated; got: {msg}");

    // One byte under the cap is a complete document and must pass.
    let mut under = output;
    under.stdout.pop();
    check_metadata_not_capped(&under).expect("just under the cap must pass");
}

/// Default half only: the override is memoised in a `OnceLock`, so it is
/// pinned in a child process by [`metadata_output_cap_honours_a_fixed_env_override`].
#[test]
fn metadata_output_cap_defaults_to_the_subprocess_cap() {
    if std::env::var_os(ops_core::subprocess::OUTPUT_CAP_ENV).is_some() {
        // Asserting here would compare the memoised value with itself.
        return;
    }
    let cap = metadata_output_cap();
    let default = u64::try_from(ops_core::subprocess::DEFAULT_OUTPUT_BYTE_CAP).unwrap_or(u64::MAX);
    assert_eq!(cap, default);
}

/// Re-execs the test binary so the override is set before the `OnceLock` initialises.
#[test]
fn metadata_output_cap_honours_a_fixed_env_override() {
    let exe = std::env::current_exe().expect("test binary path");
    let out = ops_core::subprocess::output_locked(
        std::process::Command::new(exe)
            .args([
                "--exact",
                "--ignored",
                "tests::output_cap::metadata_output_cap_resolves_the_env_override_child",
            ])
            .env(ops_core::subprocess::OUTPUT_CAP_ENV, "1234567"),
    )
    .expect("re-exec the test binary with the override set");
    assert!(
        out.status.success(),
        "child override test failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Child half of [`metadata_output_cap_honours_a_fixed_env_override`].
///
/// A `--run-ignored all` sweep runs it without the fixture env, so it reports
/// a skip rather than a silent pass.
#[test]
#[ignore = "driven by metadata_output_cap_honours_a_fixed_env_override via re-exec"]
fn metadata_output_cap_resolves_the_env_override_child() {
    let fixture_cap =
        std::env::var_os(ops_core::subprocess::OUTPUT_CAP_ENV).filter(|v| v == "1234567");
    if fixture_cap.is_none() {
        ops_core::test_utils::skip_precondition(
            "metadata_output_cap_resolves_the_env_override_child",
            "not re-exec'd by the parent test; OPS_OUTPUT_BYTE_CAP fixture absent",
        );
        return;
    }
    assert_eq!(metadata_output_cap(), 1_234_567);
}
