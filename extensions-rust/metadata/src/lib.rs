//! Metadata extension: runs `cargo metadata` and provides workspace info as JSON.
//!
//! The document is stored verbatim as the single row of the `SQLite`
//! `metadata_raw` table; its shape is documented by `MetadataProvider::schema`.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )
)]

mod ingestor;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
mod views;

use ingestor::MetadataIngestor;
use ops_core::output::format_error_tail;
use ops_core::subprocess::{run_cargo, RunError};
use ops_extension::{Context, DataProvider, DataProviderError, DataProviderSchema, ExtensionType};
use ops_sqlite::Sqlite;
use std::path::Path;
use std::process::Output;
use std::time::Duration;

const NAME: &str = "metadata";
const DESCRIPTION: &str = "Cargo metadata provider (workspace info, dependencies)";
const SHORTNAME: &str = "meta";
/// Registry and context-cache key of the `cargo metadata` data provider.
///
/// Consumers key on this constant: a drifted literal would compile and silently
/// read nothing, since a cache miss is the "not warmed" fallback.
pub const DATA_PROVIDER_NAME: &str = ops_extension::provider_names::CARGO_METADATA;

/// Default timeout for `cargo metadata`; overridable via `OPS_SUBPROCESS_TIMEOUT_SECS`.
pub(crate) const CARGO_METADATA_TIMEOUT: Duration = Duration::from_mins(2);

/// Default byte cap on the JSON payload read back from `metadata_raw`.
///
/// The read keeps two full copies live (`String` and `Value`), so an unbounded
/// payload could OOM the process. Governs the post-ingest read only: the
/// subprocess capture cap ([`metadata_output_cap`]) binds first on collect.
pub(crate) const METADATA_MAX_BYTES_DEFAULT: u64 = 64 * 1024 * 1024;

/// Environment variable that overrides [`METADATA_MAX_BYTES_DEFAULT`].
pub(crate) const METADATA_MAX_BYTES_ENV: &str = "OPS_METADATA_MAX_BYTES";

/// The per-stream capture cap that bounds [`run_cargo_metadata`]'s stdout.
///
/// Resolved exactly as `ops_core::subprocess` resolves it, so the guard compares
/// against the value the drain threads enforced.
fn metadata_output_cap() -> u64 {
    static CAP: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    ops_core::text::cached_byte_cap_env(
        &CAP,
        ops_core::subprocess::OUTPUT_CAP_ENV,
        u64::try_from(ops_core::subprocess::DEFAULT_OUTPUT_BYTE_CAP).unwrap_or(u64::MAX),
    )
}

/// Refuses a `cargo metadata` stdout that hit the subprocess capture cap,
/// rather than parsing (or staging) a silently truncated document.
///
/// The drain treats truncation as a warning only, and never returns more than
/// the cap, so a length at the cap is the signal; a document ending exactly at
/// the cap is refused too, the conservative direction.
pub(crate) fn check_metadata_not_capped(output: &Output) -> Result<(), anyhow::Error> {
    let cap = metadata_output_cap();
    let kept = u64::try_from(output.stdout.len()).unwrap_or(u64::MAX);
    if kept >= cap {
        anyhow::bail!(
            "cargo metadata stdout reached the {cap}-byte subprocess capture cap \
             ({kept} bytes kept, anything beyond was discarded); refusing to parse a \
             possibly-truncated document — raise the cap via \
             {} if the workspace genuinely produces metadata this large",
            ops_core::subprocess::OUTPUT_CAP_ENV
        );
    }
    Ok(())
}

/// Hard ceiling on the resolved cap.
///
/// Policy, not an engine limit: a value above 4 GiB is almost certainly a typo or
/// an attempt to disable the payload guard.
#[expect(
    clippy::as_conversions,
    reason = "u32 -> u64 widening is lossless, and `u64::from` is not callable in a const"
)]
pub(crate) const METADATA_MAX_BYTES_CEILING: u64 = u32::MAX as u64;

