//! Command-building helpers: cwd resolution, workspace-escape detection, and
//! tokio [`Command`] construction from an [`ExecCommandSpec`].

use super::secret_patterns::warn_if_sensitive_env;
use ops_core::config::ExecCommandSpec;
use ops_core::expand::{ExpandError, Variables};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
#[cfg(test)]
use std::sync::{Arc, OnceLock};
use tokio::process::Command;

/// Next monotonic LRU tick. `Relaxed` suffices: every access is under the
/// cache mutex and eviction only needs a strictly increasing stamp.
fn next_workspace_lru_tick() -> u64 {
    static LRU_TICK: AtomicU64 = AtomicU64::new(0);
    LRU_TICK.fetch_add(1, Ordering::Relaxed)
}

/// Cap on distinct workspace paths held resident; production sees one, tests many.
pub const WORKSPACE_CANONICAL_CACHE_CAP: usize = 256;

#[derive(Clone)]
struct WorkspaceCacheEntry {
    canonical: Option<PathBuf>,
    last_accessed: u64,
}

/// Bounded, runner-scoped, LRU-evicted cache of `canonicalize(workspace)` results.
///
/// A cached path is never re-resolved on its own; hosts that see an on-disk
/// change call [`super::CommandRunner::invalidate_workspace_cache`].
pub struct WorkspaceCanonicalCache {
    /// Poison propagates: `get_or_compute` evicts, computes and inserts under one
    /// guard, so a panic mid-section can leave the map torn.
    inner: Mutex<HashMap<PathBuf, WorkspaceCacheEntry>>,
    cap: usize,
}

impl WorkspaceCanonicalCache {
    pub(crate) fn with_capacity(cap: usize) -> Self {
        Self { inner: Mutex::new(HashMap::new()), cap }
    }

    pub(crate) fn new() -> Self {
        Self::with_capacity(WORKSPACE_CANONICAL_CACHE_CAP)
    }

    /// Forget `workspace` and every joined-path entry under it, since
    /// [`detect_workspace_escape`] caches those here too.
    pub(crate) fn invalidate(&self, workspace: &Path) {
        let mut guard = ops_core::sync::lock(&self.inner, "workspace canonicalize cache");
        guard.remove(workspace);
        guard.retain(|k, _| !k.starts_with(workspace));
    }

    /// Drop every cached entry.
    pub(crate) fn clear(&self) {
        let mut guard = ops_core::sync::lock(&self.inner, "workspace canonicalize cache");
        guard.clear();
    }

    /// Look up, or compute and insert, the canonical form of `workspace`.
    ///
    /// The mutex is held across `canonicalize` so concurrent callers for the same
    /// uncached path collapse onto one syscall, at the cost of serialising first
    /// lookups of distinct paths. A high-concurrency caller would need a per-key
    /// `OnceLock` sentinel instead.
    pub(crate) fn get_or_compute<F>(&self, workspace: &Path, canonicalize: F) -> Option<PathBuf>
    where
        F: FnOnce(&Path) -> std::io::Result<PathBuf>,
    {
        let mut guard = ops_core::sync::lock(&self.inner, "workspace canonicalize cache");
        if let Some(entry) = guard.get_mut(workspace) {
            // Bump on hit so frequently accessed workspaces survive eviction.
            entry.last_accessed = next_workspace_lru_tick();
            return entry.canonical.clone();
        }
        if guard.len() >= self.cap {
            if let Some(victim) =
                guard.iter().min_by_key(|(_, e)| e.last_accessed).map(|(k, _)| k.clone())
            {
                tracing::debug!(
                    cap = self.cap,
                    victim = ?victim.display(),
                    "workspace canonicalize cache reached cap; evicting LRU entry"
                );
                guard.remove(&victim);
            }
        }
        let canonical = canonicalize(workspace).ok();
        guard.insert(
            workspace.to_path_buf(),
            WorkspaceCacheEntry {
                canonical: canonical.clone(),
                last_accessed: next_workspace_lru_tick(),
            },
        );
        debug_assert!(
            guard.len() <= self.cap,
            "workspace canonicalize cache exceeded cap of {}",
            self.cap
        );
        drop(guard);
        canonical
    }
}

impl Default for WorkspaceCanonicalCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Return the canonical form of `workspace`, cached by raw path.
///
/// The cache is a parameter, not a global, so the spawn path reads the same
/// cache the runner's invalidate/clear APIs mutate.
fn canonical_workspace_cached(
    cache: &WorkspaceCanonicalCache,
    workspace: &Path,
) -> Option<PathBuf> {
    cache.get_or_compute(workspace, |p| std::fs::canonicalize(p))
}

/// Test seam for injecting a counting canonicalize.
#[cfg(test)]
fn canonical_workspace_cached_with<F>(
    cache: &WorkspaceCanonicalCache,
    workspace: &Path,
    canonicalize: F,
) -> Option<PathBuf>
where
    F: FnOnce(&Path) -> std::io::Result<PathBuf>,
{
    cache.get_or_compute(workspace, canonicalize)
}

/// Test-only ambient cache; production threads the runner-scoped one.
#[cfg(test)]
pub fn test_default_workspace_cache() -> &'static Arc<WorkspaceCanonicalCache> {
    static CACHE: OnceLock<Arc<WorkspaceCanonicalCache>> = OnceLock::new();
    CACHE.get_or_init(|| Arc::new(WorkspaceCanonicalCache::new()))
}

