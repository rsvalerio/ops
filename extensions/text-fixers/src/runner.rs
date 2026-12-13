//! The fixing engine: discover candidates, read each one under a hard byte
//! cap, apply the fix, and write it back atomically.

use std::fs::Metadata;
use std::io::Write;
use std::path::Path;

use anyhow::Context;

use ops_core::bounded_read::{Rejected, read_candidate, record_failure, relative_to};

use crate::options::FixerOptions;
use crate::report::{FailedFile, FailureKind, FixerReport, SkipReason};
use crate::{atomic, binary, discovery, eof, trailing};

/// Strip trailing whitespace from every text file under `opts.root`.
///
/// # Errors
///
/// If discovery fails or the writer fails. Per-file failures are recorded in
/// [`FixerReport::files_failed`] instead; see [`FixerReport::failed`].
pub fn run_trailing_whitespace(
    opts: &FixerOptions,
    writer: &mut dyn Write,
) -> anyhow::Result<FixerReport> {
    run_fixer(opts, writer, "trailing-whitespace", trailing::fix_trailing)
}

/// Ensure every text file under `opts.root` ends with exactly one newline.
///
/// # Errors
///
/// If discovery fails or the writer fails. Per-file failures are recorded in
/// [`FixerReport::files_failed`] instead; see [`FixerReport::failed`].
pub fn run_end_of_file_fixer(
    opts: &FixerOptions,
    writer: &mut dyn Write,
) -> anyhow::Result<FixerReport> {
    run_fixer(opts, writer, "end-of-file-fixer", eof::fix_eof)
}

/// Apply `fix` to every candidate file under `opts.root`.
///
/// Per-file failures do not abort the run: dying on the first unwritable file
/// would drop the report of what was already changed. Each is rendered and
/// recorded, and [`FixerReport::failed`] still fails the run.
///
/// # Errors
///
/// If discovery fails, or if `writer` fails.
fn run_fixer(
    opts: &FixerOptions,
    writer: &mut dyn Write,
    label: &str,
    fix: fn(&[u8]) -> Option<Vec<u8>>,
) -> anyhow::Result<FixerReport> {
    let discovered = discovery::discover(&opts.root, opts.scope).with_context(|| {
        format!(
            "{label}: file discovery failed for root {} (scope={:?})",
            opts.root.display(),
            opts.scope
        )
    })?;

    let mut report = FixerReport { check_only: opts.check, ..FixerReport::default() };
    let files = discovered.into_reported_files(&mut report, writer, label, &opts.root)?;

    let mut ctx = RunContext { label, check: opts.check, root: &opts.root, writer };
    for path in files {
        let outcome = classify_candidate(opts.max_bytes, fix, &path);
        record_outcome(&mut ctx, &mut report, &path, outcome)?;
    }

    Ok(report)
}

/// What the per-file stage needs to record one outcome.
struct RunContext<'a> {
    label: &'a str,
    check: bool,
    root: &'a Path,
    writer: &'a mut dyn Write,
}

/// What the examining stage found for one discovered file.
///
/// Each variant maps to exactly one counter, so `scanned + skipped + failed`
/// accounts for every discovered path exactly once.
enum FileOutcome {
    /// Nothing to change.
    Unchanged,
    /// Deliberately not examined.
    Skipped(SkipReason),
    /// Could not be read.
    Failed { kind: FailureKind, message: String },
    /// New bytes to write back, or report in check mode.
    NeedsWrite { fixed: Vec<u8>, metadata: Metadata },
}

/// Read one discovered file and classify it, without touching the report.
fn classify_candidate(
    max_bytes: u64,
    fix: fn(&[u8]) -> Option<Vec<u8>>,
    path: &Path,
) -> FileOutcome {
    let (bytes, metadata) = match read_candidate(path, max_bytes) {
        Ok(candidate) => candidate,
        Err(Rejected::Skipped(reason)) => return FileOutcome::Skipped(reason),
        Err(Rejected::Failed(kind, message)) => return FileOutcome::Failed { kind, message },
    };
    if !binary::is_text(&bytes) {
        return FileOutcome::Skipped(SkipReason::NotText);
    }
    match fix(&bytes) {
        Some(fixed) if fixed != bytes => FileOutcome::NeedsWrite { fixed, metadata },
        _ => FileOutcome::Unchanged,
    }
}

