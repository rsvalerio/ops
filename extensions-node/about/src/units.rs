//! Node `project_units` data provider.
//!
//! Enumerates workspace members from `package.json` (`workspaces`) or
//! `pnpm-workspace.yaml`. Positive `workspaces` includes shadow pnpm; an
//! exclude-only or blank-only array falls back to pnpm and never lists the root.

use std::path::Path;

use ops_about::cards::format_unit_name;
use ops_core::project_identity::ProjectUnit;
use ops_extension::{Context, DataProvider, DataProviderError};
use serde::Deserialize;

pub const PROVIDER_NAME: &str = "project_units";

pub struct NodeUnitsProvider;

impl DataProvider for NodeUnitsProvider {
    fn name(&self) -> &'static str {
        PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let units = collect_units(ctx.working_directory());
        serde_json::to_value(&units).map_err(DataProviderError::from)
    }
}

/// The resolved workspace members, shared with the identity provider so its
/// `module_count` counts the same set.
pub fn resolved_members(cwd: &Path) -> Vec<(String, String)> {
    let (includes, excludes) = workspace_member_globs(cwd);
    ops_about::workspace::resolve_member_globs(&includes, &excludes, cwd, "package.json")
}

fn collect_units(cwd: &Path) -> Vec<ProjectUnit> {
    resolved_members(cwd)
        .into_iter()
        .map(|(member, manifest)| {
            let manifest_path = cwd.join(&member).join("package.json");
            let meta =
                ops_about::workspace::parse_package_metadata(&manifest_path, &manifest, |c| {
                    // Path-tracking deserialiser, so the warn names a wrong-typed field.
                    let mut deserializer = serde_json::Deserializer::from_str(c);
                    serde_path_to_error::deserialize::<_, PackageProbe>(&mut deserializer).map(
                        |p| ops_about::workspace::PackageMetadata {
                            name: p.name,
                            version: p.version,
                            description: p.description,
                        },
                    )
                });
            // A whitespace-only `name` must still reach the `format_unit_name`
            // directory fallback.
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
struct RawRoot {
    workspaces: Option<WorkspacesField>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum WorkspacesField {
    List(Vec<String>),
    Object {
        #[serde(default)]
        packages: Vec<String>,
    },
}

/// Collect (includes, excludes) globs; the pnpm fallback fires only when
/// `package.json` declares no positive include.
fn workspace_member_globs(root: &Path) -> (Vec<String>, Vec<String>) {
    let mut includes: Vec<String> = Vec::new();
    let mut excludes: Vec<String> = Vec::new();

    let workspaces = ops_about::manifest_cache::for_filename("package.json")
        .read(root)
        .and_then(|content| {
            let path = root.join("package.json");
            super::package_json::deserialize_manifest::<RawRoot>(&path, &content)
        })
        .and_then(|raw| raw.workspaces);
    if let Some(ws) = workspaces {
        let items = match ws {
            WorkspacesField::List(items) => items,
            WorkspacesField::Object { packages } => packages,
        };
        split_include_exclude(items, &mut includes, &mut excludes);
    }

    if includes.is_empty() {
        let pnpm_path = root.join("pnpm-workspace.yaml");
        if let Some(content) =
            ops_about::manifest_io::read_optional_text(&pnpm_path, root, "pnpm-workspace.yaml")
        {
            let PnpmParse { items, saw_packages_key } = parse_pnpm_workspace_yaml(&content);
            // A matched `packages:` key with no entries means a YAML shape this
            // parser does not recognise; only a log record makes it visible.
            if items.is_empty() && saw_packages_key {
                tracing::debug!(
                    path = %pnpm_path.display(),
                    "pnpm-workspace.yaml: packages: key matched but no entries parsed"
                );
            }
            split_include_exclude(items, &mut includes, &mut excludes);
        }
    }

    (includes, excludes)
}

/// Split workspace globs into includes and `!`-prefixed excludes.
///
/// Blank entries are dropped so `"workspaces": [""]` neither resolves to the root
/// nor counts as a positive include that suppresses the pnpm fallback.
fn split_include_exclude(
    items: Vec<String>,
    includes: &mut Vec<String>,
    excludes: &mut Vec<String>,
) {
    fn clean(raw: &str) -> &str {
        let mut cur = raw.trim();
        while let Some(rest) = cur.strip_prefix("./") {
            cur = rest.trim();
        }
        cur
    }

    for item in items {
        let trimmed = clean(&item);
        if let Some(rest) = trimmed.strip_prefix('!') {
            let cleaned = clean(rest);
            if !cleaned.is_empty() {
                excludes.push(cleaned.to_string());
            }
        } else if !trimmed.is_empty() {
            includes.push(trimmed.to_string());
        }
    }
}

struct PnpmParse {
    items: Vec<String>,
    saw_packages_key: bool,
}

/// Minimal parser for the `packages:` list (block or flow form) in `pnpm-workspace.yaml`.
///
/// Quoted scalars are unquoted but escapes and `''` are not interpreted; those
/// shapes emit a `tracing::debug!` rather than yield silently-wrong globs.
fn parse_pnpm_workspace_yaml(content: &str) -> PnpmParse {
    let mut out = Vec::new();
    let mut saw_packages_key = false;
    let mut in_packages = false;
    // The block ends at the first later line indented no deeper than the key, so a
    // sibling key's list items are never read as workspace globs.
    let mut packages_indent = 0usize;
    for raw_line in content.lines() {
        let line = raw_line.trim_end();
        if line.trim_start().starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let leading_ws = line.chars().take_while(|c| c.is_whitespace()).count();
        let trimmed_start = line.trim_start();
        if in_packages
            && leading_ws <= packages_indent
            && !(leading_ws == packages_indent && is_block_sequence_item(trimmed_start))
        {
            // A `- item` at the key's own column does not end the block: YAML allows it.
            in_packages = false;
        }
        // Only a column-0 `packages:` is the workspace list; pnpm's sibling keys
        // (`catalog:`, `overrides:`, …) also hold lists.
        if leading_ws == 0 && trimmed_start.starts_with("packages:") {
            let rest = trimmed_start.strip_prefix("packages:").unwrap_or_default();
            saw_packages_key = true;
            packages_indent = leading_ws;
            let rest = strip_trailing_yaml_comment(rest.trim()).trim();
            if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                for item in split_inline_list(inner) {
                    let item = item.trim();
                    if !item.is_empty() {
                        out.push(unquote(item).to_string());
                    }
                }
                in_packages = false;
                continue;
            }
            in_packages = true;
            continue;
        }
        if in_packages {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("- ") {
                let stripped = strip_trailing_yaml_comment(rest.trim());
                out.push(unquote(stripped.trim()).to_string());
            } else if let Some(rest) = trimmed.strip_prefix('-') {
                let rest = rest.trim();
                if !rest.is_empty() {
                    let stripped = strip_trailing_yaml_comment(rest);
                    out.push(unquote(stripped.trim()).to_string());
                }
            }
        }
    }
    PnpmParse { items: out, saw_packages_key }
}

fn is_block_sequence_item(trimmed_start: &str) -> bool {
    trimmed_start
        .strip_prefix('-')
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
}

/// Split a YAML flow-sequence body on `,`, keeping commas inside quoted scalars.
fn split_inline_list(inner: &str) -> Vec<&str> {
    let bytes = inner.as_bytes();
    let mut out = Vec::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b',' if !in_single && !in_double => {
                // Both offsets are char boundaries next to an ASCII `,`, so `get`
                // cannot fail; skip rather than panic if that stops holding.
                if let Some(piece) = inner.get(start..i) {
                    out.push(piece);
                }
                start = i.saturating_add(1);
            }
            _ => {}
        }
    }
    out.push(inner.get(start..).unwrap_or(""));
    out
}

fn unquote(s: &str) -> &str {
    let s = s.trim();
    warn_if_unsupported_pnpm_scalar(s);
    s.strip_prefix('\'')
        .and_then(|t| t.strip_suffix('\''))
        .or_else(|| s.strip_prefix('"').and_then(|t| t.strip_suffix('"')))
        .unwrap_or(s)
}

/// Emit a `tracing::debug!` when a pnpm scalar uses an unsupported YAML feature
/// (backslash escapes, doubled apostrophes), which would yield silently-wrong globs.
fn warn_if_unsupported_pnpm_scalar(s: &str) {
    if let Some(inner) = s.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        if inner.contains('\\') {
            tracing::debug!(
                scalar = %s,
                "pnpm-workspace.yaml: double-quoted scalar contains a backslash escape; \
                 the hand-rolled parser does not interpret YAML escape sequences"
            );
        }
        return;
    }
    if let Some(inner) = s.strip_prefix('\'').and_then(|t| t.strip_suffix('\''))
        && inner.contains("''")
    {
        tracing::debug!(
            scalar = %s,
            "pnpm-workspace.yaml: single-quoted scalar contains a doubled apostrophe; \
             the hand-rolled parser does not interpret YAML 1.2 quote escapes"
        );
    }
}

