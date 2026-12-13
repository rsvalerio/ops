//! Variable expansion for command specs.
//!
//! Expands `$VAR`, `${VAR}`, `${VAR:-default}`, and `~` in strings using
//! built-in variables and environment fallback via `shellexpand`.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// A non-recoverable variable expansion failure, such as a non-UTF-8 env value.
///
/// Strict callers propagate it so a literal `${VAR}` never reaches argv, cwd or env.
#[derive(Debug, Clone)]
pub struct ExpandError {
    pub var_name: String,
    pub cause: std::env::VarError,
}

impl fmt::Display for ExpandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "variable expansion failed for `${}`: {}", self.var_name, self.cause)
    }
}

impl std::error::Error for ExpandError {
    // Expose the `VarError` so `{:#}` and `Error::source` can walk the chain.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}

/// Built-in variables available for expansion in command specs.
///
/// Lookup order: builtins, then `std::env::var()`. A missing variable stays
/// literal (`shellexpand` semantics) and `${VAR:-default}` still resolves; a
/// genuine `VarError` (e.g. `NotUnicode`) is logged, not treated as missing.
#[derive(Debug, Clone)]
pub struct Variables {
    builtins: HashMap<&'static str, Arc<str>>,
    /// When `Some`, every [`Variables::try_expand`] fails with this error; set by
    /// [`Variables::poisoned`].
    poison: Option<ExpandError>,
}

/// Cached absolute path of the running `ops` binary, the `OPS_BIN` builtin.
///
/// Lets a `.ops.toml` re-invoke *this* binary instead of resolving `ops` through
/// `PATH`, where a stale copy or shim could substitute another version. As a
/// builtin it shadows any ambient `OPS_BIN`, like `OPS_ROOT`.
static OPS_BIN_CACHE: OnceLock<Arc<str>> = OnceLock::new();

/// Infallible: [`crate::config::current_ops_program`] falls back to `"ops"`.
fn cached_ops_bin_arc() -> Arc<str> {
    if let Some(arc) = OPS_BIN_CACHE.get() {
        return Arc::clone(arc);
    }
    let arc: Arc<str> = Arc::from(crate::config::current_ops_program());
    // A concurrent caller may win the race; both computed the same
    // value, so either is correct.
    Arc::clone(OPS_BIN_CACHE.get_or_init(|| arc))
}

/// Cached `std::env::temp_dir()` rendering, as `Arc<str>` so `from_env` clones in O(1).
///
/// Populated on the first `Variables::from_env` call and never refreshed: a later
/// `set_var("TMPDIR", ...)` is invisible. Only a validated UTF-8 rendering is
/// stored, so one non-UTF-8 lookup cannot poison the cache.
static TMPDIR_DISPLAY: std::sync::OnceLock<Arc<str>> = std::sync::OnceLock::new();

#[cfg(test)]
thread_local! {
    /// Test-only override for the temporary directory consulted by
    /// [`cached_tmpdir_arc`]. Thread-local so parallel tests do not see each
    /// other's synthetic `TMPDIR`; it bypasses [`TMPDIR_DISPLAY`] in both directions.
    static TMPDIR_OVERRIDE: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// Render the process temporary directory, refusing to lossy-render a non-UTF-8 path.
///
/// # Errors
///
/// An [`ExpandError`] carrying `VarError::NotUnicode` for a non-Unicode path.
fn cached_tmpdir_arc() -> Result<Arc<str>, ExpandError> {
    #[cfg(test)]
    if let Some(dir) = TMPDIR_OVERRIDE.with(|o| o.borrow().clone()) {
        return tmpdir_arc_from(&dir);
    }
    if let Some(arc) = TMPDIR_DISPLAY.get() {
        return Ok(Arc::clone(arc));
    }
    let arc = tmpdir_arc_from(&std::env::temp_dir())?;
    // Only a validated rendering reaches the cache; a racing caller computed the same value.
    Ok(Arc::clone(TMPDIR_DISPLAY.get_or_init(|| arc)))
}

/// Pure renderer behind [`cached_tmpdir_arc`], testable without the process cache.
fn tmpdir_arc_from(dir: &Path) -> Result<Arc<str>, ExpandError> {
    dir.to_str().map(Arc::<str>::from).ok_or_else(|| ExpandError {
        var_name: "TMPDIR".to_string(),
        cause: std::env::VarError::NotUnicode(dir.as_os_str().to_owned()),
    })
}

/// Installs a [`TMPDIR_OVERRIDE`] for this thread and clears it on drop, so a
/// panicking assertion cannot leak it into the next test.
#[cfg(test)]
struct TmpdirOverrideGuard;

#[cfg(test)]
impl TmpdirOverrideGuard {
    fn set(dir: PathBuf) -> Self {
        TMPDIR_OVERRIDE.with(|o| *o.borrow_mut() = Some(dir));
        Self
    }
}

#[cfg(test)]
impl Drop for TmpdirOverrideGuard {
    fn drop(&mut self) {
        TMPDIR_OVERRIDE.with(|o| *o.borrow_mut() = None);
    }
}

/// Per-root cache of the rendered `OPS_ROOT`, so repeat `from_env` calls clone an `Arc`.
///
/// A map rather than an LRU-of-1 so parallel callers with different roots do not
/// evict each other; FIFO-bounded by [`OPS_ROOT_CACHE_CAP`].
struct OpsRootCache {
    map: HashMap<PathBuf, Arc<str>>,
    order: VecDeque<PathBuf>,
}

/// Maximum number of distinct workspace roots cached before evicting the oldest.
pub(crate) const OPS_ROOT_CACHE_CAP: usize = 64;

fn ops_root_cache() -> &'static Mutex<OpsRootCache> {
    static CACHE: std::sync::OnceLock<Mutex<OpsRootCache>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(OpsRootCache { map: HashMap::new(), order: VecDeque::new() }))
}