/// Validates and bounds the raw `OPS_METADATA_MAX_BYTES` value, warning on every
/// value that is not honoured verbatim.
///
/// Split from [`metadata_max_bytes`] so tests can drive every branch without
/// mutating process-global env.
pub(crate) fn resolve_metadata_max_bytes(raw: Option<&str>) -> u64 {
    let Some(raw) = raw else {
        return METADATA_MAX_BYTES_DEFAULT;
    };
    let Ok(parsed) = raw.trim().parse::<u64>() else {
        tracing::warn!(
            env = METADATA_MAX_BYTES_ENV,
            value = raw,
            default = METADATA_MAX_BYTES_DEFAULT,
            "value is not a non-negative integer byte count; using the default cap"
        );
        return METADATA_MAX_BYTES_DEFAULT;
    };
    if parsed == 0 {
        tracing::warn!(
            env = METADATA_MAX_BYTES_ENV,
            value = raw,
            default = METADATA_MAX_BYTES_DEFAULT,
            "a zero byte cap would reject every payload; using the default cap"
        );
        return METADATA_MAX_BYTES_DEFAULT;
    }
    if parsed > METADATA_MAX_BYTES_CEILING {
        tracing::warn!(
            env = METADATA_MAX_BYTES_ENV,
            value = raw,
            ceiling = METADATA_MAX_BYTES_CEILING,
            "value exceeds the sanity ceiling; clamping to the ceiling"
        );
        return METADATA_MAX_BYTES_CEILING;
    }
    parsed
}

/// Resolved metadata payload byte cap, read once per process.
///
/// The snapshot is the single moment a diagnostic can be emitted, so the warnings
/// live in [`resolve_metadata_max_bytes`].
pub(crate) fn metadata_max_bytes() -> u64 {
    use std::sync::OnceLock;
    static CACHED: OnceLock<u64> = OnceLock::new();
    *CACHED.get_or_init(|| {
        resolve_metadata_max_bytes(std::env::var(METADATA_MAX_BYTES_ENV).ok().as_deref())
    })
}

/// Run `cargo metadata --format-version 1 --locked`.
///
/// `--locked` keeps the read-only ingestor from rewriting `Cargo.lock`, which
/// would race concurrent builds and drift `data_sources.checksum`.
pub(crate) fn run_cargo_metadata(working_dir: &Path) -> Result<Output, RunError> {
    run_cargo(&CARGO_METADATA_ARGS, working_dir, CARGO_METADATA_TIMEOUT, "cargo metadata")
}

/// The argument list [`run_cargo_metadata`] hands to `cargo`.
pub(crate) const CARGO_METADATA_ARGS: [&str; 4] = ["metadata", "--format-version", "1", "--locked"];

/// Lines of stderr retained in the error when `cargo metadata` exits non-zero.
///
/// cargo prints its short diagnosis and cause chain at the end of stderr; fewer
/// lines can drop the cause, more add warning noise before it.
const STDERR_TAIL_LINES: usize = 5;

/// Turns a non-zero `cargo metadata` exit into an error naming the exit code,
/// or `signal` when killed.
pub(crate) fn check_metadata_output(output: &Output) -> Result<(), anyhow::Error> {
    if !output.status.success() {
        let tail = format_error_tail(&output.stderr, STDERR_TAIL_LINES);
        match output.status.code() {
            Some(code) => anyhow::bail!("cargo metadata exited with status {code}: {tail}"),
            None => anyhow::bail!("cargo metadata terminated by signal (exit_code = None): {tail}"),
        }
    }
    Ok(())
}

/// Extension entry point for `ops metadata`.
#[derive(Debug)]
#[non_exhaustive]
pub struct MetadataExtension;

ops_extension::impl_extension! {
    MetadataExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::DATASOURCE,
    stack: Some(ops_core::stack::Stack::Rust),
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_data_providers: |_self, registry| {
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(MetadataProvider));
    },
    factory: METADATA_FACTORY = |_, _| {
        Some((NAME, Box::new(MetadataExtension)))
    },
}

struct MetadataProvider;

impl DataProvider for MetadataProvider {
    fn name(&self) -> &'static str {
        DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        ops_sqlite::try_provide_from_db(ctx, provide_from_db, |ctx| provide_via_cargo_metadata(ctx))
    }

    /// Describes the raw `cargo metadata --format-version 1` document.
    fn schema(&self) -> DataProviderSchema {
        DataProviderSchema::new(
            "Cargo workspace metadata from `cargo metadata`",
            SCHEMA_FIELDS
                .iter()
                .map(|&(name, type_name, description)| {
                    ops_extension::DataField::new(name, type_name, description)
                })
                .collect(),
        )
    }
}

