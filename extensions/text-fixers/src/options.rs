//! Run configuration shared by both fixers.

use std::path::PathBuf;

use crate::discovery::Scope;

// Shared with the config checkers so the two cannot drift on the cap.
pub use ops_core::bounded_read::DEFAULT_MAX_BYTES;

/// Options for both fixers.
#[derive(Debug, Clone)]
pub struct FixerOptions {
    /// Directory the fixers walk; report paths are relative to it.
    pub root: PathBuf,
    /// Where candidates come from: a walk of `root`, or only the files git tracks.
    pub scope: Scope,
    /// Per-file size cap, enforced on the read itself.
    pub max_bytes: u64,
    /// Report the files a fix would change without writing any (CI mode).
    pub check: bool,
}

impl FixerOptions {
    /// Options with `max_bytes` = [`DEFAULT_MAX_BYTES`] and `check` = `false`.
    #[must_use]
    pub const fn new(root: PathBuf, scope: Scope) -> Self {
        Self { root, scope, max_bytes: DEFAULT_MAX_BYTES, check: false }
    }

    /// Override the per-file size cap.
    #[must_use]
    pub const fn with_max_bytes(mut self, max_bytes: u64) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// Switch to check-only mode.
    #[must_use]
    pub const fn with_check(mut self, check: bool) -> Self {
        self.check = check;
        self
    }
}
