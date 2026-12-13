//! Tokei extension: code statistics (lines of code, comments, blanks) via the tokei library.
//! Language-agnostic -- loads for any project regardless of stack.

mod ingestor;
#[cfg(test)]
mod tests;
pub mod views;

pub use ingestor::TokeiIngestor;

use anyhow::Context as _;
use encoding_rs_io::DecodeReaderBytesBuilder;
use ignore::{DirEntry, WalkBuilder};
use ops_extension::{
    Context, DataField, DataProvider, DataProviderError, DataProviderSchema, Deadline,
    ExtensionType,
};
use ops_sqlite::Sqlite;
use std::io::Read as _;
use std::path::Path;
use tokei::{CodeStats, Config as TokeiConfig, LanguageType, Languages, Report};

/// Extension identifier in the engine's extension registry.
pub const NAME: &str = "tokei";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str = "Code statistics provider (lines of code, comments, blanks)";
/// CLI-facing short name.
pub const SHORTNAME: &str = "tokei";
/// Registry key of the `tokei` data provider.
pub const DATA_PROVIDER_NAME: &str = ops_extension::provider_names::TOKEI;

/// Datasource extension exposing tokei-derived per-file code statistics.
pub struct TokeiExtension;

ops_extension::impl_extension! {
    TokeiExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::DATASOURCE,
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_data_providers: |_self, registry| {
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(TokeiProvider));
    },
    factory: TOKEI_FACTORY = |_, _| {
        Some((NAME, Box::new(TokeiExtension)))
    },
}

struct TokeiProvider;

impl DataProvider for TokeiProvider {
    fn name(&self) -> &'static str {
        DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        ops_sqlite::try_provide_from_db(ctx, provide_from_db, |ctx| {
            collect_tokei(ctx.working_directory(), ctx.deadline_handle().as_ref())
        })
    }

    fn schema(&self) -> DataProviderSchema {
        DataProviderSchema::new(
            "Code statistics from tokei (lines of code, comments, blanks per file)",
            vec![
                DataField::new("language", "str", "Language name (e.g., Rust, Python, JavaScript)"),
                DataField::new("file", "str", "File path relative to workspace root"),
                DataField::new("code", "int", "Lines of code"),
                DataField::new("comments", "int", "Comment lines"),
                DataField::new("blanks", "int", "Blank lines"),
                DataField::new("lines", "int", "Total lines (code + comments + blanks)"),
            ],
        )
    }
}

fn query_tokei_files(db: &Sqlite) -> Result<serde_json::Value, anyhow::Error> {
    ops_sqlite::sql::query_rows_to_json(
        db,
        // SQLite makes no row-order promise for an unordered SELECT.
        "SELECT language, file, code, comments, blanks, lines FROM tokei_files ORDER BY file, language",
        |row| {
            Ok(serde_json::json!({
                "language": row.get::<_, String>(0)?,
                "file": row.get::<_, String>(1)?,
                "code": row.get::<_, i64>(2)?,
                "comments": row.get::<_, i64>(3)?,
                "blanks": row.get::<_, i64>(4)?,
                "lines": row.get::<_, i64>(5)?,
            }))
        },
    )
}

fn provide_from_db(db: &Sqlite, ctx: &Context) -> Result<serde_json::Value, anyhow::Error> {
    ops_sqlite::sql::provide_via_ingestor(db, ctx, "tokei_files", &TokeiIngestor, query_tokei_files)
}

/// Directory names pruned from the scan, matched by exact name against direct
/// children of the scan root only (not gitignore globs). Overlaps `.gitignore`
/// on purpose: it keeps counts sane on an unversioned checkout.
pub(crate) const TOKEI_DEFAULT_EXCLUDED: &[&str] =
    &["target", ".git", "node_modules", ".venv", "venv", "dist", "build"];

/// Bounds on a single scan, so a hostile or unusual tree degrades the
/// statistic instead of taking the process down.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScanLimits {
    /// Files larger than this are skipped; tokei holds a whole file in memory.
    /// Enforced on the walk's `stat` and again on the bytes actually read.
    pub file_bytes: u64,
    /// Upper bound on files scanned. Counts language candidates only, so an
    /// asset-heavy repository does not truncate before reaching its source.
    pub files: usize,
    /// Upper bound on walk depth; `ignore` defaults to unlimited.
    pub depth: usize,
}

impl ScanLimits {
    /// Defaults sized for a source tree: no hand-written file approaches 4 MiB,
    /// 50k files covers a large monorepo, 32 levels exceeds any real layout.
    pub const DEFAULT: Self = Self { file_bytes: 4 * 1024 * 1024, files: 50_000, depth: 32 };
}

/// The outcome of one scan, including what it refused to look at, so a short
/// answer is distinguishable from a correct one.
#[derive(Debug)]
pub(crate) struct TokeiScan {
    pub records: Vec<serde_json::Value>,
    pub skipped_oversize: usize,
    pub skipped_unreadable: usize,
    /// Directories at [`ScanLimits::depth`] whose contents were not walked.
    pub skipped_too_deep: usize,
    pub truncated: bool,
}

