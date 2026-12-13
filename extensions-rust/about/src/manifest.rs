//! Loading the workspace `Cargo.toml` for the Rust about providers.
//!
//! The loader consults the cache in [`crate::manifest_cache`] and resolves
//! member globs through [`crate::members`].

use ops_cargo_toml::{
    find_workspace_root_strict, CargoToml, CargoTomlProvider, FindWorkspaceRootError, Package,
    WorkspacePackage,
};
use ops_extension::{Context, DataProviderError};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::manifest_cache;
use crate::members::resolved_workspace_members;
use crate::workspace_root_cache;

/// A parsed manifest paired with its resolved `[workspace].members`.
///
/// Not `Deref<Target = CargoToml>`: the cached `workspace.members` stays the
/// literal glob spec, and the expanded list must not share a receiver with it.
#[derive(Clone, Debug)]
pub struct LoadedManifest {
    manifest: Arc<CargoToml>,
    /// Resolved workspace root; member joins use this, never the cwd.
    workspace_root: Arc<PathBuf>,
    resolved_members: Arc<Vec<String>>,
    /// Member → canonical `Cargo.toml`, computed once and shared across clones.
    canonical_member_manifests: Arc<OnceLock<HashMap<String, PathBuf>>>,
}

impl LoadedManifest {
    fn new(manifest: CargoToml, workspace_root: Arc<PathBuf>) -> Self {
        // A sibling field keeps the cached glob spec intact for other consumers.
        let resolved_members =
            Arc::new(resolved_workspace_members(&manifest, workspace_root.as_path()));
        Self {
            manifest: Arc::new(manifest),
            workspace_root,
            resolved_members,
            canonical_member_manifests: Arc::new(OnceLock::new()),
        }
    }

    /// The resolved workspace root. Join member paths onto this, never onto
    /// `ctx.working_directory`, or a run from a member crate finds no members.
    pub(crate) fn workspace_root(&self) -> &Path {
        self.workspace_root.as_path()
    }

    /// The `[package]` table, if this manifest declares one.
    pub(crate) fn package(&self) -> Option<&Package> {
        self.manifest.package.as_ref()
    }

    /// The `[workspace.package]` inheritance table, if present.
    pub(crate) fn workspace_package(&self) -> Option<&WorkspacePackage> {
        self.manifest.workspace.as_ref().and_then(|w| w.package.as_ref())
    }

    /// Whether this manifest declares a `[workspace]` table at all.
    pub(crate) fn declares_workspace(&self) -> bool {
        self.manifest.workspace.is_some()
    }

    /// The literal `[workspace].members` spec, e.g. `["crates/*"]`.
    #[cfg(test)]
    pub(crate) fn unexpanded_workspace_members_spec(&self) -> &[String] {
        self.manifest.workspace.as_ref().map_or(&[][..], |w| w.members.as_slice())
    }

    /// Resolved workspace members, deduped and sorted; empty without `[workspace]`.
    /// Consumers must not re-sort.
    pub(crate) fn resolved_members(&self) -> &[String] {
        self.resolved_members.as_slice()
    }

    /// Member → canonical `Cargo.toml` path, built once. A failed canonicalize
    /// falls back to the joined path (e.g. broken symlinks).
    pub(crate) fn canonical_member_manifests(&self) -> &HashMap<String, PathBuf> {
        self.canonical_member_manifests.get_or_init(|| {
            self.resolved_members()
                .iter()
                .map(|member| {
                    let crate_toml = self.workspace_root().join(member).join("Cargo.toml");
                    let canonical = std::fs::canonicalize(&crate_toml).unwrap_or(crate_toml);
                    (member.clone(), canonical)
                })
                .collect()
        })
    }

    /// Whether both handles share one parsed manifest, i.e. a cache hit.
    #[cfg(test)]
    pub(crate) fn shares_manifest_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.manifest, &other.manifest)
    }
}