/// Drop a trailing YAML `# comment` (whitespace then `#`, outside quotes).
///
/// Walks `char_indices`, not bytes: a UTF-8 continuation byte such as `0xA0` read
/// as NBSP would make a literal `#` look like a comment and silently drop members.
fn strip_trailing_yaml_comment(s: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    // YAML 1.2 `s-white` is space or tab only; `char::is_whitespace` would treat
    // `a\u{a0}#b` as a comment. The `true` seed lets a leading `#` open one.
    let mut prev_ws = true;
    for (i, c) in s.char_indices() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double && prev_ws => {
                // `i` is a char boundary; the workspace denies `string_slice`.
                return s.get(..i).unwrap_or(s).trim_end();
            }
            _ => {}
        }
        prev_ws = matches!(c, ' ' | '\t');
    }
    s
}

#[derive(Debug, Deserialize)]
struct PackageProbe {
    name: Option<String>,
    version: Option<String>,
    description: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    use ops_about::test_support::write_file as write;

    #[test]
    fn workspace_member_globs_path_debug_escapes_control_characters() {
        let p = Path::new("a\nb\u{1b}[31mc/package.json");
        ops_about::test_support::assert_debug_escapes_control_chars(p.display());
    }

    #[test]
    fn wrong_typed_workspaces_warn_names_the_field() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{ "name": "x", "workspaces": 7 }"#);

