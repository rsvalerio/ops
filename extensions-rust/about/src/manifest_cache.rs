//! Bounded, freshness-checked process cache of parsed workspace manifests.
//!
//! - **Key**: the canonical workspace root, so cwds inside one workspace share
//!   an entry.
//! - **Invalidation**: the root `Cargo.toml` mtime+len is re-stat'ed on every
//!   probe; `ctx.refresh` evicts outright.
//! - **Member-set freeze**: the key covers only the root manifest's bytes, so
//!   resolved members and their canonical paths are frozen for the entry's
//!   lifetime. A long-lived host must call `ctx.refresh` to see member changes.
//!
//! The mutex is held only for a probe or insert, never across IO or parsing,
//! and assumes a single-threaded host. A parallel host needs a sharded map
//! (like [`ops_about::manifest_cache`]) first.
//!
//! Every test that reaches this cache, including via a provider's `provide()`,
//! must carry `#[serial_test::serial(typed_manifest_cache)]`.

use ops_about::lru::BoundedLruCache;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::SystemTime;

use crate::manifest::LoadedManifest;

/// Soft upper bound so a long-running host visiting many workspaces stays
/// bounded; LRU eviction on insert.
pub const MAX_TYPED_MANIFEST_CACHE_ENTRIES: usize = 64;

/// Cache freshness key. The byte length catches two writes inside one tick
/// on second-resolution mtime filesystems (HFS+, FAT, NFS).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ManifestFreshness {
    mtime: SystemTime,
    len: u64,
}

/// One root's parsed manifest and the freshness key it was parsed under.
struct CachedManifest {
    /// `None` means we couldn't stat the file at parse time; the entry is
    /// then trusted unconditionally until `ctx.refresh` evicts it.
    freshness: Option<ManifestFreshness>,
    loaded: LoadedManifest,
}

/// Root → entry map with LRU eviction via [`ops_about::lru::BoundedLruCache`].
pub struct TypedManifestCache {
    cache: BoundedLruCache<PathBuf, CachedManifest, Arc<PathBuf>>,
}

impl TypedManifestCache {
    fn new() -> Self {
        Self { cache: BoundedLruCache::new(MAX_TYPED_MANIFEST_CACHE_ENTRIES) }
    }

    /// The cached manifest if present and fresh; a stale entry is left for the
    /// insert path to overwrite.
    fn probe(&mut self, root: &Path, current: Option<ManifestFreshness>) -> Option<LoadedManifest> {
        // Without a stat on either side, trust the entry until `ctx.refresh`.
        self.cache
            .touch_if(root, |cached| match (cached.freshness, current) {
                (Some(cached), Some(now)) => cached == now,
                _ => true,
            })
            .map(|cached| cached.loaded.clone())
    }

    fn insert(
        &mut self,
        root: &Path,
        freshness: Option<ManifestFreshness>,
        loaded: &LoadedManifest,
    ) {
        self.cache.insert(root.to_path_buf(), CachedManifest { freshness, loaded: loaded.clone() });
    }
}

/// Stat `<workspace_root>/Cargo.toml` for the mtime+len freshness key.
pub fn cargo_toml_freshness(workspace_root: &Path) -> Option<ManifestFreshness> {
    let meta = std::fs::metadata(workspace_root.join("Cargo.toml")).ok()?;
    Some(ManifestFreshness { mtime: meta.modified().ok()?, len: meta.len() })
}

fn typed_manifest_cache() -> &'static Mutex<TypedManifestCache> {
    static CACHE: OnceLock<Mutex<TypedManifestCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(TypedManifestCache::new()))
}

/// Acquire the cache lock; poison panics rather than continuing with a map
/// and LRU queue a panicked holder may have left out of step.
fn lock_typed_manifest_cache(
    cache: &'static Mutex<TypedManifestCache>,
) -> MutexGuard<'static, TypedManifestCache> {
    ops_core::sync::lock(cache, "typed_manifest_cache")
}