/// Log a load failure: debug for a missing manifest, warn for a real error.
pub fn log_manifest_load_failure(err: &DataProviderError) {
    if is_manifest_missing(err) {
        tracing::debug!(
            error = %format_args!("{err:#}"),
            "Cargo.toml not found; Rust providers will produce empty results"
        );
    } else {
        tracing::warn!(
            error = %format_args!("{err:#}"),
            "failed to load workspace Cargo.toml"
        );
    }
}

fn is_manifest_missing(err: &(dyn std::error::Error + 'static)) -> bool {
    // The typed marker survives added context layers; the io `NotFound` check
    // covers IO errors raised outside the root walk.
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(err);
    while let Some(e) = current {
        if let Some(typed) = e.downcast_ref::<FindWorkspaceRootError>() {
            return typed.is_not_found();
        }
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            return io.kind() == std::io::ErrorKind::NotFound;
        }
        current = e.source();
    }
    false
}

/// Load `Cargo.toml` for the current context and resolve its member globs,
/// reusing the typed-manifest cache. The cache owns its lock scopes, so no
/// lock is held across IO or parsing.
///
/// # Errors
///
/// [`DataProviderError`] when the workspace root cannot be resolved or the
/// manifest cannot be read or parsed.
pub fn load_workspace_manifest(ctx: &mut Context) -> Result<LoadedManifest, DataProviderError> {
    // Resolve the root once; the cache key and every member join use it.
    let root = resolve_workspace_root(ctx)?;
    let freshness = manifest_cache::cargo_toml_freshness(&root);

    if ctx.is_refreshing() {
        manifest_cache::evict(&root);
    } else if let Some(cached) = manifest_cache::probe(&root, freshness) {
        return Ok(cached);
    }

    let loaded = LoadedManifest::new(parse_manifest(ctx, &root)?, Arc::clone(&root));
    manifest_cache::insert(&root, freshness, &loaded);
    Ok(loaded)
}

/// Resolve the canonical workspace root via the strict finder, which rejects a
/// `Cargo.toml` planted at a symlinked ancestor's target. Memoized per cwd;
/// `ctx.refresh` re-resolves, and failures are never memoized.
fn resolve_workspace_root(ctx: &Context) -> Result<Arc<PathBuf>, DataProviderError> {
    let cwd = ctx.working_directory();
    if !ctx.is_refreshing() {
        if let Some(root) = workspace_root_cache::probe(cwd) {
            return Ok(root);
        }
    }
    let root = find_workspace_root_strict(cwd).map_err(|err| {
        tracing::debug!(
            cwd = ?cwd.display(),
            error = ?err,
            "strict workspace-root resolution failed; surfacing typed error"
        );
        DataProviderError::from(anyhow::Error::from(err))
    })?;
    let root = Arc::new(root);
    workspace_root_cache::insert(cwd, &root);
    Ok(root)
}

