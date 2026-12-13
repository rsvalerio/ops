//! `DataIngestor` trait for loading data into `Sqlite`.

use crate::connection::Sqlite;
#[expect(unused_imports, reason = "referenced only by intra-doc links in this module")]
use crate::error::DbError;
use crate::error::DbResult;
use crate::sql::IngestDir;
use crate::sql::{CreateViewSql, JsonTableLoad};
use ops_extension::Context;
use std::path::Path;

/// Result of a load operation.
///
/// Built only through [`LoadResult::success`] so new fields stay non-breaking.
#[derive(Debug, Clone)]
#[must_use = "LoadResult carries the ingested record_count — discarding it silently hides whether any rows landed in SQLite"]
#[non_exhaustive]
pub struct LoadResult {
    /// Name of the pipeline whose data was loaded.
    pub source_name: &'static str,
    /// Rows the load landed in the database.
    pub record_count: u64,
}

impl LoadResult {
    /// Builds a successful result for `source_name` carrying `record_count`.
    #[must_use = "return the result; building it logs nothing"]
    pub const fn success(source_name: &'static str, record_count: u64) -> Self {
        Self { source_name, record_count }
    }
}

/// Configuration for a sidecar-based ingestor pipeline.
///
/// Captures the static parameters shared by ingestors that use workspace sidecar
/// files (e.g., tokei, coverage). The methods handle the common collect/load/checksum
/// workflow, eliminating duplicated boilerplate across ingestor implementations.
#[non_exhaustive]
pub struct SidecarIngestorConfig {
    /// Source name: the `data_sources` key and the workspace sidecar's prefix.
    pub name: &'static str,
    /// Entry name of the staged JSON file inside the ingest directory.
    pub json_filename: &'static str,
    /// Table whose row count is reported as the load's `record_count`.
    /// Table whose row count is reported as the load's `record_count`.
    pub count_table: crate::sql::validation::TableName,
}

impl SidecarIngestorConfig {
    /// Construct a sidecar ingestor config.
    ///
    /// # Panics
    ///
    /// If `count_table` is not a valid SQL identifier (a compile error in `const` context).
    #[must_use]
    pub const fn new(
        name: &'static str,
        json_filename: &'static str,
        count_table: &'static str,
    ) -> Self {
        Self {
            name,
            json_filename,
            count_table: crate::sql::validation::TableName::from_static(count_table),
        }
    }

    /// Refuse a workspace path the sidecar format cannot carry, before the
    /// external tool runs; call from [`DataIngestor::precheck`].
    ///
    /// # Errors
    ///
    /// [`DbError::Io`] (`InvalidInput`) for a control byte or, off Unix, non-UTF-8.
    pub fn check_workspace(&self, working_directory: &Path) -> DbResult<()> {
        crate::sql::check_workspace_path(working_directory)
    }

    /// Write serializable data to JSON and create workspace sidecar.
    ///
    /// Both are staged atomically through the verified [`IngestDir`] anchor.
    ///
    /// # Errors
    ///
    /// [`DbError::Io`] if staging fails, [`DbError::Serialization`] if `data` fails to serialize.
    pub fn collect_sidecar(
        &self,
        dir: &IngestDir,
        data: &impl serde::Serialize,
        working_directory: &Path,
    ) -> DbResult<()> {
        let json_bytes =
            serde_json::to_vec_pretty(data).map_err(crate::error::DbError::Serialization)?;
        dir.write_atomic(self.json_filename, &json_bytes)?;
        crate::sql::write_workspace_sidecar(dir, self.name, working_directory)?;
        Ok(())
    }

