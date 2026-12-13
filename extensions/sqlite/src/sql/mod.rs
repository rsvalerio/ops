//! Shared SQL utilities for `SQLite` extensions.
//!
//! Ingest data is bound as `?1` after reading through [`IngestDir`]; only SQL
//! identifiers are interpolated, and they pass [`TableName`], [`JsonColumn`] or
//! `quoted_ident` validation first.

pub mod ingest;
pub mod query;
// Crate-private so downstream callers cannot bypass the `TableName` / `quoted_ident` gates.
pub(crate) mod validation;

/// Run `query_fn` and return its `Ok` value, or log the error and return
/// `fallback`.
///
/// `MutexPoisoned` and `Timeout` (even nested in the error chain) log at `error!`:
/// they mean untrusted state or a liveness problem. Everything else logs at `warn!`.
/// Every error still returns `fallback`.
pub fn query_or_warn<T, F>(label: &'static str, degraded: &str, fallback: T, query_fn: F) -> T
where
    F: FnOnce() -> anyhow::Result<T>,
{
    match query_fn() {
        Ok(v) => v,
        Err(e) => {
            if is_hard_failure(&e) {
                tracing::error!(
                    query = label,
                    degraded,
                    error = ?e,
                    "sqlite query failed (hard)"
                );
            } else {
                tracing::warn!(
                    query = label,
                    degraded,
                    error = ?e,
                    "sqlite query failed"
                );
            }
            fallback
        }
    }
}

/// Whether the chain holds a `MutexPoisoned` or `Timeout` [`DbError`](crate::error::DbError).
///
/// Walks the whole chain: `DbError::External` can wrap a hard variant below a soft one.
fn is_hard_failure(err: &anyhow::Error) -> bool {
    use crate::error::DbError;
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(err.as_ref());
    while let Some(e) = current {
        if let Some(DbError::MutexPoisoned(_) | DbError::Timeout { .. }) =
            e.downcast_ref::<DbError>()
        {
            return true;
        }
        current = e.source();
    }
    false
}

/// Render `path` as a workspace-relative UTF-8 string for a JSON-sidecar
/// column.
///
/// Lossy on purpose: these views never round-trip the path to disk, and the values
/// are bound from JSON, not interpolated into SQL.
#[must_use]
pub fn relativize_path(path: &std::path::Path, workspace_root: &std::path::Path) -> String {
    path.strip_prefix(workspace_root).unwrap_or(path).to_string_lossy().into_owned()
}

pub(crate) use ingest::check_workspace_path;
pub use ingest::{
    data_dir_for_db, default_db_path, execute_json_load, external_err, in_transaction,
    load_json_string, provide_via_ingestor, query_rows_to_json, read_workspace_sidecar,
    remove_workspace_sidecar, sidecar_name, source_is_loaded, table_has_data,
    write_workspace_sidecar, CreateTableSql, CreateViewSql, IngestDir, JsonColumn, JsonColumnType,
    JsonLoadShape, JsonTableLoad,
};
pub use query::{
    query_crate_coverage, query_crate_dep_counts, query_crate_deps, query_crate_file_count,
    query_crate_loc, query_dependency_count, query_project_coverage, query_project_file_count,
    query_project_languages, query_project_loc, query_rust_loc_file_count, query_rust_loc_files,
    query_rust_loc_summary, CrateCoverage, RustLocStat,
};
// The whole public validation surface; the granular validators stay crate-private.
pub use validation::{quoted_ident, SqlError, TableName};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::DbError;

    /// Non-UTF-8 bytes become `U+FFFD`.
    #[cfg(unix)]
    #[test]
    fn relativize_path_replaces_invalid_utf8_with_replacement_char() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        use std::path::PathBuf;

        let root = PathBuf::from("/ws");
        let invalid = OsStr::from_bytes(b"/ws/bad\xFFname");
        let path = PathBuf::from(invalid);
        let rendered = relativize_path(&path, &root);
        assert!(
            rendered.contains('\u{FFFD}'),
            "expected lossy U+FFFD substitution, got {rendered:?}"
        );
        assert!(
            rendered.starts_with("bad") && rendered.ends_with("name"),
            "stripped + lossy result: {rendered:?}"
        );
    }

    #[test]
    fn is_hard_failure_classifies_mutex_poisoned() {
        let err: anyhow::Error = DbError::MutexPoisoned("panic".into()).into();
        assert!(is_hard_failure(&err));
    }

    #[test]
    fn is_hard_failure_classifies_timeout() {
        let err: anyhow::Error = DbError::Timeout { label: "load".into(), timeout_secs: 5 }.into();
        assert!(is_hard_failure(&err));
    }

    #[test]
    fn is_hard_failure_does_not_classify_io_or_query_failed() {
        let io: anyhow::Error = DbError::Io(std::io::Error::other("disk full")).into();
        assert!(!is_hard_failure(&io));
        let qf: anyhow::Error =
            DbError::query_failed("ctx", rusqlite::Error::InvalidParameterName("x".into())).into();
        assert!(!is_hard_failure(&qf));
    }

    /// A `.context(...)` layer does not hide a hard failure.
    #[test]
    fn is_hard_failure_walks_anyhow_context_chain() {
        use anyhow::Context as _;
        let err = anyhow::Result::<()>::Err(DbError::MutexPoisoned("p".into()).into())
            .context("loading coverage")
            .unwrap_err();
        assert!(is_hard_failure(&err));
    }

    /// A hard variant nested under `DbError::External` is still found.
    #[test]
    fn is_hard_failure_sees_mutex_poisoned_nested_under_external() {
        let nested: anyhow::Error = DbError::MutexPoisoned("p".into()).into();
        let err: anyhow::Error = DbError::External(nested).into();
        assert!(is_hard_failure(&err));
    }

    /// Same for a `Timeout` nested under `External`.
    #[test]
    fn is_hard_failure_sees_timeout_nested_under_external() {
        let nested: anyhow::Error =
            DbError::Timeout { label: "load".into(), timeout_secs: 5 }.into();
        let err: anyhow::Error = DbError::External(nested).into();
        assert!(is_hard_failure(&err));
    }

    /// A fully-soft nested chain stays soft.
    #[test]
    fn is_hard_failure_stays_false_for_a_fully_soft_nested_chain() {
        use anyhow::Context as _;
        let nested: anyhow::Error =
            anyhow::Result::<()>::Err(DbError::Io(std::io::Error::other("disk full")).into())
                .context("reading staged json")
                .unwrap_err();
        let err: anyhow::Error = DbError::External(nested).into();
        assert!(!is_hard_failure(&err));
    }

    /// Hard failures still fall back; only log severity changes.
    #[test]
    fn query_or_warn_returns_fallback_on_mutex_poisoned() {
        let v = query_or_warn("test", "fallback used", 42i32, || {
            Err(DbError::MutexPoisoned("p".into()).into())
        });
        assert_eq!(v, 42);
    }
}
