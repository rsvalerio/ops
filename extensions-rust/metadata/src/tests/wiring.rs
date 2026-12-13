//! Extension + provider wiring tests.

use crate::{check_metadata_output, MetadataProvider};
use ops_extension::{Context, DataProvider, DataProviderError};

#[test]
fn metadata_provider_name() {
    assert_eq!(MetadataProvider.name(), "metadata");
}

/// Runs the live `cargo metadata`; relies on `cargo` on `PATH` and `CARGO_MANIFEST_DIR`.
#[test]
fn metadata_provider_returns_valid_json() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut ctx = Context::test_context(manifest_dir);
    let value = MetadataProvider.provide(&mut ctx).expect("cargo metadata should succeed");
    assert!(value.is_object());
    assert!(value.get("packages").is_some());
    assert!(value.get("workspace_root").is_some());
}

/// A bare `is_err()` would also pass on a missing `cargo`, a timeout or a
/// database failure, so the chain must name cargo metadata and the missing manifest.
#[test]
fn metadata_provider_fails_in_non_cargo_dir() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut ctx = Context::test_context(dir.path().to_path_buf());
    let err =
        MetadataProvider.provide(&mut ctx).expect_err("a directory with no Cargo.toml must fail");
    let chain = format!("{err:#}");
    assert!(
        matches!(&err, DataProviderError::ComputationFailed(_)),
        "expected ComputationFailed carrying the cargo-metadata chain, got: {err:?}"
    );
    assert!(
        chain.contains("cargo metadata"),
        "failure must attribute itself to cargo metadata; a missing `cargo` on PATH or a \
         database failure before cargo ran would not: {chain}"
    );
    assert!(
        chain.contains("Cargo.toml"),
        "failure must be the missing-manifest one, not a timeout or a spawn error: {chain}"
    );
}

/// Whether `path` (the schema's notation) names a key present in `value`; an
/// array segment is satisfied by any one element.
fn path_resolves(value: &serde_json::Value, path: &str) -> bool {
    let (head, rest) = path.split_once('.').unwrap_or((path, ""));
    let (key, is_array) = head.strip_suffix("[]").map_or((head, false), |key| (key, true));
    let Some(child) = value.get(key) else {
        return false;
    };
    match (is_array, rest.is_empty()) {
        (false, true) => true,
        (false, false) => path_resolves(child, rest),
        (true, true) => child.is_array(),
        (true, false) => {
            child.as_array().is_some_and(|items| items.iter().any(|item| path_resolves(item, rest)))
        }
    }
}

#[test]
fn path_resolves_rejects_keys_the_document_lacks() {
    let doc = serde_json::json!({"packages": [{"name": "a", "dependencies": []}]});
    assert!(path_resolves(&doc, "packages"));
    assert!(path_resolves(&doc, "packages[].name"));
    assert!(!path_resolves(&doc, "members"));
    assert!(!path_resolves(&doc, "packages[].dependencies[].req"));
    assert!(!path_resolves(&doc, "packages.name"));
}

/// Every schema field must be a key of the document `provide` returns, so the
/// schema cannot advertise a field consumers will never find.
#[test]
fn every_schema_field_is_a_key_of_the_provided_document() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut ctx = Context::test_context(manifest_dir);
    let document = MetadataProvider.provide(&mut ctx).expect("cargo metadata should succeed");
    let schema = MetadataProvider.schema();
    let absent: Vec<&str> = schema
        .fields
        .iter()
        .map(|f| f.name)
        .filter(|name| !path_resolves(&document, name))
        .collect();
    assert!(absent.is_empty(), "schema fields absent from the cargo metadata document: {absent:?}");
    let names: Vec<&str> = schema.fields.iter().map(|f| f.name).collect();
    for expected in [
        "workspace_root",
        "workspace_members",
        "workspace_default_members",
        "packages[].dependencies[].req",
    ] {
        assert!(names.contains(&expected), "schema lacks {expected}");
    }
}

/// `#[cfg(unix)]` sits on the `fn` so it cannot compile to a test with no assertion.
#[cfg(unix)]
#[test]
fn check_metadata_output_success() {
    use std::process::Output;
    let output =
        Output { status: std::process::ExitStatus::default(), stdout: vec![], stderr: vec![] };
    assert!(check_metadata_output(&output).is_ok());
}

/// Exit codes must appear so a cargo failure is distinguishable from a signal kill.
#[cfg(unix)]
#[test]
fn check_metadata_output_failure_includes_exit_code() {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Output;
    let output = Output {
        status: std::process::ExitStatus::from_raw(101 << 8),
        stdout: vec![],
        stderr: b"thread 'main' panicked".to_vec(),
    };
    let err = check_metadata_output(&output).expect_err("non-zero must fail");
    let msg = err.to_string();
    assert!(msg.contains("status 101"), "exit code 101 must appear in error: {msg}");
    assert!(msg.contains("panicked"), "stderr tail must remain in error: {msg}");
}

#[cfg(unix)]
#[test]
fn check_metadata_output_failure_signal_kill_says_signal() {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Output;
    let output = Output {
        status: std::process::ExitStatus::from_raw(9),
        stdout: vec![],
        stderr: b"".to_vec(),
    };
    let err = check_metadata_output(&output).expect_err("signal must fail");
    let msg = err.to_string();
    assert!(
        msg.contains("signal") || msg.contains("None"),
        "signal-kill case must be named in error: {msg}"
    );
}

#[test]
fn run_cargo_metadata_arg_list_includes_locked() {
    let args = crate::CARGO_METADATA_ARGS;
    assert_eq!(
        args.first(),
        Some(&"metadata"),
        "cargo must be invoked with the metadata subcommand first"
    );
    assert!(args.contains(&"--locked"), "cargo metadata must run with --locked");
}