impl TokeiScan {
    /// Whether any bound or read failure left source out of `records`.
    pub(crate) const fn is_incomplete(&self) -> bool {
        self.skipped_oversize > 0
            || self.skipped_unreadable > 0
            || self.skipped_too_deep > 0
            || self.truncated
    }
}

/// Walk `working_dir` and count every source file tokei recognises.
///
/// # Errors
///
/// If `working_dir` is missing or not a directory, or `deadline` expires
/// (a silently short count is worse than none). Failures below the root are
/// counted as skips instead.
pub(crate) fn scan_tokei(
    working_dir: &Path,
    limits: ScanLimits,
    deadline: Option<&Deadline>,
) -> anyhow::Result<TokeiScan> {
    validate_scan_root(working_dir)?;
    let (candidates, mut skips) = collect_candidates(working_dir, limits, deadline)?;

    if candidates.is_empty() {
        return Ok(skips.into_scan(Vec::new()));
    }

    // Not `Languages::get_statistics`: in tokei 15.0.0 it re-walks every path
    // through a fresh `ignore` pipeline, redoing `collect_candidates`.
    let config = TokeiConfig::default();
    let mut languages = Languages::new();
    for path in candidates {
        // An open() on a wedged mount blocks like `read_dir`, so check here too.
        if let Some(deadline) = deadline {
            deadline.check()?;
        }
        // Re-classify: a file replaced since the walk may have a new language.
        let Some(lang) = LanguageType::from_path(&path, &config) else {
            continue;
        };
        match count_capped(lang, &path, &config, limits.file_bytes) {
            Ok(Some(stats)) => {
                let mut report = Report::new(path);
                report.stats = stats;
                languages.entry(lang).or_default().add_report(report);
            }
            Ok(None) => {
                skips.oversize = skips.oversize.saturating_add(1);
                tracing::warn!(
                    path = ?path,
                    cap = limits.file_bytes,
                    "tokei: skipping file that grew past the size cap after the walk"
                );
            }
            Err(error) => {
                skips.unreadable = skips.unreadable.saturating_add(1);
                tracing::warn!(path = ?path, %error, "tokei: candidate could not be opened");
            }
        }
    }
    let records = flatten_tokei_records(&languages, working_dir);

    Ok(skips.into_scan(records))
}

/// Count one candidate as `lang`, reading at most `cap` bytes of it.
///
/// Like `LanguageType::parse`, but the cap holds for the bytes actually read,
/// not a `stat` from the walk; `Ok(None)` when over the cap. The non-blocking
/// open refuses a file swapped for a FIFO; it follows symlinks as tokei does,
/// since the root may sit under a symlinked ancestor and only counts leave.
///
/// # Errors
///
/// The open, metadata or read failed, or the path is no longer a regular file.
fn count_capped(
    lang: LanguageType,
    path: &Path,
    config: &TokeiConfig,
    cap: u64,
) -> std::io::Result<Option<CodeStats>> {
    let file = ops_core::text::open_regular_following(path)?;
    let metadata = file.metadata()?;
    if metadata.len() > cap {
        return Ok(None);
    }
    let mut raw = file.take(cap.saturating_add(1));
    let capacity = usize::try_from(metadata.len()).unwrap_or(0);
    let mut text = Vec::with_capacity(capacity);
    DecodeReaderBytesBuilder::new().build(&mut raw).read_to_end(&mut text)?;
    // A spent limit means the file grew past the cap after its metadata was read.
    if raw.limit() == 0 {
        return Ok(None);
    }
    Ok(Some(lang.parse_from_slice(text, config)))
}

/// What the candidate walk and the parse loop refused to look at.
#[derive(Debug, Default)]
struct Skips {
    oversize: usize,
    unreadable: usize,
    too_deep: usize,
    truncated: bool,
}

impl Skips {
    const fn into_scan(self, records: Vec<serde_json::Value>) -> TokeiScan {
        TokeiScan {
            records,
            skipped_oversize: self.oversize,
            skipped_unreadable: self.unreadable,
            skipped_too_deep: self.too_deep,
            truncated: self.truncated,
        }
    }
}

fn validate_scan_root(working_dir: &Path) -> anyhow::Result<()> {
    let metadata = std::fs::metadata(working_dir)
        .with_context(|| format!("tokei: cannot read scan root {}", working_dir.display()))?;
    anyhow::ensure!(
        metadata.is_dir(),
        "tokei: scan root {} is not a directory",
        working_dir.display()
    );
    Ok(())
}

