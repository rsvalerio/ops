//! Stack-agnostic `about units` subpage: grid of project unit cards.

use std::io::{IsTerminal, Write};

use ops_core::project_identity::{ProjectUnit, UnitTarget};
use ops_extension::provider_names::{CARGO_METADATA, SQLITE, TOKEI};
use ops_extension::{Context, DataRegistry};

use crate::cards::{layout_cards_in_grid_with_width, render_card};
use crate::providers::{load_or_default, warm_providers};
use crate::text_util::get_terminal_width;

/// Registry key of the `project_units` provider whose [`ProjectUnit`]s this page renders.
pub const PROJECT_UNITS_PROVIDER: &str = "project_units";

/// Render `ops about units`: the project unit cards, to stdout.
///
/// # Errors
///
/// If the current directory cannot be determined, a provider fails, or writing fails.
pub fn run_about_units(data_registry: &DataRegistry) -> anyhow::Result<()> {
    let is_tty = std::io::stdout().is_terminal();
    // Only this stdout entry point probes the terminal; buffer writers pass an
    // explicit width so the 120-column fallback never reaches a `Vec<u8>`.
    run_about_units_with(data_registry, &mut std::io::stdout(), is_tty, get_terminal_width())
}

/// Render the unit cards to `writer` at `term_width` columns; `is_tty` and
/// `term_width` describe `writer`, not stdout.
///
/// # Errors
///
/// If the current directory cannot be determined, a provider fails, or writing fails.
pub fn run_about_units_with(
    data_registry: &DataRegistry,
    writer: &mut dyn Write,
    is_tty: bool,
    term_width: usize,
) -> anyhow::Result<()> {
    let mut ctx = crate::providers::subpage_context("units")?;

    // Warm sqlite + tokei for the loc/file_count enrichment below.
    warm_providers(&mut ctx, data_registry, &[SQLITE, TOKEI], "units");

    // `load_or_default` collapses "no provider registered" and "registered but
    // empty" to the same empty vec; probe first so each gets its own message.
    if data_registry.get(PROJECT_UNITS_PROVIDER).is_none() {
        writeln!(writer, "No units provider is registered for this stack.")?;
        return Ok(());
    }

    let mut units: Vec<ProjectUnit> =
        load_or_default(&mut ctx, data_registry, PROJECT_UNITS_PROVIDER)?;

    if units.is_empty() {
        writeln!(writer, "No project units found.")?;
        return Ok(());
    }

    enrich_from_db(&ctx, &mut units);

    let cards: Vec<Vec<String>> = units.iter().map(|u| render_card(u, is_tty)).collect();

    let mut lines = vec![String::new()];
    lines.extend(layout_cards_in_grid_with_width(&cards, term_width));
    writeln!(writer, "{}", lines.join("\n"))?;
    Ok(())
}

/// Version of the `ops about crates --json` shape; bump on a field rename or removal.
pub const UNITS_JSON_SCHEMA_VERSION: u32 = 1;

/// One member of the `ops about crates --json` document; field order is serialized order.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitRecord {
    /// Package name when known, else display name.
    pub name: String,
    /// Version string, when the unit declares one.
    pub version: Option<String>,
    /// Root-relative, `/`-separated manifest dir (`"."` for the root); never absolute.
    pub manifest_dir: String,
    /// `false` when the unit lives outside the project root.
    pub in_tree: bool,
    /// Build targets (kind + name, no paths); empty when the stack reports none.
    pub targets: Vec<UnitTarget>,
}

impl UnitRecord {
    /// Map a provider-supplied unit to its machine-readable record.
    #[must_use]
    pub fn from_unit(unit: &ProjectUnit) -> Self {
        let (manifest_dir, in_tree) = normalize_unit_path(&unit.path);
        Self {
            name: unit.package_name.clone().unwrap_or_else(|| unit.name.clone()),
            version: unit.version.clone(),
            manifest_dir,
            in_tree,
            targets: unit.targets.clone(),
        }
    }
}

