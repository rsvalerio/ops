//! Global-config path resolution and load-from-disk.

use std::path::{Path, PathBuf};
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

use tracing::debug;

use super::super::{merge::merge_config, Config};

/// Resolved global config path, cached for the process lifetime: env changes after
/// the first [`global_config_path`] call are not observed.
///
/// `XDG_CONFIG_HOME` wins on every platform, then `%APPDATA%` (Windows) or
/// `$HOME/.config`; an empty or relative base is rejected rather than honoured.
/// A `RwLock` rather than a `OnceLock` so test-support can reset it.
static GLOBAL_CONFIG_PATH: RwLock<CachedGlobalConfigPath> = RwLock::new(None);

/// The value [`GLOBAL_CONFIG_PATH`] guards.
// The nesting is meaningful: the outer `Option` is "has the cache been
// populated?", the inner one is "was a global config found?".
#[allow(clippy::option_option)]
type CachedGlobalConfigPath = Option<Option<PathBuf>>;

/// Write-lock `cache`. Poison is re-raised, not recovered, so later loads never
/// see the half-state a panicking holder left.
#[expect(
    clippy::expect_used,
    reason = "CONC-16: a poisoned lock is propagated, never recovered; the panic is the handling"
)]
fn write_cache(
    cache: &RwLock<CachedGlobalConfigPath>,
) -> RwLockWriteGuard<'_, CachedGlobalConfigPath> {
    cache.write().expect("GLOBAL_CONFIG_PATH lock poisoned by a panicking holder")
}

/// Read-lock `cache`, propagating poison; see [`write_cache`].
#[expect(
    clippy::expect_used,
    reason = "CONC-16: a poisoned lock is propagated, never recovered; the panic is the handling"
)]
fn read_cache(
    cache: &RwLock<CachedGlobalConfigPath>,
) -> RwLockReadGuard<'_, CachedGlobalConfigPath> {
    cache.read().expect("GLOBAL_CONFIG_PATH lock poisoned by a panicking holder")
}

fn global_config_path() -> Option<PathBuf> {
    cached_global_config_path(&GLOBAL_CONFIG_PATH, resolve_global_config_path)
}

/// Memoise `resolve` in `cache`; split out so poisoning is testable on a local lock.
fn cached_global_config_path(
    cache: &RwLock<CachedGlobalConfigPath>,
    resolve: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    {
        let r = read_cache(cache);
        if let Some(cached) = r.as_ref() {
            return cached.clone();
        }
    }
    let mut w = write_cache(cache);
    if let Some(cached) = w.as_ref() {
        return cached.clone();
    }
    let resolved = resolve();
    *w = Some(resolved.clone());
    resolved
}

/// Capability token for [`reset_global_config_path_cache`], constructible only
/// under `test-support`.
#[cfg(any(test, feature = "test-support"))]
#[non_exhaustive]
pub struct GlobalConfigPathResetToken {
    _private: (),
}

#[cfg(any(test, feature = "test-support"))]
impl GlobalConfigPathResetToken {
    /// Mint a token.
    #[must_use]
    pub const fn new() -> Self {
        Self { _private: () }
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Default for GlobalConfigPathResetToken {
    fn default() -> Self {
        Self::new()
    }
}

/// Clear the `GLOBAL_CONFIG_PATH` cache so the next lookup re-reads the env.
#[cfg(any(test, feature = "test-support"))]
pub fn reset_global_config_path_cache(_token: GlobalConfigPathResetToken) {
    *write_cache(&GLOBAL_CONFIG_PATH) = None;
}

/// Uncached resolver behind [`global_config_path`]; public so tests can drive the
/// env-precedence matrix without the cache.
pub fn resolve_global_config_path() -> Option<PathBuf> {
    let (config_dir, source) = if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        (PathBuf::from(xdg), "XDG_CONFIG_HOME")
    } else if cfg!(windows) {
        // `paths::home_dir` owns the HOME -> USERPROFILE precedence.
        let dir = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| crate::paths::home_dir().map(|h| h.join("AppData/Roaming")))?;
        (dir, "APPDATA")
    } else {
        (crate::paths::home_dir()?.join(".config"), "HOME")
    };
    if config_dir.as_os_str().is_empty() || !config_dir.is_absolute() {
        debug!(
            source,
            base = ?config_dir.display(),
            "global config base path is empty or non-absolute; skipping global config"
        );
        return None;
    }
    let path = config_dir.join("ops/config");
    debug!(source, path = ?path.display(), "resolved global config base path");
    Some(path)
}

/// Load global config, trying `<dir>/ops/config.toml` then the legacy bare
/// `<dir>/ops/config`; a read/parse error is a hard error, not silently skipped.
pub(super) fn load_global_config(config: &mut Config) -> anyhow::Result<()> {
    let Some(global_path) = global_config_path() else {
        return Ok(());
    };
    load_global_config_at(config, &global_path)
}