/// Resolve the `OPS_ROOT` `Arc<str>` for a workspace root.
///
/// Keys are also installed in canonical form, so equivalent paths (relative,
/// symlinked) share one rendering; a path that cannot be canonicalised keys raw.
fn cached_ops_root_arc(ops_root: &Path) -> Result<Arc<str>, ExpandError> {
    // The hit path probes by raw `&Path` so it never pays `realpath(2)`;
    // canonicalize runs only on a miss.
    let cache = ops_root_cache();
    // Poison propagates: the miss path updates `map` and `order` in several
    // steps, so a panic mid-update leaves them torn.
    let guard = crate::sync::lock(cache, "ops_root_cache");
    if let Some(arc) = guard.map.get(ops_root) {
        return Ok(Arc::clone(arc));
    }
    drop(guard);
    // Counted right before the syscall, which the hit path must avoid.
    #[cfg(test)]
    record_canonicalize_call(ops_root);
    let canonical = std::fs::canonicalize(ops_root).ok();
    let key: &Path = canonical.as_deref().unwrap_or(ops_root);
    // Refuse a non-UTF-8 root rather than lossy-render U+FFFD into argv/cwd/env.
    let rendered = key.to_str().ok_or_else(|| ExpandError {
        var_name: "OPS_ROOT".to_string(),
        cause: std::env::VarError::NotUnicode(key.as_os_str().to_owned()),
    })?;
    let mut guard = crate::sync::lock(cache, "ops_root_cache");
    // Another thread may have filled the raw key during the syscall window.
    if let Some(existing) = guard.map.get(ops_root) {
        return Ok(Arc::clone(existing));
    }
    // Reuse an existing canonical entry so a real + symlink pair shares one `Arc`.
    let arc = guard.map.get(key).map_or_else(|| Arc::<str>::from(rendered), Arc::clone);
    if guard.map.len() >= OPS_ROOT_CACHE_CAP {
        if let Some(oldest) = guard.order.pop_front() {
            guard.map.remove(&oldest);
        }
    }
    let raw_owned = ops_root.to_path_buf();
    guard.map.insert(raw_owned.clone(), Arc::clone(&arc));
    guard.order.push_back(raw_owned);
    // Also install the canonical key so a canonical caller hits without re-canonicalising.
    let canon_owned = key.to_path_buf();
    if canon_owned != ops_root && !guard.map.contains_key(&canon_owned) {
        if guard.map.len() >= OPS_ROOT_CACHE_CAP {
            if let Some(oldest) = guard.order.pop_front() {
                guard.map.remove(&oldest);
            }
        }
        guard.map.insert(canon_owned.clone(), Arc::clone(&arc));
        guard.order.push_back(canon_owned);
    }
    drop(guard);
    Ok(arc)
}

#[cfg(test)]
pub(crate) fn ops_root_cache_len() -> usize {
    // Panics naming this seam, so a sibling-panic flake is visible as such.
    let cache = ops_root_cache();
    crate::sync::lock(cache, "ops_root_cache").map.len()
}

