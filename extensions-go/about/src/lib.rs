//! Go stack `project_identity` + `project_units` providers.
//!
//! Read and parse errors fall back to defaults but are logged, so a malformed
//! manifest does not look like a missing one.

#![cfg_attr(test, allow(clippy::unwrap_used))]

// The modules are private, so `pub` inside them is crate-internal
// (`clippy::redundant_pub_crate` forbids `pub(crate)` there).
mod go_mod;
mod go_syntax;
mod go_work;
mod modules;

use ops_about::identity::{ParsedManifest, provide_identity_from_manifest};
use ops_core::project_identity::{AboutFieldDef, base_about_fields};
use ops_extension::{Context, DataProvider, DataProviderError, ExtensionType};

const NAME: &str = "about-go";
const DESCRIPTION: &str = "Go project identity";
const SHORTNAME: &str = "about-go";
const DATA_PROVIDER_NAME: &str = "project_identity";

/// Datasource extension supplying the Go stack's about providers.
#[non_exhaustive]
pub struct AboutGoExtension;

ops_extension::impl_extension! {
    AboutGoExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::DATASOURCE,
    stack: Some(ops_core::stack::Stack::Go),
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_data_providers: |_self, registry| {
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(GoIdentityProvider));
        let _ = registry.register(modules::PROVIDER_NAME, Box::new(modules::GoUnitsProvider));
    },
    factory: GO_ABOUT_FACTORY = |_, _| {
        Some((NAME, Box::new(AboutGoExtension)))
    },
}

struct GoIdentityProvider;

impl DataProvider for GoIdentityProvider {
    fn name(&self) -> &'static str {
        DATA_PROVIDER_NAME
    }

    fn about_fields(&self) -> Vec<AboutFieldDef> {
        base_about_fields()
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        provide_identity_from_manifest(ctx.working_directory(), |root| {
            let go_mod = go_mod::parse(root);
            let go_work_use_dirs = go_work::parse_use_dirs(root);

            // `last_segment` drops a trailing `/vN` major-version suffix.
            let name = go_mod
                .as_ref()
                .and_then(|m| m.module.as_deref())
                .and_then(modules::last_segment)
                .map(str::to_owned);

            let stack_detail =
                go_mod.as_ref().and_then(|m| m.go_version.clone()).map(|v| format!("Go {v}"));

            let module_count = compute_module_count(go_work_use_dirs.as_deref());

            ParsedManifest::build(|m| {
                m.name = name;
                m.stack_label = "Go";
                m.stack_detail = stack_detail;
                m.module_label = "modules";
                m.module_count = module_count;
            })
        })
    }
}