        let (logs, units) = ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
            collect_units(dir.path())
        });

        assert!(units.is_empty());
        assert!(logs.contains("field=workspaces"), "the warn must name the failing field: {logs}");
    }

    #[test]
    fn wrong_typed_member_field_warn_names_the_field() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": ["packages/*"] }"#,
        );
        write(&dir.path().join("packages/a/package.json"), r#"{ "name": "a", "version": 3 }"#);

        let (logs, units) = ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
            collect_units(dir.path())
        });

        assert_eq!(units.len(), 1);
        assert!(
            logs.contains("failed to parse package manifest") && logs.contains("version"),
            "the warn must name the failing field: {logs}"
        );
    }

    #[test]
    fn no_workspaces_returns_empty() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{ "name": "solo" }"#);
        assert!(collect_units(dir.path()).is_empty());
    }

    #[test]
    fn npm_workspaces_array_form() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": ["packages/*"] }"#,
        );
        write(
            &dir.path().join("packages/alpha/package.json"),
            r#"{ "name": "@scope/alpha", "version": "1.0.0", "description": "A" }"#,
        );
        write(
            &dir.path().join("packages/beta/package.json"),
            r#"{ "name": "beta", "version": "2.0.0" }"#,
        );
        std::fs::create_dir_all(dir.path().join("packages/not-a-pkg")).unwrap();

        let units = collect_units(dir.path());
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].name, "@scope/alpha");
        assert_eq!(units[0].version.as_deref(), Some("1.0.0"));
        assert_eq!(units[0].description.as_deref(), Some("A"));
        assert_eq!(units[1].name, "beta");
    }

    #[test]
    fn whitespace_only_metadata_falls_back_and_drops_blank_fields() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": ["packages/*"] }"#,
        );
        write(
            &dir.path().join("packages/blank/package.json"),
            r#"{ "name": "  ", "version": "  ", "description": "  " }"#,
        );
        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1);
        assert_ne!(units[0].name, "  ");
        assert!(units[0].version.is_none());
        assert!(units[0].description.is_none());
    }

    #[test]
    fn yarn_workspaces_object_form() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": { "packages": ["apps/*"] } }"#,
        );
        write(
            &dir.path().join("apps/web/package.json"),
            r#"{ "name": "web", "version": "0.0.1" }"#,
        );
        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].path, "apps/web");
        assert_eq!(units[0].name, "web");
    }

    #[test]
    fn parse_pnpm_block_scalar_shape_flags_empty_with_packages_key() {
        // Unrecognised shape: `packages:` must still be recorded as seen.
        let yaml = "packages: |\n  apps/*\n";
        let r = parse_pnpm_workspace_yaml(yaml);
        assert!(r.items.is_empty(), "expected empty: {:?}", r.items);
        assert!(r.saw_packages_key);

        let no_key = "name: foo\n";
        let r = parse_pnpm_workspace_yaml(no_key);
        assert!(r.items.is_empty(), "expected empty: {:?}", r.items);
        assert!(!r.saw_packages_key);
    }

    #[test]
    fn nested_packages_key_is_not_the_workspace_list() {
        let yaml = concat!(
            "tooling:\n",
            "  packages:\n",
            "    - apps/*\n",
            "  ignoredBuiltDependencies:\n",
            "    - esbuild\n",
        );
        let r = parse_pnpm_workspace_yaml(yaml);
        assert!(r.items.is_empty(), "nested entries must not leak: {:?}", r.items);
        assert!(!r.saw_packages_key);
    }

    #[test]
    fn packages_block_ends_at_sibling_key_of_equal_indentation() {
        let yaml =
            concat!("packages:\n", "  - apps/*\n", "ignoredBuiltDependencies:\n", "  - esbuild\n",);
        let r = parse_pnpm_workspace_yaml(yaml);
        assert_eq!(r.items, vec!["apps/*".to_string()]);
        assert!(r.saw_packages_key);
    }

    #[test]
    fn packages_block_sequence_at_key_column_yields_every_item() {
        let yaml = "packages:\n- 'apps/*'\n- libs/*\n";
        let r = parse_pnpm_workspace_yaml(yaml);
        assert_eq!(r.items, vec!["apps/*".to_string(), "libs/*".to_string()]);
    }

    #[test]
    fn column_zero_packages_block_ends_at_sibling_key() {
        let yaml = "packages:\n- apps/*\nignoredBuiltDependencies:\n- esbuild\n";
        let r = parse_pnpm_workspace_yaml(yaml);
        assert_eq!(r.items, vec!["apps/*".to_string()]);
    }

    #[test]
    fn packages_flow_list_with_trailing_comment_yields_items() {
        let yaml = "packages: [apps/*, libs/*] # members\n";
        let r = parse_pnpm_workspace_yaml(yaml);
        assert_eq!(r.items, vec!["apps/*".to_string(), "libs/*".to_string()]);
    }

    #[test]
    fn top_level_packages_wins_over_a_nested_one() {
        let yaml = concat!(
            "tooling:\n",
            "  packages:\n",
            "    - apps/*\n",
            "packages:\n",
            "  - libs/*\n",
        );
        let r = parse_pnpm_workspace_yaml(yaml);
        assert_eq!(r.items, vec!["libs/*".to_string()]);
        assert!(r.saw_packages_key);
    }

    #[test]
    fn pnpm_workspace_yaml() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{ "name": "root" }"#);
        write(
            &dir.path().join("pnpm-workspace.yaml"),
            "packages:\n  - 'libs/*'\n  - \"apps/web\"\n",
        );
        write(&dir.path().join("libs/foo/package.json"), r#"{ "name": "foo" }"#);
        write(&dir.path().join("apps/web/package.json"), r#"{ "name": "web" }"#);
        let units = collect_units(dir.path());
        assert_eq!(units.len(), 2);
        let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
        assert!(names.contains(&"foo"));
        assert!(names.contains(&"web"));
    }

    #[test]
    fn exclusion_pattern_filters_member() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": ["packages/*", "!packages/ignored"] }"#,
        );
        write(&dir.path().join("packages/keep/package.json"), r#"{ "name": "keep" }"#);
        write(&dir.path().join("packages/ignored/package.json"), r#"{ "name": "ignored" }"#);
        let units = collect_units(dir.path());
        let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
        assert!(names.contains(&"keep"));
        assert!(!names.contains(&"ignored"));
    }

    #[test]
    fn exclusion_glob_pattern_filters_members() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": ["packages/*", "!packages/internal-*"] }"#,
        );
        write(&dir.path().join("packages/web/package.json"), r#"{ "name": "web" }"#);
        write(
            &dir.path().join("packages/internal-tools/package.json"),
            r#"{ "name": "internal-tools" }"#,
        );
        let units = collect_units(dir.path());
        let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
        assert!(names.contains(&"web"));
        assert!(!names.contains(&"internal-tools"));
    }

    #[test]
    fn falls_back_to_dir_name_when_no_name() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": ["packages/*"] }"#,
        );
        write(&dir.path().join("packages/quiet/package.json"), r#"{ "version": "0.1.0" }"#);
        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].name, "Quiet");
    }

    #[test]
    fn pnpm_exclusion_pattern_filters_member() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{ "name": "root" }"#);
        write(
            &dir.path().join("pnpm-workspace.yaml"),
            "packages:\n  - 'packages/*'\n  - '!packages/internal-*'\n",
        );
        write(&dir.path().join("packages/keep/package.json"), r#"{ "name": "keep" }"#);
        write(
            &dir.path().join("packages/internal-thing/package.json"),
            r#"{ "name": "internal-thing" }"#,
        );
        let units = collect_units(dir.path());
        let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
        assert!(names.contains(&"keep"));
        assert!(!names.contains(&"internal-thing"));
    }

    #[test]
    fn exclude_only_workspaces_falls_back_to_pnpm() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": ["!packages/legacy"] }"#,
        );
        write(&dir.path().join("pnpm-workspace.yaml"), "packages:\n  - 'libs/*'\n");
        write(&dir.path().join("libs/foo/package.json"), r#"{ "name": "foo" }"#);
        let units = collect_units(dir.path());
        assert!(units.iter().any(|u| u.name == "foo"));
    }

    #[test]
    fn parses_pnpm_packages_list() {
        let yaml = "packages:\n  - 'apps/*'\n  - \"libs/core\"\n  - services/api\n\nother: key\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["apps/*", "libs/core", "services/api"]);
    }

    #[test]
    fn parses_pnpm_packages_inline_list() {
        let yaml = "packages: ['apps/*', \"libs/core\", services/api]\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["apps/*", "libs/core", "services/api"]);
    }

    #[test]
    fn pnpm_trailing_comment_after_quoted_item_is_stripped() {
        let yaml = "packages:\n  - 'apps/*' # note\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["apps/*"]);
    }

    #[test]
    fn pnpm_trailing_comment_after_unquoted_item_is_stripped() {
        let yaml = "packages:\n  - apps/* # note\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["apps/*"]);
    }

    #[test]
    fn pnpm_inline_list_bare_entries_split_on_comma() {
        let yaml = "packages: [apps/*, libs/*]\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["apps/*", "libs/*"]);
    }

    #[test]
    fn pnpm_inline_list_double_quoted_comma_preserved() {
        let yaml = "packages: [\"a,b\", \"c\"]\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["a,b", "c"]);
    }

    #[test]
    fn pnpm_inline_list_single_quoted_comma_preserved() {
        let yaml = "packages: ['x', 'y,z']\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["x", "y,z"]);
    }

    /// Pins the hand-rolled parser's non-interpretation of YAML escapes, so moving
    /// to a real YAML crate is a deliberate change.
    #[test]
    fn pnpm_double_quoted_backslash_escape_is_not_interpreted() {
        let yaml = "packages: [\"a\\\"b\"]\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["a\\\"b"]);
    }

    #[test]
    fn pnpm_single_quoted_doubled_apostrophe_is_not_interpreted() {
        let yaml = "packages: ['it''s']\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats.len(), 1);
        assert_ne!(pats[0], "it's");
    }

    #[test]
    fn pnpm_hash_inside_quotes_is_not_a_comment() {
        let yaml = "packages:\n  - '#literal-pattern'\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["#literal-pattern"]);
    }

    /// The scalars are unquoted on purpose: inside quotes the `#` branch is skipped
    /// on quote state alone, so a quoted fixture would pin nothing.
    #[test]
    fn pnpm_hash_after_multibyte_scalar_is_not_a_comment() {
        let yaml = "packages:\n  - \u{0120}#literal\n  - \u{30a0}#literal\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["\u{0120}#literal", "\u{30a0}#literal"]);
    }

    #[test]
    fn pnpm_unicode_space_before_hash_does_not_start_a_comment() {
        let yaml = "packages:\n  - a\u{a0}#b\n";
        let pats = parse_pnpm_workspace_yaml(yaml).items;
        assert_eq!(pats, vec!["a\u{a0}#b"]);
    }

    #[test]
    fn pnpm_ascii_space_and_tab_before_hash_still_start_a_comment() {
        let space = parse_pnpm_workspace_yaml("packages:\n  - pkgs/* # comment\n").items;
        assert_eq!(space, vec!["pkgs/*"]);

        let tab = parse_pnpm_workspace_yaml("packages:\n  - pkgs/*\t# comment\n").items;
        assert_eq!(tab, vec!["pkgs/*"]);
    }

    #[test]
    fn blank_workspaces_entry_yields_no_units() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{ "name": "root", "workspaces": [""] }"#);
        assert!(collect_units(dir.path()).is_empty());
    }

    #[test]
    fn whitespace_only_workspaces_entry_falls_back_to_pnpm() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{ "name": "root", "workspaces": ["  "] }"#);
        write(&dir.path().join("pnpm-workspace.yaml"), "packages:\n  - packages/*\n");
        write(
            &dir.path().join("packages/alpha/package.json"),
            r#"{ "name": "alpha", "version": "1.0.0" }"#,
        );

        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1, "expected the pnpm members: {units:?}");
        assert_eq!(units[0].name, "alpha");
    }

    #[test]
    fn blank_pnpm_packages_entry_yields_no_root_unit() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{ "name": "root" }"#);
        write(&dir.path().join("pnpm-workspace.yaml"), "packages:\n  - \"\"\n  - packages/*\n");
        write(
            &dir.path().join("packages/alpha/package.json"),
            r#"{ "name": "alpha", "version": "1.0.0" }"#,
        );

        let units = collect_units(dir.path());
        assert_eq!(units.len(), 1, "root leaked in as a member: {units:?}");
        assert_eq!(units[0].name, "alpha");
    }

    #[test]
    fn units_provider_name() {
        assert_eq!(NodeUnitsProvider.name(), "project_units");
    }

    #[test]
    fn units_provider_declares_no_about_fields() {
        assert!(NodeUnitsProvider.about_fields().is_empty());
    }

    #[test]
    fn units_provider_serialises_workspace_members() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("package.json"),
            r#"{ "name": "root", "workspaces": ["packages/*"] }"#,
        );
        write(
            &dir.path().join("packages/alpha/package.json"),
            r#"{ "name": "@scope/alpha", "version": "1.0.0", "description": "A" }"#,
        );

        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = NodeUnitsProvider.provide(&mut ctx).unwrap();
        let units: Vec<ProjectUnit> = serde_json::from_value(value).unwrap();

        assert_eq!(units.len(), 1, "unexpected units: {units:?}");
        assert_eq!(units[0].name, "@scope/alpha");
        assert_eq!(units[0].path, "packages/alpha");
        assert_eq!(units[0].version.as_deref(), Some("1.0.0"));
        assert_eq!(units[0].description.as_deref(), Some("A"));
    }

    #[test]
    fn units_provider_empty_workspace_is_empty_array() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{ "name": "solo" }"#);

        let mut ctx = ops_extension::Context::test_context(dir.path().to_path_buf());
        let value = NodeUnitsProvider.provide(&mut ctx).unwrap();
        assert_eq!(value, serde_json::json!([]));
        let units: Vec<ProjectUnit> = serde_json::from_value(value).unwrap();
        assert!(units.is_empty());
    }
}