#[cfg(test)]
pub(crate) fn reset_ops_root_cache() {
    let cache = ops_root_cache();
    let mut guard = crate::sync::lock(cache, "ops_root_cache");
    guard.map.clear();
    guard.order.clear();
}

/// Counts `std::fs::canonicalize` calls issued by [`cached_ops_root_arc`].
///
/// Counting proves the warm-path contract deterministically where timing flakes
/// under load. Keyed per path so parallel tests only see their own root.
#[cfg(test)]
fn canonicalize_calls() -> &'static Mutex<std::collections::HashMap<PathBuf, usize>> {
    static CALLS: OnceLock<Mutex<std::collections::HashMap<PathBuf, usize>>> = OnceLock::new();
    CALLS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

#[cfg(test)]
fn record_canonicalize_call(path: &Path) {
    crate::sync::lock(canonicalize_calls(), "canonicalize_calls")
        .entry(path.to_path_buf())
        .and_modify(|n| *n = n.saturating_add(1))
        .or_insert(1);
}

#[cfg(test)]
pub(crate) fn canonicalize_call_count(path: &Path) -> usize {
    crate::sync::lock(canonicalize_calls(), "canonicalize_calls").get(path).copied().unwrap_or(0)
}

/// Maximum number of distinct `var_name` entries [`expand_warn_seen`] holds
/// before FIFO eviction, so a stream of distinct names cannot grow it unbounded.
pub(crate) const EXPAND_WARN_SEEN_CAP: usize = 256;

/// Names for which [`Variables::expand`] already printed a user-facing warning,
/// so a bad variable does not flood stderr; `tracing::warn!` still fires every time.
/// Bounded by [`EXPAND_WARN_SEEN_CAP`]; losing an entry only repeats a warning.
struct ExpandWarnSeen {
    set: HashSet<String>,
    order: VecDeque<String>,
}

impl ExpandWarnSeen {
    fn new() -> Self {
        Self { set: HashSet::new(), order: VecDeque::new() }
    }

    /// Insert `var_name`, evicting the oldest at capacity; `true` when newly inserted.
    fn insert(&mut self, var_name: &str) -> bool {
        if self.set.contains(var_name) {
            return false;
        }
        if self.set.len() >= EXPAND_WARN_SEEN_CAP {
            if let Some(oldest) = self.order.pop_front() {
                self.set.remove(&oldest);
            }
        }
        self.set.insert(var_name.to_string());
        self.order.push_back(var_name.to_string());
        true
    }
}

fn expand_warn_seen() -> &'static Mutex<ExpandWarnSeen> {
    static SET: OnceLock<Mutex<ExpandWarnSeen>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(ExpandWarnSeen::new()))
}

/// `true` the first time `var_name` fails in this process. Poison propagates:
/// `insert` updates `set` and `order` in several steps.
fn mark_expand_warn_emitted(var_name: &str) -> bool {
    let cache = expand_warn_seen();
    let mut seen = crate::sync::lock(cache, "expand_warn_seen");
    seen.insert(var_name)
}

#[cfg(test)]
pub(crate) fn expand_warn_seen_count() -> usize {
    // Panics naming this seam, so a sibling-panic flake is visible as such.
    let cache = expand_warn_seen();
    crate::sync::lock(cache, "expand_warn_seen").set.len()
}

#[cfg(test)]
pub(crate) fn reset_expand_warn_seen() {
    let cache = expand_warn_seen();
    let mut seen = crate::sync::lock(cache, "expand_warn_seen");
    seen.set.clear();
    seen.order.clear();
}

impl Variables {
    /// Construct a `Variables` that fails **every** expansion with `err`.
    ///
    /// The fallback for construction sites that cannot return a `Result`. An
    /// empty-builtins fallback would not fail closed: `shellexpand` leaves undefined
    /// references literal and an ambient `OPS_ROOT` would resolve from the env.
    #[must_use]
    pub fn poisoned(err: ExpandError) -> Self {
        Self { builtins: HashMap::new(), poison: Some(err) }
    }

    /// Build from environment and workspace root.
    ///
    /// `TMPDIR` and `OPS_BIN` are cached once per process; set `TMPDIR` before the
    /// first call if a test needs a specific value.
    ///
    /// # Errors
    ///
    /// An [`ExpandError`] carrying `VarError::NotUnicode` if `ops_root` or
    /// `TMPDIR` is not valid Unicode.
    pub fn from_env(ops_root: &Path) -> Result<Self, ExpandError> {
        let mut builtins: HashMap<&'static str, Arc<str>> = HashMap::with_capacity(3);
        builtins.insert("OPS_ROOT", cached_ops_root_arc(ops_root)?);
        builtins.insert("OPS_BIN", cached_ops_bin_arc());
        builtins.insert("TMPDIR", cached_tmpdir_arc()?);
        Ok(Self { builtins, poison: None })
    }