/// Normalise a unit path to `/`-separated root-relative form, plus whether it is
/// in tree. Out-of-tree paths keep only their final component so no absolute path leaks.
fn normalize_unit_path(path: &str) -> (String, bool) {
    use std::path::Component;

    let mut parts: Vec<String> = Vec::new();
    let mut in_tree = true;
    for component in std::path::Path::new(path).components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                if parts.pop().is_none() {
                    in_tree = false;
                }
            }
            Component::RootDir | Component::Prefix(_) => in_tree = false,
        }
    }
    if !in_tree {
        let last = parts.last().cloned().unwrap_or_default();
        return (last, false);
    }
    if parts.is_empty() {
        return (".".to_string(), true);
    }
    (parts.join("/"), true)
}

/// The `ops about crates --json` document.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitsDocument {
    /// Version of this JSON document's schema.
    pub schema_version: u32,
    /// Document discriminator; always `"about-crates"`.
    pub kind: &'static str,
    /// One record per project unit, ordered by manifest dir then name.
    pub crates: Vec<UnitRecord>,
}

/// Build the `ops about crates --json` document, sorted by manifest dir then name.
#[must_use]
pub fn units_json(units: &[ProjectUnit]) -> UnitsDocument {
    let mut crates: Vec<UnitRecord> = units.iter().map(UnitRecord::from_unit).collect();
    crates.sort_by(|a, b| a.manifest_dir.cmp(&b.manifest_dir).then_with(|| a.name.cmp(&b.name)));
    UnitsDocument { schema_version: UNITS_JSON_SCHEMA_VERSION, kind: "about-crates", crates }
}

/// `ops about crates --json`: the project units as a versioned JSON document.
///
/// # Errors
///
/// If the current directory cannot be determined, the provider fails, or writing fails.
pub fn run_about_units_json(data_registry: &DataRegistry) -> anyhow::Result<()> {
    run_about_units_json_with(data_registry, &mut std::io::stdout())
}

/// [`run_about_units_json`] against an explicit writer. Warms only the metadata
/// provider: auto-discovered targets are not in the manifest.
///
/// # Errors
///
/// If the current directory cannot be determined, the provider fails, or writing fails.
pub fn run_about_units_json_with(
    data_registry: &DataRegistry,
    writer: &mut dyn Write,
) -> anyhow::Result<()> {
    let mut ctx = crate::providers::subpage_context("units")?;
    warm_providers(&mut ctx, data_registry, &[CARGO_METADATA], "units");
    let units: Vec<ProjectUnit> = load_or_default(&mut ctx, data_registry, PROJECT_UNITS_PROVIDER)?;
    crate::write_json_document(writer, &units_json(&units))
}