/// The `ctx.cached` arm serves consumers that filled the JSON cache; the
/// typed miss path skips the `serde_json::Value` round-trip.
fn parse_manifest(ctx: &mut Context, root: &Path) -> Result<CargoToml, DataProviderError> {
    if let Some(cached) = ctx.cached(ops_cargo_toml::DATA_PROVIDER_NAME) {
        // Deserialize from the borrowed value, avoiding a deep clone.
        return CargoToml::deserialize(cached.as_ref())
            .map_err(DataProviderError::computation_error);
    }
    // Pass the resolved root so the provider skips discovery.
    CargoTomlProvider::with_root(root.to_path_buf()).provide_typed(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_extension::Context;

    fn canonical(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).expect("canonicalize tempdir")
    }

    /// The cached view freezes the member set (the cache's documented contract):
    /// a crate added after the first load must not appear.
    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn resolved_workspace_members_are_amortised_via_typed_manifest_cache() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();
        let crates = root.join("crates");
        std::fs::create_dir(&crates).unwrap();
        let foo = crates.join("foo");
        std::fs::create_dir(&foo).unwrap();
        std::fs::write(foo.join("Cargo.toml"), "[package]\nname=\"foo\"\nversion=\"0.1.0\"\n")
            .unwrap();
        manifest_cache::evict(&canonical(root));

        let mut ctx = Context::test_context(root.to_path_buf());
        let first = load_workspace_manifest(&mut ctx).expect("first load");
        let resolved_first = first.resolved_members().to_vec();
        assert_eq!(resolved_first, vec!["crates/foo".to_string()]);

        // A re-walk would now include `crates/bar`.
        let bar = crates.join("bar");
        std::fs::create_dir(&bar).unwrap();
        std::fs::write(bar.join("Cargo.toml"), "[package]\nname=\"bar\"\nversion=\"0.1.0\"\n")
            .unwrap();

        let second = load_workspace_manifest(&mut ctx).expect("second load");
        assert!(
            first.shares_manifest_with(&second),
            "second call must serve the cached Arc, proving no re-walk"
        );
        assert_eq!(
            second.resolved_members().to_vec(),
            resolved_first,
            "resolved members must be the cached snapshot, not re-walked"
        );

        manifest_cache::evict(&canonical(root));
    }

    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn cached_manifest_preserves_original_glob_spec_across_calls() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();
        std::fs::create_dir_all(root.join("crates/foo")).unwrap();
        std::fs::write(
            root.join("crates/foo/Cargo.toml"),
            "[package]\nname=\"foo\"\nversion=\"0.1.0\"\n",
        )
        .unwrap();
        manifest_cache::evict(&canonical(root));

        let mut ctx = Context::test_context(root.to_path_buf());
        let first = load_workspace_manifest(&mut ctx).expect("first load");
        let second = load_workspace_manifest(&mut ctx).expect("second load");

        assert!(first.shares_manifest_with(&second), "second call must serve the cached Arc");

        assert_eq!(
            first.unexpanded_workspace_members_spec(),
            &["crates/*".to_string()][..],
            "cached manifest must preserve the original glob spec, not the expanded list"
        );

        assert_eq!(
            first.resolved_members(),
            second.resolved_members(),
            "repeated calls must yield the same resolved members"
        );
        assert_eq!(
            first.resolved_members(),
            &["crates/foo".to_string()][..],
            "resolved view must reflect glob expansion"
        );

        manifest_cache::evict(&canonical(root));
    }

    /// Globs must expand under the root, not `<cwd>/crates`.
    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn members_resolve_against_the_root_not_the_cwd() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        for name in ["alpha", "beta"] {
            let crate_dir = root.join("crates").join(name);
            std::fs::create_dir_all(crate_dir.join("src")).unwrap();
            std::fs::write(
                crate_dir.join("Cargo.toml"),
                format!("[package]\nname=\"{name}\"\nversion=\"0.1.0\"\n"),
            )
            .unwrap();
        }
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();
        manifest_cache::evict(&canonical(root));

        let mut sub_ctx = Context::test_context(root.join("crates/alpha/src"));
        let loaded = load_workspace_manifest(&mut sub_ctx).expect("load from subdirectory");

        assert_eq!(
            loaded.resolved_members(),
            &["crates/alpha".to_string(), "crates/beta".to_string()][..],
            "globs must expand against the resolved workspace root"
        );
        assert_eq!(
            loaded.workspace_root(),
            canonical(root),
            "the loaded manifest must carry the resolved root"
        );

        manifest_cache::evict(&canonical(root));
    }

    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn canonical_member_manifests_resolve_against_the_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let crate_dir = root.join("crates/alpha");
        std::fs::create_dir_all(crate_dir.join("src")).unwrap();
        std::fs::write(
            crate_dir.join("Cargo.toml"),
            "[package]\nname=\"alpha\"\nversion=\"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();
        manifest_cache::evict(&canonical(root));

        let mut sub_ctx = Context::test_context(crate_dir.join("src"));
        let loaded = load_workspace_manifest(&mut sub_ctx).expect("load from subdirectory");
        let map = loaded.canonical_member_manifests();

        assert_eq!(
            map.get("crates/alpha"),
            Some(&canonical(&crate_dir.join("Cargo.toml"))),
            "member manifests must be joined onto the workspace root"
        );

        manifest_cache::evict(&canonical(root));
    }

    /// A nearer `[workspace]` added after the first load would stop a second
    /// walk, so the unchanged root proves the walk was memoized.
    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn workspace_root_resolution_is_memoized_per_cwd() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let member = root.join("crates/alpha");
        std::fs::create_dir_all(member.join("src")).unwrap();
        std::fs::write(member.join("Cargo.toml"), "[package]\nname=\"alpha\"\nversion=\"0.1.0\"\n")
            .unwrap();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();
        let cwd = member.join("src");
        manifest_cache::evict(&canonical(root));
        workspace_root_cache::evict(&cwd);

        let mut ctx = Context::test_context(cwd.clone());
        let first = load_workspace_manifest(&mut ctx).expect("first load");
        assert_eq!(first.workspace_root(), canonical(root));

        // A fresh walk from the same cwd would now stop at `crates/alpha`.
        std::fs::write(
            member.join("Cargo.toml"),
            "[workspace]\nmembers = []\n\n[package]\nname=\"alpha\"\nversion=\"0.1.0\"\n",
        )
        .unwrap();

        let second = load_workspace_manifest(&mut ctx).expect("second load");
        assert_eq!(
            second.workspace_root(),
            canonical(root),
            "the memoized root must be reused instead of re-walking the ancestors"
        );

        // `ctx.refresh` bypasses the memo and finds the nearer root.
        let mut refreshing = Context::test_context(cwd.clone()).with_refresh();
        let refreshed = load_workspace_manifest(&mut refreshing).expect("refreshed load");
        assert_eq!(
            refreshed.workspace_root(),
            canonical(&member),
            "ctx.refresh must bypass the memo and re-resolve the root"
        );

        manifest_cache::evict(&canonical(root));
        manifest_cache::evict(&canonical(&member));
        workspace_root_cache::evict(&cwd);
    }

    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn missing_manifest_surfaces_the_typed_not_found_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut ctx = Context::test_context(dir.path().to_path_buf());
        let err = load_workspace_manifest(&mut ctx).expect_err("no Cargo.toml anywhere");
        assert!(
            format!("{err:#}").contains("no Cargo.toml found"),
            "expected the workspace-root NotFound error, got: {err:#}"
        );
    }

    /// The typed marker must be reachable through `SharedError`'s source chain.
    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn a_missing_manifest_is_classified_as_not_found_and_logged_at_debug() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cwd = dir.path().to_path_buf();
        workspace_root_cache::evict(&cwd);

        let mut ctx = Context::test_context(cwd.clone());
        let err = load_workspace_manifest(&mut ctx).expect_err("no Cargo.toml anywhere");

        assert!(
            is_manifest_missing(&err),
            "the typed NotFound marker must be reachable through the chain: {err:#}"
        );

        let (logs, ()) = ops_core::test_utils::capture_tracing(tracing::Level::DEBUG, || {
            log_manifest_load_failure(&err);
        });

        assert!(
            logs.contains("Cargo.toml not found"),
            "expected the debug classification, got: {logs}"
        );
        assert!(
            !logs.contains("failed to load workspace Cargo.toml"),
            "a directory that is not a Rust project must not warn: {logs}"
        );

        workspace_root_cache::evict(&cwd);
    }

    #[serial_test::serial(typed_manifest_cache)]
    #[test]
    fn an_unparseable_manifest_is_not_classified_as_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(root.join("Cargo.toml"), "[workspace\nthis is not toml").unwrap();
        let cwd = root.to_path_buf();
        manifest_cache::evict(&canonical(root));
        workspace_root_cache::evict(&cwd);

        let mut ctx = Context::test_context(cwd.clone());
        let err = load_workspace_manifest(&mut ctx).expect_err("malformed manifest must fail");
        assert!(
            !is_manifest_missing(&err),
            "a parse failure must not be mistaken for an absent manifest: {err:#}"
        );

        manifest_cache::evict(&canonical(root));
        workspace_root_cache::evict(&cwd);
    }
}
