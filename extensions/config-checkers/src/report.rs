//! What a checker run produces: per-file failures and the summary line.

use std::io::Write;

// Shared with the text fixers; this crate never constructs `FailureKind::Write`.
pub use ops_core::bounded_read::{FailedFile, FailureKind};

/// Outcome of a checker run.
///
/// `#[must_use]` sits on the type so it still warns after `?`.
#[must_use = "the report drives the process exit code; dropping it after `?` exits 0 on a failed run"]
#[derive(Debug, Default)]
pub struct CheckerReport {
    /// Files read in full and handed to the parser.
    pub files_scanned: usize,
    /// Files the run could not complete; any entry fails the run.
    pub files_failed: Vec<FailedFile>,
    /// Files not validated: oversized, not a regular file, gone, or an
    /// undecodable tracked path.
    pub files_skipped: usize,
    /// Directories the discovery walk could not traverse.
    pub walk_errors: Vec<String>,
}

impl ops_core::bounded_read::FileRunReport for CheckerReport {
    fn push_failure(&mut self, failure: FailedFile) {
        self.files_failed.push(failure);
    }

    fn adopt_walk_errors(&mut self, errors: Vec<String>) {
        self.walk_errors = errors;
    }

    fn add_skipped(&mut self, count: usize) {
        self.files_skipped = self.files_skipped.saturating_add(count);
    }
}

impl CheckerReport {
    /// Whether the run should be treated as a failure by the caller.
    ///
    /// A walk error counts: exiting 0 over unread directories is fail-open.
    #[must_use]
    pub const fn failed(&self) -> bool {
        !self.files_failed.is_empty() || !self.walk_errors.is_empty()
    }
}

/// One-line summary for the CLI.
///
/// # Errors
/// Propagates writer I/O errors.
pub fn write_summary(
    report: &CheckerReport,
    label: &str,
    writer: &mut dyn Write,
) -> std::io::Result<()> {
    writeln!(
        writer,
        "{label}: scanned {} file(s), {} failed, {} skipped, {} walk error(s)",
        report.files_scanned,
        report.files_failed.len(),
        report.files_skipped,
        report.walk_errors.len(),
    )
}
