//! `MetadataIngestor`: collect cargo metadata and load into `SQLite`.

use crate::views;
use crate::{check_metadata_not_capped, check_metadata_output, run_cargo_metadata};
use ops_extension::Context;
use ops_sqlite::sql::{external_err, in_transaction};
use ops_sqlite::{
    init_schema, io_context, upsert_data_source_with, DataIngestor, DbError, DbResult, IngestDir,
    LoadResult, Sqlite,
};
use std::path::Path;

/// Bare entry name; every use resolves it against the verified [`IngestDir`] anchor.
const METADATA_JSON: &str = "metadata.json";

pub struct MetadataIngestor;

impl DataIngestor for MetadataIngestor {
    fn name(&self) -> &'static str {
        "metadata"
    }

    fn collect(&self, ctx: &Context, dir: &IngestDir) -> DbResult<()> {
        // `IngestDir::open` already created and verified the directory; re-creating
        // it by path would bypass the anchor.
        let working_dir = ctx.working_directory();
        let output = run_cargo_metadata(working_dir).map_err(|e| match e {
            ops_core::subprocess::RunError::Io(io) => {
                io_at("running `cargo metadata` in working directory", working_dir, io)
            }
            ops_core::subprocess::RunError::Timeout(t) => {
                DbError::Timeout { label: t.label, timeout_secs: t.timeout.as_secs() }
            }
            other => external_err(anyhow::Error::new(other).context("cargo metadata")),
        })?;
        check_metadata_output(&output).map_err(external_err)?;
        // Refuse truncated stdout before staging, so it is never loaded or checksummed.
        check_metadata_not_capped(&output).map_err(external_err)?;
        // Atomic, anchored write: a crash mid-write cannot leave a torn `metadata.json`.
        dir.write_atomic(METADATA_JSON, &output.stdout)
    }

    fn load(&self, dir: &IngestDir, db: &Sqlite) -> DbResult<LoadResult> {
        let path = dir.entry_path(METADATA_JSON);
        // Armed before the first fallible step so every exit unlinks the staged dump
        // (workspace members, dependencies, absolute local paths).
        let _staged = StagedFile::new(dir);
        // Read once through the anchor so the size cap applies before the engine sees it.
        let payload = read_staged_payload(dir)?;
        // Checksummed before publishing, so a checksum failure cannot leave
        // `metadata_raw` without a provenance row.
        let checksum = dir.checksum(METADATA_JSON)?;
        init_schema(db)?;
        // One lock and one transaction over build, view, checks and upsert: `load` is
        // a public trait method so it cannot rely on the orchestrator's mutex, and any
        // failure rolls the whole publication back.
        let conn = db.lock()?;
        let record_count = in_transaction(&conn, self.name(), |conn| {
            build_views(conn, &payload)?;
            let (record_count, workspace_root) = validate_published(conn)?;
            upsert_data_source_with(
                conn,
                &ops_sqlite::DataSourceMetadata::new(
                    ops_sqlite::SourceName::new(self.name()),
                    ops_sqlite::WorkspaceRoot::new(std::ffi::OsStr::new(&workspace_root)),
                    &path,
                    record_count,
                    &checksum,
                ),
            )?;
            Ok(record_count)
        })?;
        drop(conn);
        Ok(LoadResult::success(self.name(), record_count))
    }
}

/// Post-publication invariants: one row, an object payload, a string `workspace_root`.
fn validate_published(conn: &rusqlite::Connection) -> DbResult<(u64, String)> {
    let record_count = query_record_count(conn)?;
    if record_count != 1 {
        return Err(reject_non_singleton(record_count));
    }
    ensure_object_payload(conn)?;
    let workspace_root = extract_workspace_root(conn)?;
    Ok((record_count, workspace_root))
}