/// Why a step's command could not be built — nothing was spawned.
///
/// Carried inside the returned `io::Error` so exec can tell it from a real spawn
/// failure ([`build_failure`]). Messages are path-free; details go to `debug!`
/// so they never reach `StepFailed` text or CI logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BuildFailure {
    /// The spec's `cwd` escapes the workspace under [`CwdEscapePolicy::Deny`].
    CwdEscapesWorkspace,
    /// A `${VAR}` reference in program, args, cwd or env failed to expand.
    VariableExpansion,
    /// The spec's `cwd` is not valid UTF-8.
    NonUtf8Cwd,
    /// The blocking-pool task building the command panicked or was cancelled.
    BuildTaskFailed,
}

impl BuildFailure {
    fn into_io(self, kind: std::io::ErrorKind) -> std::io::Error {
        std::io::Error::new(kind, self)
    }
}

impl std::fmt::Display for BuildFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CwdEscapesWorkspace => "cwd escapes the workspace (policy: deny)",
            Self::VariableExpansion => "variable expansion failed",
            Self::NonUtf8Cwd => "cwd is not valid UTF-8",
            Self::BuildTaskFailed => "building the command failed unexpectedly",
        })
    }
}

impl std::error::Error for BuildFailure {}

/// The [`BuildFailure`] behind `err`, if it is a build failure rather than an
/// OS spawn / wait error.
pub(super) fn build_failure(err: &std::io::Error) -> Option<BuildFailure> {
    err.get_ref()?.downcast_ref::<BuildFailure>().copied()
}

/// Convert a strict-expansion error into an `io::Error` for the spawn-error pipeline.
///
/// The message stays generic (the variable name is only logged at debug) so a
/// `${OPS_TOKEN}`-style reference cannot leak into uploaded CI logs.
// By value so call sites stay point-free (`.map_err(expand_err_to_io)`).
#[allow(clippy::needless_pass_by_value)]
fn expand_err_to_io(err: ExpandError) -> std::io::Error {
    tracing::debug!(
        error = ?err,
        var_name = ?err.var_name,
        "expand: variable expansion failed (full error)"
    );
    BuildFailure::VariableExpansion.into_io(std::io::ErrorKind::InvalidInput)
}

/// Lexically normalize a path by resolving `.` and `..` components without I/O.
fn normalize_path(p: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(c);
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Policy for spec `cwd` values that escape the workspace root.
///
/// Interactive runs trust `.ops.toml` like a Makefile; git-hook runs fail closed
/// because a co-worker's PR can land a `.ops.toml` that runs on every commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CwdEscapePolicy {
    /// Log a warning and spawn anyway. Default for interactive `ops run`.
    #[default]
    WarnAndAllow,
    /// Refuse to spawn; return an error. Used by git-hook-triggered paths.
    ///
    /// Both policies hand the canonical (symlink-free) path to `current_dir`; a
    /// narrow TOCTOU race remains (e.g. mount-over between canonicalize and exec)
    /// that only an `fchdir`-style fd handoff could close.
    ///
    /// A non-`NotFound` canonicalize failure is refused rather than treated as
    /// inside, since the lexical check cannot see symlinks. `Deny` re-canonicalizes
    /// per spawn instead of reading the cache, so a later symlink swap is caught.
    Deny,
}

/// Classification of how a spec `cwd` relates to the workspace root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeKind {
    /// Path stays inside the workspace under both lexical and canonical checks.
    Inside,
    /// Path escapes the workspace (lexically and/or via symlink canonicalization).
    Escapes,
}

/// Canonicalize outcome; a fail-closed policy must tell "missing" from "unresolvable".
enum CanonicalOutcome {
    /// Resolved to a symlink-free absolute path.
    Resolved(PathBuf),
    /// `NotFound`: cannot be a symlink out of the workspace, so the lexical check governs.
    Missing,
    /// Any other error (`EACCES`, `ELOOP`, ...): containment is unanswerable, not "no".
    Undetermined(std::io::ErrorKind),
}

/// Canonicalize `p` now, uncached, classifying the failure kind.
fn canonicalize_now(p: &Path) -> CanonicalOutcome {
    match std::fs::canonicalize(p) {
        Ok(c) => CanonicalOutcome::Resolved(c),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => CanonicalOutcome::Missing,
        Err(e) => CanonicalOutcome::Undetermined(e.kind()),
    }
}

/// Classify `joined` against `workspace`: lexical check first, then a canonical
/// check so an in-workspace symlink pointing outside is still caught.
///
/// `Deny` canonicalizes both sides per call, uncached, and treats an unresolvable
/// path as an escape. `WarnAndAllow` is advisory, so it reads the cache and lets
/// an unresolvable path through.
pub fn detect_workspace_escape(
    cache: &WorkspaceCanonicalCache,
    joined: &std::path::Path,
    workspace: &std::path::Path,
    policy: CwdEscapePolicy,
) -> EscapeKind {
    let lexically_escapes = !normalize_path(joined).starts_with(workspace);
    let canonically_escapes = match policy {
        CwdEscapePolicy::Deny => {
            match (canonicalize_now(joined), canonicalize_now(workspace)) {
                (CanonicalOutcome::Resolved(a), CanonicalOutcome::Resolved(b)) => {
                    !a.starts_with(&b)
                }
                // Fail closed, and log so a permissions problem shows why the spawn was refused.
                (CanonicalOutcome::Undetermined(kind), _)
                | (_, CanonicalOutcome::Undetermined(kind)) => {
                    tracing::warn!(
                        joined = ?joined.display(),
                        workspace = ?workspace.display(),
                        error_kind = ?kind,
                        "SEC-25: cwd could not be canonicalized under the Deny policy; \
                         treating it as an escape"
                    );
                    true
                }
                // `NotFound` on either side: the lexical check governs.
                _ => false,
            }
        }
        CwdEscapePolicy::WarnAndAllow => match (
            canonical_workspace_cached(cache, joined),
            canonical_workspace_cached(cache, workspace),
        ) {
            (Some(a), Some(b)) => !a.starts_with(&b),
            _ => false,
        },
    };
    if lexically_escapes || canonically_escapes {
        EscapeKind::Escapes
    } else {
        EscapeKind::Inside
    }
}

