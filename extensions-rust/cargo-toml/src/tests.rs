//! Tests for `cargo_toml` extension.

use super::*;

/// Sets a path to 0o000 and restores the original mode on `Drop`, so a panic
/// in the test body cannot leave an undeletable `TempDir` behind.
#[cfg(unix)]
pub struct PermGuard {
    path: std::path::PathBuf,
    restore_mode: u32,
}

#[cfg(unix)]
impl PermGuard {
    /// Set `path` to 0o000; returns `None` (mode restored) when `probe` still
    /// succeeds, i.e. running as root or on a filesystem that ignores mode bits.
    pub fn deny_all(
        path: &std::path::Path,
        probe: impl Fn(&std::path::Path) -> std::io::Result<()>,
    ) -> Option<Self> {
        use std::os::unix::fs::PermissionsExt as _;

        let restore_mode =
            std::fs::metadata(path).expect("stat target before chmod").permissions().mode();
        // Not `.ok()`: the test is meaningless if the chmod did not take effect.
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000))
            .expect("chmod 0o000 must succeed");
        let guard = Self { path: path.to_path_buf(), restore_mode };

        if probe(path).is_ok() {
            return None;
        }
        Some(guard)
    }
}

#[cfg(unix)]
impl Drop for PermGuard {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        // Best-effort: `Drop` cannot report, and panicking during unwind aborts.
        let _ = std::fs::set_permissions(
            &self.path,
            std::fs::Permissions::from_mode(self.restore_mode),
        );
    }
}

/// Skip message, so a green run as root is self-explaining.
#[cfg(unix)]
pub fn skip_no_dac_enforcement(test: &str) {
    eprintln!(
        "skipping {test}: this environment does not enforce 0o000 (running as uid 0, or a \
         filesystem that ignores mode bits)"
    );
}

mod extension;
mod find_root;
mod inheritance;
mod parse_edge;
mod provider;
mod types;
