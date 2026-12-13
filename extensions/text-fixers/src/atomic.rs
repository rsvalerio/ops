//! Replace a file's contents without ever leaving it short.
//!
//! [`replace`] stages the new content in a same-directory temp file, `fsync`s
//! it, copies ownership and mode, and `rename(2)`s it over the target, then
//! `fsync`s the parent. Before the rename it refuses if a directory component
//! became a symlink or the target is no longer the file that was read (device,
//! inode, length, mtime, and on Unix ctime). The residual one-syscall TOCTOU
//! window is accepted in
//! `.backlog/decisions/0001-text-fixers-write-back-residual-toctou-window.md`.
//!
//! The rename gives the target a new inode: hard links keep the old content and
//! open descriptors keep reading it. A killed run leaves a [`STAGE_PREFIX`]
//! sibling behind, which discovery never treats as a candidate.

use std::fmt;
use std::fs::{File, Metadata};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Stage-file name prefix used by [`replace`]; discovery rejects it.
pub const STAGE_PREFIX: &str = ".ops-text-fixers.";

/// Atomically replace the contents of `path` with `contents`, preserving the
/// mode, uid and gid recorded in `original`.
///
/// `original` must be the metadata of the handle the file was read through:
/// it is both the attribute source and the identity checked before the rename.
///
/// # Errors
///
/// [`Refusal::SymlinkedDirectory`] (`InvalidInput`) or
/// [`Refusal::ChangedSinceRead`] (`Other`), retrievable via [`Refusal::of`];
/// otherwise any I/O error from staging, syncing or renaming. On every error
/// the target is untouched and the stage file unlinked.
pub fn replace(path: &Path, contents: &[u8], original: &Metadata) -> io::Result<()> {
    // A bare filename has an empty parent; stage alongside it in the cwd.
    let parent =
        path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    refuse_symlinked_directory(parent)?;

    // Same directory so the rename stays on one filesystem (no EXDEV); random
    // name so concurrent runs stage into disjoint paths.
    let mut tmp = tempfile::Builder::new().prefix(STAGE_PREFIX).tempfile_in(parent)?;

    tmp.write_all(contents)?;
    // The content must be durable before the rename, or a crash can leave the
    // directory entry pointing at an inode whose data never reached disk.
    tmp.as_file().sync_data()?;
    preserve_attributes(tmp.as_file(), original)?;

    // Last, to keep the gap before the rename as short as possible.
    ensure_unchanged(path, original)?;

    // On failure the stage is unlinked by `Drop`; `path` is untouched.
    tmp.persist(path).map_err(|e| e.error)?;
    sync_parent_dir(parent);
    Ok(())
}

/// Why [`replace`] refused to write, as distinct from an I/O failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The target is no longer the file the new content was computed from.
    ChangedSinceRead,
    /// This directory, a component of the target's path, is a symlink.
    SymlinkedDirectory(PathBuf),
}

impl Refusal {
    /// The refusal `err` carries, or `None` when it is an ordinary I/O error.
    #[must_use]
    pub fn of(err: &io::Error) -> Option<&Self> {
        err.get_ref()?.downcast_ref()
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChangedSinceRead => {
                f.write_str("changed on disk since it was read; left untouched")
            }
            Self::SymlinkedDirectory(dir) => {
                write!(f, "refusing to write through symlinked directory {:?}", dir.display())
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// Refuse `dir` if it, or any ancestor in the path as spelled, is a symlink.
fn refuse_symlinked_directory(dir: &Path) -> io::Result<()> {
    for component in dir.ancestors().filter(|a| !a.as_os_str().is_empty()) {
        if std::fs::symlink_metadata(component)?.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                Refusal::SymlinkedDirectory(component.to_path_buf()),
            ));
        }
    }
    Ok(())
}

/// Fail unless `path` still names the regular file `original` was taken from.
///
fn ensure_unchanged(path: &Path, original: &Metadata) -> io::Result<()> {
    let current = std::fs::symlink_metadata(path)?;
    if current.file_type().is_file() && is_same_file(&current, original) {
        return Ok(());
    }
    Err(io::Error::other(Refusal::ChangedSinceRead))
}

