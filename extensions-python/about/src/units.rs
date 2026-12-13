//! Python `project_units` data provider: resolves `[tool.uv.workspace].members`
//! globs from the root `pyproject.toml` and reads each member's metadata.

use std::path::Path;

use ops_about::cards::format_unit_name;
use ops_core::project_identity::ProjectUnit;
use ops_extension::{Context, DataProvider, DataProviderError};
use serde::Deserialize;

pub const PROVIDER_NAME: &str = "project_units";

pub struct PythonUnitsProvider;

impl DataProvider for PythonUnitsProvider {
    fn name(&self) -> &'static str {
        PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let units = collect_units(ctx.working_directory());
        serde_json::to_value(&units).map_err(DataProviderError::from)
    }
}

#[derive(Debug, Deserialize)]
struct RawRoot {
    tool: Option<RawTool>,
}

#[derive(Debug, Deserialize)]
struct RawTool {
    uv: Option<RawUv>,
}

#[derive(Debug, Deserialize)]
struct RawUv {
    workspace: Option<RawWorkspace>,
}

#[derive(Debug, Deserialize)]
struct RawWorkspace {
    #[serde(default)]
    members: Vec<RawGlob>,
    #[serde(default)]
    exclude: Vec<RawGlob>,
}

/// One entry of `[tool.uv.workspace].members` / `.exclude`.
///
/// Untagged so one non-string element degrades that entry alone (with a warn)
/// instead of failing the whole workspace shape.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawGlob {
    Pattern(String),
    Unsupported(toml::Value),
}

/// Keep the string globs and warn once per unusable entry.
fn string_globs(entries: Vec<RawGlob>, field: &str, manifest_path: &Path) -> Vec<String> {
    entries
        .into_iter()
        .filter_map(|entry| match entry {
            RawGlob::Pattern(p) => Some(p),
            RawGlob::Unsupported(value) => {
                // Debug-format the path so embedded newlines / ANSI cannot forge log records.
                tracing::warn!(
                    path = ?manifest_path.display(),
                    field = %format!("tool.uv.workspace.{field}"),
                    kind = value.type_str(),
                    recovery = "skip-entry",
                    "unsupported workspace glob entry; keeping the remaining entries"
                );
                None
            }
        })
        .collect()
}

/// Resolve `[tool.uv.workspace].members` globs to concrete member dirs.
///
/// Shared with the identity provider so `module_count` counts the same members
/// as the units table.
pub fn read_workspace_members(root: &Path) -> Vec<(String, String)> {
    let Some(text) = ops_about::manifest_cache::for_filename("pyproject.toml").read(root) else {
        return Vec::new();
    };
    let raw: RawRoot = match toml::from_str(&text) {
        Ok(r) => r,
        Err(e) => {
            // Debug-format the path so embedded newlines / ANSI cannot forge log records.
            tracing::warn!(
                path = ?root.join("pyproject.toml").display(),
                error = %e,
                recovery = "no-units",
                "failed to project pyproject.toml into workspace shape"
            );
            return Vec::new();
        }
    };
    let manifest_path = root.join("pyproject.toml");
    raw.tool.and_then(|t| t.uv).and_then(|u| u.workspace).map_or_default(|w| {
        ops_about::workspace::resolve_member_globs(
            &string_globs(w.members, "members", &manifest_path),
            &string_globs(w.exclude, "exclude", &manifest_path),
            root,
            "pyproject.toml",
        )
    })
}

fn collect_units(cwd: &Path) -> Vec<ProjectUnit> {
    let members = read_workspace_members(cwd);
    members
        .into_iter()
        .map(|(member, manifest)| {
            let manifest_path = cwd.join(&member).join("pyproject.toml");
            let meta =
                ops_about::workspace::parse_package_metadata(&manifest_path, &manifest, |c| {
                    toml::from_str::<PackageProbe>(c).map(|p| {
                        p.project.map_or_default(|p| ops_about::workspace::PackageMetadata {
                            name: p.name,
                            version: p.version,
                            description: p.description,
                        })
                    })
                });
            // A whitespace-only `name` must still reach the directory fallback, and blank
            // version/description must not render as empty bullets.
            let name = ops_about::text_util::trim_nonempty(meta.name)
                .unwrap_or_else(|| format_unit_name(&member));
            let version = ops_about::text_util::trim_nonempty(meta.version);
            let description = ops_about::text_util::trim_nonempty(meta.description);
            let mut unit = ProjectUnit::new(name, member);
            unit.version = version;
            unit.description = description;
            unit
        })
        .collect()
}

#[derive(Debug, Deserialize)]
struct PackageProbe {
    project: Option<ProjectProbe>,
}

#[derive(Debug, Deserialize)]
struct ProjectProbe {
    name: Option<String>,
    version: Option<String>,
    description: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_about::test_support::write_file;

    #[test]
    fn workspace_pyproject_path_debug_escapes_control_characters() {
        let p = Path::new("a\nb\u{1b}[31mc/pyproject.toml");
        ops_about::test_support::assert_debug_escapes_control_chars(p.display());
    }

    #[test]
    fn no_workspace_returns_empty() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            "[project]\nname = \"single\"\nversion = \"0.1.0\"\n",
        );
        assert!(collect_units(dir.path()).is_empty());
    }

    #[test]
    fn workspace_glob_members() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            r#"
[project]
name = "root"
version = "0.0.0"

