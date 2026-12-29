//! Rust-specific `review_targets` data provider.
//!
//! A Cargo workspace yields one target per resolved member and a single-package project its
//! root package at `.`; a hybrid manifest yields both, since a root `[package]` is an implicit
//! member. A workspace with no members yields an empty list; a manifest with neither table is a
//! typed error.

use ops_about::cards::format_unit_name;
use ops_about_rust::{
    member_path_is_workspace_safe_or_warn, read_crate_metadata, resolved_workspace_members,
    ROOT_MEMBER,
};
use ops_cargo_toml::{find_workspace_root_strict, CargoToml, CargoTomlProvider};
use ops_create_review_tasks::disambiguate_target_names;
use ops_extension::{Context, DataProvider, DataProviderError};

/// Review skill the subtask titles reference.
pub const SKILL_NAME: &str = "code-review-rust";

/// Member path of the root package; equals what `resolved_workspace_members` emits for any
/// spelling of a root member, so the hybrid dedup compares by equality.
const ROOT_PACKAGE_PATH: &str = ROOT_MEMBER;

pub struct RustReviewTargetsProvider;

impl DataProvider for RustReviewTargetsProvider {
    fn name(&self) -> &'static str {
        ops_create_review_tasks::DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let root = find_workspace_root_strict(ctx.working_directory())
            .map_err(DataProviderError::computation_error)?;
        let manifest = CargoTomlProvider::with_root(root.clone()).provide_typed(ctx)?;
        let members = resolved_workspace_members(&manifest, &root);

        // A root `[package]` is an implicit workspace member; `resolved_workspace_members` spells
        // a root member only as `ROOT_MEMBER`, so equality is the whole dedup check.
        let mut targets: Vec<(String, String)> = Vec::new();
        if !members.iter().any(|m| m == ROOT_PACKAGE_PATH) {
            if let Some(name) = manifest.package_name() {
                targets.push((name.to_string(), ROOT_PACKAGE_PATH.to_string()));
            }
        }
        if members.is_empty() && targets.is_empty() {
            match manifest.workspace_members() {
                Some(patterns) if !patterns.is_empty() => {
                    return Err(unmatched_members(patterns, &root));
                }
                // A `[workspace]` without members is a valid, empty project; the engine decides.
                _ if manifest.workspace.is_some() => {}
                _ => return Err(neither_reviewable_shape(&manifest, &root)),
            }
        }
        targets.extend(
            members.iter().map(|member| (member_target_name(member, &root), member.clone())),
        );
        disambiguate_target_names(&mut targets);

        let targets: Vec<serde_json::Value> = targets
            .into_iter()
            .map(|(name, path)| serde_json::json!({ "name": name, "path": path }))
            .collect();

        Ok(serde_json::json!({
            "skill": SKILL_NAME,
            "targets": targets,
        }))
    }
}

/// The typed error for declared members that resolve to nothing: a typo or an unreadable
/// directory, not an empty project.
fn unmatched_members(patterns: &[String], root: &std::path::Path) -> DataProviderError {
    DataProviderError::computation_failed(format!(
        "[workspace] members {patterns:?} of the manifest at {:?} match no readable crate",
        root.display()
    ))
}

/// The typed error for a manifest with neither reviewable shape.
fn neither_reviewable_shape(manifest: &CargoToml, root: &std::path::Path) -> DataProviderError {
    debug_assert!(
        manifest.package_name().is_none(),
        "caller must only reach here when the root package does not exist"
    );
    DataProviderError::computation_failed(format!(
        "manifest at {:?} declares no [workspace] members and no [package].name; \
         create-review-tasks needs at least one review target",
        root.display()
    ))
}

