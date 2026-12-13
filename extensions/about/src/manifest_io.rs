//! Shared "read this manifest if it exists" helper for the about extensions:
//! missing is silent, anything escaping the workspace root or non-regular is refused.

use std::path::Path;

/// Read a manifest's text content if it exists and stays inside `root`.
///
/// Symlinks are followed only while they stay under `root`. `None` when absent
/// (silent), outside `root`, not a regular file, over
/// [`ops_core::text::manifest_max_bytes`], or unreadable (logged at `warn` with `kind`).
#[must_use]
pub fn read_optional_text(path: &Path, root: &Path, kind: &str) -> Option<String> {
    // Both sides are canonicalized so a symlinked operator prefix (`/var` on
    // macOS) resolves the same way on each side of the comparison.
    let canonical_root = std::fs::canonicalize(root).ok();
    read_contained(path, canonical_root.as_deref(), kind)
}

/// Read `path` only if it resolves inside `canonical_root`, size-capped.
///
/// The open refuses a symlink at every component and any non-regular file, so an
/// entry swapped in after the containment check cannot redirect the read. A `None`
/// root fails closed; `NotFound` is silent, every other failure warns.
pub(crate) fn read_contained(
    path: &Path,
    canonical_root: Option<&Path>,
    kind: &str,
) -> Option<String> {
    let canonical = match std::fs::canonicalize(path) {
        Ok(canonical) => canonical,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            warn_failed_to_read(path, kind, &e);
            return None;
        }
    };
    let contained = canonical_root.is_some_and(|root| canonical.starts_with(root));
    if !contained {
        tracing::warn!(
            path = ?path.display(),
            kind = kind,
            "manifest resolves outside the workspace root; skipping"
        );
        return None;
    }
    match ops_core::text::read_capped_to_string(&canonical) {
        Ok(content) => Some(content),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            warn_failed_to_read(path, kind, &e);
            None
        }
    }
}

/// Log a manifest that exists but could not be read; Debug formatting keeps
/// newlines and ANSI escapes from forging log lines.
fn warn_failed_to_read(path: &Path, kind: &str, error: &std::io::Error) {
    tracing::warn!(
        path = ?path.display(),
        error = ?error,
        kind = kind,
        "failed to read manifest"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_returns_none_silently() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("does-not-exist.toml");
        assert!(read_optional_text(&p, dir.path(), "test").is_none());
    }

    #[test]
    fn present_file_returns_content() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("a.txt");
        std::fs::write(&p, "hello").expect("write");
        assert_eq!(read_optional_text(&p, dir.path(), "test").as_deref(), Some("hello"));
    }

    #[cfg(unix)]
    #[test]
    fn other_io_error_returns_none_after_warn_log() {
        // Path is a directory: not a regular file, and not NotFound either.
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("subdir");
        std::fs::create_dir(&p).expect("mkdir");
        let result = read_optional_text(&p, dir.path(), "test");
        assert!(result.is_none());
    }

    #[test]
    fn oversize_file_returns_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("huge.toml");
        let oversize = usize::try_from(ops_core::text::manifest_max_bytes().saturating_add(1))
            .unwrap_or(usize::MAX);
        let content = vec![b'a'; oversize];
        std::fs::write(&p, &content).expect("write");
        assert!(read_optional_text(&p, dir.path(), "test").is_none());
    }

    #[test]
    fn at_cap_file_returns_content() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("at_cap.toml");
        let at_cap = usize::try_from(ops_core::text::manifest_max_bytes()).unwrap_or(usize::MAX);
        let content = vec![b'a'; at_cap];
        std::fs::write(&p, &content).expect("write");
        let got = read_optional_text(&p, dir.path(), "test").expect("Some");
        assert_eq!(got.len(), at_cap);
    }

    #[cfg(unix)]
    #[test]
    fn root_manifest_symlinked_outside_the_root_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        let outside = tempfile::tempdir().expect("tempdir");
        std::fs::write(outside.path().join("real.json"), "{}").expect("write");

        let link = dir.path().join("package.json");
        std::os::unix::fs::symlink(outside.path().join("real.json"), &link).expect("symlink");

        assert!(
            read_optional_text(&link, dir.path(), "package.json").is_none(),
            "a manifest symlinked out of the workspace root must not be read"
        );
    }

    #[cfg(unix)]
    #[test]
    fn root_manifest_symlinked_inside_the_root_is_followed() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("real.txt"), "hello").expect("write");

        let link = dir.path().join("a.txt");
        std::os::unix::fs::symlink(dir.path().join("real.txt"), &link).expect("symlink");

        assert_eq!(read_optional_text(&link, dir.path(), "test").as_deref(), Some("hello"));
    }

    /// Runs on its own thread so a regression fails rather than hangs the suite.
    #[cfg(unix)]
    #[test]
    fn fifo_returns_none_without_blocking() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("package.json");
        let status =
            ops_core::subprocess::status_locked(std::process::Command::new("mkfifo").arg(&p))
                .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed");

        let root = dir.path().to_path_buf();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_optional_text(&p, &root, "package.json"));
        });
        let result = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("read_optional_text blocked on a FIFO");
        assert!(result.is_none(), "a FIFO must not be read as a manifest");
    }

    /// Debug formatting of paths and `io::Error`s must escape control characters.
    #[test]
    fn io_error_debug_escapes_control_characters() {
        let e = std::io::Error::other("rogue\nINJECTED line\u{1b}[31m");
        let rendered = format!("{e:?}");
        assert!(!rendered.contains('\n'), "raw newline leaked into Debug rendering: {rendered}");
        assert!(
            !rendered.contains('\u{1b}'),
            "raw ANSI ESC leaked into Debug rendering: {rendered}"
        );
        assert!(
            rendered.contains("\\n"),
            "expected escaped newline in Debug rendering: {rendered}"
        );
    }

    #[test]
    fn path_display_debug_escapes_control_characters() {
        let p = Path::new("a\nb\u{1b}[31mc");
        let rendered = format!("{:?}", p.display());
        assert!(!rendered.contains('\n'), "raw newline leaked into log value: {rendered}");
        assert!(!rendered.contains('\u{1b}'), "raw ANSI ESC leaked into log value: {rendered}");
        assert!(rendered.contains("\\n"), "expected escaped newline in {rendered}");
    }
}
