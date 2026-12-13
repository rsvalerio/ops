//! Shared LRU primitives for manifest-style caches: a monotonic access tick,
//! an `O(log n)` victim queue with lazy invalidation, and [`BoundedLruCache`],
//! the single eviction policy every about cache uses.

use std::borrow::Borrow;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};

/// Strictly-increasing per-process access tick; the smallest live tick is the LRU.
///
/// `Relaxed` suffices: callers only need distinct increasing stamps under their own lock.
#[must_use = "stamp the returned tick on the entry; calling again yields a different tick"]
pub fn next_lru_tick() -> u64 {
    static LRU_TICK: AtomicU64 = AtomicU64::new(0);
    LRU_TICK.fetch_add(1, Ordering::Relaxed)
}

/// Min-heap of `(last_accessed_tick, key)` pairs with lazy invalidation: hits
/// push a fresh stamp and eviction skips stale heads.
pub struct LruVictimQueue<K: Ord> {
    heap: BinaryHeap<Reverse<(u64, K)>>,
}

impl<K: Ord> Default for LruVictimQueue<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Ord> LruVictimQueue<K> {
    /// An empty victim queue.
    #[must_use = "store the returned queue; each call allocates a fresh, empty one"]
    pub const fn new() -> Self {
        Self { heap: BinaryHeap::new() }
    }

    /// Drop every queued entry.
    pub fn clear(&mut self) {
        self.heap.clear();
    }

    /// Stamp a fresh `(tick, key)` access; pair with [`Self::retain_fresh`] (off
    /// [`Self::len`]) or the heap grows without bound below the cap.
    pub fn push(&mut self, tick: u64, key: K) {
        self.heap.push(Reverse((tick, key)));
    }

    /// Number of queued stamps, stale ones included (memory footprint, not live count).
    #[must_use = "use the returned count; it includes stale stamps, not just live entries"]
    pub fn len(&self) -> usize {
        self.heap.len()
    }

    /// Whether the queue holds no stamps at all, stale ones included.
    #[must_use = "branch on the verdict; it reflects the heap, not the live entry count"]
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// Drop every stamp `is_fresh` rejects; `O(n)`, so run it on a growth threshold.
    pub fn retain_fresh<F>(&mut self, mut is_fresh: F)
    where
        F: FnMut(&K, u64) -> bool,
    {
        let mut stamps = std::mem::take(&mut self.heap).into_vec();
        stamps.retain(|Reverse((tick, key))| is_fresh(key, *tick));
        self.heap = BinaryHeap::from(stamps);
    }

    /// Pop the least-recently-used key, skipping stamps `is_fresh(&key, tick)`
    /// rejects (entries re-stamped on a later access).
    pub fn pop_lru<F>(&mut self, mut is_fresh: F) -> Option<K>
    where
        F: FnMut(&K, u64) -> bool,
    {
        while let Some(Reverse((tick, key))) = self.heap.pop() {
            if is_fresh(&key, tick) {
                return Some(key);
            }
        }
        None
    }
}

/// Slack added to every [`BoundedLruCache`]'s queue-compaction threshold, so a
/// single-key cache does not compact on every other access.
pub const VICTIM_QUEUE_SLACK: usize = 16;

/// One live cache entry plus its LRU bookkeeping.
struct BoundedEntry<V, Q> {
    value: V,
    last_accessed: u64,
    /// Shared key form, so a hit-path restamp is an `Arc` bump, not an allocation.
    queue_key: Q,
}

/// A bounded LRU cache; for allocation-heavy `K` make the queue key `Q` the shared
/// form (`Arc<PathBuf>`) so a hit-path restamp is an atomic bump, not a clone.
pub struct BoundedLruCache<K, V, Q = K>
where
    K: Eq + Hash,
    Q: Ord,
{
    map: HashMap<K, BoundedEntry<V, Q>>,
    victim_queue: LruVictimQueue<Q>,
    cap: usize,
}

