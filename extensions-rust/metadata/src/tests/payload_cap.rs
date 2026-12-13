//! `query_metadata_raw` payload-cap and singleton invariant tests.
//!
//! Fixtures seed `metadata_raw` directly, pinning the reader-side invariants
//! independently of the ingest path.

use crate::{
    query_metadata_raw, query_metadata_raw_with_cap, METADATA_MAX_BYTES_DEFAULT,
    METADATA_MAX_BYTES_ENV,
};

fn seed_raw(db: &ops_sqlite::Sqlite, rows: &[&str]) {
    let conn = db.lock().expect("lock");
    conn.execute_batch("CREATE TABLE metadata_raw (json TEXT NOT NULL)").expect("create");
    for row in rows {
        conn.execute("INSERT INTO metadata_raw VALUES (?1)", [row]).expect("seed row");
    }
    drop(conn);
}

#[test]
fn query_metadata_raw_errors_on_multiple_rows() {
    let db = ops_sqlite::Sqlite::open_in_memory().expect("open in-memory");
    seed_raw(&db, &[r#"{"workspace_root":"/a"}"#, r#"{"workspace_root":"/b"}"#]);
    let err = query_metadata_raw(&db).expect_err("multi-row must fail");
    let msg = format!("{err:#}");
    assert!(msg.contains("exactly one row") || msg.contains("found 2"), "got: {msg}");
}

#[test]
fn query_metadata_raw_succeeds_on_single_row() {
    let db = ops_sqlite::Sqlite::open_in_memory().expect("open in-memory");
    seed_raw(&db, &[r#"{"workspace_root":"/a"}"#]);
    let v = query_metadata_raw(&db).expect("single-row must succeed");
    assert_eq!(v["workspace_root"], "/a");
}

/// Drives the cap directly to avoid mutating process-global env.
#[test]
fn query_metadata_raw_errors_when_payload_exceeds_cap() {
    let db = ops_sqlite::Sqlite::open_in_memory().expect("open in-memory");
    seed_raw(
        &db,
        &[r#"{"workspace_root":"/workspace","pad":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#],
    );
    let err = query_metadata_raw_with_cap(&db, 32).expect_err("oversized must fail");
    let msg = format!("{err:#}");
    assert!(msg.contains("exceeds") && msg.contains("byte cap"), "got: {msg}");
    assert!(msg.contains(METADATA_MAX_BYTES_ENV), "got: {msg}");
}

/// An over-cap row must cross FFI with `payload = NULL`, so the oversized text
/// never becomes a Rust allocation.
#[test]
fn cap_guard_sql_nulls_the_payload_over_cap_before_it_crosses_ffi() {
    let db = ops_sqlite::Sqlite::open_in_memory().expect("open in-memory");
    let over = format!(r#"{{"pad":"{}"}}"#, "a".repeat(64));
    let under = r#"{"payload":"ok"}"#;
    seed_raw(&db, &[over.as_str(), under]);
    let conn = db.lock().expect("lock");
    // Cap 40 sits between the two rows' byte lengths.
    let sql = crate::CAP_GUARD_SQL.replace('?', "40");
    let rows: Vec<(i64, Option<String>)> = {
        let mut stmt = conn.prepare(&sql).expect("prepare cap-guard SQL");
        let mapped = stmt
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?)))
            .expect("query cap-guard SQL");
        mapped.collect::<Result<Vec<_>, _>>().expect("collect rows")
    };
    drop(conn);

    // A materialise-then-check implementation cannot produce this shape.
    let over_row = rows.iter().find(|(len, _)| *len > 40).expect("over-cap row present");
    assert!(
        over_row.1.is_none(),
        "over-cap payload must be NULL at the FFI boundary, got: {:?}",
        over_row.1
    );
    // The byte count is exact (blob-length semantics), not a char count.
    assert_eq!(
        over_row.0,
        i64::try_from(over.len()).expect("len fits i64"),
        "bytes must be the payload's exact byte length"
    );

    let under_row = rows.iter().find(|(len, _)| *len <= 40).expect("under-cap row present");
    let text = under_row.1.as_deref().expect("under-cap payload must not be nulled");
    assert!(
        text.contains(r#""payload":"ok""#) || text.contains(r#""payload": "ok""#),
        "under-cap payload must carry the row's JSON text, got: {text}"
    );
}

#[test]
fn query_metadata_raw_succeeds_when_payload_within_cap() {
    let db = ops_sqlite::Sqlite::open_in_memory().expect("open in-memory");
    seed_raw(&db, &[r#"{"workspace_root":"/workspace"}"#]);
    let v = query_metadata_raw_with_cap(&db, METADATA_MAX_BYTES_DEFAULT)
        .expect("under-cap payload should parse");
    assert_eq!(v["workspace_root"], "/workspace");
}

/// `OPS_METADATA_MAX_BYTES` validation and clamping, via the injectable resolver.
mod max_bytes_env {
    use crate::{
        resolve_metadata_max_bytes, METADATA_MAX_BYTES_CEILING, METADATA_MAX_BYTES_DEFAULT,
        METADATA_MAX_BYTES_ENV,
    };
    use ops_core::test_utils::capture_tracing;

    fn resolve_capturing_warns(raw: Option<&str>) -> (u64, String) {
        let (logs, resolved) =
            capture_tracing(tracing::Level::WARN, || resolve_metadata_max_bytes(raw));
        (resolved, logs)
    }

    #[test]
    fn unset_env_resolves_to_default_without_warning() {
        let (resolved, logs) = resolve_capturing_warns(None);
        assert_eq!(resolved, METADATA_MAX_BYTES_DEFAULT);
        assert!(logs.is_empty(), "an unset knob is not a misconfiguration: {logs}");
    }

    #[test]
    fn valid_value_is_honoured_verbatim_without_warning() {
        let (resolved, logs) = resolve_capturing_warns(Some("1048576"));
        assert_eq!(resolved, 1_048_576);
        assert!(logs.is_empty(), "an accepted value must not warn: {logs}");
    }

    #[test]
    fn surrounding_whitespace_is_tolerated() {
        let (resolved, logs) = resolve_capturing_warns(Some(" 1048576\n"));
        assert_eq!(resolved, 1_048_576);
        assert!(logs.is_empty(), "a trailing newline must not silently drop the knob: {logs}");
    }

    #[test]
    fn malformed_value_warns_and_falls_back() {
        let (resolved, logs) = resolve_capturing_warns(Some("64MB"));
        assert_eq!(resolved, METADATA_MAX_BYTES_DEFAULT);
        assert!(logs.contains(METADATA_MAX_BYTES_ENV), "warn must name the variable: {logs}");
        assert!(logs.contains("64MB"), "warn must name the offending value: {logs}");
    }

    #[test]
    fn negative_value_warns_and_falls_back() {
        let (resolved, logs) = resolve_capturing_warns(Some("-1"));
        assert_eq!(resolved, METADATA_MAX_BYTES_DEFAULT);
        assert!(logs.contains(METADATA_MAX_BYTES_ENV), "warn must name the variable: {logs}");
        assert!(logs.contains("-1"), "warn must name the offending value: {logs}");
    }

    #[test]
    fn zero_warns_and_falls_back() {
        let (resolved, logs) = resolve_capturing_warns(Some("0"));
        assert_eq!(resolved, METADATA_MAX_BYTES_DEFAULT);
        assert!(logs.contains(METADATA_MAX_BYTES_ENV), "warn must name the variable: {logs}");
        assert!(logs.contains("zero byte cap"), "warn must explain the rejection: {logs}");
    }

    #[test]
    fn above_ceiling_warns_and_clamps() {
        let (resolved, logs) = resolve_capturing_warns(Some("18446744073709551615"));
        assert_eq!(
            resolved, METADATA_MAX_BYTES_CEILING,
            "an unbounded knob would silently disable the payload guard"
        );
        assert!(logs.contains(METADATA_MAX_BYTES_ENV), "warn must name the variable: {logs}");
        assert!(logs.contains("clamping"), "warn must say the value was clamped: {logs}");
    }
}

// The `OnceLock` memoisation is untested on purpose: it is unobservable
// without mutating process-global env.