/// Try `<base>.toml` then the legacy `<base>`; warns when the bare file is shadowed.
fn load_global_config_at(config: &mut Config, global_path: &Path) -> anyhow::Result<()> {
    let toml_path = global_path.with_extension("toml");
    let bare_path = global_path.to_path_buf();
    if toml_path != bare_path && toml_path.exists() && bare_path.exists() {
        tracing::warn!(
            canonical = ?toml_path.display(),
            legacy = ?bare_path.display(),
            "global config: legacy bare-extension file is shadowed by canonical .toml; edits to the legacy file are ignored"
        );
    }
    // The global config follows symlinks (Stow / chezmoi / home-manager): `$HOME`
    // is not a privilege boundary, and refusing here aborts the whole layered load.
    // The byte cap still applies. Never widen `Follow` to workspace paths.
    for path in &[toml_path, bare_path] {
        match super::read_config_file_following_symlinks(path) {
            Ok(Some(overlay)) => {
                debug!(path = ?path.display(), "merging global config");
                merge_config(config, overlay);
                return Ok(());
            }
            Ok(None) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Runs on a stack-local lock so no other test observes the poisoning.
    #[test]
    fn cached_global_config_path_propagates_a_poisoned_lock() {
        let cache: RwLock<CachedGlobalConfigPath> = RwLock::new(None);
        let joined = std::thread::scope(|s| {
            s.spawn(|| {
                let _guard = cache.write();
                panic!("poison the config-path cache");
            })
            .join()
        });
        assert!(joined.is_err(), "the holder must have panicked");
        assert!(cache.is_poisoned());

        let err = std::panic::catch_unwind(|| cached_global_config_path(&cache, || None))
            .expect_err("a poisoned lock must not be recovered");
        let msg = err.downcast_ref::<String>().map_or_default(String::as_str);
        assert!(msg.contains("GLOBAL_CONFIG_PATH"), "panic must name the lock, got: {msg}");
        assert!(cache.is_poisoned(), "poison must not be cleared");
    }

    #[test]
    fn cached_global_config_path_resolves_once() {
        let cache: RwLock<CachedGlobalConfigPath> = RwLock::new(None);
        let first = cached_global_config_path(&cache, || Some(PathBuf::from("/cfg/a")));
        let second = cached_global_config_path(&cache, || Some(PathBuf::from("/cfg/b")));
        assert_eq!(first, Some(PathBuf::from("/cfg/a")));
        assert_eq!(second, first, "the cached value wins over a second resolve");
    }

    /// The cache is sticky across env changes until the reset hook clears it.
    #[test]
    #[serial_test::serial]
    fn reset_global_config_path_cache_observes_env_change() {
        let dir_a = tempfile::tempdir().unwrap();
        let prev = std::env::var_os("XDG_CONFIG_HOME");
        std::env::set_var("XDG_CONFIG_HOME", dir_a.path());
        reset_global_config_path_cache(GlobalConfigPathResetToken::new());
        let first = global_config_path().expect("XDG_CONFIG_HOME set");
        assert!(first.starts_with(dir_a.path()));

        // Without a reset the cache is sticky.
        let dir_b = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_CONFIG_HOME", dir_b.path());
        let stale = global_config_path().expect("path resolved");
        assert!(
            stale.starts_with(dir_a.path()),
            "without reset, cache must return the prior resolution"
        );

        reset_global_config_path_cache(GlobalConfigPathResetToken::new());
        let fresh = global_config_path().expect("XDG_CONFIG_HOME set");
        assert!(fresh.starts_with(dir_b.path()));

        match prev {
            Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }
        reset_global_config_path_cache(GlobalConfigPathResetToken::new());
    }

    #[test]
    fn load_global_config_precedence_toml_over_bare() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("ops").join("config");
        fs::create_dir_all(base.parent().unwrap()).unwrap();

        // Bare file declares a command we expect NOT to be merged.
        fs::write(
            &base,
            r#"
[commands.from_bare]
program = "echo"
args = ["bare"]
"#,
        )
        .unwrap();
        fs::write(
            base.with_extension("toml"),
            r#"
[commands.from_toml]
program = "echo"
args = ["toml"]
"#,
        )
        .unwrap();

        let mut config = Config::default();
        load_global_config_at(&mut config, &base).unwrap();
        assert!(config.commands.contains_key("from_toml"), "config.toml must be loaded");
        assert!(
            !config.commands.contains_key("from_bare"),
            "bare-extension config must be shadowed by config.toml"
        );
    }

    #[test]
    fn load_global_config_falls_back_to_bare_when_toml_missing() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("ops").join("config");
        fs::create_dir_all(base.parent().unwrap()).unwrap();
        fs::write(
            &base,
            r#"
[commands.from_bare]
program = "echo"
args = ["bare"]
"#,
        )
        .unwrap();

        let mut config = Config::default();
        load_global_config_at(&mut config, &base).unwrap();
        assert!(
            config.commands.contains_key("from_bare"),
            "bare fallback must load when config.toml is absent"
        );
    }
}
