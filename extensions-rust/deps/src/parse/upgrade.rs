//! Parser for `cargo upgrade --dry-run` table output.

use crate::{UpgradeEntry, UpgradeResult};
use ops_core::subprocess::run_cargo;
use std::path::Path;
use std::time::Duration;

use super::truncate_for_log;

/// Default timeout; overridable via `OPS_SUBPROCESS_TIMEOUT_SECS`.
const CARGO_UPGRADE_TIMEOUT: Duration = Duration::from_mins(3);

/// Run `cargo upgrade --dry-run` and parse the table output.
///
/// # Errors
///
/// If `cargo upgrade` cannot be spawned, exceeds its timeout, exits
/// non-zero, or emits a table whose header or row shape is unrecognised.
pub fn run_cargo_upgrade_dry_run(working_dir: &Path) -> anyhow::Result<Vec<UpgradeEntry>> {
    let output = run_cargo(
        &["upgrade", "--dry-run"],
        working_dir,
        CARGO_UPGRADE_TIMEOUT,
        "cargo upgrade --dry-run",
    )
    .map_err(|e| anyhow::anyhow!("failed to run cargo upgrade: {e}"))?;

    interpret_upgrade_output(output.status.code(), &output.stdout, &output.stderr)
}

/// Interpret an already-collected `cargo upgrade --dry-run` result.
///
/// # Errors
///
/// If `cargo upgrade` was killed by a signal, exited non-zero, or its separator, header or
/// row shape indicates cargo-edit format drift.
pub fn interpret_upgrade_output(
    exit_code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> anyhow::Result<Vec<UpgradeEntry>> {
    match exit_code {
        Some(0) => {
            let stdout = String::from_utf8_lossy(stdout);
            let (entries, diag) = parse_upgrade_table_inner(&stdout);
            check_missing_separator_drift(&diag)?;
            check_header_drift(&diag)?;
            check_row_shape_drift(&diag)?;
            Ok(entries)
        }
        None => anyhow::bail!(
            "cargo upgrade --dry-run terminated by signal (exit_code = None); \
             refusing to treat partial output as authoritative"
        ),
        Some(other) => {
            let stderr = String::from_utf8_lossy(stderr);
            anyhow::bail!(
                "cargo upgrade --dry-run exited with status {other}; \
                 refusing to parse output as authoritative. \
                 stderr (truncated): {:?}",
                truncate_for_log(stderr.trim())
            )
        }
    }
}

/// Fail closed on content lines with no `====` separator: the other drift checks are
/// gated on it, so such output would otherwise score as "no upgrades".
fn check_missing_separator_drift(diag: &UpgradeParseDiagnostics) -> anyhow::Result<()> {
    if !diag.saw_separator && diag.content_lines > 0 {
        anyhow::bail!(
            "cargo upgrade --dry-run produced {content_lines} content line(s) but no `====` \
             separator row, so no column geometry could be derived; refusing to score as \
             `no upgrades` — suspect cargo-edit table-rendering drift",
            content_lines = diag.content_lines
        );
    }
    Ok(())
}

fn check_header_drift(diag: &UpgradeParseDiagnostics) -> anyhow::Result<()> {
    if diag.saw_separator && !diag.saw_recognised_header {
        tracing::warn!(
            "cargo-upgrade stdout had a `====` separator row but no recognised header line; \
             refusing to parse output as authoritative — suspect cargo-edit header-token drift"
        );
        anyhow::bail!(
            "cargo upgrade --dry-run produced a table whose header line was not recognised \
             (no `name` / `old req` / `new req` tokens); refusing to score as `no upgrades` — \
             suspect cargo-edit format drift"
        );
    }
    Ok(())
}

/// Max share of body rows that may fail `parse_upgrade_row`, as `NUM / DEN`. Drift
/// usually takes out most of a table while some rows keep decoding; one stray row is
/// tolerated.
const MAX_DROPPED_ROW_SHARE_NUM: usize = 1;
const MAX_DROPPED_ROW_SHARE_DEN: usize = 4;

fn check_row_shape_drift(diag: &UpgradeParseDiagnostics) -> anyhow::Result<()> {
    if !diag.saw_recognised_header || !diag.saw_separator || diag.body_lines == 0 {
        return Ok(());
    }
    let dropped = diag.body_lines.saturating_sub(diag.entries_emitted);
    if dropped == 0 {
        return Ok(());
    }
    if diag.entries_emitted == 0 {
        tracing::warn!(
            body_lines = diag.body_lines,
            "cargo-upgrade stdout had a recognised header, a `====` separator, \
             and body lines, but every row failed parse_upgrade_row (column-shape drift); \
             refusing to parse output as authoritative"
        );
        anyhow::bail!(
            "cargo upgrade --dry-run produced {body_lines} body row(s) but none filled the \
             5 fixed columns; refusing to score as `no upgrades` — suspect cargo-edit \
             row-shape drift",
            body_lines = diag.body_lines
        );
    }
    // A surviving minority of rows is the residue of an unreadable table, not an answer.
    if dropped.saturating_mul(MAX_DROPPED_ROW_SHARE_DEN)
        > diag.body_lines.saturating_mul(MAX_DROPPED_ROW_SHARE_NUM)
    {
        tracing::warn!(
            body_lines = diag.body_lines,
            entries_emitted = diag.entries_emitted,
            dropped,
            "cargo-upgrade body rows largely failed parse_upgrade_row; \
             refusing to treat the surviving subset as the complete upgrade list"
        );
        anyhow::bail!(
            "cargo upgrade --dry-run produced {body_lines} body row(s) but only {emitted} \
             filled the 5 fixed columns ({dropped} dropped); refusing to score the surviving \
             subset as the complete upgrade list — suspect cargo-edit row-shape drift that \
             silently shrank the table",
            body_lines = diag.body_lines,
            emitted = diag.entries_emitted,
            dropped = dropped
        );
    }
    Ok(())
}

/// Parse the table without the drift guards; test-only, since production goes through
/// [`interpret_upgrade_output`]. Columns come from the `====` row, not whitespace splits,
/// so multi-word notes do not shift fields.
#[cfg(test)]
#[must_use]
pub fn parse_upgrade_table(stdout: &str) -> Vec<UpgradeEntry> {
    parse_upgrade_table_inner(stdout).0
}

/// What [`parse_upgrade_table_inner`] saw, so drift can fail closed.
struct UpgradeParseDiagnostics {
    saw_separator: bool,
    saw_recognised_header: bool,
    body_lines: usize,
    /// Non-empty non-header lines anywhere: tells an empty run from a lost separator.
    content_lines: usize,
    entries_emitted: usize,
}

enum UpgradeLine {
    Header,
    Separator,
    Body,
}

fn classify_upgrade_line(line: &str) -> UpgradeLine {
    let trimmed = line.trim_start();
    if trimmed.starts_with("====") {
        return UpgradeLine::Separator;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("name") && (lower.contains("old req") || lower.contains("new req")) {
        return UpgradeLine::Header;
    }
    UpgradeLine::Body
}

fn parse_upgrade_table_inner(stdout: &str) -> (Vec<UpgradeEntry>, UpgradeParseDiagnostics) {
    let mut entries = Vec::new();
    let mut columns: Option<Vec<(usize, usize)>> = None;
    let mut saw_separator = false;
    let mut saw_recognised_header = false;
    let mut body_lines: usize = 0;
    let mut total_content_lines: usize = 0;

    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        match classify_upgrade_line(line) {
            UpgradeLine::Header if saw_recognised_header => {}
            UpgradeLine::Header => {
                columns = None;
                saw_recognised_header = true;
            }
            UpgradeLine::Separator => {
                columns = Some(separator_columns(line));
                saw_separator = true;
            }
            UpgradeLine::Body => {
                total_content_lines = total_content_lines.saturating_add(1);
                if saw_separator {
                    body_lines = body_lines.saturating_add(1);
                    if let Some(cols) = columns.as_deref() {
                        if let Some(entry) = parse_upgrade_row(line, cols) {
                            entries.push(entry);
                        }
                    }
                }
            }
        }
    }

    if total_content_lines > 0 && !saw_separator {
        tracing::warn!(
            "cargo-upgrade stdout had body lines but no `====` separator — suspect format drift"
        );
    }
    let diag = UpgradeParseDiagnostics {
        saw_separator,
        saw_recognised_header,
        body_lines,
        content_lines: total_content_lines,
        entries_emitted: entries.len(),
    };
    (entries, diag)
}

fn slice_column<'a>(line: &'a str, cols: &[(usize, usize)], idx: usize) -> Option<&'a str> {
    let &(start, end) = cols.get(idx)?;
    let (start, end) = clamp_to_char_boundaries(line, start, end)?;
    let trimmed = line.get(start..end)?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn slice_fixed_columns<'a>(line: &'a str, cols: &[(usize, usize)]) -> Option<[&'a str; 5]> {
    Some([
        slice_column(line, cols, 0)?,
        slice_column(line, cols, 1)?,
        slice_column(line, cols, 2)?,
        slice_column(line, cols, 3)?,
        slice_column(line, cols, 4)?,
    ])
}

