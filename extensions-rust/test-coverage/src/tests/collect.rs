//! `collect_coverage`'s soft-fail / hard-fail policy, driven through an
//! injected cargo runner that writes a synthetic report.

use crate::parse::has_parseable_coverage_data;

// Unix-only: synthetic `Output`s need `ExitStatusExt::from_raw`.
#[cfg(unix)]
use crate::parse::collect_coverage_with;
#[cfg(unix)]
use crate::subprocess::check_llvm_cov_output;
#[cfg(unix)]
use std::process::Output;

/// Writes `report` to the output path and exits with `raw_status`, a wait
/// status (`1 << 8` is exit code 1).
#[cfg(unix)]
fn runner_writing(
    report: &'static str,
    raw_status: i32,
    stderr: &'static str,
) -> impl FnOnce(&std::path::Path, &str) -> Result<Output, ops_core::subprocess::RunError> {
    use std::os::unix::process::ExitStatusExt;
    move |_working_dir, output_path| {
        std::fs::write(output_path, report).expect("runner writes report");
        Ok(Output {
            status: std::process::ExitStatus::from_raw(raw_status),
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
        })
    }
}

const GOOD_REPORT: &str = r#"{"data":[{"files":[
    {"filename":"src/main.rs","summary":{"lines":{"count":10,"covered":5,"percent":50.0}}}
]}]}"#;

#[cfg(unix)]
#[test]
fn collect_coverage_success_flattens_report_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rows = collect_coverage_with(dir.path(), runner_writing(GOOD_REPORT, 0, ""))
        .expect("zero exit with a parseable report must succeed");
    let arr = rows.as_array().expect("flatten output is an array");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["filename"], "src/main.rs");
    assert_eq!(arr[0]["lines_count"], 10);
}

#[cfg(unix)]
#[test]
fn collect_coverage_demotes_non_zero_exit_with_parseable_report() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rows = collect_coverage_with(
        dir.path(),
        runner_writing(GOOD_REPORT, 1 << 8, "error: 1 test failed"),
    )
    .expect("non-zero exit with a parseable report must be demoted to a warn");
    let arr = rows.as_array().expect("flatten output is an array");
    assert_eq!(arr.len(), 1, "partial coverage must survive the soft-fail demotion");
}

#[cfg(unix)]
#[test]
fn collect_coverage_non_zero_exit_with_rejected_report_surfaces_cargo_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let err = collect_coverage_with(
        dir.path(),
        runner_writing(r#"{"data":[{}]}"#, 101 << 8, "error: could not compile `ops`"),
    )
    .expect_err("a report without files must not be demoted");
    let msg = err.to_string();
    assert!(
        msg.contains("cargo llvm-cov exited with status 101"),
        "cargo exit must be the headline error, got: {msg}"
    );
    assert!(!msg.contains("'files'"), "must not surface a schema-shape parse error, got: {msg}");
}

#[cfg(unix)]
#[test]
fn collect_coverage_missing_report_falls_through_to_cargo_error() {
    use std::os::unix::process::ExitStatusExt;
    let dir = tempfile::tempdir().expect("tempdir");
    let err = collect_coverage_with(dir.path(), |_working_dir, output_path| {
        std::fs::remove_file(output_path).expect("remove the report the tempfile pre-created");
        Ok(Output {
            status: std::process::ExitStatus::from_raw(1 << 8),
            stdout: Vec::new(),
            stderr: b"error: build failed".to_vec(),
        })
    })
    .expect_err("a missing report must not be demoted");
    let msg = err.to_string();
    assert!(
        msg.contains("cargo llvm-cov exited with status 1"),
        "cargo exit must remain the headline error, got: {msg}"
    );
    assert!(
        !msg.contains("JSON"),
        "a missing report must not be reported as a JSON problem, got: {msg}"
    );
}

/// A truncated report (full TMPDIR, cargo killed mid-write) is only a
/// breadcrumb; the cargo exit stays the returned error.
#[cfg(unix)]
#[test]
fn collect_coverage_unparseable_report_falls_through_to_cargo_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let err = collect_coverage_with(
        dir.path(),
        runner_writing(r#"{"data":[{"files":["#, 1 << 8, "error: killed"),
    )
    .expect_err("an unparseable report must not be demoted");
    let msg = format!("{err:#}");
    assert!(
        msg.contains("cargo llvm-cov exited with status 1"),
        "cargo exit must remain the headline error, got: {msg}"
    );
    assert!(
        !msg.contains("parsing llvm-cov JSON report"),
        "the parse failure is a breadcrumb, not the returned error, got: {msg}"
    );
}

#[cfg(unix)]
#[test]
fn collect_coverage_success_path_parse_error_names_the_report_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let err = collect_coverage_with(dir.path(), runner_writing("not json at all", 0, ""))
        .expect_err("an unparseable report on a zero exit is a hard error");
    let msg = format!("{err:#}");
    assert!(
        msg.contains("parsing llvm-cov JSON report /"),
        "the report path must appear in the error context, got: {msg}"
    );
}

/// An empty `data[]` must fall through to the cargo error, or "'data' array
/// is empty" hides the real cause (compile error, missing toolchain, OOM).
#[test]
fn soft_fail_predicate_rejects_empty_data_array() {
    let empty = serde_json::json!({"data": []});
    let populated = serde_json::json!({"data": [{"files": []}]});
    let no_files = serde_json::json!({"data": [{}]});
    assert!(
        !has_parseable_coverage_data(&empty),
        "empty data[] must fall through to cargo error path so the operator sees the real cause"
    );
    assert!(
        has_parseable_coverage_data(&populated),
        "non-empty data[] with files must drive the soft-fail warn-and-continue branch"
    );
    assert!(
        !has_parseable_coverage_data(&no_files),
        "data[] entry without files must fall through to cargo error path"
    );
}

#[cfg(unix)]
#[test]
fn non_zero_exit_without_files_surfaces_cargo_error() {
    use std::os::unix::process::ExitStatusExt;
    let output = Output {
        status: std::process::ExitStatus::from_raw(256),
        stdout: Vec::new(),
        stderr: b"error: something failed".to_vec(),
    };
    let err = check_llvm_cov_output(&output).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("cargo llvm-cov exited with"), "should surface cargo error, got: {msg}");
    assert!(!msg.contains("'files'"), "should not mention files schema, got: {msg}");
}
