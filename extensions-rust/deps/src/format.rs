//! Report construction for the deps extension: one theme-agnostic [`ReportRow`]
//! per section, with icons, colors and footer left to the theme.

use crate::{BanEntry, DepsReport, LicenseEntry, UnusedDepEntry, UnusedDepsResult, UpgradeEntry};
use ops_core::report::{Report, ReportRow, ReportStatus};
use ops_core::style::{dim, green};
use std::borrow::Cow;
use std::fmt::Write as _;

/// Indent for detail lines, which render verbatim with no separator.
const DETAIL_INDENT: &str = "      ";

/// Severity → (icon, style) for detail rows and → [`ReportStatus`] for the row.
///
/// The crate's only partition of cargo-deny severities; the `has_issues` gate
/// classifies through it too. Unknown severities render red and warn once per section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeverityClass {
    Error,
    Warning,
    Info,
    Unknown,
}

impl SeverityClass {
    pub fn classify(severity: &str) -> Self {
        match severity {
            "error" => Self::Error,
            "warning" => Self::Warning,
            "note" | "help" | "info" => Self::Info,
            _ => Self::Unknown,
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::Error => "\u{2718}",   // ✘
            Self::Warning => "\u{26a0}", // ⚠
            Self::Info => "\u{2139}",    // ℹ
            Self::Unknown => "?",
        }
    }

    /// Color for the inline detail glyph; the theme colors the result slot.
    fn style(self, text: &str) -> Cow<'_, str> {
        use ops_core::style::{dim, red, yellow};
        match self {
            Self::Error | Self::Unknown => red(text),
            Self::Warning => yellow(text),
            Self::Info => dim(text),
        }
    }

    const fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Error => ("error", "errors"),
            Self::Warning => ("warning", "warnings"),
            Self::Info => ("info", "info"),
            Self::Unknown => ("unknown severity", "unknown severities"),
        }
    }

    /// Row status; unknown severities map to errors, matching the fail-closed gate.
    pub const fn report_status(self) -> ReportStatus {
        match self {
            Self::Error | Self::Unknown => ReportStatus::Error,
            Self::Warning => ReportStatus::Warning,
            Self::Info => ReportStatus::Info,
        }
    }
}

/// Worst-to-least order used by the result-slot count rollup.
const SUMMARY_CLASSES: [SeverityClass; 4] =
    [SeverityClass::Error, SeverityClass::Warning, SeverityClass::Info, SeverityClass::Unknown];

/// Severity rank for picking the most severe [`ReportStatus`] in a section.
const fn status_rank(status: ReportStatus) -> u8 {
    match status {
        ReportStatus::Error => 3,
        ReportStatus::Warning => 2,
        ReportStatus::Info => 1,
        ReportStatus::Ok => 0,
        // `ReportStatus` is `#[non_exhaustive]`; treat any future severity as
        // most-severe so it cannot be silently downgraded.
        _ => u8::MAX,
    }
}

/// Roll classes up into a row status and a plain count like `"1 error, 2 warnings"`.
fn rollup(classes: &[SeverityClass]) -> (ReportStatus, String) {
    let mut counts = [0usize; SUMMARY_CLASSES.len()];
    for c in classes {
        // A class outside SUMMARY_CLASSES contributes no count rather than panicking.
        // Bounded by the slice length, so `saturating_add` never saturates.
        if let Some(slot) =
            SUMMARY_CLASSES.iter().position(|x| x == c).and_then(|idx| counts.get_mut(idx))
        {
            *slot = slot.saturating_add(1);
        }
    }
    let parts: Vec<String> = SUMMARY_CLASSES
        .iter()
        .zip(&counts)
        .filter(|(_, &n)| n > 0)
        .map(|(&class, &n)| {
            let (singular, plural) = class.label();
            format!("{n} {}", if n == 1 { singular } else { plural })
        })
        .collect();

    // The empty case is handled by callers.
    let status = classes
        .iter()
        .map(|c| c.report_status())
        .max_by_key(|s| status_rank(*s))
        .unwrap_or(ReportStatus::Ok);
    (status, parts.join(", "))
}

/// Build the structured dependency health report. Rendering is the theme's job.
#[must_use]
pub fn build_report(report: &DepsReport) -> Report {
    let mut out = Report::new("Dependency Health Report");

    out.push(upgrade_row(
        "Compatible Upgrades",
        &report.upgrades.compatible,
        UpgradeKind::Compatible,
    ));
    out.push(upgrade_row(
        "Breaking Upgrades",
        &report.upgrades.incompatible,
        UpgradeKind::Breaking,
    ));
    push_check_rows(&mut out, report);
    out
}