/// Reads the staged `metadata.json` through the anchor, enforcing the
/// [`crate::metadata_max_bytes`] cap before any DDL runs.
///
/// Reads at most `cap + 1` bytes: enough to detect an over-cap payload without
/// allocating an unbounded document.
///
/// # Errors
///
/// [`DbError::Io`] if the staged file cannot be read, [`DbError::External`] if
/// the payload exceeds the cap.
fn read_staged_payload(dir: &IngestDir) -> DbResult<String> {
    use std::io::Read as _;
    let cap = crate::metadata_max_bytes();
    let mut payload = String::new();
    dir.open_read(METADATA_JSON)?
        .take(cap.saturating_add(1))
        .read_to_string(&mut payload)
        .map_err(|e| dir.entry_error("reading", METADATA_JSON, e))?;
    if payload.len() > usize::try_from(cap).unwrap_or(usize::MAX) {
        return Err(external_err(anyhow::anyhow!(
            "staged metadata payload exceeds the {cap}-byte cap (override via \
             {}); the capped read stopped at {} bytes",
            crate::METADATA_MAX_BYTES_ENV,
            payload.len()
        )));
    }
    Ok(payload)
}

/// Builds the `metadata_raw` table and the `crate_dependencies` view over it.
fn build_views(conn: &rusqlite::Connection, payload: &str) -> DbResult<()> {
    ops_sqlite::sql::load_json_string(conn, &views::METADATA_RAW_LOAD, payload)?;
    let view_sql = views::crate_dependencies_view_sql();
    // DROP VIEW + CREATE VIEW must run together, hence `execute_batch`.
    conn.execute_batch(view_sql.as_str())
        .map_err(|e| DbError::query_failed("crate_dependencies view", e))?;
    Ok(())
}

/// Wraps an IO failure with the operation and path, keeping the OS error as `source`.
///
/// Stays `DbError::Io` so a filesystem failure is not mistaken for `DbError::External`.
fn io_at(op: &str, path: &Path, e: std::io::Error) -> DbError {
    DbError::Io(io_context(format!("{op} {}", path.display()), e))
}

/// Rejects a `metadata_raw` that does not hold exactly one row.
///
/// The load makes this structural, so firing signals a foreign writer.
fn reject_non_singleton(record_count: u64) -> DbError {
    external_err(anyhow::anyhow!(
        "metadata_raw must contain exactly one row, found {record_count}; \
         the metadata_raw load was rolled back so the next ingest starts clean"
    ))
}

/// Rejects a staged payload that is not a single JSON object.
///
/// `json(?1)` accepts arrays and scalars; the view and `workspace_root` extract assume an object.
fn reject_non_object(observed: &str) -> DbError {
    external_err(anyhow::anyhow!(
        "staged metadata payload must be a single JSON object, found {observed}; \
         the metadata_raw load was rolled back so the next ingest starts clean"
    ))
}

/// Rejects the ingest unless the loaded blob is a JSON object.
fn ensure_object_payload(conn: &rusqlite::Connection) -> DbResult<()> {
    let shape: String = conn
        .query_row("SELECT json_type(json) FROM metadata_raw", [], |row| row.get(0))
        .map_err(|e| DbError::query_failed("metadata_raw payload shape", e))?;
    if shape != "object" {
        return Err(reject_non_object(&shape));
    }
    Ok(())
}

/// Counts rows in `metadata_raw`.
fn query_record_count(conn: &rusqlite::Connection) -> DbResult<u64> {
    let raw: i64 = conn
        .query_row("SELECT count(*) FROM metadata_raw", [], |row| row.get::<_, i64>(0))
        .map_err(|e| DbError::query_failed("metadata_raw count", e))?;
    u64::try_from(raw)
        .map_err(|_| DbError::InvalidRecordCount { table: "metadata_raw".to_string(), count: raw })
}