    /// Standard load pipeline: checksum the staged JSON, then under the connection
    /// lock and in one transaction load the table, create the view, count rows and
    /// upsert the `data_sources` row, then clean up staging files best-effort.
    ///
    /// Holding the lock across the transaction makes `record_count` describe the
    /// table this call wrote. A failure rolls back to the prior state and leaves the
    /// staged files for a retry; once committed, the `data_sources` row is the source
    /// of truth and any leftover JSON, `*.done` or sidecar is debris safe to delete.
    ///
    /// # Errors
    ///
    /// If schema init, sidecar read, checksum, load, view, count or upsert fails.
    pub fn load_with_sidecar(
        &self,
        db: &Sqlite,
        dir: &IngestDir,
        load: &JsonTableLoad,
        view_sql: &CreateViewSql,
    ) -> DbResult<crate::ingestor::LoadResult> {
        crate::schema::init_schema(db)?;

        let quoted = self.count_table.quoted();
        let workspace_root = crate::sql::read_workspace_sidecar(dir, self.name)?;
        // Checksum the file opened through the anchor, before taking the lock.
        let checksum = dir.checksum(self.json_filename)?;

        let record_count = {
            let conn = db.lock()?;
            crate::sql::in_transaction(&conn, self.name, |conn| {
                self.load_tables_with(conn, dir, load, view_sql)?;
                let record_count = self.count_records_with(conn, &quoted)?;
                crate::schema::upsert_data_source_with(
                    conn,
                    &crate::schema::DataSourceMetadata::new(
                        crate::schema::SourceName::new(self.name),
                        crate::schema::WorkspaceRoot::new(workspace_root.as_os_str()),
                        &dir.entry_path(self.json_filename),
                        record_count,
                        &checksum,
                    ),
                )?;
                Ok(record_count)
            })?
        };

        self.cleanup_artifacts(dir);

        Ok(LoadResult::success(self.name, record_count))
    }

    /// Table load and view batch, under the caller's lock and transaction.
    fn load_tables_with(
        &self,
        conn: &rusqlite::Connection,
        dir: &IngestDir,
        load: &JsonTableLoad,
        view_sql: &CreateViewSql,
    ) -> DbResult<()> {
        crate::sql::execute_json_load(conn, dir, load, self.json_filename)?;
        conn.execute_batch(view_sql.as_str())
            .map_err(|e| crate::error::DbError::query_failed(format!("{} view", self.name), e))?;
        Ok(())
    }

    /// Row count of `quoted` (the quoted `count_table`), inside the load transaction.
    fn count_records_with(&self, conn: &rusqlite::Connection, quoted: &str) -> DbResult<u64> {
        let raw_count: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {quoted}"), [], |row: &rusqlite::Row<'_>| {
                row.get::<_, i64>(0)
            })
            .map_err(|e| {
                crate::error::DbError::query_failed(
                    format!("{} count", self.count_table.as_str()),
                    e,
                )
            })?;
        u64::try_from(raw_count).map_err(|_| crate::error::DbError::InvalidRecordCount {
            table: self.count_table.as_str().to_string(),
            count: raw_count,
        })
    }

    /// Steps 4-5 of [`Self::load_with_sidecar`]; every removal is best-effort since
    /// the data is already committed. The sidecar is removed only once the JSON is
    /// gone, so `read_workspace_sidecar` can drive recovery on the next run.
    fn cleanup_artifacts(&self, dir: &IngestDir) {
        let effective = rename_json_to_done(self.name, dir, self.json_filename);
        unlink_and_remove_sidecar(self.name, dir, self.json_filename, &effective);
    }
}

/// Rename the staging JSON to `.done` so a crash before the unlink leaves
/// identifiable post-load debris. Returns the name the unlink should target.
fn rename_json_to_done(source: &'static str, dir: &IngestDir, json_name: &str) -> String {
    let done_name = format!("{json_name}.done");
    match dir.rename(json_name, &done_name) {
        Ok(()) => done_name,
        Err(crate::error::DbError::Io(e)) if e.kind() != std::io::ErrorKind::NotFound => {
            tracing::debug!(
                source,
                paths = %cleanup_artifacts_breadcrumb_paths(
                    &dir.entry_path(json_name),
                    &dir.entry_path(json_name),
                ),
                error = ?e,
                "cleanup_artifacts: rename to .done failed; falling back to direct unlink"
            );
            json_name.to_owned()
        }
        Err(_) => json_name.to_owned(),
    }
}