fn slice_note(line: &str, cols: &[(usize, usize)]) -> Option<String> {
    let &(start, _) = cols.get(5)?;
    let (start, end) = clamp_to_char_boundaries(line, start, line.len())?;
    let trimmed = line.get(start..end)?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_upgrade_row(line: &str, cols: &[(usize, usize)]) -> Option<UpgradeEntry> {
    if cols.len() < 5 {
        tracing::debug!(column_count = cols.len(), "skipping row — fewer than 5 columns");
        return None;
    }
    let [name, old_req, compatible, latest, new_req] =
        slice_fixed_columns(line, cols).or_else(|| {
            tracing::debug!(line = %line, "skipping row that did not fill 5 fixed columns");
            None
        })?;
    Some(UpgradeEntry {
        name: name.to_string(),
        old_req: old_req.to_string(),
        compatible: compatible.to_string(),
        latest: latest.to_string(),
        new_req: new_req.to_string(),
        note: slice_note(line, cols),
    })
}

fn clamp_to_char_boundaries(line: &str, start: usize, end: usize) -> Option<(usize, usize)> {
    let len = line.len();
    if start >= len {
        return None;
    }
    let clamped_end = end.min(len);
    let s = line.ceil_char_boundary(start);
    let e = line.floor_char_boundary(clamped_end);
    if s >= e {
        return None;
    }
    if s != start || e != clamped_end {
        tracing::warn!(
            requested_start = start,
            requested_end = clamped_end,
            adjusted_start = s,
            adjusted_end = e,
            line = %line,
            "cargo-upgrade row slice clamped to UTF-8 char boundaries (multi-byte content crossed a column edge)"
        );
    }
    Some((s, e))
}

/// Final-column `end`: clamped per data row, not to the separator's length.
const COLUMN_END_OF_ROW: usize = usize::MAX;

/// Derive `(start, end)` byte ranges from a `====` separator row.
///
/// cargo-edit sizes each run to its header token, so values can overflow it. Interior
/// columns chain to the next column's start; the last reads to the end of the data row,
/// since clamping to the separator would truncate `1.10.100` to `1.10.10` undetected.
fn separator_columns(line: &str) -> Vec<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut cols = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes.get(i), Some(b'=')) {
            let start = i;
            while matches!(bytes.get(i), Some(b'=')) {
                i = i.saturating_add(1);
            }
            cols.push((start, i));
        } else {
            i = i.saturating_add(1);
        }
    }
    cols.iter()
        .zip(cols.iter().skip(1).map(|c| c.0).chain(std::iter::once(COLUMN_END_OF_ROW)))
        .map(|(&(start, _), end)| (start, end))
        .collect()
}

/// Case-insensitive ASCII substring scan that does not allocate.
fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let n = needle.as_bytes();
    if n.is_empty() {
        return true;
    }
    let h = haystack.as_bytes();
    if h.len() < n.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

/// Split upgrade entries into compatible and incompatible.
///
/// Only a note containing `incompatible` (ASCII case-insensitive) counts as breaking.
pub fn categorize_upgrades(entries: Vec<UpgradeEntry>) -> UpgradeResult {
    let mut compatible = Vec::new();
    let mut incompatible = Vec::new();

    for entry in entries {
        let is_incompatible =
            entry.note.as_deref().is_some_and(|n| contains_ascii_ci(n, "incompatible"));
        if is_incompatible {
            incompatible.push(entry);
        } else {
            compatible.push(entry);
        }
    }

    UpgradeResult { compatible, incompatible }
}

#[cfg(test)]
mod exit_code_tests;
#[cfg(test)]
mod table_tests;
