//! Workspace-root sidecar I/O for ingestors that don't embed the path in JSON.

use super::dir::IngestDir;
use crate::{DbError, DbResult};

/// Workspace sidecar entry name (not a joined path; resolved via [`IngestDir`]).
#[must_use]
pub fn sidecar_name(name: &str) -> String {
    format!("{name}_workspace.txt")
}

/// Write a workspace root sidecar file alongside collected data.
///
/// Persists raw OS bytes so non-UTF-8 paths round-trip exactly. A path
/// [`read_workspace_sidecar`] would refuse is refused here, before staging.
///
/// # Errors
///
/// [`DbError::Io`] with [`std::io::ErrorKind::InvalidInput`] if
/// `working_directory` would be rejected on read, or [`DbError::Io`] if the
/// sidecar cannot be written atomically.
pub fn write_workspace_sidecar(
    dir: &IngestDir,
    name: &str,
    working_directory: &std::path::Path,
) -> DbResult<()> {
    check_workspace_path(working_directory)?;
    // Atomic and anchored to the verified dir descriptor, so neither a crash
    // nor a renamed ingest dir can leave a torn or redirected sidecar.
    dir.write_atomic(&sidecar_name(name), working_directory.as_os_str().as_encoded_bytes())
}

/// Refuses a workspace path a sidecar could not carry (control byte, or
/// non-UTF-8 off Unix) — the same rules [`read_workspace_sidecar`] enforces.
pub fn check_workspace_path(working_directory: &std::path::Path) -> DbResult<()> {
    sidecar_bytes_problem(working_directory.as_os_str().as_encoded_bytes()).map_or(
        Ok(()),
        |problem| {
            Err(DbError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "workspace path {:?} cannot be recorded in a sidecar: {problem}",
                    working_directory.display()
                ),
            )))
        },
    )
}

/// Acceptance rule shared by writer and reader so they cannot disagree.
fn sidecar_bytes_problem(bytes: &[u8]) -> Option<String> {
    if let Some(idx) = bytes.iter().position(|b| (*b <= 0x1f) || *b == 0x7f) {
        return Some(format!("contains ASCII control byte at offset {idx}"));
    }
    #[cfg(not(unix))]
    if let Err(e) = std::str::from_utf8(bytes) {
        return Some(format!("contains invalid UTF-8: {e}"));
    }
    None
}

/// Hard cap on workspace sidecar read size; bounds the allocation a hostile
/// (e.g. `/dev/zero`-backed) sidecar could force before content checks.
pub const MAX_SIDECAR_BYTES: u64 = 4 * 1024 * 1024;

/// Read a workspace root sidecar file written during collect.
///
/// Opened via `openat` + `O_NOFOLLOW` on the verified dir descriptor, so
/// neither the dir name nor a symlinked entry can redirect the read.
///
/// # Errors
///
/// [`DbError::Io`] if missing or unreadable; [`std::io::ErrorKind::InvalidData`]
/// if oversize, holding a control byte, or (off Unix) not UTF-8.
pub fn read_workspace_sidecar(dir: &IngestDir, name: &str) -> DbResult<std::ffi::OsString> {
    use std::io::Read;
    let entry = sidecar_name(name);
    let mut file = dir.open_read(&entry)?;
    let limit = MAX_SIDECAR_BYTES.saturating_add(1);
    let mut bytes = Vec::new();
    (&mut file)
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(|e| dir.entry_error("reading", &entry, e))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_SIDECAR_BYTES {
        return Err(DbError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "workspace sidecar {} exceeds {MAX_SIDECAR_BYTES} byte cap; refusing to load",
                dir.entry_path(&entry).display()
            ),
        )));
    }
    if let Some(problem) = sidecar_bytes_problem(&bytes) {
        return Err(DbError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "workspace sidecar {} {problem}; refusing to load",
                dir.entry_path(&entry).display()
            ),
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Ok(std::ffi::OsString::from_vec(bytes))
    }
    #[cfg(not(unix))]
    {
        let s = String::from_utf8(bytes).map_err(|e| {
            DbError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))
        })?;
        Ok(std::ffi::OsString::from(s))
    }
}