/// Apply an escape policy to a detected escape.
///
/// `Deny` returns a path-free `PermissionDenied` error (paths go to `debug!` only);
/// `WarnAndAllow` warns and continues.
pub fn apply_escape_policy(
    policy: CwdEscapePolicy,
    spec_cwd: &std::path::Path,
    workspace_cwd: &std::path::Path,
    joined: &std::path::Path,
) -> Result<(), std::io::Error> {
    match policy {
        CwdEscapePolicy::Deny => {
            tracing::debug!(
                cwd = ?workspace_cwd.display(),
                spec_cwd = ?spec_cwd.display(),
                resolved = ?joined.display(),
                "SEC-14: refusing to spawn: spec cwd escapes workspace root"
            );
            Err(BuildFailure::CwdEscapesWorkspace.into_io(std::io::ErrorKind::PermissionDenied))
        }
        CwdEscapePolicy::WarnAndAllow => {
            // Debug-formatted: these paths come from `.ops.toml`, and `display()` would
            // let embedded newlines or ANSI escapes forge log records.
            tracing::warn!(
                cwd = ?workspace_cwd.display(),
                spec_cwd = ?spec_cwd.display(),
                resolved = ?joined.display(),
                "SEC-004: spec cwd escapes workspace root"
            );
            Ok(())
        }
    }
}

/// Resolve an exec spec's `cwd` against the workspace root, checking containment
/// on canonical paths so symlinks cannot smuggle an escape past a lexical check.
///
/// Errors when the path escapes and `policy` is [`CwdEscapePolicy::Deny`].
pub fn resolve_spec_cwd(
    cache: &WorkspaceCanonicalCache,
    spec_cwd: Option<&std::path::Path>,
    workspace_cwd: &std::path::Path,
    vars: &Variables,
    policy: CwdEscapePolicy,
) -> Result<std::path::PathBuf, std::io::Error> {
    let Some(p) = spec_cwd else {
        return Ok(workspace_cwd.to_path_buf());
    };
    // Reject non-UTF-8 rather than lossy-expanding into a wrong-but-similar dir.
    let s = p.to_str().ok_or_else(|| {
        tracing::debug!(
            spec_cwd = ?p,
            "spec cwd contains non-UTF-8 bytes; refusing to lossy-expand and chdir into a wrong-but-similar path"
        );
        BuildFailure::NonUtf8Cwd.into_io(std::io::ErrorKind::InvalidInput)
    })?;
    let expanded = vars.try_expand(s).map_err(expand_err_to_io)?;
    let ep = std::path::PathBuf::from(expanded.as_ref());
    // An absolute spec cwd is checked too; it is its own joined form.
    let joined = if ep.is_relative() { workspace_cwd.join(&ep) } else { ep.clone() };
    if detect_workspace_escape(cache, &joined, workspace_cwd, policy) == EscapeKind::Escapes {
        apply_escape_policy(policy, &ep, workspace_cwd, &joined)?;
    }
    // Hand the kernel a symlink-free path so it does not re-resolve symlinks at
    // chdir time (narrows, not closes, the TOCTOU window). Best effort: on failure
    // fall back and let the spawn surface the error.
    if let Ok(canonical) = std::fs::canonicalize(&joined) {
        return Ok(canonical);
    }
    if !ep.is_relative() {
        return Ok(ep);
    }
    Ok(joined)
}

/// Build a tokio Command under [`CwdEscapePolicy::WarnAndAllow`]; hooks use
/// [`build_command_with`] with [`CwdEscapePolicy::Deny`].
#[cfg(test)]
pub fn build_command(
    spec: &ExecCommandSpec,
    cwd: &std::path::Path,
    vars: &Variables,
) -> Result<Command, std::io::Error> {
    let cache = WorkspaceCanonicalCache::new();
    build_command_with(&cache, spec, cwd, vars, CwdEscapePolicy::WarnAndAllow)
}

/// Async [`build_command_with`] that runs the `canonicalize` syscalls on the
/// blocking pool so parallel spawns do not stall tokio workers.
///
/// Inputs are `Arc`s shared across spawns so the hot path only bumps refcounts;
/// the debug assertions below pin that.
pub async fn build_command_async(
    cache: std::sync::Arc<WorkspaceCanonicalCache>,
    spec: std::sync::Arc<ExecCommandSpec>,
    cwd: std::sync::Arc<std::path::PathBuf>,
    vars: std::sync::Arc<Variables>,
    policy: CwdEscapePolicy,
) -> Result<Command, std::io::Error> {
    // Callers pass `Arc::clone` of a shared handle; a fresh `Arc::new` per spawn
    // would reintroduce deep clones on the hot path.
    debug_assert!(
        std::sync::Arc::strong_count(&cwd) > 1,
        "OWN-2 / API-2: cwd Arc must be shared across spawns (strong_count > 1); fresh Arc::new per call defeats the Arc-only invariant"
    );
    debug_assert!(
        std::sync::Arc::strong_count(&vars) > 1,
        "OWN-2 / API-2: vars Arc must be shared across spawns (strong_count > 1); fresh Arc::new per call defeats the Arc-only invariant"
    );
    // `program` is `.ops.toml`-supplied: Debug-format so it cannot forge log lines.
    tracing::trace!(
        program = ?spec.program,
        vars_strong = std::sync::Arc::strong_count(&vars),
        cwd_strong = std::sync::Arc::strong_count(&cwd),
        "build_command_async: Arc-only inputs, no deep clone"
    );
    // A panicked or cancelled build task fails the step instead of the runner.
    match tokio::task::spawn_blocking(move || {
        build_command_with(&cache, spec.as_ref(), cwd.as_ref(), vars.as_ref(), policy)
    })
    .await
    {
        Ok(result) => result,
        Err(join_err) => {
            tracing::error!(
                error = %join_err,
                "ERR-5: build_command panicked on blocking pool; converting to step failure"
            );
            Err(BuildFailure::BuildTaskFailed.into_io(std::io::ErrorKind::Other))
        }
    }
}

