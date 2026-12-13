//! Rust-specific `project_units` data provider.
//!
//! LOC/file counts are added by the generic `run_about_units` runner when
//! `SQLite` is available.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ops_about::cards::format_unit_name;
use ops_cargo_toml::CargoToml;
use ops_core::project_identity::{ProjectUnit, UnitTarget};
use ops_extension::{Context, DataProvider, DataProviderError};

use crate::manifest::{load_workspace_manifest, log_manifest_load_failure};
use crate::members::member_path_is_workspace_safe_or_warn;

/// Subset of crate manifest metadata used by the `project_units` provider.
#[derive(Debug, Default, Clone)]
pub struct CrateMetadata {
    /// `[package].name`; `None` when the manifest could not be read or parsed.
    pub name: Option<String>,
    /// `[package].version`; `None` on read or parse failure.
    pub version: Option<String>,
    /// `[package].description`; `None` on read or parse failure.
    pub description: Option<String>,
    /// `true` when the manifest says `version.workspace = true`, so the
    /// caller resolves the version from `[workspace.package]`.
    pub version_inherited: bool,
}

/// Registry key of the `project_units` provider declared in this module.
pub const PROVIDER_NAME: &str = "project_units";

/// Data provider serving workspace-member units.
pub struct RustUnitsProvider;

impl DataProvider for RustUnitsProvider {
    fn name(&self) -> &'static str {
        PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let manifest = match load_workspace_manifest(ctx) {
            Ok(m) => m,
            Err(e) => {
                log_manifest_load_failure(&e);
                return Ok(serde_json::to_value(Vec::<ProjectUnit>::new())?);
            }
        };
        let dep_counts = crate_dep_counts(ctx);
        let targets = ctx
            .cached(ops_metadata::DATA_PROVIDER_NAME)
            .map_or_default(|metadata| crate_targets(metadata));

        let canonical_manifests = manifest.canonical_member_manifests();
        let workspace_version = manifest.workspace_package().and_then(|p| p.version.as_deref());
        let units: Vec<ProjectUnit> = manifest
            .resolved_members()
            .iter()
            .map(String::as_str)
            .filter(|member| member_is_unit_safe(member))
            .map(|member| {
                build_unit(
                    member,
                    manifest.workspace_root(),
                    workspace_version,
                    &MemberLookups {
                        canonical_manifests,
                        dep_counts: &dep_counts,
                        targets: &targets,
                    },
                )
            })
            .collect();

        serde_json::to_value(&units).map_err(DataProviderError::from)
    }
}

/// Per-crate dep counts keyed by `crate_manifest_path`; a bare package name
/// collides for renamed or duplicate-named members.
fn crate_dep_counts(ctx: &Context) -> HashMap<String, i64> {
    ops_sqlite::get_db(ctx).map_or_else(HashMap::new, |db| {
        ops_sqlite::sql::query_or_warn(
            "query_crate_dep_counts",
            "per-crate dep_counts will be empty",
            HashMap::<String, i64>::new(),
            || ops_sqlite::sql::query_crate_dep_counts(db),
        )
    })
}

/// Build targets per package, keyed by cargo metadata's canonical
/// `manifest_path`. Only kind and name are kept; `src_path` is checkout-dependent.
fn crate_targets(metadata: &serde_json::Value) -> HashMap<PathBuf, Vec<UnitTarget>> {
    metadata
        .get("packages")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|package| {
            let manifest = package.get("manifest_path")?.as_str()?;
            let mut targets: Vec<UnitTarget> = package
                .get("targets")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|target| {
                    let name = target.get("name")?.as_str()?;
                    let kind = target
                        .get("kind")?
                        .as_array()?
                        .iter()
                        .filter_map(|k| k.as_str().map(str::to_string))
                        .collect();
                    Some(UnitTarget::new(kind, name))
                })
                .collect();
            targets.sort();
            Some((PathBuf::from(manifest), targets))
        })
        .collect()
}

