//! Bounded process cache of `cwd → resolved workspace root`.
//!
//! Keyed by the cwd as given, un-canonicalised: canonicalising the key would
//! reintroduce the syscall this cache removes. Only successful resolutions are
//! stored, so a `NotFound` stays re-checkable; `ctx.refresh` re-resolves.
//! Assumes a single-threaded host, like [`crate::manifest_cache`].

use ops_about::lru::BoundedLruCache;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Soft upper bound on memoized cwds; bounds a pathological host rather than
/// a realistic working set.
pub const MAX_WORKSPACE_ROOT_CACHE_ENTRIES: usize = 64;

/// Cwd→root memoization; queue keys share the entry's `Arc`.
struct WorkspaceRootCache {
    cache: BoundedLruCache<PathBuf, Arc<PathBuf>, Arc<PathBuf>>,
}

impl WorkspaceRootCache {
    fn new() -> Self {
        Self { cache: BoundedLruCache::new(MAX_WORKSPACE_ROOT_CACHE_ENTRIES) }
    }

    fn probe(&mut self, cwd: &Path) -> Option<Arc<PathBuf>> {
        self.cache.touch(cwd).cloned()
    }

    fn insert(&mut self, cwd: &Path, root: &Arc<PathBuf>) {
        self.cache.insert(cwd.to_path_buf(), Arc::clone(root));
    }
}

fn workspace_root_cache() -> &'static Mutex<WorkspaceRootCache> {
    static CACHE: OnceLock<Mutex<WorkspaceRootCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(WorkspaceRootCache::new()))
}

/// Acquire the cache lock; poison panics, since a panicked holder may have
/// left the cache mid-update.
fn lock() -> std::sync::MutexGuard<'static, WorkspaceRootCache> {
    ops_core::sync::lock(workspace_root_cache(), "workspace root cache")
}

/// The memoized workspace root for `cwd`, if one has been resolved.
pub fn probe(cwd: &Path) -> Option<Arc<PathBuf>> {
    lock().probe(cwd)
}

/// Memoize `root` for `cwd`, evicting the LRU entry at the cap.
pub fn insert(cwd: &Path, root: &Arc<PathBuf>) {
    lock().insert(cwd, root);
}

/// Drop the memoized root for `cwd`, if any.
#[cfg(test)]
pub fn evict(cwd: &Path) {
    lock().cache.remove(cwd);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_about::lru::VICTIM_QUEUE_SLACK;

    fn clear_cache() {
        lock().cache.clear();
    }

    fn cache_len() -> usize {
        lock().cache.len()
    }

    fn victim_queue_len() -> usize {
        lock().cache.victim_queue_len()
    }

    fn root_of(name: &str) -> Arc<PathBuf> {
        Arc::new(PathBuf::from(format!("/ws/{name}")))
    }

    // Holding both keys excludes `load_workspace_manifest`'s tests, which also
    // populate this cache and would break the exact-count assertions.

    #[serial_test::serial(typed_manifest_cache, workspace_root_cache)]
    #[test]
    fn probe_returns_the_memoized_root() {
        clear_cache();
        let cwd = Path::new("/ws/alpha/crates/foo");
        assert!(probe(cwd).is_none(), "cold cache must miss");

        let root = root_of("alpha");
        insert(cwd, &root);

        let hit = probe(cwd).expect("warm cache must hit");
        assert!(
            Arc::ptr_eq(&hit, &root),
            "the hit must share the memoized allocation, not clone the path"
        );
        assert!(probe(Path::new("/ws/beta/crates/foo")).is_none(), "an unrelated cwd must not hit");
        clear_cache();
    }

    /// The `ctx.refresh` path: the re-walk may land on a different root.
    #[serial_test::serial(typed_manifest_cache, workspace_root_cache)]
    #[test]
    fn insert_replaces_an_existing_entry() {
        clear_cache();
        let cwd = Path::new("/ws/alpha/crates/foo");
        insert(cwd, &root_of("alpha"));
        insert(cwd, &root_of("alpha/crates/foo"));

        assert_eq!(cache_len(), 1, "re-insert must not add an entry");
        assert_eq!(
            probe(cwd).as_deref(),
            Some(&PathBuf::from("/ws/alpha/crates/foo")),
            "re-insert must replace the memoized root"
        );
        clear_cache();
    }

    #[serial_test::serial(typed_manifest_cache, workspace_root_cache)]
    #[test]
    fn cap_evicts_the_least_recently_used_cwd() {
        clear_cache();
        let hot = PathBuf::from("/ws/hot");
        insert(&hot, &root_of("hot"));

        for i in 0..MAX_WORKSPACE_ROOT_CACHE_ENTRIES {
            // Keep `hot` the most-recently-used entry throughout.
            assert!(probe(&hot).is_some(), "hot entry must survive iteration {i}");
            insert(&PathBuf::from(format!("/ws/cold-{i}")), &root_of("cold"));
        }

        assert_eq!(cache_len(), MAX_WORKSPACE_ROOT_CACHE_ENTRIES, "the cap must hold");
        assert!(probe(&hot).is_some(), "LRU eviction must spare the repeatedly touched cwd");
        assert!(
            probe(Path::new("/ws/cold-0")).is_none(),
            "the least-recently-used cwd must be the evicted one"
        );
        clear_cache();
    }

    /// Every CLI run stays below the cap, so hit-path stamps must not leak.
    #[serial_test::serial(typed_manifest_cache, workspace_root_cache)]
    #[test]
    fn victim_queue_stays_bounded_below_the_cap() {
        clear_cache();
        let cwd = PathBuf::from("/ws/alpha/crates/foo");
        insert(&cwd, &root_of("alpha"));
        for _ in 0..500 {
            assert!(probe(&cwd).is_some());
        }
        let bound = cache_len().saturating_mul(2).saturating_add(VICTIM_QUEUE_SLACK);
        assert!(
            victim_queue_len() <= bound,
            "victim queue must compact instead of growing per hit: {}",
            victim_queue_len()
        );
        clear_cache();
    }

    #[serial_test::serial(typed_manifest_cache, workspace_root_cache)]
    #[test]
    fn evict_drops_only_the_named_cwd() {
        clear_cache();
        let kept = PathBuf::from("/ws/kept");
        let dropped = PathBuf::from("/ws/dropped");
        insert(&kept, &root_of("kept"));
        insert(&dropped, &root_of("dropped"));

        evict(&dropped);

        assert!(probe(&kept).is_some(), "unrelated entry must survive");
        assert!(probe(&dropped).is_none(), "named entry must be gone");
        clear_cache();
    }
}
