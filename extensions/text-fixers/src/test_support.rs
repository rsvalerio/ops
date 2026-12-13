//! Permission-based test fixtures, shared by the module tests.
//!
//! Each helper returns `None` when the process can defeat the permission (root
//! in CI containers); callers skip. Skips are surfaced via [`skip_precondition`],
//! and a git that runs and fails panics, so a green run cannot hide that its
//! safety assertions never executed.

use std::path::{Path, PathBuf};

use ops_core::test_utils::{GitFixtureError, git_fixture, git_fixture_os};

pub use ops_core::test_utils::skip_precondition;

/// Create a git repository at `dir`.
///
/// `false` only when git is absent (skip already surfaced); a failing git panics.
pub fn git_init(dir: &Path) -> bool {
    fixture("git fixture", dir, &["init", "-q"])
}

/// Stage `paths` in the repository at `dir`.
pub fn git_add(dir: &Path, paths: &[&Path]) {
    let mut args: Vec<&std::ffi::OsStr> = vec!["add".as_ref(), "--".as_ref()];
    args.extend(paths.iter().map(|p| p.as_os_str()));
    fixture_os("git add fixture", dir, &args);
}

/// Whether a usable `git` is on `PATH` at all.
///
/// Needed because [`is_inside_repo`] cannot tell "not a repository" from
/// "git missing".
pub fn git_available() -> bool {
    fixture("git availability probe", Path::new("."), &["--version"])
}

/// Whether `dir` is inside a git worktree (a refused command is `false`).
pub fn is_inside_repo(dir: &Path) -> bool {
    git_fixture(dir, &["rev-parse", "--is-inside-work-tree"]).is_ok()
}

fn fixture(what: &str, dir: &Path, args: &[&str]) -> bool {
    match git_fixture(dir, args) {
        Ok(()) => true,
        Err(GitFixtureError::BinaryAbsent) => {
            skip_precondition(what, "git is not on PATH; git-mode assertions did not run");
            false
        }
        Err(e @ GitFixtureError::CommandFailed { .. }) => {
            panic!("{what} broke: {e}");
        }
    }
}

fn fixture_os(what: &str, dir: &Path, args: &[&std::ffi::OsStr]) {
    match git_fixture_os(dir, args) {
        Ok(()) => {}
        Err(GitFixtureError::BinaryAbsent) => {
            skip_precondition(what, "git is not on PATH; git-mode assertions did not run");
        }
        Err(e @ GitFixtureError::CommandFailed { .. }) => {
            panic!("{what} broke: {e}");
        }
    }
}

/// Makes a directory unwritable for the lifetime of the guard.
pub struct ReadOnlyDir {
    path: PathBuf,
    original: std::fs::Permissions,
}

impl ReadOnlyDir {
    /// Returns `None` if the process can still create files inside `path`
    /// after the chmod (root ignores the mode bits).
    #[cfg(unix)]
    pub fn new(path: &Path) -> Option<Self> {
        use std::os::unix::fs::PermissionsExt;

        let original = std::fs::metadata(path).ok()?.permissions();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o555)).ok()?;
        let guard = Self { path: path.to_path_buf(), original };

        let probe = path.join(".ops-permission-probe");
        if std::fs::write(&probe, b"").is_ok() {
            let _ = std::fs::remove_file(&probe);
            return None;
        }
        Some(guard)
    }

    #[cfg(not(unix))]
    pub fn new(_path: &Path) -> Option<Self> {
        None
    }
}

impl Drop for ReadOnlyDir {
    fn drop(&mut self) {
        // Restore, or the tempdir cannot be cleaned up.
        let _ = std::fs::set_permissions(&self.path, self.original.clone());
    }
}

/// Makes a file unreadable for the lifetime of the guard.
pub struct UnreadableFile {
    path: PathBuf,
    original: std::fs::Permissions,
}

impl UnreadableFile {
    /// Returns `None` if the process can still read `path` after the chmod.
    #[cfg(unix)]
    pub fn new(path: &Path) -> Option<Self> {
        use std::os::unix::fs::PermissionsExt;

        let original = std::fs::metadata(path).ok()?.permissions();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).ok()?;
        let guard = Self { path: path.to_path_buf(), original };
        if std::fs::read(path).is_ok() {
            return None;
        }
        Some(guard)
    }

    #[cfg(not(unix))]
    pub fn new(_path: &Path) -> Option<Self> {
        None
    }
}

impl Drop for UnreadableFile {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.path, self.original.clone());
    }
}

/// Makes a directory unsearchable for the lifetime of the guard.
pub struct UnsearchableDir {
    path: PathBuf,
    original: std::fs::Permissions,
}

impl UnsearchableDir {
    /// Returns `None` if the process can still list `path` after the chmod.
    #[cfg(unix)]
    pub fn new(path: &Path) -> Option<Self> {
        use std::os::unix::fs::PermissionsExt;

        let original = std::fs::metadata(path).ok()?.permissions();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).ok()?;
        let guard = Self { path: path.to_path_buf(), original };
        if std::fs::read_dir(path).is_ok() {
            return None;
        }
        Some(guard)
    }

    #[cfg(not(unix))]
    pub fn new(_path: &Path) -> Option<Self> {
        None
    }
}

impl Drop for UnsearchableDir {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.path, self.original.clone());
    }
}
