//! Provider keys shared by stack crates and generic consumers that cannot depend on them.

/// Registry and context-cache key of the `cargo metadata` data provider.
pub const CARGO_METADATA: &str = "metadata";

/// Registry key of the per-project `SQLite` database data provider.
pub const SQLITE: &str = "sqlite";

/// Registry key of the `tokei` code-statistics data provider.
pub const TOKEI: &str = "tokei";

/// Registry key of the Rust production/test/example line-count data provider.
pub const RUST_LOC: &str = "rust-loc";

/// Registry key of the per-unit test-coverage data provider.
pub const COVERAGE: &str = "coverage";

/// Registry key of the parsed `Cargo.toml` data provider (underscore spelling).
pub const CARGO_TOML: &str = "cargo_toml";