/// Remove a workspace root sidecar file. Best-effort: a missing file is
/// fine; other errors are logged so broken cleanup is not masked.
pub fn remove_workspace_sidecar(dir: &IngestDir, name: &str) {
    let entry = sidecar_name(name);
    match dir.remove_file(&entry) {
        Ok(()) => {}
        Err(DbError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            tracing::warn!(
                path = %dir.entry_path(&entry).display(),
                error = ?e,
                "failed to remove workspace sidecar"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn anchor(tmp: &tempfile::TempDir) -> IngestDir {
        IngestDir::open(&tmp.path().join("data.db.ingest")).expect("open ingest dir")
    }

    #[test]
    fn workspace_sidecar_round_trip() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        let working = PathBuf::from("/some/workspace/root");
        write_workspace_sidecar(&dir, "tokei", &working).expect("write sidecar");

        let expected = dir.entry_path("tokei_workspace.txt");
        assert!(expected.exists(), "sidecar file at expected path");

        let read = read_workspace_sidecar(&dir, "tokei").expect("read sidecar");
        assert_eq!(read, "/some/workspace/root");

        remove_workspace_sidecar(&dir, "tokei");
        assert!(!expected.exists(), "sidecar removed");
    }

    #[test]
    #[cfg(unix)]
    fn workspace_sidecar_round_trips_non_utf8_path() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        let bytes = b"/ws/\xff\xfe/proj";
        let working = PathBuf::from(OsStr::from_bytes(bytes));
        write_workspace_sidecar(&dir, "tokei", &working).expect("write");

        let raw = std::fs::read(dir.entry_path("tokei_workspace.txt")).expect("read raw");
        assert_eq!(raw, bytes, "non-UTF-8 bytes preserved verbatim");
    }

    #[test]
    #[cfg(unix)]
    fn read_workspace_sidecar_round_trips_non_utf8_via_helper() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        let bytes = b"/ws/\xff\xfe/proj";
        let working = PathBuf::from(OsStr::from_bytes(bytes));
        write_workspace_sidecar(&dir, "tokei", &working).expect("write");

        let read = read_workspace_sidecar(&dir, "tokei").expect("read sidecar");
        assert_eq!(
            read.into_vec(),
            bytes.to_vec(),
            "non-UTF-8 bytes survive write→read round-trip via helper"
        );
    }

    #[test]
    fn workspace_sidecar_write_is_atomic_and_leaves_no_temp() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        let working = PathBuf::from("/some/workspace/root");
        write_workspace_sidecar(&dir, "tokei", &working).expect("write sidecar");

        let dest = dir.entry_path("tokei_workspace.txt");
        let bytes = std::fs::read(&dest).expect("read dest");
        assert_eq!(bytes, b"/some/workspace/root");

        let leftover = std::fs::read_dir(dir.path())
            .expect("readdir")
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .find(|name| name.starts_with(".tokei_workspace.txt.tmp."));
        assert!(leftover.is_none(), "anchored write left a temp: {leftover:?}");
    }

    #[test]
    fn read_workspace_sidecar_rejects_oversize_input() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        let oversize = usize::try_from(MAX_SIDECAR_BYTES.saturating_add(1)).unwrap_or(usize::MAX);
        std::fs::write(dir.entry_path("huge_workspace.txt"), vec![b'a'; oversize])
            .expect("plant oversize sidecar");

        let err = read_workspace_sidecar(&dir, "huge").expect_err("oversize sidecar must error");
        match err {
            DbError::Io(e) => assert_eq!(
                e.kind(),
                std::io::ErrorKind::InvalidData,
                "expected InvalidData, got {e:?}"
            ),
            other => panic!("expected DbError::Io, got {other:?}"),
        }
    }

    #[test]
    fn write_workspace_sidecar_refuses_a_path_with_a_control_byte() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        let working = PathBuf::from("/ws/new\nline");
        let err = write_workspace_sidecar(&dir, "ctl", &working)
            .expect_err("a control byte must be refused on write");
        let DbError::Io(e) = err else { panic!("expected DbError::Io, got {err:?}") };
        assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput);
        assert!(e.to_string().contains("/ws/new\\nline"), "must name the path: {e}");
        assert!(!dir.entry_path("ctl_workspace.txt").exists(), "nothing may be staged");
    }

    #[test]
    fn read_workspace_sidecar_rejects_embedded_newline() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        std::fs::write(dir.entry_path("tampered_workspace.txt"), b"/ws/path\nfake/path")
            .expect("plant tampered sidecar");

        let err =
            read_workspace_sidecar(&dir, "tampered").expect_err("control-byte sidecar must error");
        match err {
            DbError::Io(e) => assert_eq!(
                e.kind(),
                std::io::ErrorKind::InvalidData,
                "expected InvalidData, got {e:?}"
            ),
            other => panic!("expected DbError::Io, got {other:?}"),
        }
    }

    #[test]
    #[cfg(unix)]
    fn read_workspace_sidecar_refuses_symlinked_entry() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        let secret = tmp.path().join("secret.txt");
        std::fs::write(&secret, b"/attacker/root").expect("write secret");
        std::os::unix::fs::symlink(&secret, dir.entry_path("linked_workspace.txt"))
            .expect("plant symlink");

        let err =
            read_workspace_sidecar(&dir, "linked").expect_err("symlinked sidecar must not be read");
        assert!(matches!(err, DbError::Io(_)), "expected an IO error, got {err:?}");
    }

    #[test]
    fn workspace_sidecar_remove_is_best_effort() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        std::fs::write(dir.entry_path("unrelated.json"), b"{}").expect("stage unrelated entry");
        remove_workspace_sidecar(&dir, "missing_name");
        assert!(
            !dir.entry_path("missing_name_workspace.txt").exists(),
            "a missing sidecar stays absent after best-effort removal"
        );
        assert!(
            dir.entry_path("unrelated.json").exists(),
            "best-effort removal must not touch unrelated entries"
        );
    }

    #[test]
    fn workspace_sidecar_remove_logs_but_does_not_panic_on_failure() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        std::fs::create_dir(dir.entry_path("blocker_workspace.txt")).expect("create blocker dir");
        remove_workspace_sidecar(&dir, "blocker");
        assert!(dir.entry_path("blocker_workspace.txt").exists());
    }

    #[test]
    fn workspace_sidecar_filename_uses_name_prefix() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        let working = PathBuf::from("/ws");
        write_workspace_sidecar(&dir, "coverage", &working).expect("write");
        write_workspace_sidecar(&dir, "tokei", &working).expect("write");
        assert!(dir.entry_path("coverage_workspace.txt").exists());
        assert!(dir.entry_path("tokei_workspace.txt").exists());
    }

    #[cfg(not(unix))]
    #[test]
    fn read_workspace_sidecar_rejects_invalid_utf8_on_non_unix() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = anchor(&tmp);
        std::fs::write(dir.entry_path("bad_workspace.txt"), [0xFFu8, 0xFE, 0xFD])
            .expect("plant bad sidecar");
        let err =
            read_workspace_sidecar(&dir, "bad").expect_err("invalid encoding must error, not UB");
        match err {
            DbError::Io(e) => assert_eq!(
                e.kind(),
                std::io::ErrorKind::InvalidData,
                "expected InvalidData, got {e:?}"
            ),
            other => panic!("expected DbError::Io, got {other:?}"),
        }
    }
}