/// Re-validate even though `resolved_workspace_members` already filters, so
/// no caller can drive `root.join(member)` outside the workspace.
fn member_is_unit_safe(member: &str) -> bool {
    member_path_is_workspace_safe_or_warn(member, "units provider")
}

/// Per-workspace lookup tables [`build_unit`] consults for every member.
struct MemberLookups<'a> {
    /// Member path → canonical `Cargo.toml` path.
    canonical_manifests: &'a HashMap<String, PathBuf>,
    /// Canonical manifest path → dependency count.
    dep_counts: &'a HashMap<String, i64>,
    /// Canonical manifest path → build targets.
    targets: &'a HashMap<PathBuf, Vec<UnitTarget>>,
}

/// Assemble one [`ProjectUnit`]; `workspace_root` is the resolved root, not the cwd.
fn build_unit(
    member: &str,
    workspace_root: &Path,
    workspace_version: Option<&str>,
    lookups: &MemberLookups<'_>,
) -> ProjectUnit {
    let MemberLookups { canonical_manifests, dep_counts, targets } = lookups;
    let crate_toml = workspace_root.join(member).join("Cargo.toml");
    let CrateMetadata { name: pkg_name, version, description, version_inherited } =
        read_crate_metadata(&crate_toml);
    // Cargo metadata keys on canonical paths, so the lookup must too.
    let canonical_manifest_path = canonical_manifests.get(member).cloned().unwrap_or_else(|| {
        std::fs::canonicalize(&crate_toml).unwrap_or_else(|_| crate_toml.clone())
    });

    let mut unit = ProjectUnit::new(format_unit_name(member), member.to_string());
    unit.version =
        version.or_else(|| workspace_version.filter(|_| version_inherited).map(str::to_string));
    unit.description = description;
    unit.dep_count =
        resolve_dep_count(member, pkg_name.as_deref(), &canonical_manifest_path, dep_counts);
    unit.package_name = pkg_name;
    unit.targets = targets.get(&canonical_manifest_path).cloned().unwrap_or_default();
    unit
}

/// Resolve a member's dependency count, logging why when it comes up empty.
fn resolve_dep_count(
    member: &str,
    package_name: Option<&str>,
    canonical_manifest_path: &Path,
    dep_counts: &HashMap<String, i64>,
) -> Option<i64> {
    if package_name.is_none() {
        tracing::debug!(member = ?member, "no package name resolved for member; dep_count unavailable");
        return None;
    }
    // A non-UTF-8 path skips the lookup rather than keying on a lossy name.
    let Some(key) = canonical_manifest_path.to_str() else {
        tracing::debug!(
            member = ?member,
            manifest_path = ?canonical_manifest_path,
            "canonical manifest_path is not valid UTF-8; skipping dep_count lookup"
        );
        return None;
    };
    let lookup = dep_counts.get(key).copied();
    if lookup.is_none() {
        tracing::debug!(
            member = ?member,
            manifest_path = ?key,
            "no dep_count row for canonical manifest_path"
        );
    }
    lookup
}

/// Read package name, version, and description from a crate's Cargo.toml.
///
/// Returns an all-`None` [`CrateMetadata`] on failure. `NotFound` is silent,
/// other read errors log at `debug` and parse errors at `warn`.
pub fn read_crate_metadata(crate_toml_path: &Path) -> CrateMetadata {
    // Capped: this fans out across every workspace member.
    let content = match ops_core::text::read_capped_to_string(crate_toml_path) {
        Ok(c) => c,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                // Debug-format so a hostile member name cannot forge log records.
                tracing::debug!(
                    path = ?crate_toml_path.display(),
                    error = ?e,
                    "failed to read crate manifest"
                );
            }
            return CrateMetadata::default();
        }
    };

    let parsed = match CargoToml::parse(&content) {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!(
                path = ?crate_toml_path.display(),
                error = ?e,
                "failed to parse crate manifest as TOML"
            );
            return CrateMetadata::default();
        }
    };

    let name = parsed.package_name().map(str::to_string);
    let version = parsed.package_version().map(str::to_string);
    let description =
        parsed.package.as_ref().and_then(|p| p.description.as_str()).map(str::to_string);

    let version_inherited = parsed.package.as_ref().is_some_and(|p| {
        matches!(p.version, ops_cargo_toml::InheritableField::Inherited { workspace: true })
    });

    CrateMetadata { name, version, description, version_inherited }
}

