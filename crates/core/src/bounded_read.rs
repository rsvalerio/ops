//! The bounded read pipeline shared by the file-walking extensions
//! (`ops-text-fixers`, `ops-config-checkers`), so their symlink judgements
//! and failure bookkeeping cannot diverge.
//!
//! A symlink is judged as itself: its target can live outside the run's root
//! or be a FIFO or device that blocks `open(2)`. The cap bounds the read
//! itself (`Read::take`), since `metadata()` is only a snapshot.

use std::fs::{File, Metadata};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::Context;

/// Default per-file size cap: 16 MiB.
///
/// The file is held in memory (fixers may hold a second copy), and the
/// candidate set is repository-controlled: a multi-gigabyte dump would
/// otherwise OOM-kill a `git commit`.
pub const DEFAULT_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Why a discovered file was deliberately not examined (contrast [`FailureKind`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// Over the configured byte cap.
    TooLarge { len: u64, cap: u64 },
    /// A directory, device, FIFO, socket or symlink; reading one can block forever.
    NotRegularFile,
    /// Listed by discovery but absent when the consumer reached it.
    Vanished,
    /// Not text: contains a NUL byte or is not valid UTF-8.
    NotText,
}

impl std::fmt::Display for SkipReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { len, cap } => write!(f, "size {len} exceeds cap {cap}"),
            Self::NotRegularFile => f.write_str("not a regular file"),
            Self::Vanished => f.write_str("not present in the worktree"),
            Self::NotText => f.write_str("not text"),
        }
    }
}

/// Why a file could not be completed.
///
/// Kept in the type rather than a message prefix because the CLI maps each
/// kind onto a different exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    /// The handle's `metadata` failed.
    Metadata(ErrorKind),
    /// The file could not be opened or read.
    Read(ErrorKind),
    /// The rewrite was computed but could not be written back.
    Write(ErrorKind),
    /// The content was read but rejected (parse failure or checker bound).
    Parse,
}

/// A file a run could not complete.
#[derive(Debug, Clone)]
pub struct FailedFile {
    /// Relative to the run's root directory where possible.
    pub path: PathBuf,
    /// Which stage failed.
    pub kind: FailureKind,
    /// Failure detail, including the underlying I/O or parser error.
    pub message: String,
}

/// What [`read_candidate`] found at a path instead of content.
#[derive(Debug)]
pub enum Rejected {
    /// Deliberately not examined.
    Skipped(SkipReason),
    /// I/O failure, with the line to render for it.
    Failed(FailureKind, String),
}

/// Bytes read within the cap, with the metadata of the handle they came
/// from (a fixer's atomic rewrite restores it onto the new inode).
type Content = (Vec<u8>, Metadata);

/// Read one candidate file under a hard byte ceiling.
///
/// # Errors
///
/// [`Rejected::Skipped`] when the path is deliberately out of scope (wrong
/// type, over the cap, gone), [`Rejected::Failed`] when the stat, open or
/// read failed.
pub fn read_candidate(path: &Path, max_bytes: u64) -> Result<Content, Rejected> {
    let (file, metadata) = open_regular_file(path, max_bytes)?;
    read_bounded(file, metadata, max_bytes)
}

/// Open `path` only if it is a regular file within the cap.
///
/// The no-follow descriptor walk refuses a symlink at any component and
/// checks the type with `fstat(2)` under `O_NONBLOCK`, closing the stat/open
/// race and keeping a FIFO from wedging the run.
fn open_regular_file(path: &Path, max_bytes: u64) -> Result<(File, Metadata), Rejected> {
    let file = match crate::text::open_refusing_symlinks(path) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(Rejected::Skipped(SkipReason::Vanished));
        }
        // A refused symlink or non-regular entry surfaces as `InvalidInput`, or
        // `IsADirectory` where `open(2)` itself rejects a directory.
        Err(e) if e.kind() == ErrorKind::InvalidInput || e.kind() == ErrorKind::IsADirectory => {
            return Err(Rejected::Skipped(SkipReason::NotRegularFile));
        }
        Err(e) => return Err(read_failure(&e)),
    };
    // From the handle, so it describes the file that will actually be read.
    let md = match file.metadata() {
        Ok(md) => md,
        Err(e) => return Err(metadata_failure(&e)),
    };
    if !md.is_file() {
        return Err(Rejected::Skipped(SkipReason::NotRegularFile));
    }
    if md.len() > max_bytes {
        return Err(Rejected::Skipped(SkipReason::TooLarge { len: md.len(), cap: max_bytes }));
    }
    Ok((file, md))
}

