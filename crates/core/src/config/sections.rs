//! Leaf config sections of [`super::root::Config`].

use crate::serde_defaults;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

/// Extension configuration.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionConfig {
    /// Extension names to enable; `None` enables every compiled-in extension.
    pub enabled: Option<Vec<String>>,
}

impl ExtensionConfig {
    pub(crate) const fn is_default(&self) -> bool {
        self.enabled.is_none()
    }
}

/// About card display settings.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AboutConfig {
    /// Fields to display on the about card; `None` shows all.
    pub fields: Option<Vec<String>>,
}

impl AboutConfig {
    pub(crate) const fn is_default(&self) -> bool {
        self.fields.is_none()
    }
}

/// Data storage settings (`SQLite` path, provider dispatch budget).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DataConfig {
    /// `SQLite` path override, relative to the workspace root; defaults to
    /// `<workspace_root>/target/ops/data.db`.
    pub path: Option<PathBuf>,
    /// Wall-clock budget in seconds for one data provider dispatch: `None` means
    /// `ops_extension::DEFAULT_PROVIDER_BUDGET`, `0` disables the bound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_budget_secs: Option<u64>,
}

impl DataConfig {
    pub(crate) const fn is_default(&self) -> bool {
        self.path.is_none() && self.provider_budget_secs.is_none()
    }
}

/// `[cargo]`: switches applied to the cargo invocations ops runs.
///
/// `Option` leaves so a layer that omits a key leaves the lower layer's value alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CargoSection {
    /// Pass `--locked` to every cargo command that resolves the lockfile; see `config::locked`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    /// Cargo workspaces (relative to the project root, `"."` the root) the workspace-wide Rust
    /// stack defaults run over, one matrix cell each; see `config::workspaces`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<Vec<String>>,
    /// Lints a workspace may differ in, as `<workspace> -> <group>.<lint> -> reason`;
    /// `ops check-workspaces` holds the rest to the root `[workspace.lints]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lint_exemptions: Option<IndexMap<String, IndexMap<String, String>>>,
    /// Package -> the feature sets `qa` lints and tests alone, each a feature or several joined
    /// by `,`; see `config::feature_sets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_sets: Option<IndexMap<String, Vec<String>>>,
}

impl CargoSection {
    pub(crate) const fn is_default(&self) -> bool {
        self.locked.is_none()
            && self.workspaces.is_none()
            && self.lint_exemptions.is_none()
            && self.feature_sets.is_none()
    }

    /// The configured workspace directories; empty when unset.
    #[must_use]
    pub fn workspaces(&self) -> &[String] {
        self.workspaces.as_deref().unwrap_or_default()
    }
}

/// `[foundation]`: settings for `ops init --rust --check`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FoundationSection {
    /// Drift location (a key, a file or a table) -> why the divergence is deliberate.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub waivers: IndexMap<String, String>,
}

impl FoundationSection {
    pub(crate) fn is_default(&self) -> bool {
        self.waivers.is_empty()
    }
}

/// `[lint_actions]` — settings for `ops lint-actions`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LintActionsSection {
    /// `uses:` prefixes exempt from the full-SHA pin rule; local `./` references are always exempt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<String>,
}

impl LintActionsSection {
    pub(crate) const fn is_default(&self) -> bool {
        self.allow.is_empty()
    }

    /// Whether `prefix` exempts `value`, matching only at a path boundary so `my-org` does not
    /// exempt `my-org-other/…`. An empty entry exempts nothing.
    #[must_use]
    pub fn prefix_allows(prefix: &str, value: &str) -> bool {
        if prefix.is_empty() {
            return false;
        }
        let Some(after) = value.strip_prefix(prefix) else {
            return false;
        };
        prefix.ends_with('/') || after.is_empty() || after.starts_with(['/', '@'])
    }
}

/// `[bump]`: how `ops lint-commits` and `ops bump` read commits and release tags.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BumpSection {
    /// What precedes the version in a release tag; see [`BumpSection::tag_prefix`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_prefix: Option<String>,
    /// Globs of the branches `ops bump` releases from; see [`BumpSection::branches`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branches: Option<Vec<String>>,
    /// The changelog's path; see [`BumpSection::changelog`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
    /// What `ops bump --skip-ci` adds to the commit message; see [`BumpSection::skip_ci`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_ci: Option<String>,
    /// Shell commands `ops bump` runs between writing the version and committing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_hooks: Option<Vec<String>>,
    /// GitHub logins by the name git has for the author, for the changelog's links.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub authors: IndexMap<String, String>,
    /// Commit types on top of the default ones, or new changelog titles for those.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub types: IndexMap<String, BumpType>,
}

impl BumpSection {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The configured tag prefix, `v` when unset.
    #[must_use]
    pub fn tag_prefix(&self) -> &str {
        self.tag_prefix.as_deref().unwrap_or("v")
    }

    /// The globs of the branches to release from, `main` alone when unset.
    #[must_use]
    pub fn branches(&self) -> Vec<&str> {
        self.branches
            .as_ref()
            .map_or_else(|| vec!["main"], |globs| globs.iter().map(String::as_str).collect())
    }

    /// The changelog's path from the repository's root, `CHANGELOG.md` when unset.
    #[must_use]
    pub fn changelog(&self) -> &str {
        self.changelog.as_deref().unwrap_or("CHANGELOG.md")
    }

    /// The configured marker, `[skip ci]` when unset.
    #[must_use]
    pub fn skip_ci(&self) -> &str {
        self.skip_ci.as_deref().unwrap_or("[skip ci]")
    }