/// Whether two metadata snapshots describe the same, unmodified file.
///
/// `ctime` closes the hole `mtime` leaves: restoring `mtime` after a
/// same-length edit bumps `ctime`, which userspace cannot set back.
fn is_same_file(current: &Metadata, original: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if current.dev() != original.dev()
            || current.ino() != original.ino()
            || current.ctime() != original.ctime()
            || current.ctime_nsec() != original.ctime_nsec()
        {
            return false;
        }
    }
    current.len() == original.len() && current.modified().ok() == original.modified().ok()
}

/// Copy mode, uid and gid from the replaced file onto the staged one.
///
///
/// Ownership goes first: on Linux `chown` clears setuid/setgid, so a mode
/// copied before it would lose them.
fn preserve_attributes(staged: &File, original: &Metadata) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // Only a privileged process may chown to another uid; refusing the whole
        // fix over ownership would be worse than keeping the running user's.
        if let Err(e) =
            std::os::unix::fs::fchown(staged, Some(original.uid()), Some(original.gid()))
            && e.kind() != io::ErrorKind::PermissionDenied
        {
            return Err(e);
        }
    }
    staged.set_permissions(original.permissions())
}

/// Persist the parent directory entry created by the rename.
///
/// Errors are swallowed: the rewrite already succeeded and some filesystems
/// do not support directory `fsync`.
fn sync_parent_dir(parent: &Path) {
    #[cfg(not(unix))]
    let _ = parent;
    #[cfg(unix)]
    if let Ok(dir) = File::open(parent) {
        let _ = dir.sync_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tempdir path with the macOS `/var` symlink resolved.
    fn canon(dir: &tempfile::TempDir) -> std::path::PathBuf {
        dir.path().canonicalize().unwrap()
    }

    fn entry_names(dir: &Path) -> Vec<std::ffi::OsString> {
        let mut names: Vec<_> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_edited_since_the_read_is_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("a.txt");
        std::fs::write(&path, b"old  \n").unwrap();
        let md = std::fs::metadata(&path).unwrap();

        std::fs::write(&path, b"a concurrent edit\n").unwrap();

        let err = replace(&path, b"old\n", &md).unwrap_err();
        assert_eq!(Refusal::of(&err), Some(&Refusal::ChangedSinceRead));
        assert_eq!(std::fs::read(&path).unwrap(), b"a concurrent edit\n");
        assert_eq!(entry_names(&canon(&dir)), ["a.txt"], "stage unlinked");
    }

    /// Same inode and same length: the modification time alone gives it away.
    #[test]
    fn a_same_length_edit_is_detected_by_mtime() {
        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("a.txt");
        std::fs::write(&path, b"aaaa\n").unwrap();
        let md = std::fs::metadata(&path).unwrap();

        std::fs::write(&path, b"bbbb\n").unwrap();
        let later = md.modified().unwrap() + std::time::Duration::from_secs(5);
        File::options().write(true).open(&path).unwrap().set_modified(later).unwrap();

        let err = replace(&path, b"cccc\n", &md).unwrap_err();
        assert_eq!(Refusal::of(&err), Some(&Refusal::ChangedSinceRead));
        assert_eq!(std::fs::read(&path).unwrap(), b"bbbb\n");
    }

    /// Same length with mtime restored: only `ctime` gives it away.
    #[cfg(unix)]
    #[test]
    fn a_same_length_edit_with_mtime_restored_is_detected_by_ctime() {
        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("a.txt");
        std::fs::write(&path, b"aaaa\n").unwrap();
        let md = std::fs::metadata(&path).unwrap();

        std::fs::write(&path, b"bbbb\n").unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(md.modified().unwrap())
            .unwrap();

        let err = replace(&path, b"cccc\n", &md).unwrap_err();
        assert_eq!(Refusal::of(&err), Some(&Refusal::ChangedSinceRead));
        assert_eq!(std::fs::read(&path).unwrap(), b"bbbb\n");
    }

    #[test]
    fn a_file_replaced_by_another_inode_is_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let root = canon(&dir);
        let path = root.join("a.txt");
        std::fs::write(&path, b"old\n").unwrap();
        let md = std::fs::metadata(&path).unwrap();

        // An editor's save-by-rename: same name, same length, new inode.
        std::fs::write(root.join("b.txt"), b"new\n").unwrap();
        std::fs::rename(root.join("b.txt"), &path).unwrap();

        let err = replace(&path, b"fix\n", &md).unwrap_err();
        assert_eq!(Refusal::of(&err), Some(&Refusal::ChangedSinceRead));
        assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    }

    #[test]
    fn a_file_deleted_since_the_read_is_not_recreated() {
        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("a.txt");
        std::fs::write(&path, b"old\n").unwrap();
        let md = std::fs::metadata(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        let err = replace(&path, b"new\n", &md).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert_eq!(Refusal::of(&err), None, "a vanished target is an I/O error, not a refusal");
        assert!(
            entry_names(&canon(&dir)).is_empty(),
            "expected empty: {:?}",
            entry_names(&canon(&dir))
        );
    }

    /// The identity check alone would pass: the directory check must refuse.
    #[cfg(unix)]
    #[test]
    fn a_parent_swapped_for_a_symlink_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = canon(&dir);
        let path = root.join("sub").join("a.txt");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(&path, b"old\n").unwrap();
        let md = std::fs::metadata(&path).unwrap();

        std::fs::rename(root.join("sub"), root.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(root.join("elsewhere"), root.join("sub")).unwrap();

        let err = replace(&path, b"new\n", &md).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(Refusal::of(&err), Some(&Refusal::SymlinkedDirectory(root.join("sub"))));
        assert_eq!(std::fs::read(root.join("elsewhere").join("a.txt")).unwrap(), b"old\n");
        assert_eq!(
            entry_names(&root.join("elsewhere")),
            ["a.txt"],
            "nothing may be staged through the symlink"
        );
    }

    #[test]
    fn replaces_content_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("a.txt");
        std::fs::write(&path, b"old\n").unwrap();
        let md = std::fs::metadata(&path).unwrap();

        replace(&path, b"new\n", &md).unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), b"new\n");
    }

    #[test]
    fn leaves_no_temp_files_behind() {
        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("a.txt");
        std::fs::write(&path, b"old\n").unwrap();
        let md = std::fs::metadata(&path).unwrap();

        replace(&path, b"new\n", &md).unwrap();

        assert_eq!(entry_names(&canon(&dir)), ["a.txt"]);
    }

    #[cfg(unix)]
    #[test]
    fn preserves_mode() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("a.txt");
        std::fs::write(&path, b"old\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        let md = std::fs::metadata(&path).unwrap();

        replace(&path, b"new\n", &md).unwrap();

        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640, "mode must survive the rename");
    }

    /// `chown` clears setuid on Linux, so ownership must be copied first.
    #[cfg(unix)]
    #[test]
    fn preserves_the_setuid_bit() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("a.sh");
        std::fs::write(&path, b"old\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o4755)).unwrap();
        let md = std::fs::metadata(&path).unwrap();
        if md.permissions().mode() & 0o7777 != 0o4755 {
            crate::test_support::skip_precondition(
                "setuid fixture",
                "the filesystem refused to set the setuid bit; preservation was not checked",
            );
            return;
        }

        replace(&path, b"new\n", &md).unwrap();

        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o7777, 0o4755, "setuid must survive the rewrite");
    }

    #[test]
    fn a_failed_replace_leaves_the_original_intact() {
        let dir = tempfile::tempdir().unwrap();
        let path = canon(&dir).join("sub").join("a.txt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"original\n").unwrap();
        let md = std::fs::metadata(&path).unwrap();

        let Some(guard) = crate::test_support::ReadOnlyDir::new(path.parent().unwrap()) else {
            crate::test_support::skip_precondition(
                "read-only directory fixture",
                "running as root or the chmod did not deny; rollback assertions did not run",
            );
            return;
        };

        let err = replace(&path, b"clobbered\n", &md).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        drop(guard);

        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"original\n",
            "a write that failed part-way must not have touched the target"
        );
    }
}