/// Review-target name for one workspace member: its cargo package name, or
/// the capitalized display name when the manifest is absent, unreadable, or
/// unparseable.
///
/// The member-path guard runs before the join: `Path::join` discards `root` for an absolute
/// member and walks parents on `..`.
fn member_target_name(member: &str, root: &std::path::Path) -> String {
    // The shared helper Debug-formats the untrusted `member` so it cannot forge log records.
    if !member_path_is_workspace_safe_or_warn(member, "create-review-tasks provider") {
        return format_unit_name(member);
    }
    let member_toml = root.join(member).join("Cargo.toml");
    read_crate_metadata(&member_toml).name.unwrap_or_else(|| {
        tracing::warn!(
            member = ?member,
            "no package name for workspace member; falling back to display name"
        );
        format_unit_name(member)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // `tracing` caches callsite `Interest` globally, so every test reaching the fallback
    // `warn!` shares the `fallback_breadcrumb` serial group, or the capture test can go empty.

    /// Scratch workspace with one member crate per (dir, package name); `None` writes no manifest.
    fn scratch_workspace(
        members: &str,
        crates: &[(&str, Option<&str>)],
    ) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        std::fs::write(root.join("Cargo.toml"), format!("[workspace]\nmembers = [{members}]\n"))
            .expect("root manifest");
        for (dir_name, pkg_name) in crates {
            let crate_dir = root.join(dir_name);
            std::fs::create_dir_all(&crate_dir).expect("member dir");
            if let Some(pkg) = pkg_name {
                std::fs::write(
                    crate_dir.join("Cargo.toml"),
                    format!("[package]\nname = \"{pkg}\"\nversion = \"0.1.0\"\n"),
                )
                .expect("member manifest");
            }
        }
        (dir, root)
    }

    fn provide(root: &std::path::Path) -> Result<serde_json::Value, DataProviderError> {
        let mut ctx = Context::test_context(root.to_path_buf());
        RustReviewTargetsProvider.provide(&mut ctx)
    }

    #[serial_test::serial(fallback_breadcrumb)]
    #[test]
    fn payload_lists_every_member_with_package_names() {
        let (_dir, root) = scratch_workspace(
            "\"crates/*\"",
            &[
                ("crates/core", Some("ops-core")),
                ("crates/cli", Some("ops-cli")),
                ("crates/not-a-crate", None),
            ],
        );
        let value = provide(&root).expect("provide");
        assert_eq!(
            value,
            serde_json::json!({
                "skill": "code-review-rust",
                "targets": [
                    { "name": "ops-cli", "path": "crates/cli" },
                    { "name": "ops-core", "path": "crates/core" }
                ]
            })
        );
    }

    /// Decoding into the consumer's `ReviewTargets` catches payload shape drift at test time.
    #[test]
    fn payload_decodes_into_the_consumers_review_targets_type() {
        let (_dir, root) = scratch_workspace(
            "\"crates/*\"",
            &[("crates/core", Some("ops-core")), ("crates/cli", Some("ops-cli"))],
        );
        let value = provide(&root).expect("provide");
        let decoded: ops_create_review_tasks::ReviewTargets =
            serde_json::from_value(value).expect("payload must decode into ReviewTargets");
        assert_eq!(decoded.skill, SKILL_NAME);
        let pairs: Vec<(&str, &str)> =
            decoded.targets.iter().map(|t| (t.name.as_str(), t.path.as_str())).collect();
        assert_eq!(pairs, vec![("ops-cli", "crates/cli"), ("ops-core", "crates/core")]);
    }

    #[serial_test::serial(fallback_breadcrumb)]
    #[test]
    fn member_without_manifest_falls_back_to_display_name() {
        let (_dir, root) = scratch_workspace("\"crates/orphan\"", &[("crates/orphan", None)]);
        let value = provide(&root).expect("provide");
        assert_eq!(
            value["targets"][0],
            serde_json::json!({ "name": "Orphan", "path": "crates/orphan" })
        );
    }

    #[serial_test::serial(fallback_breadcrumb)]
    #[test]
    fn member_with_malformed_manifest_falls_back_to_display_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/broken\"]\n")
            .expect("root manifest");
        std::fs::create_dir_all(root.join("crates/broken")).expect("member dir");
        std::fs::write(root.join("crates/broken/Cargo.toml"), "[package\nname = \"unterminated\n")
            .expect("malformed manifest");
        let value = provide(root).expect("provide");
        assert_eq!(
            value["targets"][0],
            serde_json::json!({ "name": "Broken", "path": "crates/broken" })
        );
    }

    #[serial_test::serial(fallback_breadcrumb)]
    #[test]
    fn same_leaf_named_members_get_distinct_target_names() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/parser\", \"tools/parser\"]\n",
        )
        .expect("root manifest");
        for member in ["crates/parser", "tools/parser"] {
            std::fs::create_dir_all(root.join(member)).expect("member dir");
            std::fs::write(root.join(member).join("Cargo.toml"), "[package\nname = \"x\n")
                .expect("malformed manifest");
        }
        let value = provide(root).expect("provide");
        let decoded: ops_create_review_tasks::ReviewTargets =
            serde_json::from_value(value).expect("decode");
        let names: Vec<&str> = decoded.targets.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names.len(), 2, "both members must survive");
        assert_ne!(
            names[0], names[1],
            "colliding display names must be disambiguated, got {names:?}"
        );
        for name in names {
            assert!(
                name.contains("parser"),
                "disambiguated name must still name the member path, got {name}"
            );
        }
    }

    #[test]
    fn single_package_project_yields_the_root_package_as_the_only_target() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"solo\"\nversion = \"0.1.0\"\n",
        )
        .expect("root manifest");
        let value = provide(root).expect("provide");
        let decoded: ops_create_review_tasks::ReviewTargets =
            serde_json::from_value(value).expect("decode");
        assert_eq!(decoded.skill, SKILL_NAME);
        assert_eq!(decoded.targets.len(), 1);
        assert_eq!(decoded.targets[0].name, "solo");
        assert_eq!(decoded.targets[0].path, ROOT_PACKAGE_PATH);
    }

    /// `resolved_workspace_members` reads only listed entries, so the root is added separately.
    #[serial_test::serial(fallback_breadcrumb)]
    #[test]
    fn hybrid_manifest_yields_the_root_package_and_every_member() {
        let (_dir, root) = scratch_workspace(
            "\"crates/*\", \"xtask\"",
            &[
                ("crates/core", Some("ops-core")),
                ("crates/cli", Some("ops-cli")),
                ("xtask", Some("xtask")),
            ],
        );
        // The hybrid root: the same manifest also declares the root package.
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"ops-lib\"\nversion = \"0.1.0\"\n\n\
             [workspace]\nmembers = [\"crates/*\", \"xtask\"]\n",
        )
        .expect("hybrid root manifest");
        let value = provide(&root).expect("provide");
        let decoded: ops_create_review_tasks::ReviewTargets =
            serde_json::from_value(value).expect("decode");
        let pairs: Vec<(&str, &str)> =
            decoded.targets.iter().map(|t| (t.name.as_str(), t.path.as_str())).collect();
        assert_eq!(
            pairs,
            vec![
                ("ops-lib", ROOT_PACKAGE_PATH),
                ("ops-cli", "crates/cli"),
                ("ops-core", "crates/core"),
                ("xtask", "xtask"),
            ],
            "the root package and every member must each appear exactly once"
        );
    }

    #[serial_test::serial(fallback_breadcrumb)]
    #[test]
    fn hybrid_manifest_does_not_duplicate_a_root_listed_as_member() {
        let (_dir, root) = scratch_workspace("\".\", \"xtask\"", &[("xtask", Some("xtask"))]);
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"ops-lib\"\nversion = \"0.1.0\"\n\n\
             [workspace]\nmembers = [\".\", \"xtask\"]\n",
        )
        .expect("hybrid root manifest");
        let value = provide(&root).expect("provide");
        let decoded: ops_create_review_tasks::ReviewTargets =
            serde_json::from_value(value).expect("decode");
        let root_hits = decoded.targets.iter().filter(|t| t.path == ROOT_PACKAGE_PATH).count();
        assert_eq!(
            root_hits, 1,
            "the root path must appear exactly once, got {:?}",
            decoded.targets
        );
        assert_eq!(decoded.targets.len(), 2, "root plus xtask, no duplicates");
    }

    /// Cargo's other root spellings (`./`, `.//`) dedup the same as `.`.
    #[serial_test::serial(fallback_breadcrumb)]
    #[test]
    fn hybrid_manifest_does_not_duplicate_a_root_listed_with_a_trailing_separator() {
        for spelling in ["./", ".//"] {
            let (_dir, root) = scratch_workspace("\"xtask\"", &[("xtask", Some("xtask"))]);
            std::fs::write(
                root.join("Cargo.toml"),
                format!(
                    "[package]\nname = \"ops-lib\"\nversion = \"0.1.0\"\n\n\
                     [workspace]\nmembers = [\"{spelling}\", \"xtask\"]\n"
                ),
            )
            .expect("hybrid root manifest");
            let value = provide(&root).expect("provide");
            let decoded: ops_create_review_tasks::ReviewTargets =
                serde_json::from_value(value).expect("decode");
            let names: Vec<&str> = decoded.targets.iter().map(|t| t.name.as_str()).collect();
            assert_eq!(
                names,
                vec!["ops-lib", "xtask"],
                "root listed as {spelling:?} must yield the root package exactly once, got {:?}",
                decoded.targets
            );
        }
    }

    #[test]
    fn manifest_with_neither_workspace_nor_package_is_a_typed_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(root.join("Cargo.toml"), "[profile.release]\nopt-level = 3\n")
            .expect("root manifest");
        let err = provide(root).expect_err("must fail");
        let rendered = err.to_string();
        assert!(
            rendered.contains("[workspace]") && rendered.contains("[package]"),
            "error must name the missing tables, got: {rendered}"
        );
    }

    #[test]
    fn workspace_without_members_yields_no_targets() {
        let (_dir, root) = scratch_workspace("", &[]);
        let value = provide(&root).expect("provide");
        assert_eq!(value["targets"], serde_json::json!([]));
    }

    #[test]
    fn member_patterns_that_match_nothing_are_an_error() {
        let (_dir, root) = scratch_workspace("\"crates/*\"", &[]);
        let err = provide(&root).expect_err("must not read as an empty workspace");
        assert!(err.to_string().contains("crates/*"), "error must name the pattern, got: {err}");
    }

    /// An empty list would read as "nothing to review"; a missing manifest must be an error.
    #[test]
    fn missing_workspace_manifest_is_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let result = provide(dir.path());
        let err = result.expect_err("must fail");
        assert!(
            err.to_string().contains("Cargo.toml"),
            "error must mention the missing manifest, got: {err:#}"
        );
    }

    /// A readable manifest is planted at the escape target to prove it is never read.
    #[test]
    fn unsafe_member_entries_are_never_read_outside_the_workspace_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(&outside).expect("outside dir");
        std::fs::write(
            outside.join("Cargo.toml"),
            "[package]\nname = \"escaped\"\nversion = \"0.1.0\"\n",
        )
        .expect("outside manifest");
        let root = dir.path().join("workspace");
        std::fs::create_dir_all(&root).expect("workspace dir");

        for member in ["../outside", outside.to_str().expect("utf-8 path")] {
            let name = member_target_name(member, &root);
            assert_ne!(name, "escaped", "unsafe member {member} must not be read outside the root");
            assert_eq!(name, format_unit_name(member));
        }
    }

    /// The breadcrumb carries an untrusted member entry; `%member` would let it forge a record.
    #[serial_test::serial(fallback_breadcrumb)]
    #[test]
    fn member_breadcrumb_debug_escapes_control_characters() {
        let member = "a\nb\u{1b}31mc";
        // TOML string escapes, not Rust `Debug` ones: `\u001B` is the ESC.
        let (_dir, root) = scratch_workspace(r#""a\nb\u001B31mc""#, &[(member, None)]);

        let (logs, value) =
            ops_core::test_utils::capture_tracing(tracing::Level::WARN, || provide(&root));
        let value = value.expect("provide must fall back, not fail");
        assert_eq!(
            value["targets"][0]["path"], member,
            "the member with the hostile name must be the one that fell back"
        );

        assert!(
            logs.contains("falling back to display name"),
            "the fallback breadcrumb must have been emitted, got: {logs:?}"
        );
        ops_about::test_support::assert_debug_escapes_control_chars(member);
        assert!(!logs.contains('\u{1b}'), "raw ANSI ESC leaked into the breadcrumb: {logs:?}");
        assert!(
            logs.contains("\\n") && logs.contains("\\u{1b}"),
            "member must be rendered through the `?` formatter, got: {logs:?}"
        );
    }
}
