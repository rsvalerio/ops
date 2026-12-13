//! `Sqlite` connection wrapper and path resolution.

use crate::error::{DbError, DbResult};
use ops_core::config::DataConfig;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The in-memory connection string stored as `Sqlite::path()`; not a filesystem
/// path, so path-deriving code must reject it.
pub const IN_MEMORY_PATH: &str = ":memory:";

/// How long a statement waits for a competing SQLite lock before failing.
///
/// Without it SQLite fails immediately with `SQLITE_BUSY` when two processes overlap.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Mints distinct per-instance ids; unlike address-derived keys, immune to ABA
/// when the allocator reuses a dropped instance's address.
fn mint_db_id() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// Thread-safe SQLite connection wrapper.
///
/// `rusqlite::Connection` is `Send` but not `Sync`, so all access serializes on one mutex.
pub struct Sqlite {
    conn: Mutex<rusqlite::Connection>,
    db_path: PathBuf,
    /// Stable per-instance identity for keying process-local caches.
    id: u64,
    /// Per-table ingest locks scoped to this `Sqlite` instance.
    /// Per-table ingest locks, bounded by the schema and dropped with the instance.
    ingest_locks: Mutex<HashMap<&'static str, Arc<Mutex<()>>>>,
}

impl Sqlite {
    /// Open (or create) a database at the given path, read-write.
    ///
    /// SQLite URI filenames are never interpreted.
    ///
    /// # Errors
    ///
    /// [`DbError::Io`] if the parent directory cannot be created, or
    /// [`DbError::Sqlite`] if the database cannot be opened.
    pub fn open(path: &Path) -> DbResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                DbError::Io(crate::error::io_context(
                    format!("creating database directory {}", parent.display()),
                    e,
                ))
            })?;
        }
        // Explicit flags: the default adds SQLITE_OPEN_URI. NO_MUTEX: the crate's own
        // `Mutex` already serializes the handle.
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE
            | rusqlite::OpenFlags::SQLITE_OPEN_CREATE
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = open_conn(path, flags)?;
        Ok(Self {
            conn: Mutex::new(conn),
            db_path: path.to_path_buf(),
            id: mint_db_id(),
            ingest_locks: Mutex::new(HashMap::new()),
        })
    }

    /// Open a database at the given path in read-only mode.
    ///
    /// Unlike [`Self::open`], never creates the parent directory: the read path must
    /// not mutate the filesystem.
    ///
    /// # Errors
    ///
    /// [`DbError::Sqlite`] if the read-only access mode cannot be configured or
    /// the database cannot be opened.
    pub fn open_readonly(path: &Path) -> DbResult<Self> {
        let path = path.to_path_buf();
        // NO_MUTEX: serialized by the crate's own `Mutex`; READ_ONLY implies no-create.
        let flags =
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = open_conn(&path, flags)?;
        Ok(Self {
            conn: Mutex::new(conn),
            db_path: path,
            id: mint_db_id(),
            ingest_locks: Mutex::new(HashMap::new()),
        })
    }

    /// Open an in-memory database (for tests).
    ///
    /// `path()` is the `IN_MEMORY_PATH` sentinel, not a filesystem path.
    ///
    /// # Errors
    ///
    /// [`DbError::Sqlite`] if the in-memory database cannot be opened.
    pub fn open_in_memory() -> DbResult<Self> {
        let conn = rusqlite::Connection::open_in_memory().map_err(DbError::Sqlite)?;
        let conn = tune(conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            db_path: PathBuf::from(IN_MEMORY_PATH),
            id: mint_db_id(),
            ingest_locks: Mutex::new(HashMap::new()),
        })
    }

    /// Stable per-instance identity, distinct even across allocation reuse.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The path this handle was opened with, or the `IN_MEMORY_PATH` sentinel.
    pub fn path(&self) -> &Path {
        &self.db_path
    }

    /// Lock the connection for exclusive use.
    ///
    /// # Errors
    ///
    /// [`DbError::MutexPoisoned`] if another thread panicked while holding the
    /// connection lock.
    pub fn lock(&self) -> DbResult<std::sync::MutexGuard<'_, rusqlite::Connection>> {
        self.conn.lock().map_err(|e| DbError::MutexPoisoned(e.to_string()))
    }

    /// Return the per-table ingest mutex, creating it on first use.
    ///
    /// Poisoning propagates: a panicked holder leaves the map untrusted.
    /// # Errors
    ///
    /// [`DbError::MutexPoisoned`] if another thread panicked while holding
    /// the registry lock.
    pub(crate) fn ingest_mutex_for(&self, table_name: &'static str) -> DbResult<Arc<Mutex<()>>> {
        let mut map =
            self.ingest_locks.lock().map_err(|e| DbError::MutexPoisoned(e.to_string()))?;
        Ok(Arc::clone(map.entry(table_name).or_default()))
    }

    #[cfg(test)]
    pub(crate) fn ingest_lock_count(&self) -> usize {
        self.ingest_locks.lock().expect("ingest_locks registry poisoned").len()
    }

    /// Resolve the DB path from config and workspace root.
    /// Relative `config.data.path` joins `workspace_root`; unset defaults to `target/ops/data.db`.
    #[must_use]
    pub fn resolve_path(config: &DataConfig, workspace_root: &Path) -> PathBuf {
        config.path.as_ref().map_or_else(
            || workspace_root.join("target").join("ops").join("data.db"),
            |p| {
                if p.is_absolute() {
                    p.clone()
                } else {
                    workspace_root.join(p)
                }
            },
        )
    }
}

