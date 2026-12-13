//! Standardized project identity data model for `ops about`: stack providers return a
//! [`ProjectIdentity`] as JSON, converted to an [`AboutCard`] for rendering.

mod card;
mod format;
#[cfg(test)]
mod tests;

pub use card::AboutCard;

use serde::{Deserialize, Serialize};

/// Canonical project identity returned by stack-specific data providers; see
/// `docs/components.md` §10. Unset `loc`, `file_count` and `regions` are filled from the cache.
// `#[non_exhaustive]`: extensions construct via [`ProjectIdentity::new`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ProjectIdentity {
    /// Project name. Rust: `[package].name`, Node: `name`, fallback: directory name.
    pub name: String,
    /// Project version. Rust: `[package].version`, Node: `version`.
    pub version: Option<String>,
    /// Short project description.
    pub description: Option<String>,
    /// Human-readable stack name: "Rust", "Node", "Go", "Python", etc.
    pub stack_label: String,
    /// Stack-specific detail: "Edition 2021", "ESM", "Go 1.21", "3.12", etc.
    pub stack_detail: Option<String>,
    /// SPDX license identifier.
    pub license: Option<String>,
    /// Absolute path to the project/workspace root.
    pub project_path: String,
    /// Number of sub-projects. Rust: workspace members, Node: workspaces.
    pub module_count: Option<usize>,
    /// Stack-native label for modules: "crates", "packages", "modules", etc.
    pub module_label: String,
    /// Total lines of code (from tokei).
    pub loc: Option<i64>,
    /// Total source file count (from tokei).
    pub file_count: Option<i64>,
    /// Author list. Rust: `[package].authors`, Node: `author` + `contributors`.
    pub authors: Vec<String>,
    /// Repository URL.
    pub repository: Option<String>,
    /// Homepage URL (distinct from repository).
    #[serde(default)]
    pub homepage: Option<String>,
    /// Minimum supported Rust version / language version.
    #[serde(default)]
    pub msrv: Option<String>,
    /// Total dependency count.
    #[serde(default)]
    pub dependency_count: Option<usize>,
    /// Test coverage percentage (0.0–100.0).
    #[serde(default)]
    pub coverage_percent: Option<f64>,
    /// Languages used, with LOC, file counts and percentages, by LOC descending.
    #[serde(default)]
    pub languages: Vec<LanguageStat>,
    /// Production / test / example code split; empty when the stack has no region model.
    #[serde(default)]
    pub regions: Vec<RegionStat>,
}

impl ProjectIdentity {
    /// Build a [`ProjectIdentity`] with the four required fields set; assign the rest.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        stack_label: impl Into<String>,
        project_path: impl Into<String>,
        module_label: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            stack_label: stack_label.into(),
            project_path: project_path.into(),
            module_label: module_label.into(),
            ..Self::default()
        }
    }
}

/// Per-language breakdown entry derived from tokei data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LanguageStat {
    /// Language name (e.g. "Rust", "TOML").
    pub name: String,
    /// Lines of code in this language.
    pub loc: i64,
    /// Number of files in this language.
    pub files: i64,
    /// Percentage of total project LOC (0.0–100.0).
    pub loc_pct: f64,
    /// Percentage of total project files (0.0–100.0).
    pub files_pct: f64,
}

impl LanguageStat {
    /// Construct a [`LanguageStat`] with all current fields set.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        loc: i64,
        files: i64,
        loc_pct: f64,
        files_pct: f64,
    ) -> Self {
        Self { name: name.into(), loc, files, loc_pct, files_pct }
    }
}

/// One region of a project's production / test / example code split.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RegionStat {
    /// Raw region key (`main`, `test`, `example`); see [`region_display`].
    pub region: String,
    /// Distinct files with code in this region; regions overlap within a file, so
    /// summing across regions double-counts.
    pub files: i64,
    /// Lines of executable code.
    pub code: i64,
}

impl RegionStat {
    /// Construct a [`RegionStat`] with all current fields set.
    #[must_use]
    pub fn new(region: impl Into<String>, files: i64, code: i64) -> Self {
        Self { region: region.into(), files, code }
    }
}

/// Region keys the `rust-loc` provider emits, in display order (`main` shown as
/// "production"). Unknown regions still render, sorted last.
pub const REGION_ORDER: &[(&str, &str)] =
    &[("main", "production"), ("test", "test"), ("example", "example")];

/// The lower-case display name for a region key, and its rank in
/// [`REGION_ORDER`]. Unknown regions rank last and keep their raw name.
#[must_use]
pub fn region_display(region: &str) -> (usize, &str) {
    REGION_ORDER
        .iter()
        .enumerate()
        .find(|(_, (key, _))| *key == region)
        .map_or((REGION_ORDER.len(), region), |(i, (_, display))| (i, *display))
}

/// A sub-unit of a project (crate, module, package), from the `"project_units"` provider.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ProjectUnit {
    /// Display name (typically capitalized or from package metadata).
    pub name: String,
    /// Relative path from the project root.
    pub path: String,
    /// Semver/version string, if applicable.
    #[serde(default)]
    pub version: Option<String>,
    /// The unit's own package name, when known; `--json` reports it since `name` is
    /// only a display label.
    #[serde(default)]
    pub package_name: Option<String>,
    /// Short description.
    #[serde(default)]
    pub description: Option<String>,
    /// Lines of code.
    #[serde(default)]
    pub loc: Option<i64>,
    /// Source file count.
    #[serde(default)]
    pub file_count: Option<i64>,
    /// Dependency count.
    #[serde(default)]
    pub dep_count: Option<i64>,
    /// Build targets when the stack knows them; empty otherwise.
    #[serde(default)]
    pub targets: Vec<UnitTarget>,
}

