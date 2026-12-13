//! Tap-file lifecycle for `ProgressDisplay`.

use std::fs::File;
use std::io::{BufWriter, ErrorKind, Write};
use std::path::PathBuf;

/// Tap-file writer with truncation tracking.
///
/// The first write failure disables the tap and records the step id and kind,
/// so `on_run_finished` can warn once and append a marker. Buffered because the
/// display thread is also the event pump: a syscall per line backpressures it.
pub struct TapWriter {
    file: Option<BufWriter<File>>,
    path: Option<PathBuf>,
    truncation: Option<(String, String)>,
    /// Lets `append_marker` skip a re-open that could only fail again or hang.
    truncation_kind: Option<ErrorKind>,
}

impl TapWriter {
    pub(crate) fn new(path: PathBuf) -> Self {
        let file = match File::create(&path) {
            Ok(f) => Some(BufWriter::new(f)),
            Err(e) => {
                // Debug-format so a path with newlines or ANSI escapes cannot forge log records.
                tracing::warn!(path = ?path.display(), error = ?e, "failed to open tap file");
                None
            }
        };
        Self { file, path: Some(path), truncation: None, truncation_kind: None }
    }

    /// Append `line` to the tap; the first IO error disables the tap and records it.
    pub(crate) fn write_line(&mut self, line: &str, step_id: Option<&str>) {
        // With buffering, a failure usually surfaces on a later flush, so
        // `record_failure` is shared by both paths.
        if let Some(ref mut f) = self.file {
            if let Err(e) = writeln!(f, "{line}") {
                self.record_failure(&e, step_id);
            }
        }
    }

    /// Flush buffered tap output; called at `RunFinished` so the file is complete
    /// when the run reports done. A flush failure is recorded like a write failure.
    pub(crate) fn flush(&mut self) {
        if let Some(ref mut f) = self.file {
            if let Err(e) = f.flush() {
                self.record_failure(&e, None);
            }
        }
    }

    /// Disable the tap and record the first failure.
    fn record_failure(&mut self, e: &std::io::Error, step_id: Option<&str>) {
        tracing::debug!(error = %e, "tap file write failed; disabling further tap writes");
        self.truncation = Some((step_id.unwrap_or("<unknown>").to_string(), e.kind().to_string()));
        self.truncation_kind = Some(e.kind());
        // The buffer could not be written anyway; the truncation is recorded.
        self.file = None;
    }

    /// Drain a pending truncation record (once).
    pub(crate) const fn take_truncation(&mut self) -> Option<(String, String)> {
        self.truncation.take()
    }

    /// Best-effort: re-open the tap in append mode and write a final marker so a
    /// parser reading only the file still sees the truncation.
    pub(crate) fn append_marker(&mut self, line: &str) {
        // The marker goes through a second handle, so buffered lines must land first.
        self.flush();
        let Some(path) = self.path.as_ref() else {
            return;
        };
        // Re-opening after ENOSPC only repeats the failure, and after BrokenPipe on a
        // hung mount can block the display thread.
        if matches!(self.truncation_kind, Some(ErrorKind::StorageFull | ErrorKind::BrokenPipe)) {
            tracing::debug!(
                target: "ops::tap",
                kind = ?self.truncation_kind,
                "skipping tap marker re-open: prior failure kind cannot succeed on retry"
            );
            return;
        }
        match std::fs::OpenOptions::new().append(true).open(path) {
            Ok(mut f) => {
                if let Err(e) = writeln!(f, "{line}") {
                    tracing::warn!(
                        target: "ops::tap",
                        error = ?e,
                        path = ?path.display(),
                        "tap append-marker write failed",
                    );
                }
            }
            Err(e) => {
                tracing::warn!(
                    target: "ops::tap",
                    error = ?e,
                    path = ?path.display(),
                    "tap append-marker open failed",
                );
            }
        }
    }
}

impl Drop for TapWriter {
    /// Last-resort flush for runs that never reach `RunFinished`; unlike
    /// `BufWriter`'s own drop, the error is logged.
    fn drop(&mut self) {
        self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn append_marker_skips_reopen_on_storage_full() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tap.txt");
        let mut tap = TapWriter::new(path.clone());
        tap.file = None;
        tap.truncation_kind = Some(ErrorKind::StorageFull);

        std::fs::write(&path, b"baseline\n").unwrap();
        tap.append_marker("MARKER");
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            after, "baseline\n",
            "append_marker must short-circuit on StorageFull and not re-open the file"
        );
    }

    #[test]
    fn append_marker_skips_reopen_on_broken_pipe() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tap.txt");
        let mut tap = TapWriter::new(path.clone());
        tap.file = None;
        tap.truncation_kind = Some(ErrorKind::BrokenPipe);

        std::fs::write(&path, b"baseline\n").unwrap();
        tap.append_marker("MARKER");
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            after, "baseline\n",
            "append_marker must short-circuit on BrokenPipe and not re-open the file"
        );
    }

    /// Other kinds still try, so a transient EACCES can recover.
    #[test]
    fn append_marker_still_attempts_reopen_on_other_kinds() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tap.txt");
        let mut tap = TapWriter::new(path.clone());
        tap.file = None;
        tap.truncation_kind = Some(ErrorKind::PermissionDenied);

        std::fs::write(&path, "baseline\n").unwrap();
        tap.append_marker("MARKER");
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(
            after.contains("MARKER"),
            "non-StorageFull/BrokenPipe kind should still attempt the marker append; got: {after}"
        );
    }

    #[test]
    fn buffered_lines_reach_disk_at_the_explicit_flush_point() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tap.txt");
        let mut tap = TapWriter::new(path.clone());
        for i in 0..2_000 {
            tap.write_line(&format!("line {i}"), Some("step"));
        }
        tap.flush();
        let after_flush = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            after_flush.lines().count(),
            2_000,
            "every line must be on disk once the run has flushed"
        );
        assert!(after_flush.starts_with("line 0\n"));
        assert!(after_flush.trim_end().ends_with("line 1999"));
        tap.write_line("trailing", Some("step"));
        drop(tap);
        let after_drop = std::fs::read_to_string(&path).unwrap();
        assert!(
            after_drop.trim_end().ends_with("trailing"),
            "Drop must flush the tail written after the last explicit flush"
        );
    }

    #[test]
    fn first_write_failure_still_disables_the_tap_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tap.txt");
        let mut tap = TapWriter::new(path);
        tap.write_line("before", Some("step-a"));
        tap.record_failure(&std::io::Error::from(ErrorKind::StorageFull), Some("step-b"));
        assert!(tap.file.is_none(), "tap must be disabled after a failure");
        tap.write_line("after", Some("step-c"));
        let (step_id, kind) = tap.take_truncation().expect("truncation recorded");
        assert_eq!(step_id, "step-b");
        assert!(kind.contains("storage") || kind.contains("space"), "{kind}");
        assert!(tap.take_truncation().is_none(), "the truncation record is drained exactly once");
    }

    #[test]
    fn tap_path_debug_escapes_control_characters() {
        let p = Path::new("a\nb\u{1b}[31mc/tap.txt");
        let rendered = format!("{:?}", p.display());
        assert!(!rendered.contains('\n'));
        assert!(!rendered.contains('\u{1b}'));
        assert!(rendered.contains("\\n"));
    }
}