/// Build a tokio Command with an explicit cwd-escape policy. Returns `Err`
/// only when `policy == Deny` and the spec's cwd escapes the workspace root.
pub fn build_command_with(
    cache: &WorkspaceCanonicalCache,
    spec: &ExecCommandSpec,
    cwd: &std::path::Path,
    vars: &Variables,
    policy: CwdEscapePolicy,
) -> Result<Command, std::io::Error> {
    // `argv` always yields `program`, so the fallback is never taken.
    let mut argv = spec.argv();
    let head = argv.next().unwrap_or(&spec.program);
    let program = vars.try_expand(head).map_err(expand_err_to_io)?;
    let mut cmd = Command::new(program.as_ref());
    // `Cow::Borrowed` in the common no-substitution case, so no allocation.
    for a in argv {
        let expanded = vars.try_expand(a).map_err(expand_err_to_io)?;
        cmd.arg(expanded.as_ref());
    }
    let resolved_cwd = resolve_spec_cwd(cache, spec.cwd.as_deref(), cwd, vars, policy)?;
    cmd.current_dir(&resolved_cwd);
    for (k, v) in &spec.env {
        let expanded_v = vars.try_expand(v).map_err(expand_err_to_io)?;
        warn_if_sensitive_env(k, &expanded_v);
        cmd.env(k, expanded_v.as_ref());
    }
    // On unix the process group (see `super::process_group`) is the primary
    // cancellation; `kill_on_drop` only reaps the leader, and is the sole
    // mechanism on non-unix.
    cmd.kill_on_drop(true);
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_core::test_utils::{exec_spec, exec_spec_with_cwd};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// A poisoned cache is propagated, not recovered: it fails the step.
    #[tokio::test]
    async fn poisoned_workspace_cache_surfaces_as_a_step_failure() {
        let cache = Arc::new(WorkspaceCanonicalCache::new());
        let joined = std::thread::scope(|s| {
            s.spawn(|| {
                let _guard = cache.inner.lock().expect("uncontended lock");
                panic!("poison the workspace cache");
            })
            .join()
        });
        assert!(joined.is_err(), "the poisoning thread must have panicked");
        assert!(cache.inner.is_poisoned());

        let tmp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(tmp.path().join("sub")).expect("mkdir sub");
        let env = crate::command::exec::ExecEnv {
            cwd: Arc::new(tmp.path().to_path_buf()),
            vars: Arc::new(Variables::from_env(tmp.path()).expect("UTF-8 path")),
            policy: CwdEscapePolicy::WarnAndAllow,
            workspace_cache: Arc::clone(&cache),
        };
        // A spec cwd routes the spawn through `detect_workspace_escape`,
        // which reads the cache under `WarnAndAllow`.
        let spec = Arc::new(exec_spec_with_cwd("true", &[], Some(PathBuf::from("sub"))));
        let result = crate::command::exec::exec_command("poisoned", &spec, &env, &mut |_| {}).await;

        assert!(!result.success, "a poisoned cache must fail the step, not continue");
        let message = result.message.unwrap_or_default();
        assert!(
            message.contains("building the command failed unexpectedly"),
            "the failure must come from the build-task path, got: {message}"
        );
        assert!(cache.inner.is_poisoned(), "poison must not be cleared");
    }

    /// `wrap` spawns first, with the wrapped command after it as plain argv.
    #[test]
    fn wrap_prepends_to_the_spawned_command_line() {
        let mut spec = exec_spec("cargo", &["nextest", "run"]);
        spec.wrap = vec!["./svc.sh".to_string(), "--pg".to_string(), "--".to_string()];
        let cache = WorkspaceCanonicalCache::new();
        let cmd = build_command_with(
            &cache,
            &spec,
            std::path::Path::new("."),
            &Variables::from_env(std::path::Path::new(".")).expect("UTF-8 path"),
            CwdEscapePolicy::WarnAndAllow,
        )
        .expect("builds");
        assert_eq!(cmd.as_std().get_program(), "./svc.sh");
        let args: Vec<_> = cmd.as_std().get_args().collect();
        assert_eq!(args, ["--pg", "--", "cargo", "nextest", "run"]);
    }

    /// `${OPS_BIN}` must expand to the running binary's absolute path, not a bare name.
    #[test]
    fn ops_bin_program_spawns_the_running_binary() {
        let spec = exec_spec("${OPS_BIN}", &["some-group"]);
        let cache = WorkspaceCanonicalCache::new();
        let cmd = build_command_with(
            &cache,
            &spec,
            std::path::Path::new("."),
            &Variables::from_env(std::path::Path::new(".")).expect("UTF-8 path"),
            CwdEscapePolicy::WarnAndAllow,
        )
        .expect("builds");
        assert_eq!(
            cmd.as_std().get_program().to_string_lossy(),
            ops_core::config::current_ops_program()
        );
        let args: Vec<_> = cmd.as_std().get_args().collect();
        assert_eq!(args, ["some-group"]);
    }

    /// Canonicalize work runs on the blocking pool, so a single worker stays free.
    #[test]
    fn build_command_async_does_not_starve_concurrent_tokio_task() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let counter = Arc::new(AtomicUsize::new(0));
            let c = counter.clone();
            let counting = tokio::spawn(async move {
                for _ in 0..200 {
                    tokio::task::yield_now().await;
                    c.fetch_add(1, Ordering::Relaxed);
                }
            });

            let tmp = tempfile::tempdir().unwrap();
            std::fs::create_dir(tmp.path().join("sub")).unwrap();
            let vars = Variables::from_env(tmp.path()).expect("UTF-8 path");

            // Hold the Arcs so strong_count > 1, as the debug asserts require.
            let cwd_arc = std::sync::Arc::new(tmp.path().to_path_buf());
            let vars_arc = std::sync::Arc::new(vars.clone());
            let cache_arc = std::sync::Arc::clone(test_default_workspace_cache());
            for _ in 0..5 {
                let spec = std::sync::Arc::new(exec_spec_with_cwd(
                    "echo",
                    &["x"],
                    Some(std::path::PathBuf::from("sub")),
                ));
                let _cmd = build_command_async(
                    std::sync::Arc::clone(&cache_arc),
                    spec,
                    std::sync::Arc::clone(&cwd_arc),
                    std::sync::Arc::clone(&vars_arc),
                    CwdEscapePolicy::WarnAndAllow,
                )
                .await
                .unwrap();
            }

            counting.await.unwrap();
            assert_eq!(
                counter.load(Ordering::Relaxed),
                200,
                "concurrent task must run to completion despite repeated build_command_async calls"
            );
        });
    }

    #[tokio::test]
    async fn build_command_async_preserves_program_name() {
        let tmp = tempfile::tempdir().unwrap();
        let vars = Variables::from_env(tmp.path()).expect("UTF-8 path");
        let spec = std::sync::Arc::new(exec_spec("echo", &["hello"]));
        // Hold the Arcs so strong_count > 1, as the debug asserts require.
        let cwd_arc = std::sync::Arc::new(tmp.path().to_path_buf());
        let vars_arc = std::sync::Arc::new(vars);
        let cache_arc = std::sync::Arc::clone(test_default_workspace_cache());
        let cmd = build_command_async(
            std::sync::Arc::clone(&cache_arc),
            spec,
            std::sync::Arc::clone(&cwd_arc),
            std::sync::Arc::clone(&vars_arc),
            CwdEscapePolicy::WarnAndAllow,
        )
        .await
        .unwrap();
        let program = cmd.as_std().get_program().to_string_lossy().into_owned();
        assert_eq!(program, "echo");
    }

    #[test]
    fn resolve_spec_cwd_none_returns_workspace() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let out = resolve_spec_cwd(
            test_default_workspace_cache(),
            None,
            &ws,
            &vars,
            CwdEscapePolicy::WarnAndAllow,
        )
        .unwrap();
        assert_eq!(out, ws);
    }

    #[test]
    fn resolve_spec_cwd_absolute_inside_workspace_is_returned_verbatim() {
        // Absolute paths still go through the escape check; returned unjoined.
        let ws = std::path::PathBuf::from("/tmp/ws");
        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let abs = std::path::Path::new("/tmp/ws/inside");
        let out = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(abs),
            &ws,
            &vars,
            CwdEscapePolicy::Deny,
        )
        .unwrap();
        assert_eq!(out, std::path::PathBuf::from("/tmp/ws/inside"));
    }

    #[test]
    fn resolve_spec_cwd_absolute_outside_workspace_is_denied() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let abs = std::path::Path::new("/etc");
        let err = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(abs),
            &ws,
            &vars,
            CwdEscapePolicy::Deny,
        )
        .expect_err("absolute path outside workspace must be denied under Deny");
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(build_failure(&err), Some(BuildFailure::CwdEscapesWorkspace));
        assert!(!err.to_string().contains("/etc"), "no path in the error: {err}");
    }

    #[test]
    fn resolve_spec_cwd_absolute_outside_workspace_warns_under_warn_and_allow() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let abs = std::path::Path::new("/opt/elsewhere");
        let out = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(abs),
            &ws,
            &vars,
            CwdEscapePolicy::WarnAndAllow,
        )
        .unwrap();
        assert_eq!(out, std::path::PathBuf::from("/opt/elsewhere"));
    }

    #[test]
    fn resolve_spec_cwd_deny_rejects_escape() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let escaping = std::path::Path::new("../etc");
        let err = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(escaping),
            &ws,
            &vars,
            CwdEscapePolicy::Deny,
        )
        .expect_err("escape should fail under Deny");
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(build_failure(&err), Some(BuildFailure::CwdEscapesWorkspace));
        assert!(!err.to_string().contains("/etc"), "no path in the error: {err}");
    }

    #[test]
    fn resolve_spec_cwd_warn_allows_escape() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let escaping = std::path::Path::new("../etc");
        let out = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(escaping),
            &ws,
            &vars,
            CwdEscapePolicy::WarnAndAllow,
        )
        .unwrap();
        // Still joined; caller trusts `.ops.toml` in interactive mode.
        assert_eq!(out, ws.join("../etc"));
    }

    #[test]
    fn resolve_spec_cwd_relative_inside_workspace_is_joined() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let inside = std::path::Path::new("sub/dir");
        let out = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(inside),
            &ws,
            &vars,
            CwdEscapePolicy::Deny,
        )
        .unwrap();
        assert_eq!(out, ws.join("sub/dir"));
    }

    #[cfg(unix)]
    #[test]
    fn resolve_spec_cwd_rejects_non_utf8_cwd_loudly() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let ws = std::path::PathBuf::from("/tmp/ws");
        let bad: OsString = OsString::from_vec(vec![b's', b'u', b'b', 0xff]);
        let bad_path: std::path::PathBuf = bad.into();
        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let err = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(bad_path.as_path()),
            &ws,
            &vars,
            CwdEscapePolicy::WarnAndAllow,
        )
        .expect_err("non-UTF-8 cwd must surface as an error");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(build_failure(&err), Some(BuildFailure::NonUtf8Cwd));
        assert!(
            err.to_string().contains("not valid UTF-8"),
            "error message must mention the cause, got: {err}"
        );
    }

    #[test]
    fn detect_workspace_escape_inside_is_inside() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let inside = ws.join("sub/dir");
        assert_eq!(
            detect_workspace_escape(
                test_default_workspace_cache(),
                &inside,
                &ws,
                CwdEscapePolicy::WarnAndAllow
            ),
            EscapeKind::Inside
        );
    }

    #[test]
    fn detect_workspace_escape_parent_escapes() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let escaping = ws.join("../etc");
        assert_eq!(
            detect_workspace_escape(
                test_default_workspace_cache(),
                &escaping,
                &ws,
                CwdEscapePolicy::WarnAndAllow
            ),
            EscapeKind::Escapes
        );
    }

    #[test]
    fn apply_escape_policy_deny_returns_permission_denied() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let spec = std::path::Path::new("../etc");
        let joined = ws.join(spec);
        let err = apply_escape_policy(CwdEscapePolicy::Deny, spec, &ws, &joined)
            .expect_err("Deny should produce an error");
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(build_failure(&err), Some(BuildFailure::CwdEscapesWorkspace));
    }

    #[test]
    fn apply_escape_policy_warn_is_ok() {
        let ws = std::path::PathBuf::from("/tmp/ws");
        let spec = std::path::Path::new("../etc");
        let joined = ws.join(spec);
        assert!(apply_escape_policy(CwdEscapePolicy::WarnAndAllow, spec, &ws, &joined).is_ok());
    }

    /// Absolute paths get the same canonicalize narrowing as relative ones.
    #[cfg(unix)]
    #[test]
    fn deny_canonicalizes_absolute_inside_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = std::fs::canonicalize(tmp.path()).unwrap();
        let inside = ws.join("sub");
        std::fs::create_dir(&inside).unwrap();
        let escape_target = tempfile::tempdir().unwrap();
        let escape_target_canonical = std::fs::canonicalize(escape_target.path()).unwrap();

        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let resolved = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(&inside),
            &ws,
            &vars,
            CwdEscapePolicy::Deny,
        )
        .expect("absolute path inside workspace must be allowed under Deny");
        assert_eq!(resolved, inside, "Deny should return the canonical path");

        // Swap the target for an outside symlink; the resolved path is unaffected.
        std::fs::remove_dir(&inside).unwrap();
        std::os::unix::fs::symlink(&escape_target_canonical, &inside).unwrap();
        assert_ne!(
            resolved, escape_target_canonical,
            "resolved path must not be the post-swap escape target"
        );
    }

    /// N concurrent first-callers for one path collapse to a single canonicalize.
    /// The mutex is held across the closure, so a `Barrier` is the only rendezvous needed.
    #[test]
    fn canonical_workspace_cached_collapses_burst_to_single_canonicalize() {
        use std::sync::Barrier;

        let cache = Arc::new(WorkspaceCanonicalCache::new());
        let key = std::env::temp_dir().join("ops-task-1095-burst");
        let n = 32usize;
        let counter = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(Barrier::new(n));
        let mut handles = Vec::with_capacity(n);
        let expected = std::path::PathBuf::from("/expected/canonical");
        for _ in 0..n {
            let cache = Arc::clone(&cache);
            let counter = Arc::clone(&counter);
            let barrier = Arc::clone(&barrier);
            let key = key.clone();
            let expected = expected.clone();
            handles.push(std::thread::spawn(move || {
                barrier.wait();
                canonical_workspace_cached_with(&cache, &key, |_p| {
                    counter.fetch_add(1, Ordering::SeqCst);
                    Ok(expected.clone())
                })
            }));
        }
        for h in handles {
            let got = h.join().unwrap();
            assert_eq!(got, Some(expected.clone()));
        }
        assert_eq!(
            counter.load(Ordering::SeqCst),
            1,
            "mutex-guarded get_or_compute must collapse N concurrent first-callers to a single canonicalize"
        );
    }

    #[cfg(unix)]
    #[test]
    fn detect_workspace_escape_via_symlink_still_fires_with_cached_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = std::fs::canonicalize(tmp.path()).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_canonical = std::fs::canonicalize(outside.path()).unwrap();
        let trap = ws.join("trap");
        std::os::unix::fs::symlink(&outside_canonical, &trap).unwrap();

        // Prime the cache by detecting an inside path first.
        let inside = ws.join("inside");
        std::fs::create_dir(&inside).unwrap();
        assert_eq!(
            detect_workspace_escape(
                test_default_workspace_cache(),
                &inside,
                &ws,
                CwdEscapePolicy::WarnAndAllow
            ),
            EscapeKind::Inside
        );

        // Lexically inside, resolves outside: the cached workspace must not mask it.
        assert_eq!(
            detect_workspace_escape(
                test_default_workspace_cache(),
                &trap,
                &ws,
                CwdEscapePolicy::WarnAndAllow
            ),
            EscapeKind::Escapes
        );
    }

    /// Fail closed: a lexically-inside `ELOOP` path is refused under `Deny`.
    #[cfg(unix)]
    #[test]
    fn deny_refuses_a_joined_path_that_cannot_be_canonicalized() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = std::fs::canonicalize(tmp.path()).unwrap();
        // A mutually-referential symlink pair: resolving either yields ELOOP.
        let a = ws.join("loop-a");
        let b = ws.join("loop-b");
        std::os::unix::fs::symlink(&b, &a).unwrap();
        std::os::unix::fs::symlink(&a, &b).unwrap();
        assert!(
            std::fs::canonicalize(&a).is_err(),
            "test fixture must produce an unresolvable path"
        );
        assert!(
            normalize_path(&a).starts_with(&ws),
            "the fixture must be lexically inside, so only the canonical check can catch it"
        );

        let cache = WorkspaceCanonicalCache::new();
        assert_eq!(
            detect_workspace_escape(&cache, &a, &ws, CwdEscapePolicy::Deny),
            EscapeKind::Escapes,
            "Deny must treat an unresolvable cwd as an escape, not as 'does not escape'"
        );
        // WarnAndAllow is advisory by design: it admits the same path.
        assert_eq!(
            detect_workspace_escape(&cache, &a, &ws, CwdEscapePolicy::WarnAndAllow),
            EscapeKind::Inside
        );
    }

    /// A missing dir cannot be a symlink out; refusing it would break steps whose
    /// directory an earlier step creates.
    #[test]
    fn deny_still_admits_a_missing_but_contained_cwd() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().to_path_buf();
        let missing = ws.join("not-created-yet");
        let cache = WorkspaceCanonicalCache::new();
        assert_eq!(
            detect_workspace_escape(&cache, &missing, &ws, CwdEscapePolicy::Deny),
            EscapeKind::Inside
        );
    }

    /// A host cannot know a swap happened, so memoising the `Deny` verdict would
    /// widen the TOCTOU window.
    #[cfg(unix)]
    #[test]
    fn deny_re_resolves_the_joined_path_on_every_spawn() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = std::fs::canonicalize(tmp.path()).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_canonical = std::fs::canonicalize(outside.path()).unwrap();

        // First spawn: `sub` is a real directory inside the workspace.
        let sub = ws.join("sub");
        std::fs::create_dir(&sub).unwrap();
        let cache = WorkspaceCanonicalCache::new();
        assert_eq!(
            detect_workspace_escape(&cache, &sub, &ws, CwdEscapePolicy::Deny),
            EscapeKind::Inside
        );

        // Swap it for a symlink pointing outside; no invalidate call.
        std::fs::remove_dir(&sub).unwrap();
        std::os::unix::fs::symlink(&outside_canonical, &sub).unwrap();
        assert_eq!(
            detect_workspace_escape(&cache, &sub, &ws, CwdEscapePolicy::Deny),
            EscapeKind::Escapes,
            "Deny must re-canonicalize per call; a first-spawn result must not decide later spawns"
        );
    }

    #[cfg(unix)]
    #[test]
    fn cache_eviction_by_many_distinct_cwds_does_not_change_escape_outcomes() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = std::fs::canonicalize(tmp.path()).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_canonical = std::fs::canonicalize(outside.path()).unwrap();
        let trap = ws.join("trap");
        std::os::unix::fs::symlink(&outside_canonical, &trap).unwrap();
        let inside = ws.join("inside");
        std::fs::create_dir(&inside).unwrap();

        // A cache far smaller than the fan below, so eviction is certain.
        let cache = WorkspaceCanonicalCache::with_capacity(4);
        for policy in [CwdEscapePolicy::Deny, CwdEscapePolicy::WarnAndAllow] {
            assert_eq!(detect_workspace_escape(&cache, &inside, &ws, policy), EscapeKind::Inside);
            for i in 0..32 {
                let p = ws.join(format!("fan{i}"));
                let _ = detect_workspace_escape(&cache, &p, &ws, policy);
            }
            assert_eq!(
                detect_workspace_escape(&cache, &trap, &ws, policy),
                EscapeKind::Escapes,
                "eviction must not mask a symlink escape under {policy:?}"
            );
            assert_eq!(
                detect_workspace_escape(&cache, &inside, &ws, policy),
                EscapeKind::Inside,
                "eviction must not invent an escape under {policy:?}"
            );
        }
    }

    /// After a symlink swap, the path `Deny` returned is still the in-workspace one.
    #[cfg(unix)]
    #[test]
    fn deny_returns_canonical_path_to_shrink_toctou_window() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = std::fs::canonicalize(tmp.path()).unwrap();
        let escape_target = tempfile::tempdir().unwrap();
        let escape_target_canonical = std::fs::canonicalize(escape_target.path()).unwrap();
        let inside = ws.join("sub");
        std::fs::create_dir(&inside).unwrap();

        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let resolved = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(std::path::Path::new("sub")),
            &ws,
            &vars,
            CwdEscapePolicy::Deny,
        )
        .expect("sub is inside the workspace");
        assert_eq!(resolved, inside, "Deny should return the canonical path");

        // Simulate the swap that would race a real spawn: replace `sub`
        // with a symlink to a directory outside the workspace.
        std::fs::remove_dir(&inside).unwrap();
        std::os::unix::fs::symlink(&escape_target_canonical, &inside).unwrap();

        assert_ne!(
            resolved, escape_target_canonical,
            "resolved path must not be the post-swap escape target"
        );
    }

    /// `WarnAndAllow` also gets the symlink-free path, so the interactive path is
    /// not uniquely exposed to a swap.
    #[cfg(unix)]
    #[test]
    fn warn_and_allow_canonicalizes_inside_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = std::fs::canonicalize(tmp.path()).unwrap();
        let real = ws.join("real");
        std::fs::create_dir(&real).unwrap();
        let link = ws.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let vars = Variables::from_env(&ws).expect("UTF-8 path");
        let resolved = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(std::path::Path::new("link")),
            &ws,
            &vars,
            CwdEscapePolicy::WarnAndAllow,
        )
        .expect("inside-workspace symlink must be allowed under WarnAndAllow");
        assert_eq!(
            resolved, real,
            "WarnAndAllow must hand the kernel the symlink-free canonical path"
        );
    }

    /// After `invalidate`, a swapped workspace symlink is re-canonicalized.
    #[cfg(unix)]
    #[test]
    fn workspace_canonical_cache_re_canonicalizes_after_symlink_swap_and_invalidate() {
        let target_a = tempfile::tempdir().unwrap();
        let target_b = tempfile::tempdir().unwrap();
        let canonical_a = std::fs::canonicalize(target_a.path()).unwrap();
        let canonical_b = std::fs::canonicalize(target_b.path()).unwrap();
        assert_ne!(canonical_a, canonical_b, "two tempdirs must canonicalize to distinct paths");

        let parent = tempfile::tempdir().unwrap();
        let workspace = parent.path().join("ws-link");
        std::os::unix::fs::symlink(&canonical_a, &workspace).unwrap();

        let cache = WorkspaceCanonicalCache::new();
        let first = cache
            .get_or_compute(&workspace, |p| std::fs::canonicalize(p))
            .expect("first canonicalize must succeed");
        assert_eq!(first, canonical_a, "first call resolves to target_a");

        // Without invalidation the stale entry is served.
        std::fs::remove_file(&workspace).unwrap();
        std::os::unix::fs::symlink(&canonical_b, &workspace).unwrap();
        let stale = cache
            .get_or_compute(&workspace, |p| std::fs::canonicalize(p))
            .expect("cached entry survives without invalidation");
        assert_eq!(
            stale, canonical_a,
            "cache hit must return the original canonicalization until invalidated"
        );

        // After invalidation the new target is observed.
        cache.invalidate(&workspace);
        let refreshed = cache
            .get_or_compute(&workspace, |p| std::fs::canonicalize(p))
            .expect("post-invalidate canonicalize must succeed");
        assert_eq!(
            refreshed, canonical_b,
            "after invalidate, the swapped symlink must be re-canonicalized to target_b"
        );
    }

    /// The spawn path and the invalidate API share one cache instance.
    #[cfg(unix)]
    #[test]
    fn invalidate_workspace_cache_changes_subsequent_spawn_canonicalize() {
        let target_a = tempfile::tempdir().unwrap();
        let target_b = tempfile::tempdir().unwrap();
        let canonical_a = std::fs::canonicalize(target_a.path()).unwrap();
        let canonical_b = std::fs::canonicalize(target_b.path()).unwrap();
        std::fs::create_dir(canonical_a.join("inside")).unwrap();
        std::fs::create_dir(canonical_b.join("inside")).unwrap();

        let parent = tempfile::tempdir().unwrap();
        let workspace = parent.path().join("ws-link");
        std::os::unix::fs::symlink(&canonical_a, &workspace).unwrap();

        let cache = WorkspaceCanonicalCache::new();

        // Prime: `inside` resolves under target_a.
        let inside = workspace.join("inside");
        assert_eq!(
            detect_workspace_escape(&cache, &inside, &workspace, CwdEscapePolicy::WarnAndAllow),
            EscapeKind::Inside
        );

        // Joined paths are cached too, so a fresh path after the swap is checked
        // against the stale workspace canonical and misclassified.
        std::fs::create_dir(canonical_a.join("inside2")).unwrap();
        std::fs::create_dir(canonical_b.join("inside2")).unwrap();
        std::fs::remove_file(&workspace).unwrap();
        std::os::unix::fs::symlink(&canonical_b, &workspace).unwrap();
        let inside2 = workspace.join("inside2");
        assert_eq!(
            detect_workspace_escape(&cache, &inside2, &workspace, CwdEscapePolicy::WarnAndAllow),
            EscapeKind::Escapes,
            "stale workspace cache must mis-classify a freshly-issued path until invalidate"
        );

        // Invalidate clears descendants too, so the path reclassifies as inside.
        cache.invalidate(&workspace);
        assert_eq!(
            detect_workspace_escape(&cache, &inside2, &workspace, CwdEscapePolicy::WarnAndAllow),
            EscapeKind::Inside,
            "invalidate must let the spawn path re-canonicalize and reclassify"
        );
    }

    #[test]
    fn workspace_canonical_cache_evicts_lru_at_cap() {
        let cap = 4;
        let cache = WorkspaceCanonicalCache::with_capacity(cap);
        let keys: Vec<PathBuf> =
            (0..cap + 2).map(|i| PathBuf::from(format!("/tmp/ops-task-1063-key-{i}"))).collect();
        for k in &keys {
            cache.get_or_compute(k, |p| Ok(p.to_path_buf()));
        }
        let len = cache.inner.lock().unwrap().len();
        assert!(len <= cap, "cache residency {len} must be bounded by cap {cap}");
    }

    #[test]
    fn expand_err_to_io_does_not_leak_variable_name_in_message() {
        let err = ops_core::expand::ExpandError {
            var_name: "OPS_SECRET_TOKEN".to_string(),
            cause: std::env::VarError::NotPresent,
        };
        let io_err = expand_err_to_io(err);
        let msg = io_err.to_string();
        assert!(
            !msg.contains("OPS_SECRET_TOKEN"),
            "variable name leaked to user-facing message: {msg}"
        );
        assert_eq!(io_err.kind(), std::io::ErrorKind::InvalidInput);
        assert!(msg.contains("variable expansion failed"));
        assert_eq!(build_failure(&io_err), Some(BuildFailure::VariableExpansion));
    }
}