/// The `(name, type, description)` of every documented key of the raw
/// `cargo metadata` document; `.` descends into an object and `[]` into an array.
const SCHEMA_FIELDS: [(&str, &str, &str); 25] = [
    ("workspace_root", "String", "Absolute path to the workspace root directory"),
    ("target_directory", "String", "Absolute path to the build artifacts directory"),
    ("version", "u64", "Format version of the document (always 1)"),
    ("workspace_members", "Vec<String>", "Package ids of the workspace members"),
    ("workspace_default_members", "Vec<String>", "Package ids of the default workspace members"),
    ("resolve", "Option<Object>", "Resolved dependency graph (`nodes`, `root`)"),
    ("packages", "Vec<Object>", "Every package in the dependency graph, members included"),
    ("packages[].id", "String", "Package id, as listed in `workspace_members`"),
    ("packages[].name", "String", "Package name"),
    ("packages[].version", "String", "Package version string"),
    ("packages[].edition", "String", "Rust edition (e.g., 2021)"),
    ("packages[].license", "Option<String>", "License identifier"),
    ("packages[].manifest_path", "String", "Absolute path to the package's Cargo.toml"),
    ("packages[].source", "Option<String>", "Registry or git source; null for a path package"),
    ("packages[].dependencies", "Vec<Object>", "Declared dependencies of every kind"),
    ("packages[].dependencies[].name", "String", "Dependency name"),
    ("packages[].dependencies[].req", "String", "Version requirement (e.g., ^1.0)"),
    (
        "packages[].dependencies[].kind",
        "Option<String>",
        "null for a normal dependency, else `dev` or `build`",
    ),
    ("packages[].dependencies[].optional", "bool", "Whether the dependency is optional"),
    ("packages[].dependencies[].features", "Vec<String>", "Enabled features"),
    (
        "packages[].dependencies[].target",
        "Option<String>",
        "The `cfg(...)` the dependency is declared under; null for all targets",
    ),
    ("packages[].targets", "Vec<Object>", "Build targets (lib, bins, tests, examples, benches)"),
    ("packages[].targets[].name", "String", "Target name"),
    ("packages[].targets[].kind", "Vec<String>", "Target kinds (lib, bin, test, example, bench)"),
    ("packages[].targets[].src_path", "String", "Absolute path to the target's root source file"),
];

/// Bounds the JSON payload size before materialising it into a Rust `String`.
///
/// The payload is `NULL` when over cap, so an oversized document never crosses
/// FFI. `length()` counts characters on TEXT, hence the cast to BLOB to count bytes.
const CAP_GUARD_SQL: &str = "SELECT length(CAST(m.json AS BLOB)) AS bytes, \
            CASE WHEN length(CAST(m.json AS BLOB)) > ? \
                 THEN NULL ELSE m.json END AS payload \
     FROM metadata_raw m";

fn query_metadata_raw(db: &Sqlite) -> Result<serde_json::Value, anyhow::Error> {
    query_metadata_raw_with_cap(db, metadata_max_bytes())
}

fn query_metadata_raw_with_cap(db: &Sqlite, cap: u64) -> Result<serde_json::Value, anyhow::Error> {
    use anyhow::Context as AnyhowContext;
    let conn = db.lock().context("acquiring db lock for metadata query")?;
    // Assert exactly one row: a `LIMIT 1` read would silently pick an arbitrary one.
    let count: i64 = conn
        .query_row("SELECT count(*) FROM metadata_raw", [], |row: &rusqlite::Row<'_>| row.get(0))
        .context("counting metadata_raw rows")?;
    anyhow::ensure!(count == 1, "metadata_raw must contain exactly one row, found {count}");
    let (len, json_text): (i64, Option<String>) = conn
        .query_row(
            CAP_GUARD_SQL,
            rusqlite::params![i64::try_from(cap).unwrap_or(i64::MAX)],
            |row: &rusqlite::Row<'_>| Ok((row.get(0)?, row.get(1)?)),
        )
        .context("reading metadata_raw payload with cap guard")?;
    drop(conn);
    // Treat a negative length as zero so the over-cap branch cannot fire on a sentinel.
    let len = u64::try_from(len).unwrap_or(0);
    if len > cap {
        anyhow::bail!(
            "metadata_raw payload is {len} bytes, exceeds {cap}-byte cap \
             (override via {METADATA_MAX_BYTES_ENV})"
        );
    }
    let json_text =
        json_text.ok_or_else(|| anyhow::anyhow!("metadata_raw payload missing under cap"))?;
    let json: serde_json::Value =
        serde_json::from_str(&json_text).context("parsing metadata JSON")?;
    Ok(json)
}

fn provide_from_db(db: &Sqlite, ctx: &Context) -> Result<serde_json::Value, anyhow::Error> {
    ops_sqlite::sql::provide_via_ingestor(
        db,
        ctx,
        "metadata_raw",
        &MetadataIngestor,
        query_metadata_raw,
    )
}

fn provide_via_cargo_metadata(ctx: &Context) -> Result<serde_json::Value, anyhow::Error> {
    use anyhow::Context as _;
    let output = run_cargo_metadata(ctx.working_directory())?;
    check_metadata_output(&output)?;
    // Refuse truncated stdout here rather than let serde fail with a misattributed
    // parse error.
    check_metadata_not_capped(&output)?;
    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).context("parsing cargo metadata stdout")?;
    Ok(json)
}