/// Record one classified outcome: tally its counter and render its line.
///
/// # Errors
///
/// If `writer` fails while rendering a line.
fn record_outcome(
    ctx: &mut RunContext<'_>,
    report: &mut FixerReport,
    path: &Path,
    outcome: FileOutcome,
) -> anyhow::Result<()> {
    match outcome {
        FileOutcome::Unchanged => {
            report.files_scanned = report.files_scanned.saturating_add(1);
        }
        FileOutcome::Skipped(reason) => {
            report.files_skipped = report.files_skipped.saturating_add(1);
            let display = relative_to(path, ctx.root);
            write_skip(ctx.writer, ctx.label, &display, &reason)?;
        }
        FileOutcome::Failed { kind, message } => {
            let display = relative_to(path, ctx.root);
            let failure = FailedFile { path: display, kind, message };
            record_failure(report, ctx.writer, ctx.label, failure)?;
        }
        FileOutcome::NeedsWrite { fixed, metadata } => {
            record_rewrite(ctx, report, path, &fixed, &metadata)?;
        }
    }
    Ok(())
}

/// Write back a fixed file (or, in check mode, report it) and tally it.
///
/// # Errors
///
/// If `writer` fails while rendering a line.
fn record_rewrite(
    ctx: &mut RunContext<'_>,
    report: &mut FixerReport,
    path: &Path,
    fixed: &[u8],
    metadata: &Metadata,
) -> anyhow::Result<()> {
    let display = relative_to(path, ctx.root);
    let label = ctx.label;
    if ctx.check {
        // Recorded exactly like a rewrite so the exit code matches.
        report.files_scanned = report.files_scanned.saturating_add(1);
        writeln!(ctx.writer, "{label}: would fix {}", display.display())
            .with_context(|| format!("{label}: writing the would-fix line failed"))?;
        report.files_changed.push(display);
        return Ok(());
    }
    // Counted as scanned only after the write, so a failed rewrite is not in
    // two buckets.
    if let Err(e) = atomic::replace(path, fixed, metadata) {
        let message = atomic::Refusal::of(&e)
            .map_or_else(|| format!("write: {e}"), |refusal| format!("write refused: {refusal}"));
        record_failure(
            report,
            ctx.writer,
            label,
            FailedFile { path: display, kind: FailureKind::Write(e.kind()), message },
        )?;
        return Ok(());
    }
    report.files_scanned = report.files_scanned.saturating_add(1);
    writeln!(ctx.writer, "{label}: fixed {}", display.display())
        .with_context(|| format!("{label}: writing the fixed-file line failed"))?;
    report.files_changed.push(display);
    Ok(())
}

/// Render a per-file skip line, except for the one skip that is routine.
///
/// Every file is a candidate here, so `NotText` would drown the run in lines;
/// it is only counted. The unusual skips are each named.
fn write_skip(
    writer: &mut dyn Write,
    label: &str,
    display: &Path,
    reason: &SkipReason,
) -> anyhow::Result<()> {
    if matches!(reason, SkipReason::NotText) {
        return Ok(());
    }
    writeln!(writer, "{label}: {}: skipped ({reason})", display.display())
        .with_context(|| format!("{label}: writing skip notice failed"))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use super::*;
    use crate::discovery::Scope;

    thread_local! {
        /// The file [`edit_then_fix`] overwrites mid-run.
        static VICTIM: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    const CONCURRENT_EDIT: &[u8] = b"saved by an editor mid-run\n";

    /// A fix that edits the file on disk before returning: a concurrent edit.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the signature is the one `run_fixer` takes for `fix`"
    )]
    fn edit_then_fix(_input: &[u8]) -> Option<Vec<u8>> {
        VICTIM.with_borrow(|victim| {
            let path = victim.as_ref().expect("the test sets the victim path");
            std::fs::write(path, CONCURRENT_EDIT).expect("the concurrent edit lands");
        });
        Some(b"rewritten from stale bytes\n".to_vec())
    }

    #[test]
    fn a_file_edited_between_read_and_write_back_is_reported_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let path = root.join("a.txt");
        std::fs::write(&path, b"original  \n").unwrap();
        VICTIM.set(Some(path.clone()));

        let mut out = Vec::new();
        let opts = FixerOptions::new(root, Scope::Walk);
        let report = run_fixer(&opts, &mut out, "test-fixer", edit_then_fix).unwrap();

        assert_eq!(
            std::fs::read(&path).unwrap(),
            CONCURRENT_EDIT,
            "the concurrent edit must survive the run"
        );
        assert!(report.failed());
        assert!(report.files_changed.is_empty(), "expected empty: {:?}", report.files_changed);
        let [failure] = report.files_failed.as_slice() else {
            panic!("expected one failure, got {:?}", report.files_failed);
        };
        assert_eq!(failure.path, PathBuf::from("a.txt"));
        assert!(matches!(failure.kind, FailureKind::Write(_)));
        let rendered = String::from_utf8(out).unwrap();
        assert!(
            rendered
                .contains(&format!("a.txt: write refused: {}", atomic::Refusal::ChangedSinceRead)),
            "the refusal must be named in the output: {rendered}"
        );
    }
}