/// Unlink the staging file, then remove the sidecar only if the JSON is gone.
fn unlink_and_remove_sidecar(
    source: &'static str,
    dir: &IngestDir,
    json_name: &str,
    effective_name: &str,
) {
    match dir.remove_file(effective_name) {
        Ok(()) => crate::sql::remove_workspace_sidecar(dir, source),
        Err(crate::error::DbError::Io(err)) if err.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!(
                source,
                paths = %cleanup_artifacts_breadcrumb_paths(
                    &dir.entry_path(json_name),
                    &dir.entry_path(effective_name),
                ),
                "cleanup_artifacts: JSON staging file already absent before removal; removing sidecar anyway"
            );
            crate::sql::remove_workspace_sidecar(dir, source);
        }
        Err(err) => {
            tracing::warn!(
                source,
                paths = %cleanup_artifacts_breadcrumb_paths(
                    &dir.entry_path(json_name),
                    &dir.entry_path(effective_name),
                ),
                error = ?err,
                "failed to remove staged JSON after ingest; \
                 leaving sidecar to drive recovery on next run"
            );
        }
    }
}

/// Both the original and post-rename paths, so a half-cleaned crash is traceable.
fn cleanup_artifacts_breadcrumb_paths(original: &Path, effective: &Path) -> String {
    format!("original={:?} effective={:?}", original.display(), effective.display())
}

/// Trait for data sources that collect raw data and load it into `SQLite`.
///
/// # Example
///
/// ```text
/// struct MetadataIngestor;
///
/// impl DataIngestor for MetadataIngestor {
///     fn name(&self) -> &'static str { "metadata" }
///     fn collect(&self, ctx: &Context, dir: &IngestDir) -> DbResult<()> {
///         // Run `cargo metadata` and stage it via `dir.write_atomic(..)`
///     }
///     fn load(&self, dir: &IngestDir, db: &Sqlite) -> DbResult<LoadResult> {
///         // Read the staged JSON through `dir` and create the SQLite view
///     }
/// }
/// ```
pub trait DataIngestor: Send + Sync {
    /// Unique source name; the primary key in `data_sources`.
    fn name(&self) -> &'static str;

    /// Cheap pre-flight check, run before the ingest dir is created or [`Self::collect`]
    /// runs. Must not run external commands or stage files.
    ///
    /// # Errors
    ///
    /// If `collect` is certain to fail for this context.
    fn precheck(&self, ctx: &Context) -> DbResult<()> {
        let _ = ctx;
        Ok(())
    }

    /// Run the external tool and stage its output in `dir`; no database access.
    ///
    /// Stage through [`IngestDir::write_atomic`]: a path built from
    /// [`IngestDir::path`] could be redirected by a swapped directory name.
    ///
    /// # Errors
    ///
    /// If the provider cannot gather its data or stage it into `dir`.
    fn collect(&self, ctx: &Context, dir: &IngestDir) -> DbResult<()>;

    /// Load staged data into `SQLite` tables/views; should be idempotent.
    ///
    /// Read through the anchor; [`IngestDir::entry_path`] is for provenance labels only.
    ///
    /// # Errors
    ///
    /// If the staged files cannot be read or the tables/views cannot be created.
    fn load(&self, dir: &IngestDir, db: &Sqlite) -> DbResult<LoadResult>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{connection::Sqlite, error::DbError};

    #[test]
    fn cleanup_breadcrumb_includes_both_original_and_effective_paths() {
        let original = Path::new("/tmp/ops-data/source.json");
        let effective = original.with_extension("json.done");

        let rendered = cleanup_artifacts_breadcrumb_paths(original, &effective);
        assert!(
            rendered.contains("original=") && rendered.contains("source.json"),
            "must label and include the original JSON path: got {rendered}"
        );
        assert!(
            rendered.contains("effective=") && rendered.contains("source.json.done"),
            "must label and include the post-rename effective path: got {rendered}"
        );
    }