/// One build target of a [`ProjectUnit`]: identity only, never a source path.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[non_exhaustive]
pub struct UnitTarget {
    /// Target kinds as the build tool lists them; one target can have several.
    pub kind: Vec<String>,
    /// Target name.
    pub name: String,
}

impl UnitTarget {
    /// A target with the build tool's `kind` list and target `name`.
    #[must_use]
    pub fn new(kind: Vec<String>, name: impl Into<String>) -> Self {
        Self { kind, name: name.into() }
    }
}

impl ProjectUnit {
    /// Required-only constructor; assign optional fields on the returned value.
    #[must_use]
    pub fn new(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self { name: name.into(), path: path.into(), ..Self::default() }
    }
}

/// Lines-covered / total for a coverage report.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CoverageStats {
    pub lines_percent: f64,
    pub lines_covered: i64,
    pub lines_count: i64,
}

impl CoverageStats {
    /// Coverage figures from a report: percent, lines covered, total lines.
    #[must_use]
    pub const fn new(lines_percent: f64, lines_covered: i64, lines_count: i64) -> Self {
        Self { lines_percent, lines_covered, lines_count }
    }
}

/// Coverage breakdown for a single unit (crate/module/package).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct UnitCoverage {
    /// Display name for the unit (typically resolved from stack metadata).
    pub unit_name: String,
    /// Relative path of the unit from the project root.
    pub unit_path: String,
    pub stats: CoverageStats,
}

impl UnitCoverage {
    /// Coverage for one unit: display name, path from the project root, and its stats.
    #[must_use]
    pub fn new(
        unit_name: impl Into<String>,
        unit_path: impl Into<String>,
        stats: CoverageStats,
    ) -> Self {
        Self { unit_name: unit_name.into(), unit_path: unit_path.into(), stats }
    }
}

/// Project-wide coverage, optionally broken down by unit.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ProjectCoverage {
    pub total: CoverageStats,
    #[serde(default)]
    pub units: Vec<UnitCoverage>,
}

impl ProjectCoverage {
    /// Project-wide coverage with its per-unit breakdown.
    #[must_use]
    pub const fn new(total: CoverageStats, units: Vec<UnitCoverage>) -> Self {
        Self { total, units }
    }
}

/// Direct dependencies of a single unit.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct UnitDeps {
    pub unit_name: String,
    /// (dependency name, version requirement) pairs.
    pub deps: Vec<(String, String)>,
}

impl UnitDeps {
    /// Direct dependencies of `unit_name` as (name, version requirement) pairs.
    #[must_use]
    pub fn new(unit_name: impl Into<String>, deps: Vec<(String, String)>) -> Self {
        Self { unit_name: unit_name.into(), deps }
    }
}

/// Project-wide dependency tree, keyed by unit.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ProjectDependencies {
    pub units: Vec<UnitDeps>,
}

impl ProjectDependencies {
    /// The project's dependency tree, one entry per unit.
    #[must_use]
    pub const fn new(units: Vec<UnitDeps>) -> Self {
        Self { units }
    }
}

/// Metadata for a field that can appear on the about card.
#[derive(Debug, Clone)]
pub struct AboutFieldDef {
    /// Identifier used in config (e.g. "project", "code").
    pub id: &'static str,
    /// Human-readable label for interactive prompts.
    pub label: &'static str,
    /// Short description shown in the `MultiSelect` prompt.
    pub description: &'static str,
}

impl AboutFieldDef {
    /// Const constructor for [`BASE_ABOUT_FIELDS`].
    #[must_use]
    pub const fn new(id: &'static str, label: &'static str, description: &'static str) -> Self {
        Self { id, label, description }
    }
}

/// Common about-field definitions shared by all stack identity providers.
pub const BASE_ABOUT_FIELDS: &[AboutFieldDef] = &[
    AboutFieldDef::new("stack", "Stack", "Language/stack and variant (e.g. Edition 2021)"),
    AboutFieldDef::new("license", "License", "SPDX license identifier"),
    AboutFieldDef::new("project", "Project", "Project name, version, and path"),
    AboutFieldDef::new("modules", "Module count", "Number of project modules"),
    AboutFieldDef::new(
        "codebase",
        "Codebase",
        "LOC, file count, and production/test/example split",
    ),
    AboutFieldDef::new("repository", "Repository", "Repository URL"),
    AboutFieldDef::new("authors", "Authors", "Project author(s)"),
    AboutFieldDef::new("coverage", "Coverage", "Test coverage percentage"),
];

/// Convert [`BASE_ABOUT_FIELDS`] into a `Vec<AboutFieldDef>`.
#[must_use]
pub fn base_about_fields() -> Vec<AboutFieldDef> {
    BASE_ABOUT_FIELDS.to_vec()
}

/// Insert a `homepage` field just before `coverage` (or at the end), so every stack
/// renders it in the same slot.
pub fn insert_homepage_field(fields: &mut Vec<AboutFieldDef>) {
    let insert_pos = fields.iter().position(|f| f.id == "coverage").unwrap_or(fields.len());
    fields.insert(
        insert_pos,
        AboutFieldDef { id: "homepage", label: "Homepage", description: "Project homepage URL" },
    );
}