    /// Expand `$VAR`, `${VAR}`, `${VAR:-default}`, and `~` in the input string.
    ///
    /// Lossy: on error it warns and returns the input unchanged. Paths that put the
    /// result into argv, cwd or env must use [`Self::try_expand`].
    pub fn expand<'a>(&'a self, input: &'a str) -> Cow<'a, str> {
        match self.try_expand(input) {
            Ok(out) => out,
            Err(err) => {
                tracing::warn!(
                    var = %err.var_name,
                    cause = %err.cause,
                    "variable expansion failed; passing input through unchanged"
                );
                // The default log level hides the tracing line, so warn once per variable on
                // the user-facing channel.
                if mark_expand_warn_emitted(&err.var_name) {
                    crate::ui::warn(format!(
                        "variable expansion failed for `${}`: {} — passing input \
                         through unchanged",
                        err.var_name, err.cause
                    ));
                }
                Cow::Borrowed(input)
            }
        }
    }

    /// Strict variant of [`Self::expand`] for argv, cwd and env values.
    ///
    /// # Errors
    ///
    /// An [`ExpandError`] when a referenced variable is not valid Unicode, or always
    /// when built by [`Self::poisoned`]. An undefined variable is not an error: it
    /// stays literal, and erroring would break the indistinguishable `:-` form.
    pub fn try_expand<'a>(&'a self, input: &'a str) -> Result<Cow<'a, str>, ExpandError> {
        // No builtin lookup and no env fallback that could resolve an ambient `$OPS_ROOT`.
        if let Some(err) = &self.poison {
            return Err(err.clone());
        }
        let home_dir = || -> Option<String> {
            crate::paths::home_dir().as_deref().and_then(std::path::Path::to_str).map(String::from)
        };

        // Builtins borrow from `self`; env values are inherently owned.
        let lookup = |var: &str| -> Result<Option<Cow<'_, str>>, std::env::VarError> {
            if let Some(val) = self.builtins.get(var) {
                return Ok(Some(Cow::Borrowed(val.as_ref())));
            }
            match std::env::var(var) {
                Ok(val) => Ok(Some(Cow::Owned(val))),
                Err(std::env::VarError::NotPresent) => Ok(None),
                Err(e) => Err(e),
            }
        };

        shellexpand::full_with_context(input, home_dir, lookup)
            .map_err(|err| ExpandError { var_name: err.var_name, cause: err.cause })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_vars() -> Variables {
        Variables::from_env(&PathBuf::from("/test/project"))
            .expect("UTF-8 test path; from_env must succeed")
    }

    #[test]
    fn expands_ops_root() {
        let vars = test_vars();
        assert_eq!(vars.expand("$OPS_ROOT/src"), "/test/project/src");
    }

    #[test]
    fn expands_ops_root_braced() {
        let vars = test_vars();
        assert_eq!(vars.expand("${OPS_ROOT}/src"), "/test/project/src");
    }

    #[test]
    fn expands_tilde() {
        let vars = test_vars();
        let result = vars.expand("~/config");
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap();
        assert_eq!(result, format!("{home}/config"));
    }

    #[test]
    fn expands_home_var() {
        let vars = test_vars();
        let result = vars.expand("$HOME/.config");
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap();
        assert_eq!(result, format!("{home}/.config"));
    }

    #[test]
    #[serial_test::serial(ops_root_cache)]
    fn from_env_reuses_cached_ops_root_arc() {
        let root = PathBuf::from("/test/project/lru-pinned");
        let v1 = Variables::from_env(&root).expect("UTF-8 path");
        let v2 = Variables::from_env(&root).expect("UTF-8 path");
        let a = v1.builtins.get("OPS_ROOT").expect("OPS_ROOT populated");
        let b = v2.builtins.get("OPS_ROOT").expect("OPS_ROOT populated");
        assert!(
            Arc::ptr_eq(a, b),
            "OPS_ROOT must be the same Arc across from_env calls with the same root"
        );
    }