/// Read `file` with the cap enforced by the reader itself.
fn read_bounded(file: File, metadata: Metadata, max_bytes: u64) -> Result<Content, Rejected> {
    // One byte past the cap makes an over-cap file detectable instead of
    // silently truncated, which a fixer would then write back.
    let ceiling = max_bytes.saturating_add(1);
    let mut bytes = Vec::with_capacity(usize::try_from(metadata.len().min(max_bytes)).unwrap_or(0));
    if let Err(e) = file.take(ceiling).read_to_end(&mut bytes) {
        return Err(read_failure(&e));
    }
    // The stat was a snapshot; this measures what was actually read.
    let read = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if read > max_bytes {
        return Err(Rejected::Skipped(SkipReason::TooLarge { len: read, cap: max_bytes }));
    }
    Ok((bytes, metadata))
}

fn metadata_failure(e: &std::io::Error) -> Rejected {
    Rejected::Failed(FailureKind::Metadata(e.kind()), format!("metadata: {e}"))
}

fn read_failure(e: &std::io::Error) -> Rejected {
    Rejected::Failed(FailureKind::Read(e.kind()), format!("read: {e}"))
}

/// `path` relative to the run's `root` where possible, unchanged otherwise.
#[must_use]
pub fn relative_to(path: &Path, root: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

/// Where per-file failures and discovery walk errors land in a consumer's report.
pub trait FileRunReport {
    /// Record one file the run could not complete.
    fn push_failure(&mut self, failure: FailedFile);

    /// Adopt the discovery walk's traversal errors as the report's own.
    fn adopt_walk_errors(&mut self, errors: Vec<String>);

    /// Count `count` more candidates as deliberately skipped.
    fn add_skipped(&mut self, count: usize);
}

/// Emit one failure line naming the path and record it.
///
/// The path and message come from the walked tree, so the rendered line is
/// escaped; the record keeps the raw path for programmatic consumers.
/// # Errors
///
/// If `writer` fails while rendering the line.
pub fn record_failure<R: FileRunReport>(
    report: &mut R,
    writer: &mut dyn Write,
    label: &str,
    failure: FailedFile,
) -> anyhow::Result<()> {
    writeln!(
        writer,
        "{label}: {}: {}",
        crate::ui::sanitise_to_string(&failure.path.display().to_string()),
        crate::ui::sanitise_to_string(&failure.message)
    )
    .with_context(|| format!("{label}: writing failure line failed"))?;
    report.push_failure(failure);
    Ok(())
}

/// Print every discovery walk error and adopt it into the report.
///
/// Print every discovery walk error and adopt it into the report.
///
/// An untraversed entry hides files, so the errors must reach the report
/// for its `failed` verdict to drive a non-zero exit. Printed lines are
/// escaped like [`record_failure`] lines.
/// # Errors
///
/// If `writer` fails while rendering a line.
pub fn report_walk_errors<R: FileRunReport>(
    report: &mut R,
    writer: &mut dyn Write,
    label: &str,
    errors: Vec<String>,
) -> anyhow::Result<()> {
    for error in &errors {
        writeln!(writer, "{label}: walk error: {}", crate::ui::sanitise_to_string(error))
            .with_context(|| format!("{label}: writing the walk-error notice failed"))?;
    }
    report.adopt_walk_errors(errors);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Created under the canonicalized tempdir so the test hits the final-
    /// component link, not the `/var` -> `/private/var` prefix refusal on macOS.
    #[cfg(unix)]
    #[test]
    fn a_symlink_is_never_judged_by_its_target() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let target = root.join("target.json");
        std::fs::write(&target, br#"{"a": 1}"#).unwrap();
        let link = root.join("link.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        match read_candidate(&link, DEFAULT_MAX_BYTES) {
            Err(Rejected::Skipped(SkipReason::NotRegularFile)) => {}
            other => panic!("a symlink must be a NotRegularFile skip, got {other:?}"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_directory_component_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let real_dir = root.join("real");
        std::fs::create_dir(&real_dir).unwrap();
        std::fs::write(real_dir.join("a.txt"), b"hello\n").unwrap();
        std::os::unix::fs::symlink(&real_dir, root.join("alias")).unwrap();

        match read_candidate(&root.join("alias").join("a.txt"), DEFAULT_MAX_BYTES) {
            Err(Rejected::Skipped(SkipReason::NotRegularFile)) => {}
            other => panic!("a symlinked component must be refused, got {other:?}"),
        }
    }

    #[test]
    fn reads_a_regular_file_within_the_cap() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let p = root.join("a.txt");
        std::fs::write(&p, b"hello\n").unwrap();

        let (bytes, metadata) = match read_candidate(&p, DEFAULT_MAX_BYTES) {
            Ok(c) => c,
            other => panic!("expected a read, got {other:?}"),
        };
        assert_eq!(bytes, b"hello\n");
        assert!(metadata.is_file());
    }

    #[test]
    fn an_over_cap_file_is_skipped_by_the_read_itself() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let p = root.join("big.txt");
        std::fs::write(&p, b"trailing space   \n").unwrap();

        match read_candidate(&p, 4) {
            Err(Rejected::Skipped(SkipReason::TooLarge { len, cap })) => {
                assert_eq!(len, 18);
                assert_eq!(cap, 4);
            }
            other => panic!("expected a TooLarge skip, got {other:?}"),
        }
    }

    #[test]
    fn a_vanished_file_is_a_skip_not_a_failure() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        match read_candidate(&root.join("gone.txt"), DEFAULT_MAX_BYTES) {
            Err(Rejected::Skipped(SkipReason::Vanished)) => {}
            other => panic!("expected a Vanished skip, got {other:?}"),
        }
    }

    /// A filename with a newline or ANSI escape must not forge report lines.
    #[test]
    fn record_failure_escapes_control_bytes_in_the_rendered_line() {
        struct Sink {
            failures: Vec<FailedFile>,
        }
        impl FileRunReport for Sink {
            fn push_failure(&mut self, failure: FailedFile) {
                self.failures.push(failure);
            }
            fn adopt_walk_errors(&mut self, _errors: Vec<String>) {}
            fn add_skipped(&mut self, _count: usize) {}
        }

        let mut sink = Sink { failures: Vec::new() };
        let mut line = Vec::new();
        let failure = FailedFile {
            path: std::path::PathBuf::from("evil\nINJECT.txt"),
            kind: FailureKind::Read(ErrorKind::PermissionDenied),
            message: "read: \u{1b}[31mdenied".to_string(),
        };
        record_failure(&mut sink, &mut line, "fix", failure).unwrap();
        let rendered = String::from_utf8(line).unwrap();
        assert_eq!(rendered, "fix: evil\\x0aINJECT.txt: read: \\x1b[31mdenied\n");
        assert_eq!(sink.failures[0].path, std::path::Path::new("evil\nINJECT.txt"));
        assert_eq!(crate::ui::sanitise_to_string("plain/path.txt"), "plain/path.txt");
    }

    #[test]
    fn report_walk_errors_escapes_control_bytes_in_the_rendered_line() {
        struct Sink {
            walk_errors: Vec<String>,
        }
        impl FileRunReport for Sink {
            fn push_failure(&mut self, _failure: FailedFile) {}
            fn adopt_walk_errors(&mut self, errors: Vec<String>) {
                self.walk_errors = errors;
            }
            fn add_skipped(&mut self, _count: usize) {}
        }

        let raw = "IO error for operation on evil\nok: all clean\u{1b}[2J: denied".to_string();
        let mut sink = Sink { walk_errors: Vec::new() };
        let mut line = Vec::new();
        report_walk_errors(&mut sink, &mut line, "fix", vec![raw.clone()]).unwrap();
        let rendered = String::from_utf8(line).unwrap();
        assert_eq!(
            rendered,
            "fix: walk error: IO error for operation on evil\\x0aok: all clean\\x1b[2J: denied\n"
        );
        assert_eq!(rendered.matches('\n').count(), 1, "one physical line per error");
        assert!(!rendered.contains('\u{1b}'), "no raw ESC may reach the terminal");
        assert_eq!(sink.walk_errors, vec![raw]);
    }

    /// The skip wording is user-facing; a change must be deliberate.
    #[test]
    fn skip_reason_wording_is_pinned() {
        assert_eq!(SkipReason::TooLarge { len: 20, cap: 4 }.to_string(), "size 20 exceeds cap 4");
        assert_eq!(SkipReason::NotRegularFile.to_string(), "not a regular file");
        assert_eq!(SkipReason::Vanished.to_string(), "not present in the worktree");
        assert_eq!(SkipReason::NotText.to_string(), "not text");
    }
}