impl<K, V, Q> BoundedLruCache<K, V, Q>
where
    K: Eq + Hash + Clone,
    Q: Ord + Clone + Borrow<K> + From<K>,
{
    /// An empty cache holding at most `cap` live entries, evicting the LRU on overflow.
    #[must_use = "store the returned cache; each call allocates a fresh, empty one"]
    pub fn new(cap: usize) -> Self {
        Self { map: HashMap::new(), victim_queue: LruVictimQueue::new(), cap }
    }

    /// The soft cap this cache was built with.
    #[must_use = "read the returned cap; the call does not resize the cache"]
    pub const fn cap(&self) -> usize {
        self.cap
    }

    /// Number of live entries (the map, not the victim queue).
    #[must_use = "use the returned count; it counts live entries, not queued stamps"]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether the cache holds no live entries.
    #[must_use = "branch on the verdict; it reflects live entries, not queued stamps"]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Live keys, in map order (diagnostics).
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }

    /// Live values, in map order (diagnostics).
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.map.values().map(|entry| &entry.value)
    }

    /// Whether `key` has a live entry. Does not stamp an access.
    #[must_use = "branch on the verdict; the probe stamps no access, so discarding it is a no-op"]
    pub fn contains_key<QL>(&self, key: &QL) -> bool
    where
        K: Borrow<QL>,
        QL: Hash + Eq + ?Sized,
    {
        self.map.contains_key(key)
    }

    /// The value for `key`, without stamping an access.
    #[must_use = "read the returned value; the lookup stamps no access, so discarding it is a no-op"]
    pub fn get<QL>(&self, key: &QL) -> Option<&V>
    where
        K: Borrow<QL>,
        QL: Hash + Eq + ?Sized,
    {
        self.map.get(key).map(|entry| &entry.value)
    }

    /// Mutable access to the value for `key`, without stamping an access.
    pub fn get_mut<QL>(&mut self, key: &QL) -> Option<&mut V>
    where
        K: Borrow<QL>,
        QL: Hash + Eq + ?Sized,
    {
        self.map.get_mut(key).map(|entry| &mut entry.value)
    }

    /// Whether a queued stamp's tick still matches its entry's.
    fn stamp_is_fresh(map: &HashMap<K, BoundedEntry<V, Q>>, key: &Q, tick: u64) -> bool {
        map.get(key.borrow()).is_some_and(|entry| entry.last_accessed == tick)
    }

    /// Push a stamp, compacting past `2 * live + VICTIM_QUEUE_SLACK`. Must run *after*
    /// the map reflects the access, or compaction drops the stamp just pushed.
    fn push_stamp(&mut self, queue_key: Q, tick: u64) {
        self.victim_queue.push(tick, queue_key);
        let threshold = self.map.len().saturating_mul(2).saturating_add(VICTIM_QUEUE_SLACK);
        if self.victim_queue.len() > threshold {
            let map = &self.map;
            self.victim_queue.retain_fresh(|key, tick| Self::stamp_is_fresh(map, key, tick));
        }
    }

    /// Look `key` up and, when `accept` approves the value, stamp it most-recently-used;
    /// a rejected value returns `None` unstamped, for the insert path to overwrite.
    pub fn touch_if<QL>(&mut self, key: &QL, accept: impl FnOnce(&V) -> bool) -> Option<&V>
    where
        K: Borrow<QL>,
        QL: Hash + Eq + ?Sized,
    {
        // Scope the mutable borrow so it ends before `push_stamp`.
        let (queue_key, tick) = {
            let entry = self.map.get_mut(key)?;
            if !accept(&entry.value) {
                return None;
            }
            let tick = next_lru_tick();
            entry.last_accessed = tick;
            (Q::clone(&entry.queue_key), tick)
        };
        self.push_stamp(queue_key, tick);
        self.map.get(key).map(|entry| &entry.value)
    }

    /// [`Self::touch_if`] with an always-accepting check.
    pub fn touch<QL>(&mut self, key: &QL) -> Option<&V>
    where
        K: Borrow<QL>,
        QL: Hash + Eq + ?Sized,
    {
        self.touch_if(key, |_| true)
    }

    /// Drop the LRU entry `can_evict` accepts and return its queue key; pinned entries
    /// keep their tick, and `None` leaves the cache over cap by at most the pinned count.
    pub fn evict_lru_where(&mut self, can_evict: impl Fn(&V) -> bool) -> Option<Q> {
        let Self { map, victim_queue, .. } = self;
        let mut pinned: Vec<(u64, Q)> = Vec::new();
        let victim = loop {
            let Some(candidate) =
                victim_queue.pop_lru(|key, tick| Self::stamp_is_fresh(map, key, tick))
            else {
                break None;
            };
            // A fresh stamp's tick *is* the entry's `last_accessed`, so the
            // pinned re-push keeps the entry exactly as evictable as before.
            let pinned_tick = map
                .get(candidate.borrow())
                .filter(|entry| !can_evict(&entry.value))
                .map(|entry| entry.last_accessed);
            match pinned_tick {
                Some(original_tick) => pinned.push((original_tick, candidate)),
                None => break Some(candidate),
            }
        };
        if let Some(victim) = victim.as_ref() {
            map.remove(victim.borrow());
        }
        for (tick, key) in pinned {
            victim_queue.push(tick, key);
        }
        victim
    }

    /// Insert or replace `key`'s entry, evicting the LRU first when a *new* key
    /// would exceed the cap; replacing never evicts.
    pub fn insert(&mut self, key: K, value: V) {
        self.insert_filtered(key, value, |_| true);
    }

    /// [`Self::insert`] where only values `can_evict` accepts are eviction
    /// candidates; returns the evicted queue key, if any.
    pub fn insert_filtered(
        &mut self,
        key: K,
        value: V,
        can_evict: impl Fn(&V) -> bool,
    ) -> Option<Q> {
        let victim = if !self.map.contains_key(&key) && self.map.len() >= self.cap {
            self.evict_lru_where(can_evict)
        } else {
            None
        };
        let queue_key = Q::from(key.clone());
        let tick = next_lru_tick();
        self.map.insert(
            key,
            BoundedEntry { value, last_accessed: tick, queue_key: Q::clone(&queue_key) },
        );
        self.push_stamp(queue_key, tick);
        victim
    }

    /// Drop `key`'s entry; compaction and eviction skip its stale stamps.
    pub fn remove<QL>(&mut self, key: &QL) -> Option<V>
    where
        K: Borrow<QL>,
        QL: Hash + Eq + ?Sized,
    {
        self.map.remove(key).map(|entry| entry.value)
    }

    /// Drop every entry and every stamp (test resets).
    pub fn clear(&mut self) {
        self.map.clear();
        self.victim_queue.clear();
    }

    /// Number of queued stamps, stale ones included.
    #[must_use = "use the returned count; it includes stale stamps, not just live entries"]
    pub fn victim_queue_len(&self) -> usize {
        self.victim_queue.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_strictly_increase() {
        let a = next_lru_tick();
        let b = next_lru_tick();
        let c = next_lru_tick();
        assert!(a < b && b < c);
    }

    #[test]
    fn lru_pop_returns_smallest_fresh_tick() {
        let mut q = LruVictimQueue::<&'static str>::new();
        q.push(10, "a");
        q.push(5, "b");
        q.push(7, "c");
        let first = q.pop_lru(|_, _| true);
        assert_eq!(first, Some("b"));
        let second = q.pop_lru(|_, _| true);
        assert_eq!(second, Some("c"));
    }

    #[test]
    fn lru_skips_stale_heads() {
        let mut q = LruVictimQueue::<&'static str>::new();
        q.push(1, "a");
        q.push(3, "b");
        q.push(5, "a"); // refreshed: the (1,"a") head is now stale.
                        // Caller's authoritative state: a@5, b@3.
        let popped = q.pop_lru(|k, t| match *k {
            "a" => t == 5,
            "b" => t == 3,
            _ => false,
        });
        assert_eq!(popped, Some("b"), "smallest fresh tick wins, stale skipped");
    }

    #[test]
    fn retain_fresh_drops_stale_stamps_and_preserves_order() {
        let mut q = LruVictimQueue::<&'static str>::new();
        // Three keys, each re-stamped twice: six pushes, three live stamps.
        for (tick, key) in [(1, "a"), (2, "b"), (3, "c"), (4, "b"), (5, "a"), (6, "c")] {
            q.push(tick, key);
        }
        assert_eq!(q.len(), 6);

        // Authoritative state: a@5, b@4, c@6.
        let live = |k: &&'static str, t: u64| matches!((*k, t), ("a", 5) | ("b", 4) | ("c", 6));
        q.retain_fresh(live);
        assert_eq!(q.len(), 3, "one stamp per live key survives compaction");
        assert!(!q.is_empty());

        // Min-heap order still holds after the rebuild: b@4, a@5, c@6.
        assert_eq!(q.pop_lru(live), Some("b"));
        assert_eq!(q.pop_lru(live), Some("a"));
        assert_eq!(q.pop_lru(live), Some("c"));
        assert!(q.is_empty());
    }

    #[test]
    fn retain_fresh_can_empty_the_queue() {
        let mut q = LruVictimQueue::<&'static str>::new();
        q.push(1, "a");
        q.push(2, "b");
        q.retain_fresh(|_, _| false);
        assert!(q.is_empty());
        assert_eq!(q.len(), 0);
    }

    #[test]
    fn lru_returns_none_when_all_stale() {
        let mut q = LruVictimQueue::<&'static str>::new();
        q.push(1, "a");
        q.push(2, "b");
        let popped = q.pop_lru(|_, _| false);
        assert!(popped.is_none());
    }

    mod bounded_cache {
        use super::super::{BoundedLruCache, VICTIM_QUEUE_SLACK};

        #[test]
        fn cap_evicts_the_least_recently_used_key() {
            let mut cache = BoundedLruCache::<&'static str, u8>::new(3);
            cache.insert("a", 1);
            cache.insert("b", 2);
            cache.insert("c", 3);
            assert_eq!(cache.len(), 3);

            // Touch `a`: the LRU victim must now be `b`, never the hot key.
            assert_eq!(cache.touch(&"a"), Some(&1));
            cache.insert("d", 4);

            assert_eq!(cache.len(), 3, "the cap must hold");
            assert!(cache.contains_key(&"a"), "hot key must survive eviction");
            assert!(cache.contains_key(&"d"), "newly inserted key must remain");
            assert!(!cache.contains_key(&"b"), "the coldest key must be the victim");
        }

        /// Hit-stamping must not leak stamps while the map sits below its cap.
        #[test]
        fn victim_queue_stays_bounded_below_the_cap() {
            let mut cache = BoundedLruCache::<u32, u8>::new(64);
            cache.insert(1, 1);
            for _ in 0..500 {
                assert!(cache.touch(&1).is_some());
            }
            let bound = cache.len().saturating_mul(2).saturating_add(VICTIM_QUEUE_SLACK);
            assert!(
                cache.victim_queue_len() <= bound,
                "victim queue holds {} stamps after 500 hits on one key; expected at most {bound}",
                cache.victim_queue_len()
            );
        }

        #[test]
        fn touch_if_rejects_without_restamping() {
            let mut cache = BoundedLruCache::<&'static str, bool>::new(2);
            cache.insert("stale", false);
            assert_eq!(
                cache.touch_if(&"stale", |fresh| *fresh),
                None,
                "a rejected value must not be served or restamped"
            );
            cache.insert("stale", true);
            assert_eq!(
                cache.touch_if(&"stale", |fresh| *fresh),
                Some(&true),
                "the replacement must be servable"
            );
        }

        #[test]
        fn remove_leaves_no_phantom_victim() {
            let mut cache = BoundedLruCache::<&'static str, u8>::new(2);
            cache.insert("gone", 1);
            cache.insert("kept", 2);
            assert_eq!(cache.remove(&"gone"), Some(1));
            // The stale `gone` stamp must be skipped, not evict the live `kept`.
            cache.insert("x", 3);
            assert!(cache.touch(&"kept").is_some());
            cache.insert("y", 4);
            assert!(cache.contains_key(&"kept"));
            assert!(cache.contains_key(&"y"));
            assert!(!cache.contains_key(&"x"), "the coldest live key is the victim");
        }
    }
}