    /// `Arc::ptr_eq`, since value equality would pass even if every call re-rendered.
    #[test]
    fn from_env_reuses_cached_tmpdir_arc() {
        let v1 = test_vars();
        let v2 = test_vars();
        let a = v1.builtins.get("TMPDIR").expect("TMPDIR populated");
        let b = v2.builtins.get("TMPDIR").expect("TMPDIR populated");
        assert!(Arc::ptr_eq(a, b), "TMPDIR must be the same Arc across from_env calls");
    }

    #[test]
    fn ops_bin_expands_to_the_running_binary() {
        let vars = test_vars();
        let expected = crate::config::current_ops_program();
        assert_eq!(vars.expand("${OPS_BIN}"), expected);
        assert_eq!(vars.expand("$OPS_BIN"), expected);
    }

    #[test]
    #[serial_test::serial]
    fn ops_bin_shadows_ambient_environment() {
        // Save and restore so the process-global window is invisible to other tests.
        let saved = std::env::var("OPS_BIN").ok();
        // SAFETY: test-only mutation, serialised by `#[serial]` and restored before
        // any assertion.
        unsafe {
            std::env::set_var("OPS_BIN", "/nonexistent/ops-shim");
        }
        let vars = test_vars();
        let expanded = vars.expand("${OPS_BIN}");
        // Restore before asserting so a panic does not leak state.
        // SAFETY: same test-only window as the swap above.
        unsafe {
            match saved {
                Some(v) => std::env::set_var("OPS_BIN", v),
                None => std::env::remove_var("OPS_BIN"),
            }
        }
        assert_eq!(
            expanded,
            crate::config::current_ops_program(),
            "ambient OPS_BIN must be shadowed by the builtin"
        );
    }

    #[test]
    #[serial_test::serial]
    fn tmpdir_swap_after_from_env_is_not_observed() {
        // Populate the cache (idempotent if already initialised).
        let v_before = test_vars();
        let cached = v_before.builtins.get("TMPDIR").expect("TMPDIR populated").clone();

        // Swap to a real directory: `set_var` is process-global and concurrent
        // non-serial tests calling `tempfile::tempdir()` would fail on a missing path.
        // Created before the swap, so it lands under the original TMPDIR.
        let swap_dir = tempfile::tempdir().expect("tempdir for the TMPDIR swap target");
        let prev = std::env::var_os("TMPDIR");
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe {
            std::env::set_var("TMPDIR", swap_dir.path());
        }

        let v_after = test_vars();
        let observed = v_after.builtins.get("TMPDIR").expect("TMPDIR populated");

        // Restore TMPDIR before asserting so a panic does not leak state.
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe {
            match prev {
                Some(val) => std::env::set_var("TMPDIR", val),
                None => std::env::remove_var("TMPDIR"),
            }
        }

        assert!(
            Arc::ptr_eq(&cached, observed),
            "post-init TMPDIR swap must not be observed: cache contract is process-lifetime"
        );
    }

    #[test]
    fn expands_tmpdir() {
        let vars = test_vars();
        let result = vars.expand("$TMPDIR/ops-test");
        let tmpdir = std::env::temp_dir().display().to_string();
        assert_eq!(result, format!("{tmpdir}/ops-test"));
    }

    #[test]
    fn expands_user() {
        let vars = test_vars();
        let result = vars.expand("$USER");
        if let Ok(user) = std::env::var("USER") {
            assert_eq!(result, user);
        }
    }

    #[test]
    fn expands_pwd() {
        let vars = test_vars();
        let result = vars.expand("$PWD");
        if let Ok(pwd) = std::env::var("PWD") {
            assert_eq!(result, pwd);
        }
    }

    #[test]
    fn no_expansion_for_plain_string() {
        let vars = test_vars();
        let input = "just a plain string";
        let result = vars.expand(input);
        assert_eq!(result, input);
        assert!(matches!(result, Cow::Borrowed(_)));
    }

    #[test]
    fn unknown_var_passes_through() {
        let vars = test_vars();
        // Use a var name extremely unlikely to exist in env
        let input = "$__OPS_NONEXISTENT_TEST_VAR_12345__";
        let result = vars.expand(input);
        assert_eq!(result, input);
    }

    /// Uses a deterministically removed var; breaks if `shellexpand` starts
    /// substituting empty strings for `Ok(None)`.
    #[test]
    #[serial_test::serial]
    fn missing_env_var_passes_through_unchanged() {
        let key = "OPS_TEST_DEFINITELY_UNSET_VAR";
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe { std::env::remove_var(key) };
        let vars = test_vars();
        let input = format!("${key}");
        let result = vars.expand(&input);
        assert_eq!(result.as_ref(), input, "missing env var must pass through");
    }