/// Resolve display name for a member from its Cargo.toml, falling back to
/// the capitalized last path segment. Absolute and `..` members skip the read.
pub fn resolve_crate_display_name(member: &str, workspace_root: &Path) -> String {
    if !member_path_is_workspace_safe_or_warn(member, "display-name resolver") {
        return format_unit_name(member);
    }
    let toml_path = workspace_root.join(member).join("Cargo.toml");
    read_crate_metadata(&toml_path).name.unwrap_or_else(|| format_unit_name(member))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_core::test_utils::capture_tracing;

    /// Swapping `path = ?…` for `path = %…` must fail this: hostile member names
    /// must not forge log records.
    #[cfg(unix)]
    #[test]
    fn crate_metadata_breadcrumbs_debug_escape_control_characters() {
        let dir = tempfile::tempdir().expect("tempdir");
        let hostile = dir.path().canonicalize().unwrap().join("a\nb\u{1b}[31mc");
        std::fs::create_dir_all(&hostile).unwrap();

        // (a) Non-`NotFound` read failure: the manifest path is a directory.
        let as_dir = hostile.join("Cargo.toml");
        std::fs::create_dir_all(&as_dir).unwrap();
        // (b) parse failure: a sibling member with malformed TOML.
        let malformed_dir = dir.path().canonicalize().unwrap().join("m\nalformed\u{1b}[31m");
        std::fs::create_dir_all(&malformed_dir).unwrap();
        let malformed = malformed_dir.join("Cargo.toml");
        std::fs::write(&malformed, "[package\nname = \"unterminated\n").unwrap();

        let (logs, ()) = capture_tracing(tracing::Level::DEBUG, || {
            assert!(read_crate_metadata(&as_dir).name.is_none());
            assert!(read_crate_metadata(&malformed).name.is_none());
        });

        assert!(
            logs.contains("failed to read crate manifest"),
            "expected the read-failure debug breadcrumb, got: {logs}"
        );
        assert!(
            logs.contains("failed to parse crate manifest as TOML"),
            "expected the parse-failure warn breadcrumb, got: {logs}"
        );
        assert!(!logs.contains('\u{1b}'), "raw ESC must not reach the log lines: {logs:?}");
        // Only the path fields carry embedded newlines; a `%` formatter would
        // emit them raw and split the log record.
        assert_eq!(logs.lines().count(), 2, "each breadcrumb must stay on one line, got: {logs:?}");
        assert!(
            logs.contains("\\u{1b}"),
            "paths must be Debug-escaped in the log lines, got: {logs}"
        );
    }

    /// Swapping `?` for `%` in the shared rejection warn must fail this.
    #[test]
    fn member_safety_breadcrumbs_debug_escape_control_characters() {
        let dir = tempfile::tempdir().expect("tempdir");
        let hostile = "../a\nb\u{1b}[31mc";

        let (logs, ()) = capture_tracing(tracing::Level::WARN, || {
            // Both entry points reject independently, so both warn.
            assert!(!member_is_unit_safe(hostile));
            let _ = resolve_crate_display_name(hostile, dir.path());
        });

        assert!(
            logs.contains("rejecting absolute or `..` workspace member"),
            "expected the shared rejection breadcrumb, got: {logs}"
        );
        assert!(!logs.contains('\u{1b}'), "raw ESC must not reach the log lines: {logs:?}");
        assert_eq!(logs.lines().count(), 2, "each breadcrumb must stay on one line, got: {logs:?}");
        assert!(
            logs.contains("\\u{1b}"),
            "member must be Debug-escaped in the log lines, got: {logs}"
        );
        assert!(
            logs.contains("\\n"),
            "the embedded newline must be escaped, not emitted raw, got: {logs:?}"
        );
    }

    #[test]
    fn read_crate_metadata_basic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("Cargo.toml");
        std::fs::write(
            &path,
            "[package]\nname = \"foo\"\nversion = \"1.0.0\"\ndescription = \"a foo\"\n",
        )
        .unwrap();
        let meta = read_crate_metadata(&path);
        assert_eq!(meta.name.as_deref(), Some("foo"));
        assert_eq!(meta.version.as_deref(), Some("1.0.0"));
        assert_eq!(meta.description.as_deref(), Some("a foo"));
    }

    #[test]
    fn build_unit_resolves_inherited_version_and_package_name() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("crates/foo")).unwrap();
        std::fs::write(
            root.join("crates/foo/Cargo.toml"),
            "[package]\nname = \"foo-pkg\"\nversion.workspace = true\n",
        )
        .unwrap();
        let meta = read_crate_metadata(&root.join("crates/foo/Cargo.toml"));
        assert!(meta.version_inherited);
        assert!(meta.version.is_none());

        let unit = build_unit(
            "crates/foo",
            &root,
            Some("0.65.0"),
            &MemberLookups {
                canonical_manifests: &HashMap::new(),
                dep_counts: &HashMap::new(),
                targets: &HashMap::new(),
            },
        );
        assert_eq!(unit.version.as_deref(), Some("0.65.0"));
        assert_eq!(unit.package_name.as_deref(), Some("foo-pkg"));
        assert!(unit.targets.is_empty(), "no metadata → no targets");
    }

    #[test]
    fn build_unit_attaches_targets_from_cargo_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("crates/foo")).unwrap();
        let manifest = root.join("crates/foo/Cargo.toml");
        std::fs::write(&manifest, "[package]\nname = \"foo\"\nversion = \"1.0.0\"\n").unwrap();
        let metadata = serde_json::json!({
            "packages": [{
                "name": "foo",
                "manifest_path": manifest.to_str().unwrap(),
                "targets": [
                    {"kind": ["bin"], "name": "foo", "src_path": "/abs/src/main.rs"},
                    {"kind": ["lib"], "name": "foo", "src_path": "/abs/src/lib.rs"},
                    {"kind": ["test"], "name": "it", "src_path": "/abs/tests/it.rs"}
                ]
            }]
        });
        let targets = crate_targets(&metadata);

        let unit = build_unit(
            "crates/foo",
            &root,
            None,
            &MemberLookups {
                canonical_manifests: &HashMap::new(),
                dep_counts: &HashMap::new(),
                targets: &targets,
            },
        );
        assert_eq!(
            unit.targets,
            vec![
                UnitTarget::new(vec!["bin".to_string()], "foo"),
                UnitTarget::new(vec!["lib".to_string()], "foo"),
                UnitTarget::new(vec!["test".to_string()], "it"),
            ]
        );
        let text = serde_json::to_string(&unit.targets).unwrap();
        assert!(!text.contains("src_path") && !text.contains("/abs"), "{text}");
    }

    #[test]
    fn read_crate_metadata_missing() {
        let meta = read_crate_metadata(Path::new("/nonexistent/Cargo.toml"));
        assert!(meta.name.is_none());
        assert!(meta.version.is_none());
        assert!(meta.description.is_none());
    }

    #[test]
    fn read_crate_metadata_malformed_toml() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("Cargo.toml");
        std::fs::write(&path, "[package\nname = \"unterminated\n").unwrap();
        let meta = read_crate_metadata(&path);
        assert!(meta.name.is_none());
        assert!(meta.version.is_none());
        assert!(meta.description.is_none());
    }

    #[test]
    fn resolve_crate_display_name_with_toml() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("crates/my-lib")).unwrap();
        std::fs::write(root.join("crates/my-lib/Cargo.toml"), "[package]\nname = \"ops-my-lib\"\n")
            .unwrap();
        assert_eq!(resolve_crate_display_name("crates/my-lib", &root), "ops-my-lib");
    }

    #[test]
    fn resolve_dep_count_hits_missing_and_nameless() {
        let mut dep_counts = HashMap::new();
        dep_counts.insert("/ws/crates/foo/Cargo.toml".to_string(), 7);

        assert_eq!(
            resolve_dep_count(
                "crates/foo",
                Some("foo"),
                Path::new("/ws/crates/foo/Cargo.toml"),
                &dep_counts
            ),
            Some(7),
            "a canonical manifest_path present in the map resolves"
        );
        assert_eq!(
            resolve_dep_count(
                "crates/bar",
                Some("bar"),
                Path::new("/ws/crates/bar/Cargo.toml"),
                &dep_counts
            ),
            None,
            "a member with no dep_count row yields None"
        );
        assert_eq!(
            resolve_dep_count(
                "crates/foo",
                None,
                Path::new("/ws/crates/foo/Cargo.toml"),
                &dep_counts
            ),
            None,
            "a member with no package name never reaches the lookup"
        );
    }

    #[cfg(unix)]
    #[test]
    fn resolve_dep_count_skips_non_utf8_manifest_path() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let mut dep_counts = HashMap::new();
        // The lossy rendering of the path below; a `to_string_lossy` regression
        // would key on exactly this.
        let lossy = Path::new(OsStr::from_bytes(b"/ws/n\xC3\x28/Cargo.toml"))
            .to_string_lossy()
            .into_owned();
        dep_counts.insert(lossy, 3);

        let path = Path::new(OsStr::from_bytes(b"/ws/n\xC3\x28/Cargo.toml"));
        assert!(path.to_str().is_none(), "test premise: path is not UTF-8");
        assert_eq!(
            resolve_dep_count("crates/n", Some("n"), path, &dep_counts),
            None,
            "a non-UTF-8 manifest path must not resolve via a lossy key"
        );
    }

    /// The hostile `escape` sibling lives inside this test's tempdir: a fixed
    /// path like `/tmp/escape` would race across concurrent runs and could pass
    /// for the wrong reason.
    #[test]
    #[serial_test::serial(typed_manifest_cache)]
    fn provide_drops_absolute_and_traversal_members() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("ws");
        std::fs::create_dir_all(&root).unwrap();
        // A regression would surface the planted manifest's `hostile` unit.
        let hostile = dir.path().join("escape");
        std::fs::create_dir_all(&hostile).unwrap();
        std::fs::write(
            hostile.join("Cargo.toml"),
            "[package]\nname = \"hostile\"\nversion = \"0.0.0\"\n",
        )
        .unwrap();

        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"../escape\", \"/abs\"]\n",
        )
        .unwrap();

        let mut ctx = Context::test_context(root);
        let v = RustUnitsProvider.provide(&mut ctx).expect("provide");
        let arr = v.as_array().expect("array");
        assert!(arr.is_empty(), "absolute and `..` members must produce zero units, got: {arr:?}");
    }

    #[test]
    #[serial_test::serial(typed_manifest_cache)]
    fn rust_units_provider_traversal_order_is_stable_across_provides() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for name in ["zeta", "alpha", "mu", "beta"] {
            let crate_dir = root.join(format!("crates/{name}"));
            std::fs::create_dir_all(&crate_dir).unwrap();
            std::fs::write(
                crate_dir.join("Cargo.toml"),
                format!("[package]\nname=\"{name}\"\nversion=\"0.1.0\"\n"),
            )
            .unwrap();
        }
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();

        let mut ctx = Context::test_context(root.to_path_buf());
        let v1 = RustUnitsProvider.provide(&mut ctx).expect("provide1");
        let v2 = RustUnitsProvider.provide(&mut ctx).expect("provide2");

        let order1 = unit_paths(&v1);
        let order2 = unit_paths(&v2);
        assert_eq!(order1, order2, "traversal order must be stable");
        let mut sorted = order1.clone();
        sorted.sort();
        assert_eq!(order1, sorted, "must traverse in sorted order");
    }

    fn unit_paths(v: &serde_json::Value) -> Vec<String> {
        v.as_array()
            .expect("array")
            .iter()
            .filter_map(|u| u.get("path").and_then(|p| p.as_str()).map(String::from))
            .collect()
    }

    /// Two members named `lib` must not collide on the bare package name.
    #[test]
    #[serial_test::serial(typed_manifest_cache)]
    fn rust_units_provider_handles_duplicate_named_members() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for parent in ["a", "b"] {
            let crate_dir = root.join(parent).join("lib");
            std::fs::create_dir_all(&crate_dir).unwrap();
            std::fs::write(
                crate_dir.join("Cargo.toml"),
                "[package]\nname = \"lib\"\nversion = \"0.1.0\"\n",
            )
            .unwrap();
        }
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"a/lib\", \"b/lib\"]\n")
            .unwrap();

        let mut ctx = Context::test_context(root.to_path_buf());
        let v = RustUnitsProvider.provide(&mut ctx).expect("provide");
        let arr = v.as_array().expect("array");
        assert_eq!(
            arr.len(),
            2,
            "duplicate-named members must each surface as a distinct unit, got: {arr:?}"
        );
        let paths: std::collections::BTreeSet<&str> =
            arr.iter().filter_map(|u| u.get("path").and_then(|p| p.as_str())).collect();
        assert!(paths.contains("a/lib"));
        assert!(paths.contains("b/lib"));
    }

    /// Clearing the cache between runs makes the equality come from root-relative
    /// resolution, not a shared cache hit.
    #[test]
    #[serial_test::serial(typed_manifest_cache)]
    fn providers_agree_between_root_and_subdirectory_cwd() {
        use crate::coverage_provider::RustCoverageProvider;
        use crate::identity::RustIdentityProvider;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for name in ["alpha", "beta", "gamma"] {
            let crate_dir = root.join(format!("crates/{name}/src"));
            std::fs::create_dir_all(&crate_dir).unwrap();
            std::fs::write(
                root.join(format!("crates/{name}/Cargo.toml")),
                format!("[package]\nname=\"{name}\"\nversion=\"0.1.0\"\n"),
            )
            .unwrap();
        }
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();

        let canonical_root = std::fs::canonicalize(root).expect("canonicalize");
        let run = |cwd: std::path::PathBuf| {
            crate::manifest_cache::evict(&canonical_root);
            let mut ctx = Context::test_context(cwd);
            let units = RustUnitsProvider.provide(&mut ctx).expect("units");
            let identity = RustIdentityProvider.provide(&mut ctx).expect("identity");
            let coverage = RustCoverageProvider.provide(&mut ctx).expect("coverage");
            (units, identity, coverage)
        };

        let (root_units, root_identity, root_coverage) = run(root.to_path_buf());
        let (sub_units, sub_identity, sub_coverage) = run(root.join("crates/alpha/src"));

        assert_eq!(
            unit_paths(&root_units),
            vec!["crates/alpha", "crates/beta", "crates/gamma"],
            "premise: the root run sees all three glob members"
        );
        assert_eq!(
            unit_paths(&sub_units),
            unit_paths(&root_units),
            "a subdirectory cwd must resolve the same workspace members"
        );
        assert_eq!(
            sub_identity.get("module_count"),
            root_identity.get("module_count"),
            "module_count must not depend on the cwd"
        );
        assert_eq!(
            root_identity.get("module_count").and_then(serde_json::Value::as_u64),
            Some(3),
            "premise: module_count counts the expanded members"
        );
        assert_eq!(sub_coverage, root_coverage, "coverage must not depend on the cwd");

        crate::manifest_cache::evict(&canonical_root);
    }

    #[test]
    fn resolve_crate_display_name_missing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(resolve_crate_display_name("crates/nothing", dir.path()), "Nothing");
    }
}