/// Reads `workspace_root`, naming the observed JSON type on failure.
fn extract_workspace_root(conn: &rusqlite::Connection) -> DbResult<String> {
    conn.query_row("SELECT json_extract(json, '$.workspace_root') FROM metadata_raw", [], |row| {
        row.get(0)
    })
    .map_err(|e| {
        let observed_type = conn
            .query_row(
                "SELECT typeof(json_extract(json, '$.workspace_root')) FROM metadata_raw",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap_or_else(|_| "<probe failed>".to_string());
        DbError::query_failed(
            format!("metadata_raw workspace_root extract (observed type: {observed_type})"),
            e,
        )
    })
}

/// Unlinks the staged `metadata.json` on drop, covering every exit from
/// [`MetadataIngestor::load`].
struct StagedFile<'a> {
    dir: &'a IngestDir,
}

impl<'a> StagedFile<'a> {
    const fn new(dir: &'a IngestDir) -> Self {
        Self { dir }
    }
}

impl Drop for StagedFile<'_> {
    fn drop(&mut self) {
        cleanup_staged_file(self.dir);
    }
}

/// Best-effort removal of the staged JSON file.
///
/// Never propagates: after commit it would cause a re-ingest loop, and on a
/// failure path the caller's error is the one worth surfacing.
fn cleanup_staged_file(dir: &IngestDir) {
    // No `exists()` probe (check-then-act); `NotFound` is normal when nothing was staged.
    match dir.remove_file(METADATA_JSON) {
        Ok(()) => {}
        Err(DbError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            tracing::warn!(
                path = %dir.entry_path(METADATA_JSON).display(),
                error = ?e,
                "failed to remove staged metadata file after load; leaving in place"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{ingest_anchor, ingest_dep, ingest_metadata, write_metadata_json};

    #[test]
    fn metadata_ingestor_name() {
        let ingestor = MetadataIngestor;
        assert_eq!(ingestor.name(), "metadata");
    }

    /// The original `io::Error` must survive as `source()`, not flattened text.
    #[test]
    fn io_at_keeps_the_original_io_error_as_source() {
        use std::error::Error as _;

        let original = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let cause = original.to_string();
        let err = io_at(
            "running `cargo metadata` in working directory",
            Path::new("/some/dir"),
            original,
        );
        let DbError::Io(wrapped) = &err else {
            panic!("io_at must return DbError::Io, got: {err:?}");
        };
        assert_eq!(
            wrapped.kind(),
            std::io::ErrorKind::PermissionDenied,
            "ErrorKind must survive the wrap"
        );
        assert_eq!(
            wrapped.source().map(ToString::to_string).as_deref(),
            Some(cause.as_str()),
            "the original io::Error must be the source of the wrapped error"
        );
        let rendered = format!("{:#}", anyhow::Error::new(err));
        assert!(
            rendered.contains("/some/dir") && rendered.contains("cargo metadata"),
            "message must name the operation and the path, got: {rendered}"
        );
        assert_eq!(
            rendered.matches(&cause).count(),
            1,
            "the cause must appear exactly once in the chain (ERR-9), got: {rendered}"
        );
    }

    /// Invalid UTF-8 makes the read (not the open) fail, pinning the `entry_error` wrap.
    #[test]
    fn read_staged_payload_failure_names_the_staged_entry() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        dir.write_atomic(METADATA_JSON, &[0xff, 0xfe, 0xfd, 0x00])
            .expect("stage invalid-UTF-8 payload");

        let err = read_staged_payload(&dir).expect_err("invalid UTF-8 must fail the read");
        let rendered = format!("{:#}", anyhow::Error::new(err));
        assert!(
            rendered.contains("reading staged entry")
                && rendered.contains(&dir.entry_path(METADATA_JSON).display().to_string()),
            "the read failure must name the staged entry, got: {rendered}"
        );
        assert!(
            rendered.contains("valid UTF-8"),
            "the OS-level cause must stay reachable in the chain, got: {rendered}"
        );
    }

    /// Pins `DbError::External` from cargo, not `Io` (no cargo on PATH) or `Timeout`.
    #[test]
    fn metadata_collect_fails_with_nonexistent_directory() {
        let ingestor = MetadataIngestor;
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("does-not-exist");
        let ctx = ops_extension::Context::test_context(missing);
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        let err = ingestor
            .collect(&ctx, &dir)
            .expect_err("collect must fail on a missing working directory");
        match &err {
            DbError::External(inner) => {
                let chain = format!("{inner:#}");
                assert!(
                    chain.contains("cargo metadata"),
                    "External error should attribute to cargo metadata; got: {chain}"
                );
            }
            DbError::Io(_) => panic!(
                "expected a cargo-metadata External error, got DbError::Io \
                 (is `cargo` on PATH?): {err}"
            ),
            other => panic!("expected DbError::External, got: {other:?}"),
        }
    }

    /// A directory parked on the staged name makes the publish rename fail.
    #[test]
    fn metadata_collect_io_error_names_the_offending_path() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        std::fs::create_dir(dir.entry_path(METADATA_JSON)).expect("park a dir on the JSON name");

        let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let ctx = ops_extension::Context::test_context(manifest_dir);
        let err = MetadataIngestor
            .collect(&ctx, &dir)
            .expect_err("publishing over a directory must fail");
        let rendered = format!("{:#}", anyhow::Error::new(err));
        assert!(
            rendered.contains(&dir.entry_path(METADATA_JSON).display().to_string()),
            "IO error must name the path it operated on, got: {rendered}"
        );
        assert!(
            rendered.contains("writing staged entry"),
            "IO error must name the operation that failed, got: {rendered}"
        );
    }

    #[test]
    fn metadata_collect_writes_atomically_no_tmp_leftover() {
        let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let ctx = ops_extension::Context::test_context(manifest_dir);
        let data_dir = tempfile::tempdir().expect("tempdir");
        let dir = ingest_anchor(&data_dir);
        let ingestor = MetadataIngestor;
        ingestor.collect(&ctx, &dir).expect("collect succeeds against this crate's manifest");
        let json_path = dir.entry_path(METADATA_JSON);
        assert!(json_path.exists(), "metadata.json was written");
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "atomic_write left a tmp sibling: {leftovers:?}");
    }

    #[test]
    fn metadata_load_with_sample_data() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);

        let metadata_json = ingest_metadata().dep(ingest_dep("serde", "^1.0")).value();
        let json_path = write_metadata_json(&dir, &metadata_json);

        let db = Sqlite::open_in_memory().expect("open in-memory db");
        let ingestor = MetadataIngestor;
        let result = ingestor.load(&dir, &db);
        assert!(result.is_ok());
        let load_result = result.unwrap();
        assert_eq!(load_result.source_name, "metadata");
        assert_eq!(load_result.record_count, 1);

        let conn = db.lock().unwrap();
        let dep_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM crate_dependencies WHERE dependency_name = 'serde'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        drop(conn);
        assert_eq!(dep_count, 1);

        assert!(!json_path.exists());
    }

    /// Path dependencies have `source = null`.
    #[test]
    fn crate_dependencies_view_includes_path_deps() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        let metadata_json = ingest_metadata()
            .source(serde_json::json!(""))
            .dep(ingest_dep("serde", "^1.0"))
            .dep(ingest_dep("ws-sibling", "*").path_source())
            .value();
        write_metadata_json(&dir, &metadata_json);

        let db = Sqlite::open_in_memory().expect("open in-memory db");
        let ingestor = MetadataIngestor;
        let _ = ingestor.load(&dir, &db).unwrap();

        let conn = db.lock().unwrap();
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM crate_dependencies", [], |row| row.get(0))
            .unwrap();
        assert_eq!(total, 2, "both registry and path deps should be present");

        let path_dep_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM crate_dependencies WHERE dependency_name = 'ws-sibling'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        drop(conn);
        assert_eq!(path_dep_count, 1, "path dep (source=null) must be retained");
    }

    /// The rejection propagates, so it must not also warn.
    #[test]
    fn metadata_load_rejects_metadata_raw_with_multiple_rows() {
        use ops_core::test_utils::capture_tracing;

        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        // One blob row, rejected by the object-shape guard.
        let metadata_json = serde_json::Value::Array(vec![
            ingest_metadata().root("/test/a").value(),
            ingest_metadata().root("/test/b").value(),
        ]);
        write_metadata_json(&dir, &metadata_json);

        let db = Sqlite::open_in_memory().expect("open in-memory db");
        let ingestor = MetadataIngestor;
        let (logs, result) = capture_tracing(tracing::Level::WARN, || ingestor.load(&dir, &db));
        let err = result.expect_err("a non-object payload must not load successfully");
        let rendered = format!("{:#}", anyhow::Error::new(err));
        assert!(
            rendered.contains("single JSON object") && rendered.contains("found array"),
            "error must name the invariant and the observed shape, got: {rendered}"
        );

        assert!(
            rendered.contains("rolled back"),
            "error must say the load was undone, got: {rendered}"
        );
        assert!(logs.is_empty(), "a propagated rejection must not also warn, got: {logs}");
    }

    /// A table occupying the view's name makes the view batch fail after
    /// `metadata_raw` was built.
    #[test]
    fn metadata_load_view_failure_leaves_no_metadata_raw() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        write_metadata_json(&dir, &ingest_metadata().value());

        let db = Sqlite::open_in_memory().unwrap();
        db.lock().unwrap().execute_batch("CREATE TABLE crate_dependencies (x)").unwrap();

        let err = MetadataIngestor.load(&dir, &db).expect_err("the view batch must fail");
        assert!(
            format!("{:#}", anyhow::Error::new(err)).contains("crate_dependencies view"),
            "the failure must come from the view batch"
        );
        let conn = db.lock().unwrap();
        let (tables, provenance): (i64, i64) = conn
            .query_row(
                "SELECT (SELECT count(*) FROM sqlite_master WHERE name = 'metadata_raw'), \
                        (SELECT count(*) FROM data_sources)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        drop(conn);
        assert_eq!(tables, 0, "metadata_raw must not survive a failed view build");
        assert_eq!(provenance, 0, "no provenance row may certify a failed load");
    }

    /// A rejected load leaves no table, so the next run re-ingests instead of
    /// replaying the read failure.
    #[test]
    fn metadata_load_rejection_leaves_no_sticky_metadata_raw() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        let metadata_json = serde_json::Value::Array(vec![
            ingest_metadata().root("/test/a").value(),
            ingest_metadata().root("/test/b").value(),
        ]);
        write_metadata_json(&dir, &metadata_json);

        let db = Sqlite::open_in_memory().expect("open in-memory db");
        let ingestor = MetadataIngestor;
        ingestor.load(&dir, &db).expect_err("non-object load must fail");

        // The reader must fail for the table's absence, not a row-count mismatch.
        let read_err = crate::query_metadata_raw(&db)
            .expect_err("no metadata_raw should remain after a rejected load");
        let rendered = format!("{read_err:#}");
        assert!(
            !rendered.contains("exactly one row"),
            "a rejected load must not leave a multi-row table behind, got: {rendered}"
        );

        let conn = db.lock().expect("lock");
        let tables: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'metadata_raw'",
                [],
                |row| row.get(0),
            )
            .expect("catalog probe");
        drop(conn);
        assert_eq!(tables, 0, "metadata_raw must be gone after a rejected load");
    }

    /// Fails after publication, later than the shape/row-count guards.
    #[test]
    fn metadata_load_rejection_on_non_string_workspace_root_leaves_no_sticky_table() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        let mut metadata_json = ingest_metadata().value();
        metadata_json["workspace_root"] = serde_json::json!(42);
        write_metadata_json(&dir, &metadata_json);

        let db = Sqlite::open_in_memory().unwrap();
        MetadataIngestor.load(&dir, &db).expect_err("a numeric workspace_root must fail the load");

        let conn = db.lock().unwrap();
        let objects: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master \
                 WHERE name IN ('metadata_raw', 'crate_dependencies')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        drop(conn);
        assert_eq!(objects, 0, "no metadata objects may survive a post-publication rejection");
    }

    #[test]
    fn metadata_load_rejection_removes_the_staged_json() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        let metadata_json = serde_json::Value::Array(vec![
            ingest_metadata().root("/test/a").value(),
            ingest_metadata().root("/test/b").value(),
        ]);
        let json_path = write_metadata_json(&dir, &metadata_json);

        let db = Sqlite::open_in_memory().expect("open in-memory db");
        MetadataIngestor.load(&dir, &db).expect_err("two-row load must fail");

        assert!(!json_path.exists(), "the staged metadata.json must not survive a rejected load");
    }

    /// A failure before the row-count check cleans up too: the cleanup is a scope guard.
    #[test]
    fn metadata_load_removes_the_staged_json_when_the_table_build_fails() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        let json_path = dir.entry_path(METADATA_JSON);
        dir.write_atomic(METADATA_JSON, b"this is not JSON at all").unwrap();

        let db = Sqlite::open_in_memory().expect("open in-memory db");
        MetadataIngestor.load(&dir, &db).expect_err("unparseable staged JSON must fail the load");

        assert!(
            !json_path.exists(),
            "the staged metadata.json must not survive a failed table build"
        );
    }

    /// cargo metadata emits one entry per `[target.'cfg(...)'.dependencies]`
    /// declaration; the view must keep both.
    #[test]
    fn crate_dependencies_view_preserves_target_conditional_duplicates() {
        let data_dir = tempfile::tempdir().unwrap();
        let dir = ingest_anchor(&data_dir);
        let metadata_json = ingest_metadata()
            .dep(ingest_dep("libc", "^0.2").target("cfg(unix)"))
            .dep(ingest_dep("libc", "^0.2").target("cfg(windows)"))
            .value();
        write_metadata_json(&dir, &metadata_json);

        let db = Sqlite::open_in_memory().expect("open in-memory db");
        let ingestor = MetadataIngestor;
        let _ = ingestor.load(&dir, &db).unwrap();

        let conn = db.lock().unwrap();
        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM crate_dependencies WHERE dependency_name = 'libc'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            total, 2,
            "both target-conditional libc declarations must surface as distinct rows"
        );

        let mut targets: Vec<String> = Vec::new();
        let mut stmt = conn
            .prepare(
                "SELECT target FROM crate_dependencies \
                 WHERE dependency_name = 'libc' \
                 ORDER BY target",
            )
            .unwrap();
        let rows = stmt
            .query_map([], |row| {
                Ok(row.get::<_, Option<String>>(0)?.unwrap_or_else(|| "<null>".to_string()))
            })
            .unwrap();
        for r in rows {
            targets.push(r.unwrap());
        }
        drop(stmt);
        drop(conn);
        assert_eq!(targets, vec!["cfg(unix)", "cfg(windows)"]);
    }

    /// A numeric `workspace_root` drives the typeof-probe fallback.
    #[test]
    fn extract_workspace_root_typeof_probe_surfaces_observed_type() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        let conn = db.lock().expect("acquire connection");
        conn.execute("CREATE TABLE metadata_raw (json TEXT NOT NULL)", []).expect("create table");
        conn.execute("INSERT INTO metadata_raw VALUES ('{\"workspace_root\": 42}')", [])
            .expect("seed row");
        let err = super::extract_workspace_root(&conn)
            .expect_err("numeric workspace_root cannot deserialise to String");
        drop(conn);
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("observed type: integer"),
            "typeof-probe must name observed value type; got: {rendered}"
        );
    }
}