/// Walk `working_dir` and collect the paths tokei should count.
///
/// # Errors
///
/// `DataProviderError::TimedOut`, boxed into `anyhow`, if `deadline` expires.
fn collect_candidates(
    working_dir: &Path,
    limits: ScanLimits,
    deadline: Option<&Deadline>,
) -> anyhow::Result<(Vec<std::path::PathBuf>, Skips)> {
    let config = TokeiConfig::default();
    let mut candidates = Vec::new();
    let mut skips = Skips::default();

    let walker = WalkBuilder::new(working_dir)
        .max_depth(Some(limits.depth))
        .filter_entry(|entry| !is_pruned_dir(entry))
        .build();

    for entry in walker {
        // A cap is not a clock: checked per entry, since `read_dir` and `stat`
        // are what block on a wedged network mount.
        if let Some(deadline) = deadline {
            deadline.check()?;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                skips.unreadable = skips.unreadable.saturating_add(1);
                tracing::warn!(%error, "tokei: skipping unwalkable path");
                continue;
            }
        };
        let Some(path) = screen_entry(&entry, &config, limits, &mut skips) else {
            continue;
        };
        if candidates.len() >= limits.files {
            skips.truncated = true;
            tracing::warn!(cap = limits.files, "tokei: file cap reached; statistics are truncated");
            break;
        }
        candidates.push(path);
    }

    Ok((candidates, skips))
}

/// Apply the per-entry skip policies and return the path to count. Non-file
/// and unrecognised-language entries are silently ignored, not skips.
fn screen_entry(
    entry: &DirEntry,
    config: &TokeiConfig,
    limits: ScanLimits,
    skips: &mut Skips,
) -> Option<std::path::PathBuf> {
    let path = entry.path();
    if is_unentered_dir(entry, limits) {
        skips.too_deep = skips.too_deep.saturating_add(1);
        tracing::warn!(
            path = ?path,
            cap = limits.depth,
            "tokei: depth cap reached; directory contents are not counted"
        );
        return None;
    }
    if !entry.file_type().is_some_and(|ft| ft.is_file()) {
        return None;
    }
    let _language = LanguageType::from_path(path, config)?;
    let file_len = match entry.metadata() {
        Ok(metadata) => metadata.len(),
        Err(error) => {
            skips.unreadable = skips.unreadable.saturating_add(1);
            // Debug-format the path so embedded newlines cannot forge log lines.
            tracing::warn!(path = ?path, %error, "tokei: skipping file with unreadable metadata");
            return None;
        }
    };
    if file_len > limits.file_bytes {
        skips.oversize = skips.oversize.saturating_add(1);
        tracing::warn!(
            path = ?path,
            bytes = file_len,
            cap = limits.file_bytes,
            "tokei: skipping oversized file"
        );
        return None;
    }
    Some(path.to_path_buf())
}

fn is_unentered_dir(entry: &DirEntry, limits: ScanLimits) -> bool {
    entry.depth() >= limits.depth && entry.file_type().is_some_and(|ft| ft.is_dir())
}

/// The root itself is never pruned: a workspace named `build` is still the
/// directory the operator asked for.
fn is_pruned_dir(entry: &DirEntry) -> bool {
    if entry.depth() != 1 || !entry.file_type().is_some_and(|ft| ft.is_dir()) {
        return false;
    }
    entry.file_name().to_str().is_some_and(|name| TOKEI_DEFAULT_EXCLUDED.contains(&name))
}

/// Collect per-file statistics under `working_dir` as a JSON array.
///
/// Files skipped by the scan limits are reported through a warning.
///
/// # Errors
///
/// If `working_dir` is missing or not a directory, or `deadline` expires.
pub fn collect_tokei(
    working_dir: &Path,
    deadline: Option<&Deadline>,
) -> Result<serde_json::Value, anyhow::Error> {
    let scan = scan_tokei(working_dir, ScanLimits::DEFAULT, deadline)?;
    if scan.is_incomplete() {
        tracing::warn!(
            skipped_oversize = scan.skipped_oversize,
            skipped_unreadable = scan.skipped_unreadable,
            skipped_too_deep = scan.skipped_too_deep,
            truncated = scan.truncated,
            counted = scan.records.len(),
            "tokei: statistics are incomplete"
        );
    }
    Ok(serde_json::Value::Array(scan.records))
}

/// Flatten tokei's per-language report tree into one JSON record per file.
/// Sorted because walk order is filesystem-dependent; a stable order keeps
/// the sidecar and `data_sources.checksum` byte-stable across runs.
pub(crate) fn flatten_tokei_records(
    languages: &Languages,
    workspace_root: &Path,
) -> Vec<serde_json::Value> {
    let mut records: Vec<serde_json::Value> = languages
        .iter()
        .flat_map(|(lang_type, language)| {
            language
                .reports
                .iter()
                .map(move |report| report_to_json(lang_type.name(), report, workspace_root))
        })
        .collect();
    records.sort_by(|a, b| row_key(a).cmp(&row_key(b)));
    records
}

/// File path, then language; matches `row_key` in `extensions-rust/loc`.
fn row_key(record: &serde_json::Value) -> (&str, &str) {
    (record["file"].as_str().unwrap_or_default(), record["language"].as_str().unwrap_or_default())
}

fn report_to_json(
    language: &str,
    report: &tokei::Report,
    workspace_root: &Path,
) -> serde_json::Value {
    let file_str = ops_sqlite::sql::relativize_path(&report.name, workspace_root);
    let stats = &report.stats;
    serde_json::json!({
        "language": language,
        "file": file_str,
        "code": stats.code,
        "comments": stats.comments,
        "blanks": stats.blanks,
        "lines": stats.lines(),
    })
}
