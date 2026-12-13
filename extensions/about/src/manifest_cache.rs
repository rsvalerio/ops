//! Shared process-local cache for raw manifest text, handing out a shared `Arc<str>`.
//!
//! Residency is capped at [`CACHE_MAX_ENTRIES`] with LRU eviction via
//! [`crate::lru::BoundedLruCache`]. There is no TTL and no mtime check: correct for a
//! one-command CLI process, while long-running hosts must call
//! [`ArcTextCache::invalidate`] when they see a manifest change. Tests construct a local
//! [`ArcTextCache`] so poisoning and ordering do not bleed between tests.

use crate::lru::BoundedLruCache;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Per-key slot. Its own `OnceLock` lets distinct paths read in parallel with the outer
/// mutex released; a `None` payload caches a missing manifest too.
type CacheSlot = Arc<OnceLock<Option<Arc<str>>>>;

/// Entry map plus its LRU victim queue; eviction candidacy is `is_evictable`.
type CacheMap = BoundedLruCache<PathBuf, CacheSlot>;

/// Whether `slot` may be evicted: only once its read has completed.
///
/// Evicting an in-flight entry would make the next reader insert a second slot and re-read,
/// breaking `Arc::ptr_eq` dedup. The cache may briefly exceed its cap instead.
fn is_evictable(slot: &CacheSlot) -> bool {
    slot.get().is_some()
}

/// Hard cap on cached manifests; far above one CLI run, it bounds long-running embedders.
pub const CACHE_MAX_ENTRIES: usize = 1024;

/// Process-local cache mapping `<root>/<filename>` → `Arc<str>` of the raw file text.
pub struct ArcTextCache {
    filename: &'static str,
    cache: OnceLock<Mutex<CacheMap>>,
}

impl ArcTextCache {
    /// Create a new cache that reads `<root>/<filename>`; `filename` also labels logs and panics.
    #[must_use = "keep the returned cache; a dropped one loses its memoised manifests"]
    pub const fn new(filename: &'static str) -> Self {
        Self { filename, cache: OnceLock::new() }
    }

    /// Read `<root>/<self.filename>` once per process per `root`; `None` when missing or
    /// unreadable.
    pub fn read(&self, root: &Path) -> Option<Arc<str>> {
        let cache = self.cache.get_or_init(|| Mutex::new(BoundedLruCache::new(CACHE_MAX_ENTRIES)));
        let path = root.join(self.filename);
        // Hold the outer mutex only to get-or-insert the per-key slot; the read runs outside it.
        // Poison propagates: `insert_filtered` updates map and queue in separate steps, so a
        // panicked holder can leave them out of step.
        let entry_slot: CacheSlot = {
            let mut guard = ops_core::sync::lock(cache, self.filename);
            // `map_or_else` would not borrow-check: the miss branch needs `&mut guard`.
            #[allow(clippy::option_if_let_else)]
            if let Some(slot) = guard.touch(&path) {
                // `touch` bumps the LRU tick so hot manifests survive eviction.
                Arc::clone(slot)
            } else {
                insert_slot(&mut guard, &path, self.filename)
            }
        };
        // OnceLock runs the read once per slot, so all callers share one `Arc`.
        entry_slot
            .get_or_init(|| {
                crate::manifest_io::read_optional_text(&path, root, self.filename)
                    .map(Arc::<str>::from)
            })
            .clone()
    }

    /// Drop any cached text for `<root>/<self.filename>`, so the next [`Self::read`] re-reads it.
    ///
    /// Returns `true` when an entry was removed. Existing `Arc`s are unaffected; the next reader
    /// gets a fresh, non-`ptr_eq` one.
    pub fn invalidate(&self, root: &Path) -> bool {
        let Some(cache) = self.cache.get() else {
            return false;
        };
        let path = root.join(self.filename);
        let mut guard = ops_core::sync::lock(cache, self.filename);
        guard.remove(&path).is_some()
    }

    /// Return the underlying mutex if it has been initialised (test-only hook).
    #[cfg(any(test, feature = "test-support"))]
    pub fn raw_mutex(&self) -> Option<&Mutex<CacheMap>> {
        self.cache.get()
    }
}

