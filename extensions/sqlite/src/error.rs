//! Database error type for `Sqlite`.

use thiserror::Error;

/// Database operations error.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DbError {
    /// The connection mutex was poisoned. Rendered with `{0:?}` so control bytes
    /// in the panic payload cannot inject into logs.
    #[error("database mutex poisoned: {0:?}")]
    MutexPoisoned(String),

    /// An error raised by the underlying `rusqlite` library.
    #[error("database operation failed")]
    Sqlite(#[from] rusqlite::Error),

    /// A filesystem error while opening or reading database artifacts.
    #[error("filesystem operation failed")]
    Io(#[from] std::io::Error),

    /// A query failed; `context` names what was being run.
    #[error("query failed: {context}")]
    QueryFailed {
        /// What the failing query was doing, for the operator message.
        context: String,
        /// The underlying `rusqlite` error.
        #[source]
        source: rusqlite::Error,
    },

    /// A JSON payload failed to (de)serialize.
    #[error("JSON serialization failed")]
    Serialization(#[from] serde_json::Error),

    /// A row count exceeded the `i64` column range.
    #[error("record count overflow: {0} exceeds i64::MAX")]
    RecordCountOverflow(u64),

    /// A table reported a negative row count, which no table can have.
    #[error("invalid record count for {table}: {count} (must be non-negative)")]
    InvalidRecordCount {
        /// The table whose count was read.
        table: String,
        /// The negative count that was read.
        count: i64,
    },

    /// A database path is not valid UTF-8 and cannot be persisted.
    #[error("path is not valid UTF-8 (cannot persist to data_sources): {0:?}")]
    NonUtf8Path(std::ffi::OsString),

    /// `:memory:` has no path to stage next to; `:memory:.ingest` would land in the cwd.
    #[error("database {0:?} is not file-backed; the ingest pipeline needs a real database path")]
    NotFileBacked(std::path::PathBuf),

    /// A generated SQL statement failed shared validation.
    #[error("SQL validation failed")]
    SqlValidation(#[from] crate::sql::SqlError),

    /// Subprocess exceeded its bounded-wait deadline.
    ///
    /// Distinct from [`DbError::Io`] so callers can branch on a real timeout.
    #[error("{label} timed out after {timeout_secs}s")]
    Timeout {
        /// Name of the subprocess or operation that was being awaited.
        label: String,
        /// The deadline that elapsed, in whole seconds.
        timeout_secs: u64,
    },

    /// External collection/validation error that is not IO or serialization.
    ///
    /// The wrapped error is the `#[source]`; the message names only this layer.
    #[error("external data collection failed")]
    External(#[source] anyhow::Error),
}

impl DbError {
    /// Builds a [`DbError::QueryFailed`].
    #[must_use = "return the constructed error; building it reports nothing"]
    pub fn query_failed(context: impl Into<String>, source: rusqlite::Error) -> Self {
        Self::QueryFailed { context: context.into(), source }
    }
}

/// An [`std::io::Error`] paired with the operation and path it acted on.
///
/// Displays as the context alone; the original error is the `source`.
#[derive(Debug)]
struct IoContext {
    context: String,
    source: std::io::Error,
}

impl std::fmt::Display for IoContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.context)
    }
}

impl std::error::Error for IoContext {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// Attach `context` (the operation and the path it acted on) to `source`.
///
/// Keeps `source`'s [`std::io::ErrorKind`] so `NotFound` checks still work.
pub fn io_context(context: impl Into<String>, source: std::io::Error) -> std::io::Error {
    std::io::Error::new(source.kind(), IoContext { context: context.into(), source })
}

/// Result alias for database operations.
pub type DbResult<T> = Result<T, DbError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_error_mutex_poisoned_message() {
        let err = DbError::MutexPoisoned("test panic".to_string());
        assert!(err.to_string().contains("mutex poisoned"));
        assert!(err.to_string().contains("test panic"));
    }

    /// Control bytes in a poisoned-mutex payload are escaped in Display.
    #[test]
    fn db_error_mutex_poisoned_escapes_control_bytes() {
        let payload = "panic at line 42\n\u{1b}[31mFAKE ERROR\u{1b}[0m";
        let err = DbError::MutexPoisoned(payload.to_string());
        let rendered = err.to_string();
        assert!(
            !rendered.contains('\n'),
            "rendered Display must not contain raw newline; got: {rendered:?}"
        );
        assert!(
            !rendered.contains('\u{1b}'),
            "rendered Display must not contain raw ESC byte; got: {rendered:?}"
        );
        assert!(rendered.contains("\\n"), "expected escaped newline; got: {rendered:?}");
        assert!(rendered.contains("FAKE ERROR"), "payload text preserved; got: {rendered:?}");
    }

    /// Render `err` the way anyhow's `{:#}` does.
    fn chain(err: DbError) -> String {
        format!("{:#}", anyhow::Error::new(err))
    }

    #[test]
    fn db_error_serialization_message() {
        let json = serde_json::from_str::<serde_json::Value>("not valid json");
        let err = json.unwrap_err();
        let cause = err.to_string();
        let db_err = DbError::Serialization(err);
        assert_eq!(db_err.to_string(), "JSON serialization failed");
        assert_eq!(chain(db_err), format!("JSON serialization failed: {cause}"));
    }

    /// Each layer names itself and leaves the cause to the source chain.
    #[test]
    fn db_error_chain_names_each_cause_exactly_once() {
        let sqlite = || rusqlite::Error::InvalidParameterName("needle".into());
        let rendered = [
            chain(DbError::Sqlite(sqlite())),
            chain(DbError::query_failed("test_op", sqlite())),
            chain(DbError::Io(std::io::Error::other("needle"))),
            chain(DbError::SqlValidation(crate::sql::SqlError::InvalidIdentifier("needle".into()))),
            chain(DbError::External(anyhow::anyhow!("needle"))),
        ];
        for line in rendered {
            assert_eq!(line.matches("needle").count(), 1, "cause must appear exactly once: {line}");
        }
    }

    #[test]
    fn io_context_names_the_path_and_keeps_the_original_error_as_source() {
        use std::error::Error as _;

        let original = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let cause = original.to_string();
        let wrapped = io_context("creating /some/dir", original);
        assert_eq!(wrapped.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(wrapped.to_string(), "creating /some/dir");
        assert_eq!(wrapped.source().map(ToString::to_string).as_deref(), Some(cause.as_str()));
        assert_eq!(
            chain(DbError::Io(wrapped)),
            format!("filesystem operation failed: creating /some/dir: {cause}")
        );
    }

    #[test]
    fn db_error_record_count_overflow_message() {
        let err = DbError::RecordCountOverflow(u64::MAX);
        let msg = err.to_string();
        assert!(msg.contains("record count overflow"));
        assert!(msg.contains(&u64::MAX.to_string()));
    }

    #[test]
    fn db_error_query_failed_context() {
        let err =
            DbError::query_failed("test_op", rusqlite::Error::InvalidParameterName("test".into()));
        assert!(err.to_string().contains("test_op"));
    }
}
