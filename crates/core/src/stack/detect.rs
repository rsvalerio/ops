//! Filesystem walk that resolves a [`Stack`] from manifest presence.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use strum::IntoEnumIterator;

use super::Stack;

/// Per-process `start -> canonical` cache: canonicalize costs a stat per component, which
/// shows up on deep or network mounts. FIFO-bounded by [`CANONICALIZE_CACHE_CAP`] so a
/// long-lived embedder rotating start paths cannot grow it without bound.
struct CanonicalizeCache {
    map: HashMap<PathBuf, PathBuf>,
    order: VecDeque<PathBuf>,
}

const CANONICALIZE_CACHE_CAP: usize = 64;

static CANONICALIZE_CACHE: OnceLock<Mutex<CanonicalizeCache>> = OnceLock::new();

fn canonicalize_cached(start: &Path) -> PathBuf {
    let cache = CANONICALIZE_CACHE.get_or_init(|| {
        Mutex::new(CanonicalizeCache { map: HashMap::new(), order: VecDeque::new() })
    });
    // Poison propagates: eviction updates `order` and `map` in separate steps.
    if let Some(p) = crate::sync::lock(cache, "canonicalize_cache").map.get(start) {
        return p.clone();
    }
    let resolved = match std::fs::canonicalize(start) {
        Ok(p) => p,
        Err(e) => {
            tracing::debug!(
                path = ?start.display(),
                error = ?e,
                "Stack::detect could not canonicalize start; falling back to lexical walk"
            );
            start.to_path_buf()
        }
    };
    let mut guard = crate::sync::lock(cache, "canonicalize_cache");
    // Another thread may have inserted meanwhile; skipping keeps `order` free of
    // duplicates, which FIFO eviction relies on.
    if guard.map.contains_key(start) {
        return resolved;
    }
    if guard.map.len() >= CANONICALIZE_CACHE_CAP {
        if let Some(oldest) = guard.order.pop_front() {
            guard.map.remove(&oldest);
        }
    }
    let key = start.to_path_buf();
    guard.map.insert(key.clone(), resolved.clone());
    guard.order.push_back(key);
    resolved
}

/// Test seam: whether `start` is cached by [`canonicalize_cached`] (per-path, unaffected
/// by other tests).
#[cfg(test)]
pub(super) fn canonicalize_cache_contains(start: &Path) -> bool {
    CANONICALIZE_CACHE
        .get()
        .is_some_and(|c| crate::sync::lock(c, "canonicalize_cache").map.contains_key(start))
}

/// Test seam: cache size.
#[cfg(test)]
pub(super) fn canonicalize_cache_len() -> usize {
    CANONICALIZE_CACHE.get().map_or(0, |c| crate::sync::lock(c, "canonicalize_cache").map.len())
}

/// Test seam clearing the cache.
#[cfg(test)]
pub(super) fn reset_canonicalize_cache() {
    if let Some(c) = CANONICALIZE_CACHE.get() {
        let mut guard = crate::sync::lock(c, "canonicalize_cache");
        guard.map.clear();
        guard.order.clear();
    }
}

/// Probe a manifest path with `try_exists` so transient errors are
/// logged rather than silently swallowed by `Path::exists`.
pub(super) fn manifest_present(path: &Path) -> bool {
    match path.try_exists() {
        Ok(present) => present,
        Err(err) => {
            // Debug-format so paths with newlines / ANSI escapes cannot forge log records.
            tracing::debug!(
                path = ?path.display(),
                error = ?err,
                "stack manifest probe failed; treating as not present",
            );
            false
        }
    }
}

/// File extensions used for extension-based detection (in addition to exact manifest files).
const fn manifest_extensions(stack: Stack) -> &'static [&'static str] {
    match stack {
        Stack::Terraform => &["tf"],
        _ => &[],
    }
}

/// Whether `stack` has a manifest (exact filename or extension match) in `dir`.
pub(super) fn has_manifest_in_dir(stack: Stack, dir: &Path) -> bool {
    if stack.manifest_files().iter().any(|f| manifest_present(&dir.join(f))) {
        return true;
    }
    let extensions = manifest_extensions(stack);
    if !extensions.is_empty() {
        // An unreadable dir (EACCES) would otherwise silently report "no manifest".
        let entries = match dir.read_dir() {
            Ok(entries) => Some(entries),
            Err(e) => {
                tracing::debug!(
                    parent = ?dir.display(),
                    error = ?e,
                    "stack manifest extension probe: read_dir failed; treating as no manifest here",
                );
                None
            }
        };
        if let Some(entries) = entries {
            for entry in entries {
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        tracing::debug!(
                            parent = ?dir.display(),
                            error = ?e,
                            "stack manifest extension probe: read_dir entry failed; skipping",
                        );
                        continue;
                    }
                };
                if let Some(ext) = entry.path().extension() {
                    if extensions.iter().any(|e| ext == *e) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// The cache stays bounded at [`CANONICALIZE_CACHE_CAP`] with FIFO eviction.
#[test]
#[serial_test::serial(canonicalize_cache)]
fn canonicalize_cache_is_bounded_with_fifo_eviction() {
    reset_canonicalize_cache();
    let cap = CANONICALIZE_CACHE_CAP;
    // Non-existent paths: canonicalize fails and the raw path is cached.
    for i in 0..(cap * 2) {
        let start = PathBuf::from(format!("/synthetic/canonicalize/bound/{i}"));
        let _ = canonicalize_cached(&start);
    }
    assert!(
        canonicalize_cache_len() <= cap,
        "cache must stay clamped to CANONICALIZE_CACHE_CAP under churn (got {})",
        canonicalize_cache_len()
    );
    reset_canonicalize_cache();
}

/// Walk ancestors of `start` looking for a manifest match, from the canonical path so a
/// symlinked cwd cannot reach a sibling project's manifests through lexical `..`.
pub(super) fn detect(start: &Path) -> Option<Stack> {
    let mut current = canonicalize_cached(start);
    // Priority is `Stack` declaration order; `Generic` has no manifest.
    for _ in 0..Stack::MAX_DETECT_DEPTH {
        if let Some(stack) = Stack::iter()
            .filter(|s| !s.manifest_files().is_empty())
            .find(|s| has_manifest_in_dir(*s, &current))
        {
            return Some(stack);
        }
        if !current.pop() {
            return None;
        }
    }
    None
}