[tool.uv.workspace]
members = ["packages/*"]
"#,
        );
        write_file(
            &dir.path().join("packages/alpha/pyproject.toml"),
            "[project]\nname = \"alpha\"\nversion = \"1.0.0\"\ndescription = \"A\"\n",
        );
        write_file(
            &dir.path().join("packages/beta/pyproject.toml"),
            "[project]\nname = \"beta\"\nversion = \"2.0.0\"\n",
        );
        std::fs::create_dir_all(dir.path().join("packages/not-a-pkg")).unwrap();

        let units = collect_units(dir.path());
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].name, "alpha");
        assert_eq!(units[0].version.as_deref(), Some("1.0.0"));
        assert_eq!(units[0].description.as_deref(), Some("A"));
        assert_eq!(units[1].name, "beta");
    }

    #[test]
    fn workspace_explicit_member() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            r#"
[project]
name = "root"

[tool.uv.workspace]
members = ["libs/mylib"]
"#,
        );
        write_file(
            &dir.path().join("libs/mylib/pyproject.toml"),
            "[project]\nname = \"mylib\"\nversion = \"0.3.0\"\n",
        );
        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].path, "libs/mylib");
        assert_eq!(units[0].name, "mylib");
    }

    #[test]
    fn workspace_exclude_filters_members() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            r#"
[project]
name = "root"

[tool.uv.workspace]
members = ["packages/*"]
exclude = ["packages/internal-*"]
"#,
        );
        write_file(
            &dir.path().join("packages/public/pyproject.toml"),
            "[project]\nname = \"public\"\n",
        );
        write_file(
            &dir.path().join("packages/internal-thing/pyproject.toml"),
            "[project]\nname = \"internal-thing\"\n",
        );
        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].name, "public");
    }

    #[test]
    fn whitespace_only_metadata_falls_back_and_drops_blank_fields() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            r#"
[project]
name = "root"

[tool.uv.workspace]
members = ["libs/blank"]
"#,
        );
        write_file(
            &dir.path().join("libs/blank/pyproject.toml"),
            "[project]\nname = \"  \"\nversion = \"  \"\ndescription = \"  \"\n",
        );
        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1);
        assert_ne!(units[0].name, "  ");
        assert!(units[0].version.is_none());
        assert!(units[0].description.is_none());
    }

    #[test]
    fn invalid_root_pyproject_yields_no_units() {
        let dir = tempfile::tempdir().unwrap();
        write_file(&dir.path().join("pyproject.toml"), "[tool.uv.workspace\n");

        let (logs, units) = ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
            collect_units(dir.path())
        });

        assert!(units.is_empty());
        assert!(
            logs.contains("failed to project pyproject.toml into workspace shape"),
            "the degradation warn must fire: {logs}"
        );
        assert!(logs.contains("pyproject.toml"), "the warn must name the manifest: {logs}");
        assert!(logs.contains("recovery=\"no-units\""), "the warn must state its recovery: {logs}");
    }

    #[test]
    fn invalid_member_pyproject_falls_back_to_the_directory_name() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            r#"
[project]
name = "root"

[tool.uv.workspace]
members = ["packages/broken"]
"#,
        );
        write_file(
            &dir.path().join("packages/broken/pyproject.toml"),
            "[project\nname = \"broken\"\n",
        );

        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].path, "packages/broken");
        assert_eq!(units[0].name, format_unit_name("packages/broken"));
        assert!(units[0].version.is_none());
    }

    #[test]
    fn non_string_workspace_glob_entry_does_not_zero_the_unit_list() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            r#"
[project]
name = "root"

[tool.uv.workspace]
members = ["packages/*", 42]
exclude = ["packages/internal-*", { bad = true }]
"#,
        );
        write_file(
            &dir.path().join("packages/public/pyproject.toml"),
            "[project]\nname = \"public\"\n",
        );
        write_file(
            &dir.path().join("packages/internal-thing/pyproject.toml"),
            "[project]\nname = \"internal-thing\"\n",
        );

        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1, "got: {units:?}");
        assert_eq!(units[0].name, "public");
    }

    #[test]
    fn falls_back_to_dir_name_when_no_project_table() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            r#"
[tool.uv.workspace]
members = ["packages/quiet"]
"#,
        );
        write_file(
            &dir.path().join("packages/quiet/pyproject.toml"),
            "[tool.something]\nkey = \"v\"\n",
        );
        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].name, "Quiet");
    }

    #[test]
    fn units_provider_serialises_workspace_members() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            r#"
[project]
name = "root"

[tool.uv.workspace]
members = ["packages/*"]
"#,
        );
        write_file(
            &dir.path().join("packages/alpha/pyproject.toml"),
            "[project]\nname = \"alpha\"\nversion = \"1.0.0\"\ndescription = \"A\"\n",
        );

        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = PythonUnitsProvider.provide(&mut ctx).unwrap();
        let units: Vec<ProjectUnit> = serde_json::from_value(value).unwrap();

        assert_eq!(units.len(), 1, "unexpected units: {units:?}");
        assert_eq!(units[0].name, "alpha");
        assert_eq!(units[0].path, "packages/alpha");
        assert_eq!(units[0].version.as_deref(), Some("1.0.0"));
        assert_eq!(units[0].description.as_deref(), Some("A"));
    }

    #[test]
    fn units_provider_no_workspace_is_empty_array() {
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join("pyproject.toml"),
            "[project]\nname = \"single\"\nversion = \"0.1.0\"\n",
        );

        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = PythonUnitsProvider.provide(&mut ctx).unwrap();
        assert_eq!(value, serde_json::json!([]));
        let units: Vec<ProjectUnit> = serde_json::from_value(value).unwrap();
        assert!(units.is_empty());
    }
}
