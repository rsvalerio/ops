//! Run configuration shared by both checkers.

use std::path::PathBuf;

use ops_text_fixers::discovery::Scope;

use crate::DEFAULT_MAX_BYTES;

/// Options shared by both checkers.
#[derive(Debug, Clone)]
pub struct CheckerOptions {
    /// Discovery root; reported paths are relative to it.
    pub root: PathBuf,
    /// Selects the candidate set: the git index or a gitignore-aware walk.
    pub scope: Scope,
    /// JSON only: accept JSON5 (a superset of JSONC).
    pub allow_json5: bool,
    /// Per-file size cap, enforced on the read itself; larger files are skipped.
    pub max_bytes: u64,
}

impl CheckerOptions {
    /// Creates options with JSON5 off and the default byte cap.
    #[must_use]
    pub const fn new(root: PathBuf, scope: Scope) -> Self {
        Self { root, scope, allow_json5: false, max_bytes: DEFAULT_MAX_BYTES }
    }

    /// Enables JSON5 acceptance (JSON checker only).
    #[must_use]
    pub const fn with_allow_json5(mut self, allow: bool) -> Self {
        self.allow_json5 = allow;
        self
    }

    /// Overrides the per-file byte cap.
    #[must_use]
    pub const fn with_max_bytes(mut self, max_bytes: u64) -> Self {
        self.max_bytes = max_bytes;
        self
    }
}
