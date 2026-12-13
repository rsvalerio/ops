//! `coverage_summary` view: the generated DDL and its query behaviour.

use super::setup_loaded_db;
use crate::ingestor::CoverageIngestor;
use crate::views::{coverage_summary_view_sql, COVERAGE_FILES_LOAD};
use ops_sqlite::{DataIngestor, Sqlite};

#[test]
fn coverage_files_load_declares_typed_columns() {
    let sql = COVERAGE_FILES_LOAD.create_table_sql().to_string();
    assert!(
        sql.contains("DROP TABLE IF EXISTS \"coverage_files\";"),
        "expected drop+create batch: {sql}"
    );
    assert!(
        sql.contains("\"filename\" TEXT NOT NULL")
            && sql.contains("\"lines_count\" INTEGER NOT NULL")
            && sql.contains("\"lines_percent\" REAL NOT NULL"),
        "expected typed NOT NULL columns: {sql}"
    );
}

#[test]
fn coverage_summary_view_sql_contains_aggregation() {
    let sql = coverage_summary_view_sql().to_string();
    // SQLite has no CREATE OR REPLACE: the batch drops first.
    assert!(sql.contains("DROP VIEW IF EXISTS \"coverage_summary\""));
    assert!(sql.contains("CREATE VIEW \"coverage_summary\""));
    assert!(sql.contains("SUM(lines_count)"));
    assert!(sql.contains("SUM(lines_covered)"));
    assert!(sql.contains("SUM(functions_count)"));
    assert!(sql.contains("SUM(regions_count)"));
    assert!(sql.contains("SUM(branches_count)"));
    assert!(sql.contains("CASE WHEN"));
}

#[test]
fn coverage_summary_view_sql_has_all_percentage_columns() {
    let sql = coverage_summary_view_sql().to_string();
    assert!(sql.contains("AS lines_percent"));
    assert!(sql.contains("AS functions_percent"));
    assert!(sql.contains("AS regions_percent"));
    assert!(sql.contains("AS branches_percent"));
}

#[test]
fn coverage_summary_view_sql_has_zero_division_guards() {
    let sql = coverage_summary_view_sql().to_string();
    assert_eq!(
        sql.matches("ELSE 0.0 END").count(),
        4,
        "should have zero-division guards for lines, functions, regions, branches"
    );
}

#[test]
fn coverage_summary_view_sql_has_notcovered_columns() {
    let sql = coverage_summary_view_sql().to_string();
    assert!(sql.contains("regions_notcovered"));
    assert!(sql.contains("branches_notcovered"));
}

/// No ROUND, so consumers get full f64 precision.
#[test]
fn coverage_summary_view_sql_has_no_round() {
    let sql = coverage_summary_view_sql().to_string();
    assert!(
        !sql.contains("ROUND"),
        "view should not round; let presentation layer handle precision"
    );
}

#[test]
fn coverage_summary_view_sql_coalesces_every_count_column() {
    let sql = coverage_summary_view_sql().to_string();
    for col in COUNT_COLUMNS {
        assert!(
            sql.contains(&format!("COALESCE(SUM({col}), 0) AS {col}")),
            "{col} must be COALESCEd so an empty coverage_files yields 0, not NULL"
        );
    }
}

const COUNT_COLUMNS: &[&str] = &[
    "lines_count",
    "lines_covered",
    "functions_count",
    "functions_covered",
    "regions_count",
    "regions_covered",
    "regions_notcovered",
    "branches_count",
    "branches_covered",
    "branches_notcovered",
];

const PERCENT_COLUMNS: &[&str] =
    &["lines_percent", "functions_percent", "regions_percent", "branches_percent"];

#[test]
fn coverage_summary_view_computes_percentages() {
    let (_data_dir, _dir, db) = setup_loaded_db();
    let conn = db.lock().expect("lock");
    let lines_percent: f64 = conn
        .query_row("SELECT lines_percent FROM coverage_summary", [], |row| row.get(0))
        .expect("lines_percent query");
    drop(conn);
    assert!((lines_percent - 90.0).abs() < 0.01, "expected ~90.0%, got {lines_percent}");
}