/// Open a connection with `flags` and apply the shared pragmas.
///
/// # Errors
///
/// [`DbError::Sqlite`] if the open fails or a pragma statement errors.
fn open_conn(path: &Path, flags: rusqlite::OpenFlags) -> DbResult<rusqlite::Connection> {
    let conn = rusqlite::Connection::open_with_flags(literal_path(path), flags)
        .map_err(DbError::Sqlite)?;
    tune(conn)
}

/// `path` in a form SQLite cannot parse as a URI filename.
///
/// The bundled SQLite is compiled with `SQLITE_USE_URI`, which turns URI
/// The bundled SQLite enables URI parsing regardless of open flags, so a name
/// starting with `file:` could carry `mode=memory`/`vfs=` parameters. Such a name
/// is always relative, so a `./` prefix names the same file literally.
fn literal_path(path: &Path) -> std::borrow::Cow<'_, Path> {
    if path.as_os_str().as_encoded_bytes().starts_with(b"file:") {
        std::borrow::Cow::Owned(Path::new(".").join(path))
    } else {
        std::borrow::Cow::Borrowed(path)
    }
}

/// Apply connection-level settings shared by every open mode.
///
/// `foreign_keys` is on so a future FK does not silently drift.
fn tune(conn: rusqlite::Connection) -> DbResult<rusqlite::Connection> {
    conn.busy_timeout(BUSY_TIMEOUT)
        .and_then(|()| conn.pragma_update(None, "foreign_keys", "ON"))
        .map_err(DbError::Sqlite)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_path_default() {
        let config = DataConfig::default();
        let root = Path::new("/home/proj");
        let path = Sqlite::resolve_path(&config, root);
        assert_eq!(path, PathBuf::from("/home/proj/target/ops/data.db"));
    }

    #[test]
    fn resolve_path_relative() {
        let config = DataConfig {
            path: Some(PathBuf::from(".ops-data/project.db")),
            ..DataConfig::default()
        };
        let root = Path::new("/home/proj");
        let path = Sqlite::resolve_path(&config, root);
        assert_eq!(path, PathBuf::from("/home/proj/.ops-data/project.db"));
    }

    #[test]
    fn resolve_path_absolute() {
        let config = DataConfig {
            path: Some(PathBuf::from("/absolute/shared.db")),
            ..DataConfig::default()
        };
        let root = Path::new("/home/proj");
        let path = Sqlite::resolve_path(&config, root);
        assert_eq!(path, PathBuf::from("/absolute/shared.db"));
    }

    /// Child half of `sqlite_open_takes_a_file_prefix_literally`, run in a scratch cwd.
    #[cfg(unix)]
    #[test]
    #[ignore = "run in a child process by sqlite_open_takes_a_file_prefix_literally"]
    fn open_file_prefixed_path_in_cwd() {
        if std::env::var_os(FILE_PREFIX_CHILD_ENV).is_none() {
            return;
        }
        let db = Sqlite::open(Path::new(FILE_PREFIX_NAME)).expect("open");
        db.lock().expect("lock").execute_batch("CREATE TABLE t (x)").expect("write");
    }

    #[cfg(unix)]
    const FILE_PREFIX_CHILD_ENV: &str = "OPS_SQLITE_FILE_PREFIX_CHILD";
    #[cfg(unix)]
    const FILE_PREFIX_NAME: &str = "file:literal.db?mode=memory";

    /// A `file:` path is literal: with URI parsing, `?mode=memory` would write nothing to disk.
    #[cfg(unix)]
    #[test]
    fn sqlite_open_takes_a_file_prefix_literally() {
        let cwd = tempfile::tempdir().expect("tempdir");
        let status = ops_core::subprocess::status_locked(
            std::process::Command::new(std::env::current_exe().expect("test binary"))
                .args(["--exact", "connection::tests::open_file_prefixed_path_in_cwd"])
                .args(["--ignored", "--quiet"])
                .env(FILE_PREFIX_CHILD_ENV, "1")
                .current_dir(cwd.path())
                .stdout(std::process::Stdio::null()),
        )
        .expect("re-run the test binary");
        assert!(status.success(), "child open failed: {status}");
        assert!(
            cwd.path().join(FILE_PREFIX_NAME).is_file(),
            "a literal {FILE_PREFIX_NAME:?} file must be created"
        );
    }

    mod error_path_tests {
        use super::*;

        #[test]
        fn sqlite_open_in_memory_succeeds() {
            let result = Sqlite::open_in_memory();
            assert!(result.is_ok(), "in-memory DB should always succeed");
        }

        #[test]
        fn sqlite_open_creates_parent_directory() {
            let dir = tempfile::tempdir().expect("tempdir");
            let db_path = dir.path().join("subdir/nested/db.sqlite");
            let result = Sqlite::open(&db_path);

            assert!(result.is_ok(), "should create parent directories");
            assert!(db_path.exists(), "db file should exist");
        }

        #[test]
        fn sqlite_open_names_the_directory_it_could_not_create() {
            let dir = tempfile::tempdir().expect("tempdir");
            let blocker = dir.path().join("not-a-dir");
            std::fs::write(&blocker, b"x").expect("write");
            let Err(DbError::Io(io)) = Sqlite::open(&blocker.join("db.sqlite")) else {
                panic!("expected DbError::Io");
            };
            assert!(
                io.to_string().contains(&blocker.display().to_string()),
                "error must name the directory: {io}"
            );
            assert!(std::error::Error::source(&io).is_some());
        }

        #[test]
        fn sqlite_lock_returns_guard() {
            let db = Sqlite::open_in_memory().expect("open");
            assert!(db.lock().is_ok(), "lock should succeed");
        }

        #[test]
        fn sqlite_path_returns_stored_path() {
            let db = Sqlite::open_in_memory().expect("open");
            assert_eq!(db.path(), Path::new(":memory:"));
        }

        #[test]
        fn sqlite_open_readonly_nonexistent_fails() {
            let result = Sqlite::open_readonly(Path::new("/nonexistent/path/db.sqlite"));
            assert!(result.is_err(), "readonly open of nonexistent should fail");
        }

        /// `open_readonly` does not create parent directories.
        #[test]
        fn sqlite_open_readonly_does_not_create_parent_dir() {
            let dir = tempfile::tempdir().expect("tempdir");
            let missing_parent = dir.path().join("does/not/exist");
            let db_path = missing_parent.join("db.sqlite");
            let result = Sqlite::open_readonly(&db_path);
            assert!(result.is_err(), "readonly open of nonexistent should fail");
            assert!(
                !missing_parent.exists(),
                "open_readonly must not mkdir parent: {missing_parent:?}"
            );
        }

        /// A poisoned registry errors on every acquire and is never cleared.
        #[test]
        fn ingest_mutex_for_surfaces_a_poisoned_registry_as_an_error() {
            let db = Sqlite::open_in_memory().expect("open");

            let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _guard = db.ingest_locks.lock().expect("registry lock");
                panic!("poison the registry mutex");
            }));
            assert!(panicked.is_err(), "setup must have poisoned the registry");

            for table in ["poisoned_table", "poisoned_table", "other_table"] {
                let err = db
                    .ingest_mutex_for(table)
                    .expect_err("a poisoned registry must surface as an error");
                assert!(matches!(err, DbError::MutexPoisoned(_)), "{table}: got {err:?}");
            }
            assert!(db.ingest_locks.is_poisoned(), "poison must not be cleared");
        }
    }
}