/// Enrich `units` with LOC and file counts from sqlite `tokei_files`. The queries
/// lock independently, so a concurrent ingest can skew one frame; accepted.
#[cfg(feature = "sqlite")]
fn enrich_from_db(ctx: &Context, units: &mut [ProjectUnit]) {
    let Some(db) = ops_sqlite::get_db(ctx) else {
        return;
    };
    // Root-module entries (path == "" or ".") need project-wide totals; the
    // per-crate `starts_with(file, path || '/')` join never matches them.
    let per_crate_paths: Vec<&str> =
        units.iter().map(|u| u.path.as_str()).filter(|p| !p.is_empty() && *p != ".").collect();

    let unit_count = units.len();
    // A failed query must not overwrite provider-supplied fields with None.
    let mut partial_failures: Vec<(&'static str, String)> = Vec::new();
    let locs = try_query(
        &mut partial_failures,
        "crate_loc",
        ops_sqlite::sql::query_crate_loc(db, &per_crate_paths),
    );
    let files = try_query(
        &mut partial_failures,
        "crate_file_count",
        ops_sqlite::sql::query_crate_file_count(db, &per_crate_paths),
    );
    let project_loc =
        try_query(&mut partial_failures, "project_loc", ops_sqlite::sql::query_project_loc(db));
    let project_files = try_query(
        &mut partial_failures,
        "project_file_count",
        ops_sqlite::sql::query_project_file_count(db),
    );
    if !partial_failures.is_empty() {
        let (fields, errors): (Vec<&'static str>, Vec<String>) =
            partial_failures.into_iter().unzip();
        tracing::warn!(
            unit_count,
            fields = ?fields,
            errors = ?errors,
            "about/units: rendered frame is partial; leaving provider-supplied fields untouched"
        );
    }

    for unit in units.iter_mut() {
        let is_root = unit.path.is_empty() || unit.path == ".";
        if unit.loc.is_none() {
            let candidate = if is_root {
                project_loc
            } else {
                locs.as_ref().and_then(|m| m.get(&unit.path).copied())
            };
            if candidate.is_some() {
                unit.loc = candidate;
            }
        }
        if unit.file_count.is_none() {
            let candidate = if is_root {
                project_files
            } else {
                files.as_ref().and_then(|m| m.get(&unit.path).copied())
            };
            if candidate.is_some() {
                unit.file_count = candidate;
            }
        }
    }
}

/// Run one enrichment query, recording `field` in `partial_failures` on error.
#[cfg(feature = "sqlite")]
fn try_query<T>(
    partial_failures: &mut Vec<(&'static str, String)>,
    field: &'static str,
    query: anyhow::Result<T>,
) -> Option<T> {
    match query {
        Ok(value) => Some(value),
        Err(e) => {
            partial_failures.push((field, format!("{e:#}")));
            None
        }
    }
}

#[cfg(not(feature = "sqlite"))]
// `const` keeps `cargo clippy -p ops-about` green with the `sqlite`
// feature off, where `missing_const_for_fn` fires on this empty stub.
const fn enrich_from_db(_ctx: &Context, _units: &mut [ProjectUnit]) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `project_units` provider under test control.
    struct StubUnitsProvider(Vec<ProjectUnit>);

    impl ops_extension::DataProvider for StubUnitsProvider {
        fn name(&self) -> &'static str {
            PROJECT_UNITS_PROVIDER
        }
        fn provide(
            &self,
            _ctx: &mut Context,
        ) -> Result<serde_json::Value, ops_extension::DataProviderError> {
            Ok(serde_json::to_value(&self.0).expect("ProjectUnit serializes"))
        }
    }

    fn registry_with_units(count: usize) -> DataRegistry {
        let units: Vec<ProjectUnit> = (0..count)
            .map(|i| ProjectUnit::new(format!("unit-{i}"), format!("crates/unit-{i}")))
            .collect();
        let mut registry = DataRegistry::new();
        let _ = registry.register(PROJECT_UNITS_PROVIDER, Box::new(StubUnitsProvider(units)));
        registry
    }

    /// An unregistered provider is reported distinctly from a registered empty one.
    #[test]
    fn run_about_units_with_reports_no_units_for_an_empty_registry() {
        let registry = DataRegistry::new();
        let mut out: Vec<u8> = Vec::new();
        run_about_units_with(&registry, &mut out, false, 80).expect("runner must succeed");
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "No units provider is registered for this stack.\n"
        );
    }

    #[test]
    fn run_about_units_with_reports_no_units_for_a_registered_empty_provider() {
        let registry = registry_with_units(0);
        let mut out: Vec<u8> = Vec::new();
        run_about_units_with(&registry, &mut out, false, 80).expect("runner must succeed");
        assert_eq!(String::from_utf8(out).unwrap(), "No project units found.\n");
    }

    /// A narrow caller-supplied width must need more rows than a wide one.
    #[test]
    fn run_about_units_with_honours_the_caller_supplied_term_width() {
        let registry = registry_with_units(6);

        let mut narrow: Vec<u8> = Vec::new();
        run_about_units_with(&registry, &mut narrow, false, 40).expect("narrow render");
        let mut wide: Vec<u8> = Vec::new();
        run_about_units_with(&registry, &mut wide, false, 200).expect("wide render");

        let narrow = String::from_utf8(narrow).unwrap();
        let wide = String::from_utf8(wide).unwrap();
        assert!(narrow.contains("unit-0") && wide.contains("unit-0"));

        let narrow_lines = narrow.lines().count();
        let wide_lines = wide.lines().count();
        assert!(
            wide_lines < narrow_lines,
            "term_width must drive cards-per-row: 40 cols produced {narrow_lines} lines, \
             200 cols produced {wide_lines}"
        );
    }

    #[test]
    fn run_about_units_with_emits_no_ansi_escapes_for_a_non_tty_writer() {
        let registry = registry_with_units(3);
        let mut out: Vec<u8> = Vec::new();
        run_about_units_with(&registry, &mut out, false, 100).expect("runner must succeed");
        assert!(
            !out.contains(&0x1b),
            "non-TTY writer must receive no ESC bytes; got {:?}",
            String::from_utf8_lossy(&out)
        );
        assert!(
            String::from_utf8_lossy(&out).contains("unit-0"),
            "the render must not be trivially empty"
        );
    }

    #[test]
    fn units_json_pins_the_document_shape() {
        let mut member = ProjectUnit::new("Cli", "crates/cli");
        member.package_name = Some("ops-cli".to_string());
        member.version = Some("0.65.0".to_string());
        member.targets = vec![UnitTarget::new(vec!["bin".to_string()], "ops")];
        let root = ProjectUnit::new("Root", "");
        let mut outside = ProjectUnit::new("Shared", "../shared/lib");
        outside.package_name = Some("shared".to_string());

        let doc = units_json(&[member, root, outside]);
        let text = serde_json::to_string(&doc).expect("serialize");
        assert_eq!(
            text,
            "{\"schemaVersion\":1,\"kind\":\"about-crates\",\"crates\":[\
             {\"name\":\"Root\",\"version\":null,\"manifestDir\":\".\",\"inTree\":true,\"targets\":[]},\
             {\"name\":\"ops-cli\",\"version\":\"0.65.0\",\"manifestDir\":\"crates/cli\",\"inTree\":true,\
             \"targets\":[{\"kind\":[\"bin\"],\"name\":\"ops\"}]},\
             {\"name\":\"shared\",\"version\":null,\"manifestDir\":\"lib\",\"inTree\":false,\"targets\":[]}]}"
        );
    }

    #[test]
    fn normalize_unit_path_never_emits_an_absolute_path() {
        assert_eq!(normalize_unit_path("./crates/a/"), ("crates/a".to_string(), true));
        assert_eq!(normalize_unit_path("crates/a/../b"), ("crates/b".to_string(), true));
        assert_eq!(normalize_unit_path("/home/u/x"), ("x".to_string(), false));
        assert_eq!(normalize_unit_path("."), (".".to_string(), true));
    }

    #[test]
    fn run_about_units_json_with_empty_registry_emits_an_empty_list() {
        let registry = DataRegistry::new();
        let mut out: Vec<u8> = Vec::new();
        run_about_units_json_with(&registry, &mut out).expect("runner must succeed");
        let value: serde_json::Value = serde_json::from_slice(&out).expect("valid json");
        assert_eq!(value["schemaVersion"], 1);
        assert_eq!(value["crates"], serde_json::json!([]));
    }

    #[test]
    fn enrich_from_db_without_db_is_noop() {
        let cwd = std::env::current_dir().expect("cwd");
        let config = std::sync::Arc::new(ops_core::config::Config::empty());
        let ctx = Context::new(config, cwd);
        let mut u = ProjectUnit::new("demo", "demo");
        u.loc = Some(42);
        u.file_count = Some(7);
        let mut units = vec![u];
        enrich_from_db(&ctx, &mut units);
        assert_eq!(units[0].loc, Some(42));
        assert_eq!(units[0].file_count, Some(7));
    }
}