/// The `ops deps --check` report: gate rows only, since check mode never scans upgrades.
pub fn build_check_report(report: &DepsReport) -> Report {
    let mut out = Report::new("Dependency Check");
    push_check_rows(&mut out, report);
    out
}

/// Rows both reports share: cargo-deny's four sections and unused dependencies.
fn push_check_rows(out: &mut Report, report: &DepsReport) {
    out.push(severity_row(
        "Advisories",
        &report.deny.advisories,
        |a| AdvisoryRow {
            id: Some(&a.id),
            package: &a.package,
            message: &a.title,
            severity: &a.severity,
        },
        "Run `cargo deny check advisories` for details. Update affected crates or add exceptions to deny.toml.",
    ));

    // Unused `[licenses]` allowances share the license row; only the gate treats them
    // differently.
    let licenses: Vec<&LicenseEntry> =
        report.deny.licenses.iter().chain(&report.deny.unused_license_allowances).collect();
    out.push(severity_row(
        "License Issues",
        &licenses,
        |l| AdvisoryRow {
            id: None,
            package: &l.package,
            message: &l.message,
            severity: &l.severity,
        },
        "Run `cargo deny check licenses` for details. Configure allowed licenses in deny.toml.",
    ));

    out.push(bans_row(&report.deny.bans));

    out.push(severity_row(
        "Source Issues",
        &report.deny.sources,
        |s| AdvisoryRow {
            id: None,
            package: &s.package,
            message: &s.message,
            severity: &s.severity,
        },
        "Configure trusted sources in deny.toml [sources] section.",
    ));

    out.push(unused_row(&report.unused));
}

#[derive(Clone, Copy)]
enum UpgradeKind {
    Compatible,
    Breaking,
}

fn upgrade_row(title: &str, entries: &[UpgradeEntry], kind: UpgradeKind) -> ReportRow {
    if entries.is_empty() {
        return ReportRow::new(ReportStatus::Ok, title, "None");
    }

    let result =
        format!("{} {}", entries.len(), if entries.len() == 1 { "upgrade" } else { "upgrades" });

    let name_width = entries.iter().map(|e| e.name.len()).max().unwrap_or(0);
    let old_width = entries.iter().map(|e| e.old_req.len()).max().unwrap_or(0);
    let latest_width = match kind {
        UpgradeKind::Breaking => entries.iter().map(|e| e.latest.len()).max().unwrap_or(0),
        UpgradeKind::Compatible => 0,
    };

    let mut details = Vec::with_capacity(entries.len().saturating_add(1));
    for e in entries {
        let suffix = match kind {
            UpgradeKind::Breaking => {
                format!("  (latest {})", dim(&format!("{:<w$}", e.latest, w = latest_width)))
            }
            UpgradeKind::Compatible => String::new(),
        };
        let mut line = String::new();
        let _ = write!(
            line,
            "{DETAIL_INDENT}{:<name_w$}  {}  {}  {}{}",
            e.name,
            dim(&format!("{:<old_w$}", e.old_req, old_w = old_width)),
            dim("->"),
            green(&e.new_req),
            suffix,
            name_w = name_width,
        );
        details.push(line);
    }

    let advice = match kind {
        UpgradeKind::Breaking => "Run `cargo upgrade --incompatible` to apply breaking upgrades.",
        UpgradeKind::Compatible => "Run `cargo upgrade` to apply compatible upgrades.",
    };
    details.push(format!("{DETAIL_INDENT}{} {}", dim("\u{1f4a1}"), dim(advice)));

    ReportRow::new(ReportStatus::Info, title, result).with_details(details)
}

/// One severity-bearing entry; `id` is `Some` only for advisories.
struct AdvisoryRow<'a> {
    id: Option<&'a str>,
    package: &'a str,
    message: &'a str,
    severity: &'a str,
}