    /// `VarError::NotUnicode` is not "missing": lossy `expand` warns and passes through.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn non_utf8_env_var_passes_through_after_logging() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let key = "OPS_TEST_NON_UTF8_VAR";
        let bad: OsString = OsString::from_vec(vec![0xff, 0xfe, 0xfd]);
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe {
            std::env::set_var(key, &bad);
        }
        let vars = test_vars();
        let input = format!("${key}");
        let result = vars.expand(&input);
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe {
            std::env::remove_var(key);
        }
        assert_eq!(result.as_ref(), input, "non-UTF-8 env value must fall back to original input");
    }

    /// Warn on the user channel once per distinct variable, not per failure.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn expand_warn_emits_once_per_distinct_var() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        super::reset_expand_warn_seen();
        assert_eq!(super::expand_warn_seen_count(), 0, "precondition");

        let key_a = "OPS_TEST_TASK1224_VAR_A";
        let key_b = "OPS_TEST_TASK1224_VAR_B";
        let bad: OsString = OsString::from_vec(vec![0xff, 0xfe, 0xfd]);
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe {
            std::env::set_var(key_a, &bad);
            std::env::set_var(key_b, &bad);
        }

        let vars = test_vars();
        let _ = vars.expand(&format!("${key_a}"));
        let _ = vars.expand(&format!("${key_a}/extra"));
        assert_eq!(
            super::expand_warn_seen_count(),
            1,
            "repeated failures on the same var must dedupe"
        );

        let _ = vars.expand(&format!("${key_b}"));
        assert_eq!(super::expand_warn_seen_count(), 2, "distinct var must surface a new ui::warn");

        // SAFETY: test-only guard via #[serial] attribute.
        unsafe {
            std::env::remove_var(key_a);
            std::env::remove_var(key_b);
        }
        super::reset_expand_warn_seen();
    }

    #[test]
    #[serial_test::serial(ops_root_cache)]
    fn ops_root_cache_is_bounded_with_fifo_eviction() {
        super::reset_ops_root_cache();
        let cap = super::OPS_ROOT_CACHE_CAP;
        // Non-existent paths so canonicalize fails and the raw path is the key.
        for i in 0..(cap * 2) {
            let root = PathBuf::from(format!("/synthetic/cache/bound/{i}"));
            let _ = Variables::from_env(&root).expect("UTF-8 path");
        }
        assert!(
            super::ops_root_cache_len() <= cap,
            "cache must stay clamped to OPS_ROOT_CACHE_CAP under churn (got {})",
            super::ops_root_cache_len()
        );
        super::reset_ops_root_cache();
    }

    #[test]
    #[serial_test::serial(ops_root_cache)]
    fn ops_root_cache_hit_path_reuses_arc() {
        super::reset_ops_root_cache();
        let root = PathBuf::from("/synthetic/cache/hit/pin");
        let warm = Variables::from_env(&root).expect("UTF-8 path");
        let warm_arc = warm.builtins.get("OPS_ROOT").expect("OPS_ROOT populated").clone();
        for _ in 0..1024 {
            let v = Variables::from_env(&root).expect("UTF-8 path");
            let got = v.builtins.get("OPS_ROOT").expect("OPS_ROOT populated");
            assert!(Arc::ptr_eq(got, &warm_arc), "OPS_ROOT Arc must be reused on cache hits");
        }
        super::reset_ops_root_cache();
    }

    /// A non-existent path makes canonicalize fail, so the raw `&Path` feeds `to_str()`.
    #[cfg(unix)]
    #[test]
    fn from_env_rejects_non_utf8_workspace_root() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        // 0xff never appears in valid UTF-8.
        let bytes: &[u8] = b"/tmp/non-utf8-task-1462-\xff/root";
        let bad: PathBuf = PathBuf::from(OsStr::from_bytes(bytes));

        let err = Variables::from_env(&bad).expect_err("non-UTF-8 root must error");
        assert_eq!(err.var_name, "OPS_ROOT");
        assert!(
            matches!(err.cause, std::env::VarError::NotUnicode(_)),
            "expected VarError::NotUnicode, got {:?}",
            err.cause
        );
    }

    /// Counts the syscall rather than timing it, which flaked under CI load.
    #[test]
    #[serial_test::serial(ops_root_cache)]
    fn from_env_hit_path_avoids_canonicalize_syscall() {
        super::reset_ops_root_cache();
        let root = PathBuf::from("/synthetic/task-1465/no-canonicalize-on-hit");

        let _ = Variables::from_env(&root).expect("UTF-8 path; first call installs cache");

        // Count only the warm calls: the miss above legitimately canonicalises.
        let before = super::canonicalize_call_count(&root);
        for _ in 0..1_000 {
            let _ = Variables::from_env(&root).expect("UTF-8 path");
        }
        let after = super::canonicalize_call_count(&root);
        assert_eq!(
            after,
            before,
            "1000 warm `from_env` calls must not reach canonicalize; \
             saw {} syscall(s) — the hit path regressed to canonicalising \
             before the cache probe",
            after - before
        );

        super::reset_ops_root_cache();
    }

    /// A root derived twice (relative and absolute) must not render two ways.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial(ops_root_cache)]
    fn ops_root_cache_collapses_equivalent_paths() {
        super::reset_ops_root_cache();
        let dir = tempfile::tempdir().expect("tempdir");
        let real = dir.path().to_path_buf();
        let link = dir.path().with_extension("link");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");

        let v_real = Variables::from_env(&real).expect("UTF-8 path");
        let v_link = Variables::from_env(&link).expect("UTF-8 path");
        let a = v_real.builtins.get("OPS_ROOT").expect("OPS_ROOT populated");
        let b = v_link.builtins.get("OPS_ROOT").expect("OPS_ROOT populated");
        assert!(
            Arc::ptr_eq(a, b),
            "equivalent paths (real + symlink) must collapse to one Arc<str>"
        );

        let _ = std::fs::remove_file(&link);
        super::reset_ops_root_cache();
    }

    #[test]
    #[serial_test::serial]
    fn expand_warn_seen_is_bounded_with_fifo_eviction() {
        super::reset_expand_warn_seen();
        let cap = super::EXPAND_WARN_SEEN_CAP;
        for i in 0..(cap * 2) {
            let name = format!("ADVERSARIAL_VAR_{i}");
            let first = super::mark_expand_warn_emitted(&name);
            assert!(first, "first sighting of `{name}` must mark as new");
        }
        assert_eq!(
            super::expand_warn_seen_count(),
            cap,
            "set size must be clamped to the documented cap"
        );

        // The first name was evicted, so it warns again.
        let first_name = "ADVERSARIAL_VAR_0";
        let re_marked = super::mark_expand_warn_emitted(first_name);
        assert!(re_marked, "evicted name must re-mark as new on next sighting (FIFO eviction)");

        let recent_name = format!("ADVERSARIAL_VAR_{}", cap * 2 - 1);
        let recent_dedupe = super::mark_expand_warn_emitted(&recent_name);
        assert!(!recent_dedupe, "recent name must still dedupe within the capacity window");

        super::reset_expand_warn_seen();
    }

    /// Realistic workloads must never evict.
    const _: () = assert!(
        super::EXPAND_WARN_SEEN_CAP >= 64,
        "documented floor (TASK-1444): cap must accommodate realistic workloads"
    );

    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn try_expand_fails_loudly_on_non_utf8_env_var() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let key = "OPS_TEST_NON_UTF8_TRY_EXPAND";
        let bad: OsString = OsString::from_vec(vec![0xff, 0xfe, 0xfd]);
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe { std::env::set_var(key, &bad) };
        let vars = test_vars();
        let input = format!("${key}");
        let outcome = vars.try_expand(&input);
        // SAFETY: test-only guard via #[serial] attribute.
        unsafe { std::env::remove_var(key) };
        let err = outcome.expect_err("non-UTF-8 env var must fail strict expansion");
        assert_eq!(err.var_name, key);
        assert!(
            matches!(err.cause, std::env::VarError::NotUnicode(_)),
            "ExpandError must carry the typed VarError cause: {:?}",
            err.cause
        );
        let src = std::error::Error::source(&err).expect("source chain present");
        assert!(src.is::<std::env::VarError>(), "source should be VarError");
    }

    #[test]
    fn try_expand_propagates_value_for_known_var() {
        let vars = test_vars();
        let result = vars.try_expand("$OPS_ROOT/src").expect("known var must succeed");
        assert_eq!(result, "/test/project/src");
    }

    #[test]
    fn default_value_syntax() {
        let vars = test_vars();
        let result = vars.expand("${__OPS_NONEXISTENT_TEST_VAR__:-fallback}");
        assert_eq!(result, "fallback");
    }

    #[test]
    fn multiple_vars_in_one_string() {
        let vars = test_vars();
        let result = vars.expand("$OPS_ROOT and $TMPDIR");
        let tmpdir = std::env::temp_dir().display().to_string();
        assert_eq!(result, format!("/test/project and {tmpdir}"));
    }

    #[test]
    fn from_env_amortises_tmpdir() {
        let root = PathBuf::from("/bench/root");
        let warm = Variables::from_env(&root).expect("UTF-8 path");
        let warm_tmpdir = warm.builtins.get("TMPDIR").expect("TMPDIR populated").clone();
        // `Arc::ptr_eq`: value equality would pass even if every call re-rendered.
        for _ in 0..1000 {
            let v = Variables::from_env(&root).expect("UTF-8 path");
            let got = v.builtins.get("TMPDIR").expect("TMPDIR populated");
            assert!(
                Arc::ptr_eq(got, &warm_tmpdir),
                "TMPDIR Arc must be reused across from_env calls (OnceLock cache)"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn from_env_rejects_non_utf8_tmpdir() {
        use std::os::unix::ffi::OsStringExt as _;

        // 0xff is not a valid UTF-8 lead byte: a legal Unix path with no `&str` form.
        let bad = PathBuf::from(std::ffi::OsString::from_vec(b"/tmp/\xff-not-utf8".to_vec()));
        let _guard = TmpdirOverrideGuard::set(bad);
        let err = Variables::from_env(&PathBuf::from("/test/project"))
            .expect_err("non-UTF-8 TMPDIR must be refused");
        assert_eq!(err.var_name, "TMPDIR");
        assert!(
            matches!(err.cause, std::env::VarError::NotUnicode(_)),
            "expected VarError::NotUnicode, got {:?}",
            err.cause
        );
    }

    /// A refused rendering must not be cached for later valid callers.
    #[cfg(unix)]
    #[test]
    fn non_utf8_tmpdir_does_not_poison_the_cache() {
        use std::os::unix::ffi::OsStringExt as _;

        {
            let _guard = TmpdirOverrideGuard::set(PathBuf::from(std::ffi::OsString::from_vec(
                b"/tmp/\xfe-not-utf8".to_vec(),
            )));
            assert!(Variables::from_env(&PathBuf::from("/test/project")).is_err());
        }
        let vars = Variables::from_env(&PathBuf::from("/test/project"))
            .expect("valid TMPDIR must still resolve after a refused one");
        let tmpdir = vars.builtins.get("TMPDIR").expect("TMPDIR populated");
        assert!(
            !tmpdir.contains('\u{fffd}'),
            "TMPDIR must not carry a lossy replacement character: {tmpdir}"
        );
    }

    /// Undefined variables stay literal and `:-` resolves, without error, which is
    /// why the poisoned fallback exists.
    #[test]
    fn undefined_variable_forms_are_pinned() {
        let vars = test_vars();
        let name = "OPS_DEFINITELY_UNSET_TASK_1854";
        assert!(std::env::var_os(name).is_none(), "test precondition");
        assert_eq!(
            vars.try_expand(&format!("${name}/src")).expect("undefined variable is not an error"),
            format!("${name}/src")
        );
        assert_eq!(
            vars.try_expand(&format!("${{{name}}}/src"))
                .expect("undefined variable is not an error"),
            format!("${{{name}}}/src")
        );
        assert_eq!(
            vars.try_expand(&format!("${{{name}:-fallback}}/src")).expect("default form resolves"),
            "fallback/src"
        );
    }

    /// A poisoned `Variables` must not resolve `$OPS_ROOT` from the ambient env.
    #[test]
    #[serial_test::serial]
    fn poisoned_variables_fail_closed_even_with_ambient_ops_root() {
        let _env = crate::test_utils::EnvGuard::set("OPS_ROOT", "/unrelated/ambient/root");
        let vars = Variables::poisoned(ExpandError {
            var_name: "OPS_ROOT".to_string(),
            cause: std::env::VarError::NotUnicode(std::ffi::OsString::from("bad")),
        });
        let err = vars
            .try_expand("$OPS_ROOT/target")
            .expect_err("poisoned Variables must fail every expansion");
        assert_eq!(err.var_name, "OPS_ROOT");
        let lossy = vars.expand("$OPS_ROOT/target");
        assert_eq!(lossy, "$OPS_ROOT/target");
        assert!(
            !lossy.contains("/unrelated/ambient/root"),
            "poisoned expansion leaked the ambient OPS_ROOT: {lossy}"
        );
    }
}