/// Drop the cached entry for `root` (`ctx.refresh` semantics).
pub fn evict(root: &Path) {
    let mut guard = lock_typed_manifest_cache(typed_manifest_cache());
    guard.cache.remove(root);
}

/// Probe for a fresh entry under `root`; the caller stats before locking.
pub fn probe(root: &Path, current: Option<ManifestFreshness>) -> Option<LoadedManifest> {
    let mut guard = lock_typed_manifest_cache(typed_manifest_cache());
    guard.probe(root, current)
}

/// Insert (or replace) the entry for `root`, evicting the LRU entry at the cap.
pub fn insert(root: &Path, freshness: Option<ManifestFreshness>, loaded: &LoadedManifest) {
    let mut guard = lock_typed_manifest_cache(typed_manifest_cache());
    guard.insert(root, freshness, loaded);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::load_workspace_manifest;
    use ops_about::lru::VICTIM_QUEUE_SLACK;
    use ops_extension::Context;

    /// Keys are canonical; `/tmp` is a symlink on macOS.
    fn canonical(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).expect("canonicalize tempdir")
    }

    fn cache_len() -> usize {
        lock_typed_manifest_cache(typed_manifest_cache()).cache.len()
    }

    fn clear_cache() {
        lock_typed_manifest_cache(typed_manifest_cache()).cache.clear();
    }

    fn contains(root: &Path) -> bool {
        lock_typed_manifest_cache(typed_manifest_cache()).cache.contains_key(root)
    }

    fn victim_queue_len() -> usize {
        lock_typed_manifest_cache(typed_manifest_cache()).cache.victim_queue_len()
    }

    /// Every hit stamps the victim queue but eviction drains it only at the cap,
    /// so below the cap the queue must compact rather than grow per probe.
    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn repeated_hits_below_cap_keep_the_victim_queue_bounded() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname=\"x\"\nversion=\"0.1.0\"\n")
            .unwrap();
        clear_cache();

        const PROBES: usize = 500;
        let mut ctx = Context::test_context(dir.path().to_path_buf());
        for _ in 0..PROBES {
            let _ = load_workspace_manifest(&mut ctx).expect("load");
        }

        let map_len = cache_len();
        let queue_len = victim_queue_len();
        assert_eq!(map_len, 1, "one root, so one live entry");
        assert!(
            map_len < MAX_TYPED_MANIFEST_CACHE_ENTRIES,
            "the test must stay below the cap or it stops covering the leak"
        );
        // Without compaction this is PROBES == 500 stamps.
        let bound = map_len.saturating_mul(2).saturating_add(VICTIM_QUEUE_SLACK);
        assert!(
            queue_len <= bound,
            "victim queue holds {queue_len} stamps after {PROBES} probes of {map_len} root(s); \
             expected at most {bound} — it is growing with the probe count again"
        );

        clear_cache();
    }

    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn typed_manifest_cache_returns_same_arc_then_invalidates_on_refresh() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname=\"x\"\nversion=\"0.1.0\"\n")
            .unwrap();
        evict(&canonical(dir.path()));

        let mut ctx = Context::test_context(dir.path().to_path_buf());
        let first = load_workspace_manifest(&mut ctx).expect("load1");
        let second = load_workspace_manifest(&mut ctx).expect("load2");
        assert!(first.shares_manifest_with(&second), "second call must reuse cached Arc");

        let mut ctx = ctx.with_refresh();
        let third = load_workspace_manifest(&mut ctx).expect("load3");
        assert!(
            !first.shares_manifest_with(&third),
            "refresh=true must invalidate cache and reparse"
        );

        evict(&canonical(dir.path()));
    }

    /// A `thread_local!` would silently reparse once per worker.
    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn typed_manifest_cache_is_shared_across_threads() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname=\"x\"\nversion=\"0.1.0\"\n")
            .unwrap();
        evict(&canonical(dir.path()));

        let path = dir.path().to_path_buf();
        let path_for_thread = path.clone();
        let primer = std::thread::spawn(move || {
            let mut ctx = Context::test_context(path_for_thread);
            load_workspace_manifest(&mut ctx).expect("primer load")
        });
        let first = primer.join().expect("primer thread");

        let path_for_reader = path.clone();
        let reader = std::thread::spawn(move || {
            let mut ctx = Context::test_context(path_for_reader);
            load_workspace_manifest(&mut ctx).expect("reader load")
        });
        let second = reader.join().expect("reader thread");

        assert!(
            first.shares_manifest_with(&second),
            "cross-thread callers must share the cached Arc"
        );

        evict(&canonical(&path));
    }

    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn cache_is_keyed_by_workspace_root_not_cwd() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("crates/foo/src")).unwrap();
        std::fs::write(
            root.join("crates/foo/Cargo.toml"),
            "[package]\nname=\"foo\"\nversion=\"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();
        clear_cache();

        let mut root_ctx = Context::test_context(root.to_path_buf());
        let from_root = load_workspace_manifest(&mut root_ctx).expect("load from root");

        let mut sub_ctx = Context::test_context(root.join("crates/foo/src"));
        let from_sub = load_workspace_manifest(&mut sub_ctx).expect("load from subdirectory");

        assert!(
            from_root.shares_manifest_with(&from_sub),
            "a subdirectory cwd must hit the root's cache entry"
        );
        assert_eq!(cache_len(), 1, "two cwds inside one workspace must occupy a single cache slot");
        assert!(contains(&canonical(root)), "the key must be the root");

        clear_cache();
    }

    /// Simulates a same-tick rewrite by pinning the cached mtime to the new
    /// file's mtime; only the length differs, so the entry must be rejected.
    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn typed_manifest_cache_invalidates_on_size_change_within_same_mtime_tick() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manifest_path = dir.path().join("Cargo.toml");
        std::fs::write(&manifest_path, "[package]\nname=\"x\"\nversion=\"0.1.0\"\n").unwrap();
        let root = canonical(dir.path());
        evict(&root);

        let mut ctx = Context::test_context(dir.path().to_path_buf());
        let first = load_workspace_manifest(&mut ctx).expect("load1");

        let new_body = "[package]\nname=\"x\"\nversion=\"0.1.0\"\n# trailing comment that bumps len significantly so the freshness comparison can detect the change\n";
        std::fs::write(&manifest_path, new_body).unwrap();
        let new_meta = std::fs::metadata(&manifest_path).unwrap();
        let new_mtime = new_meta.modified().unwrap();

        // Same mtime, pre-write len: the same-second-tick illusion.
        {
            let mut guard = lock_typed_manifest_cache(typed_manifest_cache());
            let entry = guard.cache.get_mut(&root).expect("entry");
            let pre_len = entry.freshness.as_ref().map(|f| f.len).expect("freshness present");
            entry.freshness = Some(ManifestFreshness { mtime: new_mtime, len: pre_len });
            drop(guard);
        }

        let second = load_workspace_manifest(&mut ctx).expect("load2");
        assert!(
            !first.shares_manifest_with(&second),
            "size change inside the same mtime tick must invalidate the cache"
        );

        evict(&root);
    }

    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn typed_manifest_cache_invalidates_on_mtime_change() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manifest_path = dir.path().join("Cargo.toml");
        std::fs::write(&manifest_path, "[package]\nname=\"x\"\nversion=\"0.1.0\"\n").unwrap();
        evict(&canonical(dir.path()));

        let mut ctx = Context::test_context(dir.path().to_path_buf());
        let first = load_workspace_manifest(&mut ctx).expect("load1");

        // Set the mtime explicitly; sleeping past second-resolution mtime is slow
        // and unreliable.
        std::fs::write(&manifest_path, "[package]\nname=\"y\"\nversion=\"0.2.0\"\n").unwrap();
        // The fallback still differs from the cached mtime, which is all we need.
        let bumped = std::time::SystemTime::now()
            .checked_add(std::time::Duration::from_secs(2))
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&manifest_path)
            .expect("open for set_modified")
            .set_modified(bumped)
            .expect("set mtime");

        let second = load_workspace_manifest(&mut ctx).expect("load2");
        assert!(
            !first.shares_manifest_with(&second),
            "mtime change must invalidate cache and reparse"
        );

        evict(&canonical(dir.path()));
    }

    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn typed_manifest_cache_is_bounded() {
        let dir = tempfile::tempdir().expect("tempdir");
        clear_cache();
        for i in 0..(MAX_TYPED_MANIFEST_CACHE_ENTRIES + 10) {
            let cwd = dir.path().join(format!("ws-{i}"));
            std::fs::create_dir_all(&cwd).unwrap();
            std::fs::write(
                cwd.join("Cargo.toml"),
                format!("[package]\nname=\"w{i}\"\nversion=\"0.1.0\"\n"),
            )
            .unwrap();
            let mut ctx = Context::test_context(cwd);
            let _ = load_workspace_manifest(&mut ctx).expect("load");
        }
        let len = cache_len();
        assert!(
            len <= MAX_TYPED_MANIFEST_CACHE_ENTRIES,
            "cache size {len} must stay within MAX_TYPED_MANIFEST_CACHE_ENTRIES = {MAX_TYPED_MANIFEST_CACHE_ENTRIES}"
        );
        clear_cache();
    }

    /// The victim must be the coldest key, not an arbitrary `HashMap` bucket.
    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn typed_manifest_cache_evicts_lru_not_hot_key() {
        let dir = tempfile::tempdir().expect("tempdir");
        clear_cache();

        let mut keys = Vec::with_capacity(MAX_TYPED_MANIFEST_CACHE_ENTRIES);
        for i in 0..MAX_TYPED_MANIFEST_CACHE_ENTRIES {
            let cwd = dir.path().join(format!("ws-{i:03}"));
            std::fs::create_dir_all(&cwd).unwrap();
            std::fs::write(
                cwd.join("Cargo.toml"),
                format!("[package]\nname=\"w{i}\"\nversion=\"0.1.0\"\n"),
            )
            .unwrap();
            let mut ctx = Context::test_context(cwd.clone());
            let _ = load_workspace_manifest(&mut ctx).expect("load");
            keys.push(canonical(&cwd));
        }
        assert_eq!(cache_len(), MAX_TYPED_MANIFEST_CACHE_ENTRIES);

        // Touch the first key so it becomes the most recent.
        let hot = keys[0].clone();
        let mut hot_ctx = Context::test_context(hot.clone());
        let _ = load_workspace_manifest(&mut hot_ctx).expect("hot reload");

        // keys[1] is now the coldest.
        let coldest = keys[1].clone();

        let fresh = dir.path().join("ws-fresh");
        std::fs::create_dir_all(&fresh).unwrap();
        std::fs::write(fresh.join("Cargo.toml"), "[package]\nname=\"fresh\"\nversion=\"0.1.0\"\n")
            .unwrap();
        let mut fresh_ctx = Context::test_context(fresh.clone());
        let _ = load_workspace_manifest(&mut fresh_ctx).expect("fresh load");

        assert_eq!(cache_len(), MAX_TYPED_MANIFEST_CACHE_ENTRIES, "cap must hold after eviction");
        assert!(contains(&hot), "hot key must survive LRU eviction");
        assert!(contains(&canonical(&fresh)), "newly inserted key must remain");
        assert!(
            !contains(&coldest),
            "victim must be the coldest key (LRU), got cache keys: {:?}",
            lock_typed_manifest_cache(typed_manifest_cache()).cache.keys().collect::<Vec<_>>()
        );

        clear_cache();
    }
}