/// Compute the module count surfaced in the About card.
///
/// Counts `go.work` use dirs only, so it always equals the unit list length;
/// a `go.mod`-only project reports `None`, since replaces are not members.
fn compute_module_count(go_work_use_dirs: Option<&[String]>) -> Option<usize> {
    go_work_use_dirs.map(<[String]>::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_core::project_identity::ProjectIdentity;

    #[test]
    fn compute_module_count_counts_go_work_use_dirs() {
        let work = vec!["./a".to_string(), "./b".to_string()];
        assert_eq!(compute_module_count(Some(&work)), Some(2));
        assert_eq!(compute_module_count(Some(&[])), Some(0));
    }

    #[test]
    fn compute_module_count_single_mod_project_is_none() {
        assert_eq!(compute_module_count(None), None);
    }

    #[test]
    fn provider_about_fields_match_base() {
        let provider = GoIdentityProvider;
        let fields = provider.about_fields();
        let ids: Vec<&str> = fields.iter().map(|f| f.id).collect();
        assert_eq!(
            ids,
            vec![
                "stack",
                "license",
                "project",
                "modules",
                "codebase",
                "repository",
                "authors",
                "coverage",
            ]
        );
    }

    #[test]
    fn provide_simple_go_project() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module github.com/user/myapp\n\ngo 1.22\n")
            .unwrap();

        let provider = GoIdentityProvider;
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = provider.provide(&mut ctx).unwrap();
        let id: ProjectIdentity = serde_json::from_value(value).unwrap();

        assert_eq!(id.name, "myapp");
        assert_eq!(id.stack_label, "Go");
        assert_eq!(id.stack_detail.as_deref(), Some("Go 1.22"));
        assert_eq!(id.module_label, "modules");
        assert!(id.module_count.is_none()); // single module: no count on the card
    }

    #[test]
    fn provide_go_project_with_local_replaces() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("go.mod"),
            "module github.com/org/mono\n\ngo 1.21\n\nreplace github.com/org/mono/api => ./api\nreplace github.com/org/mono/sdk => ./sdk\n",
        )
        .unwrap();

        let provider = GoIdentityProvider;
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = provider.provide(&mut ctx).unwrap();
        let id: ProjectIdentity = serde_json::from_value(value).unwrap();

        assert_eq!(id.name, "mono");
        assert_eq!(id.module_count, None);
    }

    #[test]
    fn identity_module_count_agrees_with_units_on_local_replaces() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("go.mod"),
            "module github.com/org/mono\n\ngo 1.21\n\nreplace github.com/org/mono/api => ./api\nreplace github.com/org/mono/sdk => ./sdk\n",
        )
        .unwrap();
        for target in ["api", "sdk"] {
            std::fs::create_dir(dir.path().join(target)).unwrap();
            std::fs::write(
                dir.path().join(target).join("go.mod"),
                format!("module github.com/org/mono/{target}\n\ngo 1.21\n"),
            )
            .unwrap();
        }

        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let identity: ProjectIdentity =
            serde_json::from_value(GoIdentityProvider.provide(&mut ctx).unwrap()).unwrap();
        let units: Vec<ops_core::project_identity::ProjectUnit> =
            serde_json::from_value(modules::GoUnitsProvider.provide(&mut ctx).unwrap()).unwrap();

        assert_eq!(units.len(), 1, "a go.mod-only project lists exactly the root module");
        assert!(
            identity.module_count.is_none_or(|count| count == units.len()),
            "module_count {:?} must be None or equal the units length {}; \
             the card and the units table must count the same things",
            identity.module_count,
            units.len()
        );
        assert_eq!(identity.module_count, None);
    }

    #[test]
    fn provide_go_workspace_module_count_from_go_work() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module github.com/user/ws\n\ngo 1.21\n")
            .unwrap();
        std::fs::write(
            dir.path().join("go.work"),
            "go 1.21\n\nuse (\n\t./svc-a\n\t./svc-b\n\t./lib\n)\n",
        )
        .unwrap();

        let provider = GoIdentityProvider;
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = provider.provide(&mut ctx).unwrap();
        let id: ProjectIdentity = serde_json::from_value(value).unwrap();

        assert_eq!(id.module_count, Some(3));
    }

    #[test]
    fn provide_no_go_mod_falls_back_to_dir_name() {
        let dir = tempfile::tempdir().unwrap();

        let provider = GoIdentityProvider;
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = provider.provide(&mut ctx).unwrap();
        let id: ProjectIdentity = serde_json::from_value(value).unwrap();

        let expected = dir.path().file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(id.name, expected);
        assert_eq!(id.stack_label, "Go");
        assert!(id.stack_detail.is_none());
        assert!(id.module_count.is_none());
    }

    #[test]
    fn provide_populates_repository_from_git_remote() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module github.com/openbao/openbao\n\ngo 1.21\n")
            .unwrap();
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(
            git_dir.join("config"),
            "[remote \"origin\"]\n\turl = https://github.com/openbao/openbao.git\n",
        )
        .unwrap();

        let provider = GoIdentityProvider;
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = provider.provide(&mut ctx).unwrap();
        let id: ProjectIdentity = serde_json::from_value(value).unwrap();

        assert_eq!(id.repository.as_deref(), Some("https://github.com/openbao/openbao"));
    }

    #[test]
    fn provide_no_git_leaves_repository_empty() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module example.com/foo\n\ngo 1.21\n").unwrap();

        let provider = GoIdentityProvider;
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = provider.provide(&mut ctx).unwrap();
        let id: ProjectIdentity = serde_json::from_value(value).unwrap();

        assert!(id.repository.is_none());
    }

    #[test]
    fn provide_whitespace_only_module_falls_back_to_dir_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module    \n\ngo 1.22\n").unwrap();

        let provider = GoIdentityProvider;
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = provider.provide(&mut ctx).unwrap();
        let id: ProjectIdentity = serde_json::from_value(value).unwrap();

        let expected = dir.path().file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(id.name, expected);
        assert_eq!(id.stack_detail.as_deref(), Some("Go 1.22"));
    }

    #[test]
    fn provide_simple_module_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module myutil\n\ngo 1.20\n").unwrap();

        let provider = GoIdentityProvider;
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = provider.provide(&mut ctx).unwrap();
        let id: ProjectIdentity = serde_json::from_value(value).unwrap();

        assert_eq!(id.name, "myutil");
    }

    #[test]
    fn extension_registers_identity_and_units_providers() {
        use ops_extension::{DataRegistry, Extension};

        let mut registry = DataRegistry::new();
        AboutGoExtension.register_data_providers(&mut registry);
        assert_eq!(
            registry.provider_names(),
            vec!["project_identity", "project_units"],
            "both providers must land under distinct keys"
        );

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module example.com/app\n\ngo 1.22\n").unwrap();
        std::fs::write(dir.path().join("go.work"), "go 1.22\n\nuse (\n\t.\n)\n").unwrap();
        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let identity =
            registry.provide("project_identity", &mut ctx).expect("identity provider must answer");
        assert_eq!(identity["stack_label"], serde_json::json!("Go"));
        let units =
            registry.provide("project_units", &mut ctx).expect("units provider must answer");
        assert!(
            units.as_array().is_some_and(|a| !a.is_empty()),
            "units payload must be a non-empty array over a go.work fixture: {units}"
        );
    }
}