    #[test]
    fn cleanup_breadcrumb_dual_path_on_cross_device_fallback() {
        // EXDEV fallback: `effective` equals `original`, both fields still emitted.
        let original = Path::new("/mnt/dataA/source.json");
        let effective = original;
        let rendered = cleanup_artifacts_breadcrumb_paths(original, effective);
        assert!(
            rendered.contains("original=") && rendered.contains("effective="),
            "fallback must still emit both labelled fields: got {rendered}"
        );
        let occurrences = rendered.matches("/mnt/dataA/source.json").count();
        assert_eq!(
            occurrences, 2,
            "fallback must repeat the path under both fields: got {rendered}"
        );
    }

    fn anchor(tmp: &tempfile::TempDir) -> IngestDir {
        IngestDir::open(&tmp.path().join("data.db.ingest")).expect("open ingest dir")
    }

    #[test]
    fn load_result_success() {
        let result = LoadResult::success("test_source", 100);
        assert_eq!(result.source_name, "test_source");
        assert_eq!(result.record_count, 100);
    }

    struct MockIngestor {
        name: &'static str,
    }

    impl DataIngestor for MockIngestor {
        fn name(&self) -> &'static str {
            self.name
        }

        fn collect(&self, _ctx: &Context, dir: &IngestDir) -> DbResult<()> {
            dir.write_atomic("data.json", br#"{"test": "data"}"#)
        }

        fn load(&self, dir: &IngestDir, _db: &Sqlite) -> DbResult<LoadResult> {
            let json_path = dir.entry_path("data.json");
            if json_path.exists() {
                Ok(LoadResult::success(self.name, 1))
            } else {
                Ok(LoadResult::success(self.name, 0))
            }
        }
    }

