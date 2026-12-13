//! Rust LOC extension: production / test / example line counts with doc
//! comments split from ordinary comments.
//!
//! Complements the language-agnostic `tokei` extension, which has no model
//! for `#[cfg(test)]` blocks living beside the code they exercise.

// `src/tests.rs` relies on `unwrap()`.
#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod counter;
mod ingestor;
#[cfg(test)]
mod tests;
pub mod views;

pub use ingestor::RustLocIngestor;

use std::io::{BufRead, BufReader, Read, Seek as _};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use ignore::{DirEntry, WalkBuilder, WalkState};
use ops_extension::{
    Context, DataField, DataProvider, DataProviderError, DataProviderSchema, Deadline,
    ExtensionType,
};
use ops_sqlite::Sqlite;

use counter::{FileCounts, Region, count_source, region_from_path};

/// Extension identifier in the engine's extension registry.
pub const NAME: &str = "rust-loc";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str = "Rust line counts split into production, test, and example code";
/// CLI-facing short name used in commands and user-facing output.
pub const SHORTNAME: &str = "rust-loc";
/// Registry key of the `rust-loc` data provider.
pub const DATA_PROVIDER_NAME: &str = ops_extension::provider_names::RUST_LOC;

/// Datasource extension exposing per-region Rust line counts under the
/// [`DATA_PROVIDER_NAME`] key.
pub struct RustLocExtension;

ops_extension::impl_extension! {
    RustLocExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::DATASOURCE,
    stack: Some(ops_core::stack::Stack::Rust),
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_data_providers: |_self, registry| {
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(RustLocProvider));
    },
    factory: RUST_LOC_FACTORY = |_, _| {
        Some((NAME, Box::new(RustLocExtension)))
    },
}

struct RustLocProvider;

impl DataProvider for RustLocProvider {
    fn name(&self) -> &'static str {
        DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        ops_sqlite::try_provide_from_db(ctx, provide_from_db, |ctx| {
            collect_rust_loc(ctx.working_directory(), ctx.deadline_handle().as_ref())
        })
    }

    fn schema(&self) -> DataProviderSchema {
        DataProviderSchema::new(
            "Rust line counts per file and region (production, test, example)",
            vec![
                DataField::new("file", "str", "File path relative to workspace root"),
                DataField::new("region", "str", "One of: main, test, example"),
                DataField::new("code", "int", "Lines of code"),
                DataField::new("docs", "int", "Doc comment lines (/// //! /** /*!)"),
                DataField::new("comments", "int", "Ordinary comment lines"),
                DataField::new("blanks", "int", "Blank lines"),
                DataField::new("lines", "int", "Total lines in this region"),
            ],
        )
    }
}

/// Directories that never hold first-party Rust source.
///
/// Pruned at any depth: a nested `target/` or `.git/` is just as
/// uninteresting. A generic name like `build` must be anchored to the root.
pub(crate) const EXCLUDED_DIRS: &[&str] = &["target", ".git"];

/// Largest `.rs` file that is read into memory, lexed, and parsed.
///
/// Parsing holds several times a file's size resident, so one generated file
/// could OOM the process. Over-cap files get a streaming blank-vs-non-blank
/// count instead. The cap is per worker, not per scan.
pub const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024;

/// Walk `working_dir` for `.rs` files and classify each one.
///
/// Unreadable files and subtrees are warned and skipped: a partial count beats
/// none for a display-only statistic. Rows are sorted by `(file, region)`.
///
/// # Errors
///
/// `DataProviderError::TimedOut`, boxed into `anyhow`, when `deadline`
/// expires mid-walk; a short count would otherwise look complete.
///
/// # Panics
///
/// When a walk worker panicked while holding the row sink.
pub fn collect_rust_loc(
    working_dir: &Path,
    deadline: Option<&Deadline>,
) -> Result<serde_json::Value, anyhow::Error> {
    // Each worker keeps its own thread-local span map; only the sink is shared.
    let records = Mutex::new(Vec::new());
    // Workers cannot borrow `&mut Context`, hence the `Send + Sync` `Deadline`.
    // `Quit` stops every worker; the flag carries the outcome past `run`.
    let timed_out = AtomicBool::new(false);

    WalkBuilder::new(working_dir)
        .filter_entry(|entry| !is_excluded_dir(entry))
        .build_parallel()
        .run(|| {
            Box::new(|entry| {
                if deadline.is_some_and(Deadline::is_expired) {
                    // `Relaxed`: the only read follows `run`, which joins workers.
                    timed_out.store(true, Ordering::Relaxed);
                    return WalkState::Quit;
                }
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        tracing::warn!(%error, "rust-loc: skipping unwalkable path");
                        return WalkState::Continue;
                    }
                };
                match count_entry(&entry, working_dir, deadline) {
                    EntryCount::Counted(relative, counts) => {
                        let mut sink = ops_core::sync::lock(&records, "rust-loc record sink");
                        push_records(&mut sink, &relative, &counts);
                    }
                    EntryCount::Skipped => {}
                    EntryCount::TimedOut => {
                        timed_out.store(true, Ordering::Relaxed);
                        return WalkState::Quit;
                    }
                }
                WalkState::Continue
            })
        });

    if timed_out.load(Ordering::Relaxed) {
        // `Quit` is only set with an expired deadline, so this always errors.
        if let Some(deadline) = deadline {
            deadline.check()?;
        }
    }

    // A worker that panicked mid-push may have left half-written rows.
    #[expect(
        clippy::expect_used,
        reason = "CONC-16: a poisoned lock is propagated, never recovered; the panic is the handling"
    )]
    let mut records =
        records.into_inner().expect("rust-loc record sink poisoned by a panicking worker");
    // Workers finish in arbitrary order; sorting keeps the output byte-stable.
    records.sort_by(|a, b| row_key(a).cmp(&row_key(b)));
    Ok(serde_json::Value::Array(records))
}