/// Shared scaffold for severity-bearing deny sections: empty row, classify pass with
/// drift warn, rollup and row assembly. `details` gets entries paired with classes.
fn severity_section_row<'a, T, F, D>(
    title: &str,
    entries: &'a [T],
    extract: F,
    details: D,
) -> ReportRow
where
    F: Fn(&'a T) -> AdvisoryRow<'a>,
    D: FnOnce(&'a [T], &[SeverityClass]) -> Vec<String>,
{
    if entries.is_empty() {
        return ReportRow::new(ReportStatus::Ok, title, "None");
    }

    let mut warned_unknown = false;
    let classes: Vec<SeverityClass> = entries
        .iter()
        .map(|e| {
            let class = SeverityClass::classify(extract(e).severity);
            // One drift warn per section: the entry still renders red, so this is a breadcrumb.
            if class == SeverityClass::Unknown && !warned_unknown {
                warned_unknown = true;
                tracing::warn!(
                    severity = %extract(e).severity,
                    "unknown cargo-deny severity rendered with fallback style"
                );
            }
            class
        })
        .collect();
    let (status, result) = rollup(&classes);

    ReportRow::new(status, title, result).with_details(details(entries, &classes))
}

fn severity_row<T, F>(title: &str, entries: &[T], extract: F, advice: &str) -> ReportRow
where
    F: for<'a> Fn(&'a T) -> AdvisoryRow<'a>,
{
    // `&extract` also implements `Fn`, so the shared scaffold can keep its
    // by-value parameter while this wrapper's details closure still uses it.
    severity_section_row(title, entries, &extract, |entries, classes| {
        let pkg_w = entries.iter().map(|e| extract(e).package.len()).max().unwrap_or(0);
        let id_w = entries.iter().filter_map(|e| extract(e).id.map(str::len)).max().unwrap_or(0);

        let mut details = Vec::with_capacity(entries.len().saturating_add(2));
        for (entry, class) in entries.iter().zip(classes) {
            let row = extract(entry);
            let mut line = String::new();
            let _ = write!(line, "{DETAIL_INDENT}{} ", class.style(class.icon()));
            if let Some(id) = row.id {
                let _ = write!(line, "{id:<id_w$}  ");
            }
            let _ = write!(line, "{:<pkg_w$}  {}", row.package, dim(row.message));
            details.push(line);
        }
        for line in advice.lines() {
            details.push(format!("{DETAIL_INDENT}{} {}", dim("\u{1f4a1}"), dim(line)));
        }
        details
    })
}

/// Bans use the shared scaffold; only the details are a single fixed note.
fn bans_row(bans: &[BanEntry]) -> ReportRow {
    severity_section_row(
        "Duplicate Crates",
        bans,
        |b: &BanEntry| AdvisoryRow {
            id: None,
            package: &b.package,
            message: &b.message,
            severity: &b.severity,
        },
        |_, _| vec![format!("{DETAIL_INDENT}{}", dim("(transitive, usually harmless)"))],
    )
}

/// Unused deps cap at warning (machete is heuristic); a skipped check renders as
/// `Skipped` with the install hint.
fn unused_row(unused: &UnusedDepsResult) -> ReportRow {
    const TITLE: &str = "Unused Dependencies";
    let entries: &[UnusedDepEntry] = match unused {
        UnusedDepsResult::Checked { entries } => entries,
        UnusedDepsResult::NotInstalled => {
            return ReportRow::new(ReportStatus::Info, TITLE, "Skipped").with_details(vec![
                format!(
                    "{DETAIL_INDENT}{} {}",
                    dim("\u{1f4a1}"),
                    dim(&crate::CARGO_MACHETE.not_installed_hint())
                ),
            ]);
        }
    };
    if entries.is_empty() {
        return ReportRow::new(ReportStatus::Ok, TITLE, "None");
    }

    let result = format!(
        "{} {}",
        entries.len(),
        if entries.len() == 1 { "dependency" } else { "dependencies" }
    );
    let pkg_w = entries.iter().map(|e| e.package.len()).max().unwrap_or(0);
    let dep_w = entries.iter().map(|e| e.dependency.len()).max().unwrap_or(0);
    let icon = SeverityClass::Warning.style(SeverityClass::Warning.icon());

    let mut details = Vec::with_capacity(entries.len().saturating_add(2));
    for e in entries {
        details.push(format!(
            "{DETAIL_INDENT}{icon} {:<pkg_w$}  {:<dep_w$}  {}",
            e.package,
            e.dependency,
            dim(&e.manifest_path),
        ));
    }
    for advice in [
        "Remove them from Cargo.toml, or run `cargo machete --fix`.",
        "cargo-machete is heuristic: list false positives under [package.metadata.cargo-machete] ignored = [...].",
    ] {
        details.push(format!("{DETAIL_INDENT}{} {}", dim("\u{1f4a1}"), dim(advice)));
    }

    ReportRow::new(ReportStatus::Warning, TITLE, result).with_details(details)
}

#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod row_tests;