    /// The configured hooks, none when unset.
    #[must_use]
    pub fn pre_hooks(&self) -> &[String] {
        self.pre_hooks.as_deref().unwrap_or_default()
    }
}

/// A `[bump.types]` value.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "BumpTypeValue", into = "BumpTypeValue")]
pub enum BumpType {
    /// The changelog section the type's commits go under.
    Titled(String),
    /// `false`: allowed, but left out of the changelog.
    Hidden,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged, expecting = "expected a changelog title or `false`")]
enum BumpTypeValue {
    Title(String),
    Listed(bool),
}

impl TryFrom<BumpTypeValue> for BumpType {
    type Error = &'static str;

    fn try_from(value: BumpTypeValue) -> Result<Self, Self::Error> {
        match value {
            BumpTypeValue::Title(title) => Ok(Self::Titled(title)),
            BumpTypeValue::Listed(false) => Ok(Self::Hidden),
            BumpTypeValue::Listed(true) => Err("expected a changelog title or `false`, not `true`"),
        }
    }
}

impl From<BumpType> for BumpTypeValue {
    fn from(value: BumpType) -> Self {
        match value {
            BumpType::Titled(title) => Self::Title(title),
            BumpType::Hidden => Self::Listed(false),
        }
    }
}

/// `[backlog]` settings; every leaf is `Option` so unset keys fall back to the defaults.
///
/// [`BacklogSection::sane_defaults`] mirrors `ops-backlog`'s `BacklogConfig::default()`; a CLI
/// test pins the two together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BacklogSection {
    /// Status a fresh task gets when `-s` is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_status: Option<String>,
    /// Status column order for `task list` grouping; the last entry is the
    /// terminal status cleanup moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statuses: Option<Vec<String>>,
    /// Zero-padding width of the numeric id part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zero_padded_ids: Option<usize>,
    /// Task id prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_prefix: Option<String>,
    /// Backlog directory relative to the workspace root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backlog_directory: Option<String>,
}

impl BacklogSection {
    /// The values `ops init` / `ops backlog init` write into a fresh `.ops.toml`.
    #[must_use]
    pub fn sane_defaults() -> Self {
        Self {
            default_status: Some("Triage".to_string()),
            statuses: Some(vec![
                "Triage".to_string(),
                "To Do".to_string(),
                "In Progress".to_string(),
                "Done".to_string(),
            ]),
            zero_padded_ids: Some(4),
            task_prefix: Some("TASK".to_string()),
            backlog_directory: Some(".backlog".to_string()),
        }
    }

    /// True when no key is set, so the yml fallback and built-in defaults apply.
    pub(crate) const fn is_default(&self) -> bool {
        self.default_status.is_none()
            && self.statuses.is_none()
            && self.zero_padded_ids.is_none()
            && self.task_prefix.is_none()
            && self.backlog_directory.is_none()
    }
}

/// Output and theme settings.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OutputConfig {
    /// Theme name (built-in: "classic", "compact"; or custom theme from `[themes]`).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Step line width; `0` (omitted) auto-detects 90% of the terminal width.
    #[serde(default = "default_columns", skip_serializing_if = "is_default_columns")]
    pub columns: u16,
    /// Show error details (exit status, stderr tail) below a failed step line.
    #[serde(default = "serde_defaults::default_true")]
    pub show_error_detail: bool,
    /// Stderr tail lines in error details; `--verbose` shows all.
    #[serde(
        default = "default_stderr_tail_lines",
        skip_serializing_if = "is_default_stderr_tail_lines"
    )]
    pub stderr_tail_lines: usize,
    /// Category order in help output; unlisted categories follow alphabetically.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub category_order: Vec<String>,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            columns: AUTO_COLUMNS,
            show_error_detail: true,
            stderr_tail_lines: default_stderr_tail_lines(),
            category_order: Vec::new(),
        }
    }
}

fn default_theme() -> String {
    "classic".into()
}

/// Serde default for `columns`, keeping deserialisation terminal-independent; resolved at render
/// time by [`OutputConfig::resolve_columns`].
pub const AUTO_COLUMNS: u16 = 0;

/// Width when no terminal is attached and `columns` is not pinned.
const FALLBACK_COLUMNS: u16 = 80;

const fn default_columns() -> u16 {
    AUTO_COLUMNS
}

/// 90% of `width`, multiplied in u32 so wide terminals do not overflow.
pub fn scale_columns(width: u16) -> u16 {
    let scaled = u32::from(width) * 9 / 10;
    u16::try_from(scaled).unwrap_or(u16::MAX)
}

// serde's `skip_serializing_if` predicates are always called with `&T`.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_default_columns(v: &u16) -> bool {
    *v == AUTO_COLUMNS
}

/// Auto-resolved width, probed once per process: each probe is an ioctl, and resizes mid-run are
/// not observed.
static AUTO_COLUMNS_CACHE: OnceLock<u16> = OnceLock::new();

fn probe_auto_columns() -> u16 {
    terminal_size::terminal_size().map_or(FALLBACK_COLUMNS, |(w, _)| scale_columns(w.0))
}

impl OutputConfig {
    /// Effective column width: the pinned value, or the terminal probe cached per process.
    #[must_use]
    pub fn resolve_columns(&self) -> u16 {
        if self.columns == AUTO_COLUMNS {
            *AUTO_COLUMNS_CACHE.get_or_init(probe_auto_columns)
        } else {
            self.columns
        }
    }
}

const fn default_stderr_tail_lines() -> usize {
    5
}

// serde's `skip_serializing_if` predicates are always called with `&T`.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_default_stderr_tail_lines(v: &usize) -> bool {
    *v == default_stderr_tail_lines()
}
