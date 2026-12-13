//! Extension registration wiring and the public `load_coverage` entry point.

use super::write_coverage_fixture;
use crate::{load_coverage, CoverageExtension};
use ops_extension::Extension;
use ops_sqlite::Sqlite;

ops_extension::test_datasource_extension!(
    CoverageExtension,
    name: "coverage",
    data_provider: "coverage"
);

#[test]
fn coverage_extension_stack_is_none() {
    assert!(CoverageExtension.stack().is_none(), "coverage should be language-agnostic");
}

#[test]
fn load_coverage_missing_json_file_errors() {
    // The sidecar is read first, so it must exist for the JSON read to fail.
    let data_dir = tempfile::tempdir().expect("tempdir");
    let dir = ops_sqlite::IngestDir::open(&data_dir.path().join("ingest")).expect("anchor");
    dir.write_atomic("coverage_workspace.txt", b"/test/workspace")
        .expect("write workspace sidecar");
    let db = Sqlite::open_in_memory().expect("open in-memory db");
    let err = load_coverage(&dir, &db).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("coverage_files.json"),
        "expected the missing coverage JSON to be named, got: {msg}"
    );
}

#[test]
fn load_coverage_returns_record_count() {
    let data_dir = tempfile::tempdir().expect("tempdir");
    let dir = ops_sqlite::IngestDir::open(&data_dir.path().join("ingest")).expect("anchor");
    let db = Sqlite::open_in_memory().expect("open in-memory db");
    write_coverage_fixture(&dir);

    let result = load_coverage(&dir, &db).expect("load_coverage");
    assert_eq!(result.record_count, 2);
}