/// Sort key giving the emitted rows a deterministic order.
fn row_key(row: &serde_json::Value) -> (&str, &str) {
    (row["file"].as_str().unwrap_or_default(), row["region"].as_str().unwrap_or_default())
}

/// What classifying one walk entry produced.
enum EntryCount {
    /// The file's counts, keyed by its workspace-relative path.
    Counted(String, FileCounts),
    /// Not a `.rs` file, or not readable (warned).
    Skipped,
    /// The deadline expired part-way through counting this file.
    TimedOut,
}

/// Classify one walk entry.
fn count_entry(entry: &DirEntry, working_dir: &Path, deadline: Option<&Deadline>) -> EntryCount {
    if !entry.file_type().is_some_and(|ft| ft.is_file()) {
        return EntryCount::Skipped;
    }
    let path = entry.path();
    if path.extension().is_none_or(|ext| ext != "rs") {
        return EntryCount::Skipped;
    }

    let relative = ops_sqlite::sql::relativize_path(path, working_dir);
    let region = region_from_path(Path::new(&relative));

    let Some((mut reader, size)) = open_sized(path) else {
        return EntryCount::Skipped;
    };
    if size > MAX_SOURCE_BYTES {
        tracing::warn!(
            path = ?path,
            size,
            max_bytes = MAX_SOURCE_BYTES,
            "rust-loc: file over the size cap; counting blank vs non-blank only"
        );
        return streaming_outcome(&mut reader, region, deadline, path, relative);
    }
    match read_capped_source(&mut reader, MAX_SOURCE_BYTES, size) {
        Ok(Some(source)) => {
            // Names the path in `count_source`'s nesting-depth warning.
            let _span = tracing::warn_span!("rust-loc.count_source", path = ?path).entered();
            EntryCount::Counted(relative, count_source(&source, region))
        }
        Ok(None) => recount_grown_file(&mut reader, region, deadline, path, relative),
        Err(error) => skip_unreadable(path, &error),
    }
}

/// Open `path` and report its size from that same handle, so a concurrent
/// writer cannot grow the file between the size check and the read.
///
/// Returns `None`, having warned, when the file cannot be opened or stat'd.
fn open_sized(path: &Path) -> Option<(BufReader<std::fs::File>, u64)> {
    let handle = match std::fs::File::open(path) {
        Ok(handle) => handle,
        Err(error) => {
            tracing::warn!(path = ?path, %error, "rust-loc: skipping unreadable file");
            return None;
        }
    };
    let size = match handle.metadata() {
        Ok(metadata) => metadata.len(),
        Err(error) => {
            tracing::warn!(path = ?path, %error, "rust-loc: skipping file with unreadable metadata");
            return None;
        }
    };
    Some((BufReader::new(handle), size))
}

/// Warn that `path` could not be read and skip it.
fn skip_unreadable(path: &Path, error: &std::io::Error) -> EntryCount {
    tracing::warn!(path = ?path, %error, "rust-loc: skipping unreadable file");
    EntryCount::Skipped
}

/// Map a [`count_streaming`] result onto the entry outcome.
fn streaming_outcome(
    reader: &mut impl BufRead,
    region: Region,
    deadline: Option<&Deadline>,
    path: &Path,
    relative: String,
) -> EntryCount {
    match count_streaming(reader, region, deadline) {
        Ok(Some(counts)) => EntryCount::Counted(relative, counts),
        Ok(None) => EntryCount::TimedOut,
        Err(error) => skip_unreadable(path, &error),
    }
}