/// Zero rows: an ungrouped aggregate over an empty table yields one
/// all-NULL row, which `COALESCE` must turn into zeros.
#[test]
fn coverage_summary_view_empty_table_yields_zero_counts() {
    let (_data_dir, _dir, db) = setup_loaded_db();
    {
        let conn = db.lock().expect("lock");
        conn.execute_batch("DELETE FROM coverage_files")
            .expect("empty the table without dropping it or the view");
    }
    let conn = db.lock().expect("lock");
    for col in COUNT_COLUMNS {
        let value: i64 = conn
            .query_row(&format!("SELECT {col} FROM coverage_summary"), [], |row| row.get(0))
            .unwrap_or_else(|e| panic!("{col} must decode as an integer over an empty table: {e}"));
        assert_eq!(value, 0, "{col} over zero rows must be 0, not NULL");
    }
    for col in PERCENT_COLUMNS {
        let value: f64 = conn
            .query_row(&format!("SELECT {col} FROM coverage_summary"), [], |row| row.get(0))
            .unwrap_or_else(|e| panic!("{col} must decode as a float over an empty table: {e}"));
        assert!(value.abs() < f64::EPSILON, "{col} over zero rows must be 0.0, got {value}");
    }
    drop(conn);
}

/// One all-zero row: the percentage `CASE` must yield 0.0, not NaN.
#[test]
fn coverage_summary_view_handles_zero_counts() {
    let data_dir = tempfile::tempdir().expect("tempdir");
    let dir = ops_sqlite::IngestDir::open(&data_dir.path().join("ingest")).expect("anchor");
    let db = Sqlite::open_in_memory().expect("open in-memory db");

    let flat = serde_json::json!([{
        "filename": "empty.rs",
        "lines_count": 0, "lines_covered": 0, "lines_percent": 0.0,
        "functions_count": 0, "functions_covered": 0, "functions_percent": 0.0,
        "regions_count": 0, "regions_covered": 0, "regions_notcovered": 0, "regions_percent": 0.0,
        "branches_count": 0, "branches_covered": 0, "branches_notcovered": 0, "branches_percent": 0.0
    }]);
    let json_bytes = serde_json::to_vec_pretty(&flat).expect("serialize");
    dir.write_atomic("coverage_files.json", &json_bytes).expect("write");
    dir.write_atomic("coverage_workspace.txt", b"/test/workspace").expect("write workspace");

    let ingestor = CoverageIngestor;
    let _ = ingestor.load(&dir, &db).expect("load should succeed");

    let conn = db.lock().expect("lock");
    let lines_percent: f64 = conn
        .query_row("SELECT lines_percent FROM coverage_summary", [], |row| row.get(0))
        .expect("lines_percent query");
    drop(conn);
    assert!((lines_percent - 0.0).abs() < 0.01, "zero counts should give 0% not NaN");
}

#[test]
fn coverage_summary_view_all_metric_percentages() {
    let (_data_dir, _dir, db) = setup_loaded_db();
    let conn = db.lock().expect("lock");

    // functions: 27/30 = 90%
    let functions_percent: f64 = conn
        .query_row("SELECT functions_percent FROM coverage_summary", [], |row| row.get(0))
        .expect("functions_percent");
    assert!((functions_percent - 90.0).abs() < 0.01, "expected ~90%, got {functions_percent}");

    // regions: 54/60 = 90%
    let regions_percent: f64 = conn
        .query_row("SELECT regions_percent FROM coverage_summary", [], |row| row.get(0))
        .expect("regions_percent");
    assert!((regions_percent - 90.0).abs() < 0.01, "expected ~90%, got {regions_percent}");

    // branches: 12/15 = 80%
    let branches_percent: f64 = conn
        .query_row("SELECT branches_percent FROM coverage_summary", [], |row| row.get(0))
        .expect("branches_percent");
    assert!((branches_percent - 80.0).abs() < 0.01, "expected ~80%, got {branches_percent}");

    let regions_notcovered: i64 = conn
        .query_row("SELECT regions_notcovered FROM coverage_summary", [], |row| row.get(0))
        .expect("regions_notcovered");
    assert_eq!(regions_notcovered, 6);

    let branches_notcovered: i64 = conn
        .query_row("SELECT branches_notcovered FROM coverage_summary", [], |row| row.get(0))
        .expect("branches_notcovered");
    drop(conn);
    assert_eq!(branches_notcovered, 3);
}