/// Insert a fresh slot for `path` on a miss, evicting the LRU evictable entry at the cap.
/// The caller initialises the slot after releasing the outer mutex.
fn insert_slot(map: &mut CacheMap, path: &Path, filename: &'static str) -> CacheSlot {
    let slot: CacheSlot = Arc::new(OnceLock::new());
    if let Some(victim) = map.insert_filtered(path.to_path_buf(), Arc::clone(&slot), is_evictable) {
        tracing::debug!(
            filename,
            cap = CACHE_MAX_ENTRIES,
            victim = ?victim.display(),
            "manifest cache reached cap; evicting LRU entry"
        );
    }
    debug_assert!(
        map.len() <= CACHE_MAX_ENTRIES || map.values().any(|slot| slot.get().is_none()),
        "manifest cache exceeded cap of {CACHE_MAX_ENTRIES} with no in-flight entry pinning it"
    );
    slot
}

/// Per-process accessor returning the cached text for `<root>/<filename>`.
///
/// Keyed by `&'static str` filename, so every consumer of a filename shares one cache.
#[must_use = "read through the returned cache handle; it is the process-wide instance"]
pub fn for_filename(filename: &'static str) -> &'static ArcTextCache {
    use std::collections::HashMap as StdHashMap;
    static REGISTRY: OnceLock<Mutex<StdHashMap<&'static str, &'static ArcTextCache>>> =
        OnceLock::new();
    let registry = REGISTRY.get_or_init(|| Mutex::new(StdHashMap::new()));
    let mut guard = ops_core::sync::lock(registry, "manifest cache registry");
    if let Some(cache) = guard.get(filename) {
        return cache;
    }
    // Intentional leak: a dynamically registered `static`, bounded by the number of stacks.
    let leaked: &'static ArcTextCache = Box::leak(Box::new(ArcTextCache::new(filename)));
    guard.insert(filename, leaked);
    leaked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lru::VICTIM_QUEUE_SLACK;

    #[test]
    fn second_call_returns_same_arc() {
        let cache = ArcTextCache::new("manifest.txt");
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("manifest.txt"), "hello").unwrap();
        let a = cache.read(dir.path()).unwrap();
        let b = cache.read(dir.path()).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
    }

    /// Eviction must not reclaim a slot whose `OnceLock` is still being initialised.
    /// Driven through `CacheMap` directly, since the window is racy to hold open with real IO.
    #[test]
    fn eviction_skips_in_flight_entry_and_keeps_it_evictable_after_init() {
        let mut cache: CacheMap = BoundedLruCache::new(CACHE_MAX_ENTRIES);

        let in_flight = PathBuf::from("/in-flight/manifest.txt");
        let settled = PathBuf::from("/settled/manifest.txt");

        // Inserted first, so it is the natural LRU victim.
        let in_flight_slot: CacheSlot = Arc::new(OnceLock::new());
        cache.insert(in_flight.clone(), Arc::clone(&in_flight_slot));

        let settled_slot: CacheSlot = Arc::new(OnceLock::new());
        let _ = settled_slot.set(Some(Arc::<str>::from("done")));
        cache.insert(settled.clone(), settled_slot);

        assert_eq!(cache.evict_lru_where(is_evictable), Some(settled));
        assert!(
            cache.contains_key(&in_flight),
            "in-flight entry must stay pinned so same-path readers share its slot"
        );

        // Nothing else is evictable while the read is still pending.
        assert_eq!(cache.evict_lru_where(is_evictable), None);
        assert!(cache.contains_key(&in_flight));

        // Once initialised, the pin lifts and the entry is a normal victim again.
        let _ = in_flight_slot.set(Some(Arc::<str>::from("now here")));
        assert_eq!(cache.evict_lru_where(is_evictable), Some(in_flight));
        assert_eq!(cache.len(), 0);
    }

    /// Below the cap only compaction drains the victim queue; it must stay proportional to
    /// the live entry count, not the read count.
    #[test]
    fn repeated_reads_below_cap_keep_the_victim_queue_bounded() {
        let cache = ArcTextCache::new("manifest.txt");
        let dir = tempfile::tempdir().unwrap();

        const ROOTS: usize = 3;
        const PASSES: usize = 500;

        let mut roots: Vec<PathBuf> = Vec::with_capacity(ROOTS);
        for i in 0..ROOTS {
            let root = dir.path().join(format!("root-{i}"));
            std::fs::create_dir(&root).unwrap();
            std::fs::write(root.join("manifest.txt"), format!("body-{i}")).unwrap();
            roots.push(root);
        }

        for _ in 0..PASSES {
            for root in &roots {
                let _ = cache.read(root).expect("manifest present");
            }
        }

        let mutex = cache.raw_mutex().expect("initialised by the reads above");
        let guard = mutex.lock().expect("cache mutex not poisoned");
        let map_len = guard.len();
        let queue_len = guard.victim_queue_len();
        drop(guard);

        assert_eq!(map_len, ROOTS, "no eviction should have happened below cap");
        assert!(
            map_len < CACHE_MAX_ENTRIES,
            "the test must stay below the cap or it stops covering the leak"
        );
        // Without compaction this would be ROOTS * PASSES == 1500 stamps.
        let bound = map_len * 2 + VICTIM_QUEUE_SLACK;
        assert!(
            queue_len <= bound,
            "victim queue holds {queue_len} stamps after {} reads of {map_len} roots; \
             expected at most {bound} — it is growing with the read count again",
            ROOTS * PASSES
        );
    }

    /// `invalidate` forces a re-read and reports whether anything was dropped.
    #[test]
    fn invalidate_forces_a_reread_of_edited_text() {
        let cache = ArcTextCache::new("manifest.txt");
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("manifest.txt");
        std::fs::write(&manifest, "before").unwrap();

        let first = cache.read(dir.path()).expect("manifest present");
        assert_eq!(&*first, "before");

        // Without invalidation the edit is invisible (no TTL).
        std::fs::write(&manifest, "after").unwrap();
        let stale = cache.read(dir.path()).expect("manifest present");
        assert!(Arc::ptr_eq(&first, &stale), "no TTL: the old Arc is reused");

        assert!(cache.invalidate(dir.path()), "an entry was cached");
        let fresh = cache.read(dir.path()).expect("manifest present");
        assert_eq!(&*fresh, "after");
        assert!(!Arc::ptr_eq(&first, &fresh), "invalidation must re-read");

        let other = tempfile::tempdir().unwrap();
        assert!(!cache.invalidate(other.path()));
    }

    /// `invalidate` before the cache's `OnceLock` has ever been initialised
    /// must not force the allocation — it has nothing to drop.
    #[test]
    fn invalidate_on_a_cold_cache_is_a_noop() {
        let cache = ArcTextCache::new("manifest.txt");
        let dir = tempfile::tempdir().unwrap();
        assert!(!cache.invalidate(dir.path()));
        assert!(cache.raw_mutex().is_none(), "a cold invalidate must not initialise the cache");
    }

    #[test]
    fn missing_file_returns_none() {
        let cache = ArcTextCache::new("manifest.txt");
        let dir = tempfile::tempdir().unwrap();
        assert!(cache.read(dir.path()).is_none());
    }

    /// Concurrent first readers of one path must all get a `ptr_eq` Arc.
    #[test]
    fn concurrent_first_reads_return_same_arc() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("manifest.txt"), "racing").unwrap();
        let cache = Arc::new(ArcTextCache::new("manifest.txt"));
        let root: Arc<PathBuf> = Arc::new(dir.path().to_path_buf());
        let barrier = Arc::new(std::sync::Barrier::new(8));
        // Spawn every thread before joining any, or the barrier deadlocks.
        #[allow(clippy::needless_collect)]
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let cache = Arc::clone(&cache);
                let root = Arc::clone(&root);
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    cache.read(root.as_path()).expect("text present")
                })
            })
            .collect();
        let arcs: Vec<Arc<str>> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        let first = &arcs[0];
        for (i, other) in arcs.iter().enumerate().skip(1) {
            assert!(
                Arc::ptr_eq(first, other),
                "thread {i} returned a distinct Arc — racing readers broke the dedup contract"
            );
        }
    }

    /// At the cap, eviction drops the LRU entry, not the whole map.
    #[test]
    fn cap_eviction_drops_lru_not_whole_map() {
        let cache = ArcTextCache::new("manifest.txt");
        let dir = tempfile::tempdir().unwrap();

        let mut roots: Vec<PathBuf> = Vec::with_capacity(CACHE_MAX_ENTRIES);
        for i in 0..CACHE_MAX_ENTRIES {
            let root = dir.path().join(format!("root-{i}"));
            std::fs::create_dir(&root).unwrap();
            std::fs::write(root.join("manifest.txt"), format!("body-{i}")).unwrap();
            let arc = cache.read(&root).expect("warm read");
            assert!(arc.contains(&format!("body-{i}")));
            roots.push(root);
        }

        // Bump root 0 to most-recently-used; root 1 is now the LRU victim.
        let touched = cache.read(&roots[0]).expect("re-read warm root");
        let touched_ptr = Arc::as_ptr(&touched);
        drop(touched);

        let fresh = dir.path().join("fresh");
        std::fs::create_dir(&fresh).unwrap();
        std::fs::write(fresh.join("manifest.txt"), "fresh-body").unwrap();
        let _ = cache.read(&fresh).expect("fresh read");

        // root 0 must still be cached as the same Arc — pin the LRU contract.
        let after = cache.read(&roots[0]).expect("root 0 still cached");
        assert_eq!(
            Arc::as_ptr(&after),
            touched_ptr,
            "LRU eviction must keep recently-touched root 0 cached; \
             a full-flush regression would re-read the file and yield a new Arc"
        );

        let mutex = cache.raw_mutex().expect("initialised");
        let guard = mutex.lock().expect("cache mutex not poisoned");
        let cached_len = guard.len();
        // Release the mutex before asserting so a failing assert does not hold it.
        drop(guard);
        assert!(
            cached_len <= CACHE_MAX_ENTRIES,
            "cache size {cached_len} exceeds cap {CACHE_MAX_ENTRIES}"
        );
    }

    /// Distinct uncached paths must not serialise on the outer cache mutex. No wall-clock
    /// assertion: a deadlock shows as `join` never returning.
    #[test]
    fn concurrent_distinct_path_reads_do_not_block_each_other() {
        let cache = Arc::new(ArcTextCache::new("manifest.txt"));
        let dir = tempfile::tempdir().unwrap();
        let root_a = dir.path().join("a");
        let root_b = dir.path().join("b");
        std::fs::create_dir(&root_a).unwrap();
        std::fs::create_dir(&root_b).unwrap();
        let big = "x".repeat(64 * 1024);
        std::fs::write(root_a.join("manifest.txt"), &big).unwrap();
        std::fs::write(root_b.join("manifest.txt"), &big).unwrap();

        let barrier = Arc::new(std::sync::Barrier::new(2));
        let runs: u32 = 200;

        let h_a = {
            let cache = Arc::clone(&cache);
            let root = root_a.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                for _ in 0..runs {
                    let _ = cache.read(&root).expect("text present");
                }
            })
        };
        let h_b = {
            let cache = Arc::clone(&cache);
            let root = root_b.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                for _ in 0..runs {
                    let _ = cache.read(&root).expect("text present");
                }
            })
        };

        h_a.join().expect("reader thread a must not panic");
        h_b.join().expect("reader thread b must not panic");

        // Warm reads must observe the same Arc per path.
        let a1 = cache.read(&root_a).unwrap();
        let a2 = cache.read(&root_a).unwrap();
        assert!(Arc::ptr_eq(&a1, &a2));
        let b1 = cache.read(&root_b).unwrap();
        let b2 = cache.read(&root_b).unwrap();
        assert!(Arc::ptr_eq(&b1, &b2));

        // And distinct paths must yield distinct Arcs.
        assert!(!Arc::ptr_eq(&a1, &b1));
    }

    /// A panic while holding the cache lock propagates to the next reader, naming the manifest.
    #[test]
    fn poisoned_cache_lock_is_propagated() {
        let cache = ArcTextCache::new("manifest.txt");
        // Initialise the OnceLock so the poisoning thread can take the inner mutex.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("manifest.txt"), "warmup").unwrap();
        let _ = cache.read(dir.path());

        let mutex = cache.raw_mutex().expect("initialised above");
        let joined = std::thread::scope(|s| {
            s.spawn(|| {
                let _g = mutex.lock().expect("uncontended");
                panic!("simulated provider panic while holding the cache lock");
            })
            .join()
        });
        assert!(joined.is_err(), "spawned thread should have panicked");
        assert!(mutex.is_poisoned(), "lock must now be poisoned");

        for (op, outcome) in [
            ("read", std::panic::catch_unwind(|| cache.read(dir.path()).is_some())),
            ("invalidate", std::panic::catch_unwind(|| cache.invalidate(dir.path()))),
        ] {
            let err = outcome.expect_err("a poisoned lock must not be recovered");
            let msg = err.downcast_ref::<String>().map_or_default(String::as_str);
            assert!(msg.contains("manifest.txt"), "{op}: panic must name the manifest, got: {msg}");
        }
        assert!(mutex.is_poisoned(), "poison must not be cleared");
    }
}
