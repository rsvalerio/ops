//! Coverage extension: LLVM code coverage via `cargo llvm-cov`.
//! Collects per-file coverage data and loads into `SQLite`.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        reason = "test code uses unwrap and expect as its failure mechanism (ERR-5 scanning guidance)"
    )
)]

// Private modules: their `pub` items are crate-internal (`pub` rather than
// `pub(crate)` per `clippy::redundant_pub_crate`).
mod ingestor;
mod parse;
mod provider;
mod subprocess;
#[cfg(test)]
mod tests;
mod views;

use crate::ingestor::CoverageIngestor;
use ops_extension::ExtensionType;
use ops_sqlite::{init_schema, DataIngestor, IngestDir, LoadResult, Sqlite};

/// Extension identifier in the engine's extension registry.
pub const NAME: &str = "coverage";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str = "LLVM code coverage provider (per-file line, function, region, \
     branch coverage); requires cargo-llvm-cov (cargo install cargo-llvm-cov + \
     rustup component add llvm-tools-preview)";
/// CLI-facing short name (`cov`) used in commands and user-facing output.
pub const SHORTNAME: &str = "cov";
/// Registry key of the `coverage` data provider this crate registers.
pub const DATA_PROVIDER_NAME: &str = ops_extension::provider_names::COVERAGE;

/// Lines of stderr retained when `cargo llvm-cov` exits non-zero.
///
/// Cargo prints its actionable `error:` summary at the end of stderr; five
/// lines keep it while bounding screens of per-crate compile errors.
pub(crate) const STDERR_TAIL_LINES: usize = 5;

/// Construct via the registered extension factory only.
#[non_exhaustive]
pub struct CoverageExtension;

ops_extension::impl_extension! {
    CoverageExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::DATASOURCE,
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_data_providers: |_self, registry| {
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(provider::CoverageProvider));
    },
    factory: COVERAGE_FACTORY = |_, _| {
        Some((NAME, Box::new(CoverageExtension)))
    },
}

/// Ingest coverage sidecar data into `SQLite` and return the load report.
///
/// A zero-record load is also logged at `warn` so fire-and-forget callers
/// still see the health signal.
///
/// # Errors
///
/// If the schema cannot be initialised, or the sidecar in `dir` cannot be
/// read or loaded.
#[must_use = "load report carries the record_count health signal"]
pub fn load_coverage(dir: &IngestDir, db: &Sqlite) -> Result<LoadResult, anyhow::Error> {
    init_schema(db)?;
    let ingestor = CoverageIngestor;
    let load_result = ingestor.load(dir, db)?;
    if load_result.record_count == 0 {
        tracing::warn!(
            source = load_result.source_name,
            data_dir = %dir.path().display(),
            "coverage load completed with zero records"
        );
    }
    Ok(load_result)
}