/// Count a file that grew past the cap between its size check and the read.
///
/// Rewinds and degrades to the streaming count rather than counting a prefix.
fn recount_grown_file(
    reader: &mut BufReader<std::fs::File>,
    region: Region,
    deadline: Option<&Deadline>,
    path: &Path,
    relative: String,
) -> EntryCount {
    tracing::warn!(
        path = ?path,
        max_bytes = MAX_SOURCE_BYTES,
        "rust-loc: file grew past the size cap after opening; counting blank vs non-blank only"
    );
    if let Err(error) = reader.rewind() {
        return skip_unreadable(path, &error);
    }
    streaming_outcome(reader, region, deadline, path, relative)
}

/// Read at most `cap` bytes of Rust source into memory, as UTF-8.
///
/// Reads `cap + 1` bytes so a file that grew past the cap is detected:
/// `Ok(None)` tells the caller to degrade to the streaming count. The buffer is
/// pre-sized from `measured_len`, so an unchanged file never reallocates.
///
/// # Errors
///
/// The read failed, or the bytes are not valid UTF-8.
fn read_capped_source<R: Read>(
    reader: &mut R,
    cap: u64,
    measured_len: u64,
) -> std::io::Result<Option<String>> {
    // Only a target narrower than the cap fails to fit; that just means growth.
    let capacity = usize::try_from(measured_len.min(cap).saturating_add(1)).unwrap_or(0);
    let mut bytes = Vec::with_capacity(capacity);
    reader.take(cap.saturating_add(1)).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > cap {
        return Ok(None);
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
}

/// Count an over-cap file without holding it in memory.
///
/// Reads bytes so invalid UTF-8 still counts. Returns `Ok(None)` once
/// `deadline` expires: an over-cap file is unbounded, so the deadline is polled
/// per buffer refill rather than only per entry.
fn count_streaming(
    reader: &mut impl BufRead,
    region: Region,
    deadline: Option<&Deadline>,
) -> std::io::Result<Option<FileCounts>> {
    let mut counts = FileCounts::default();
    // Carried across chunk boundaries; `started` keeps a trailing newline
    // from adding an extra line.
    let mut blank = true;
    let mut started = false;

    loop {
        if deadline.is_some_and(Deadline::is_expired) {
            return Ok(None);
        }
        let consumed = {
            let chunk = reader.fill_buf()?;
            if chunk.is_empty() {
                break;
            }
            for &byte in chunk {
                if byte == b'\n' {
                    counts.add_fallback_line(region, blank);
                    blank = true;
                    started = false;
                } else {
                    started = true;
                    if !byte.is_ascii_whitespace() {
                        blank = false;
                    }
                }
            }
            chunk.len()
        };
        reader.consume(consumed);
    }

    // A final line with no trailing newline still counts.
    if started {
        counts.add_fallback_line(region, blank);
    }

    Ok(Some(counts))
}

/// Is this entry a build/VCS directory to prune?
///
/// The walk root is never pruned, even if it is named `target`.
fn is_excluded_dir(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_some_and(|ft| ft.is_dir()) {
        return false;
    }
    entry.file_name().to_str().is_some_and(|name| EXCLUDED_DIRS.contains(&name))
}

fn push_records(records: &mut Vec<serde_json::Value>, file: &str, counts: &FileCounts) {
    for (region, locs) in counts.non_empty() {
        records.push(serde_json::json!({
            "file": file,
            "region": region.as_str(),
            "code": locs.code,
            "docs": locs.docs,
            "comments": locs.comments,
            "blanks": locs.blanks,
            "lines": locs.lines(),
        }));
    }
}

fn query_rust_loc_files(db: &Sqlite) -> Result<serde_json::Value, anyhow::Error> {
    ops_sqlite::sql::query_rows_to_json(
        db,
        "SELECT file, region, code, docs, comments, blanks, lines FROM rust_loc_files",
        |row| {
            Ok(serde_json::json!({
                "file": row.get::<_, String>(0)?,
                "region": row.get::<_, String>(1)?,
                "code": row.get::<_, i64>(2)?,
                "docs": row.get::<_, i64>(3)?,
                "comments": row.get::<_, i64>(4)?,
                "blanks": row.get::<_, i64>(5)?,
                "lines": row.get::<_, i64>(6)?,
            }))
        },
    )
}

fn provide_from_db(db: &Sqlite, ctx: &Context) -> Result<serde_json::Value, anyhow::Error> {
    ops_sqlite::sql::provide_via_ingestor(
        db,
        ctx,
        "rust_loc_files",
        &RustLocIngestor,
        query_rust_loc_files,
    )
}