    #[test]
    fn data_ingestor_trait_collect() {
        let ingestor = MockIngestor { name: "test" };
        let config = std::sync::Arc::new(ops_core::config::Config::empty());
        let ctx = Context::new(config, std::path::PathBuf::from("."));
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&temp_dir);
        ingestor.collect(&ctx, &dir).expect("collect should succeed");
        assert!(dir.entry_path("data.json").exists());
    }

    #[test]
    fn check_workspace_refuses_control_byte_path() {
        let cfg = SidecarIngestorConfig::new("precheck", "data.json", "data_sources");
        cfg.check_workspace(Path::new("/some/workspace")).expect("ordinary path accepted");
        let err = cfg
            .check_workspace(Path::new("/some/work\nspace"))
            .expect_err("a control byte cannot be carried by the sidecar");
        match err {
            DbError::Io(e) => assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput),
            other => panic!("expected DbError::Io, got {other:?}"),
        }
    }

    #[test]
    fn default_precheck_accepts() {
        let ingestor = MockIngestor { name: "test" };
        let ctx = Context::new(
            std::sync::Arc::new(ops_core::config::Config::empty()),
            std::path::PathBuf::from("/some/work\nspace"),
        );
        ingestor.precheck(&ctx).expect("default precheck accepts");
    }

    #[test]
    fn collect_sidecar_writes_json_atomically_no_tmp_leftover() {
        let cfg = SidecarIngestorConfig {
            name: "atomic_collect",
            json_filename: "data.json",
            count_table: crate::sql::validation::TableName::from_static("data_sources"),
        };
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&temp_dir);
        let workspace = tempfile::tempdir().expect("workspace");
        cfg.collect_sidecar(&dir, &serde_json::json!({"k": "v"}), workspace.path())
            .expect("collect_sidecar");
        let json_path = dir.entry_path("data.json");
        assert!(json_path.exists(), "json written");
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "atomic_write left a tmp sibling: {leftovers:?}");
    }

    /// A failed JSON removal must leave the sidecar for the next run's recovery.
    #[cfg(unix)]
    #[test]
    fn cleanup_keeps_sidecar_when_json_removal_fails() {
        use std::os::unix::fs::PermissionsExt;
        let config = SidecarIngestorConfig {
            name: "cleanup_keeps_sidecar",
            json_filename: "data.json",
            count_table: crate::sql::validation::TableName::from_static("data_sources"),
        };
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&temp_dir);
        let parent = dir.path().to_path_buf();
        dir.write_atomic("data.json", b"{}").expect("write json");
        crate::sql::write_workspace_sidecar(&dir, config.name, temp_dir.path())
            .expect("write sidecar");

        // Guard restores perms even if an assertion panics.
        struct PermsGuard {
            path: std::path::PathBuf,
            original: std::fs::Permissions,
        }
        impl Drop for PermsGuard {
            fn drop(&mut self) {
                let _ = std::fs::set_permissions(&self.path, self.original.clone());
            }
        }
        let original = std::fs::metadata(&parent).expect("meta").permissions();
        let _guard = PermsGuard { path: parent.clone(), original: original.clone() };
        let mut readonly = original.clone();
        readonly.set_mode(0o500);
        std::fs::set_permissions(&parent, readonly).expect("chmod");

        config.cleanup_artifacts(&dir);

        std::fs::set_permissions(&parent, original).expect("restore");

        let sidecar = dir.entry_path(&crate::sql::sidecar_name(config.name));
        assert!(sidecar.exists(), "sidecar must remain when JSON removal fails: {sidecar:?}");
    }

    /// A rerun after a crash left `*.json.done` must clear both JSON and `.done`.
    #[test]
    fn cleanup_artifacts_clears_done_residue_left_by_prior_crash() {
        let config = SidecarIngestorConfig {
            name: "crash_resume",
            json_filename: "data.json",
            count_table: crate::sql::validation::TableName::from_static("data_sources"),
        };
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&temp_dir);
        let json_path = dir.entry_path("data.json");
        let done_path = dir.entry_path("data.json.done");

        dir.write_atomic("data.json.done", b"crash-residue").unwrap();

        dir.write_atomic("data.json", b"new-load").unwrap();
        crate::sql::write_workspace_sidecar(&dir, config.name, temp_dir.path()).unwrap();
        config.cleanup_artifacts(&dir);

        assert!(!json_path.exists(), "json staging file must be gone after successful cleanup");
        assert!(
            !done_path.exists(),
            "prior-crash .done residue must be reaped by the next successful cleanup"
        );
    }

    #[test]
    fn cleanup_is_best_effort_when_json_missing() {
        let config = SidecarIngestorConfig {
            name: "cleanup_best_effort",
            json_filename: "data.json",
            count_table: crate::sql::validation::TableName::from_static("data_sources"),
        };
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&temp_dir);
        // No data.json staged: simulates a removal racing cleanup.
        crate::sql::write_workspace_sidecar(&dir, config.name, temp_dir.path()).unwrap();
        config.cleanup_artifacts(&dir);
        assert!(
            !dir.entry_path("cleanup_best_effort_workspace.txt").exists(),
            "sidecar removal should still complete"
        );
    }

    #[test]
    fn data_ingestor_trait_load() {
        let ingestor = MockIngestor { name: "test" };
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&temp_dir);
        let db = Sqlite::open_in_memory().expect("db");
        dir.write_atomic("data.json", br#"{"test": "data"}"#).unwrap();
        let result = ingestor.load(&dir, &db).expect("load should succeed");
        assert_eq!(result.source_name, "test");
        assert_eq!(result.record_count, 1);
    }

    mod ingestor_error_tests {
        use super::*;

        struct FailingCollectIngestor;

        impl DataIngestor for FailingCollectIngestor {
            fn name(&self) -> &'static str {
                "failing_collect"
            }
            fn collect(&self, _ctx: &Context, _dir: &IngestDir) -> DbResult<()> {
                Err(DbError::Io(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "collect failed",
                )))
            }
            fn load(&self, _dir: &IngestDir, _db: &Sqlite) -> DbResult<LoadResult> {
                Ok(LoadResult::success(self.name(), 0))
            }
        }

        #[test]
        fn ingestor_collect_error_propagates() {
            let ingestor = FailingCollectIngestor;
            let config = std::sync::Arc::new(ops_core::config::Config::empty());
            let ctx = Context::new(config, std::path::PathBuf::from("."));
            let temp_dir = tempfile::tempdir().expect("tempdir");
            let dir = anchor(&temp_dir);
            let result = ingestor.collect(&ctx, &dir);
            let err = result.expect_err("collect must fail");
            let chain = format!("{:#}", anyhow::Error::new(err));
            assert!(chain.contains("collect failed"), "got: {chain}");
        }

        #[test]
        fn negative_record_count_surfaces_as_invalid_record_count_error() {
            let raw_count: i64 = -1;
            let result: Result<u64, _> = u64::try_from(raw_count).map_err(|_| {
                DbError::InvalidRecordCount { table: "tokei_files".to_string(), count: raw_count }
            });
            match result {
                Err(DbError::InvalidRecordCount { table, count }) => {
                    assert_eq!(table, "tokei_files");
                    assert_eq!(count, -1);
                }
                _ => panic!("expected InvalidRecordCount error"),
            }
        }

        /// Concurrent loads into the same `count_table` each observe their own count.
        #[test]
        fn concurrent_load_each_observes_own_record_count() {
            use crate::sql::JsonColumn;
            use std::sync::Arc;
            let db = Arc::new(Sqlite::open_in_memory().expect("db"));
            crate::schema::init_schema(&db).expect("init_schema");

            let tmp_a = tempfile::tempdir().expect("dir a");
            let tmp_b = tempfile::tempdir().expect("dir b");
            let dir_a = anchor(&tmp_a);
            let dir_b = anchor(&tmp_b);
            dir_a.write_atomic("a.json", br#"[{"i":1},{"i":2},{"i":3}]"#).expect("write a.json");
            dir_b
                .write_atomic("b.json", br#"[{"i":1},{"i":2},{"i":3},{"i":4},{"i":5}]"#)
                .expect("write b.json");
            crate::sql::write_workspace_sidecar(&dir_a, "ingA", Path::new("/wA"))
                .expect("sidecar a");
            crate::sql::write_workspace_sidecar(&dir_b, "ingB", Path::new("/wB"))
                .expect("sidecar b");

            let cfg_a = SidecarIngestorConfig {
                name: "ingA",
                json_filename: "a.json",
                count_table: crate::sql::validation::TableName::from_static("shared_table"),
            };
            let cfg_b = SidecarIngestorConfig {
                name: "ingB",
                json_filename: "b.json",
                count_table: crate::sql::validation::TableName::from_static("shared_table"),
            };
            // Const-fn calls are not rvalue-promotable, so the slice is a named const.
            const SHARED_COLS: &[JsonColumn] = &[JsonColumn::integer("i", "$.i")];
            let load_a = JsonTableLoad::flat_array("shared_table", SHARED_COLS);
            let load_b = JsonTableLoad::flat_array("shared_table", SHARED_COLS);
            let view = CreateViewSql::from_literal_for_tests(
                "DROP VIEW IF EXISTS shared_v; CREATE VIEW shared_v AS SELECT * FROM shared_table",
            );

            let db_a = Arc::clone(&db);
            let db_b = Arc::clone(&db);
            let view_b = view.clone();
            let h1 =
                std::thread::spawn(move || cfg_a.load_with_sidecar(&db_a, &dir_a, &load_a, &view));
            let h2 = std::thread::spawn(move || {
                cfg_b.load_with_sidecar(&db_b, &dir_b, &load_b, &view_b)
            });

            let res_a = h1.join().expect("join a").expect("ingestor a");
            let res_b = h2.join().expect("join b").expect("ingestor b");

            assert_eq!(res_a.record_count, 3, "ingA must observe its own 3 rows");
            assert_eq!(res_b.record_count, 5, "ingB must observe its own 5 rows");
        }

        /// An invalid `count_table` is a compile error; this pins the accepted shape.
        #[test]
        fn count_table_const_validation_accepts_simple_identifier() {
            const CFG: SidecarIngestorConfig =
                SidecarIngestorConfig::new("ok", "ok.json", "data_sources");
            assert_eq!(CFG.count_table.as_str(), "data_sources");
        }
    }
}
