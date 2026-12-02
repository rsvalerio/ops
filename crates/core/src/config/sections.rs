//! The `[extensions]`, `[about]`, `[data]` and `[output]` config sections.
//!
//! Each is an independent leaf of [`super::root::Config`]; the terminal-width
//! resolution behind `output.columns` is the only non-trivial logic.

use crate::serde_defaults;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

/// Extension configuration.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionConfig {
    /// List of extension names to enable. Empty = no extensions.
    /// If None (missing from config), all compiled-in extensions are enabled.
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
    /// Fields to display on the about card. None = show all fields.
    /// Values: "project", "modules", "codebase", "authors", "repository", "coverage"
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
    /// Optional path override for the `SQLite` database.
    /// Absolute paths are used as-is; relative paths resolve from workspace root.
    /// Default (when None): `<workspace_root>/target/ops/data.db`
    pub path: Option<PathBuf>,
    /// Wall-clock budget, in whole seconds, for one data
    /// provider dispatch.
    ///
    /// `None` (the default) means `ops_extension::DEFAULT_PROVIDER_BUDGET`.
    /// `0` opts out of the bound entirely, for the operator running a
    /// genuinely long provider (a full-workspace `cargo llvm-cov` through the
    /// coverage providers) who would rather wait than be handed a `TimedOut`.
    /// Any other value replaces the default, which is what lets an operator on
    /// a slow network filesystem *tighten* it: the compiled-in constant has to
    /// be generous enough for the slowest in-tree provider, and is therefore
    /// loose for the tree-walking ones the bound was introduced for.
    ///
    /// Read by `ops_extension::Context::from_cwd_arc`, so every construction
    /// path honours it without separate wiring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_budget_secs: Option<u64>,
}

impl DataConfig {
    pub(crate) const fn is_default(&self) -> bool {
        self.path.is_none() && self.provider_budget_secs.is_none()
    }
}

/// `[cargo]` — switches applied to the cargo invocations ops runs.
///
/// `Option` leaves so a layer that does not mention a key leaves the lower
/// layer's value alone; `OPS__CARGO__LOCKED=true` sets it from the
/// environment like any other key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CargoSection {
    /// Pass `--locked` to every cargo command that resolves the lockfile
    /// (build, check, clippy, doc, test, nextest, run, bench), stack
    /// defaults and config commands alike; see `config::locked`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    /// The cargo workspaces the workspace-wide Rust stack defaults run over,
    /// as directories relative to the project root (`"."` is the root
    /// workspace), e.g. `[".", "fuzz"]` for cargo-fuzz's separate workspace.
    /// `fmt`, `fmt-check`, `check`, `clippy` and `build` become one matrix
    /// cell per entry, and `ops deps` reports each; see `config::workspaces`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<Vec<String>>,
    /// Lints a workspace named in `workspaces` may differ in or omit, as
    /// `<workspace> -> <group>.<lint> -> the reason the exception exists`.
    /// `ops check-workspaces` holds each nested `[lints]` table to the root
    /// `[workspace.lints]`; an entry here is the one deliberate difference,
    /// written down by whoever allowed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lint_exemptions: Option<IndexMap<String, IndexMap<String, String>>>,
}

impl CargoSection {
    pub(crate) const fn is_default(&self) -> bool {
        self.locked.is_none() && self.workspaces.is_none() && self.lint_exemptions.is_none()
    }

    /// The configured workspace directories; empty when unset.
    #[must_use]
    pub fn workspaces(&self) -> &[String] {
        self.workspaces.as_deref().unwrap_or_default()
    }
}

/// `[foundation]` — settings for the Rust foundation check
/// (`ops init --rust --check`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FoundationSection {
    /// Drift location → why the divergence is deliberate. A key names one
    /// location (`clippy.toml:cognitive-complexity-threshold`), a whole file
    /// (`rustfmt.toml`) or a table (`Cargo.toml:workspace.lints.clippy`).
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
    /// `uses:` reference prefixes exempt from the full-SHA pin rule — a
    /// first-party reusable workflow version-pinned by decision, say
    /// (`owner/repo/`). A prefix matches only at a path boundary, so `owner`
    /// does not exempt `owner-other/…`. Local references (`./…`) are always
    /// exempt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<String>,
}

impl LintActionsSection {
    pub(crate) const fn is_default(&self) -> bool {
        self.allow.is_empty()
    }

    /// Whether the allow-list entry `prefix` exempts the reference `value`.
    /// The match holds only at a path boundary: `prefix` ends with `/`, or
    /// the character of `value` right after it is `/` or `@` (or there is
    /// none). So `my-org` exempts `my-org/x@main` but not the look-alike
    /// owner `my-org-other/x@main`, and `my-org/act` does not exempt
    /// `my-org/action-typosquat@main`. An empty entry exempts nothing.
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

/// Backlog settings (`[backlog]` in `.ops.toml`) — the five keys the ops
/// backlog features read.
///
/// All leaves are `Option` so a section that sets only some keys falls back
/// to the built-in defaults for the rest; a missing section means "not
/// configured here" and the yml fallback (or the defaults) applies.
///
/// The values themselves live in `ops-backlog`'s `BacklogConfig::default()`;
/// [`BacklogSection::sane_defaults`] mirrors them for `ops init` /
/// `ops backlog init`, and a CLI test pins the two copies together.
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
    /// The values `ops backlog init` / `ops init` write into a fresh
    /// `.ops.toml` — the same sane defaults `ops-backlog` ships
    /// (`Triage/To Do/In Progress/Done`, `.backlog`, `TASK`, width 4).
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

    /// True when no key is set — the section is absent or empty, so the
    /// yml fallback (and the built-in defaults) apply instead.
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
    /// Line width in columns for step lines (command + spacer + time). No runtime change.
    /// When omitted, auto-detected from terminal width (90%).
    #[serde(default = "default_columns", skip_serializing_if = "is_default_columns")]
    pub columns: u16,
    /// When true (default), show error details (exit status, stderr tail) inline
    /// below the failed step line. When false, only the step line with failure icon is shown.
    #[serde(default = "serde_defaults::default_true")]
    pub show_error_detail: bool,
    /// Maximum number of stderr tail lines to show in error details.
    /// Default: 5. Use `--verbose` to show all lines.
    #[serde(
        default = "default_stderr_tail_lines",
        skip_serializing_if = "is_default_stderr_tail_lines"
    )]
    pub stderr_tail_lines: usize,
    /// Display order of command categories in help output.
    /// Categories listed here appear first, in the given order.
    /// Unlisted categories are appended alphabetically after.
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

/// Deserialising `[output]` must produce a deterministic
/// `Config` regardless of the calling terminal. Use `0` as an "auto" sentinel
/// for the serde default; terminal-aware width is resolved at render time via
/// [`OutputConfig::resolve_columns`].
pub const AUTO_COLUMNS: u16 = 0;

/// Fallback used when no terminal is attached (CI, piped output) and the user
/// did not pin `columns` in `.ops.toml`.
const FALLBACK_COLUMNS: u16 = 80;

const fn default_columns() -> u16 {
    AUTO_COLUMNS
}

/// Compute 90% of the reported terminal width without wrapping u16.
/// Widths above ~7281 cols would overflow `w * 9`.
/// Promote to u32 for the multiply, then clamp back to u16.
pub fn scale_columns(width: u16) -> u16 {
    let scaled = u32::from(width) * 9 / 10;
    u16::try_from(scaled).unwrap_or(u16::MAX)
}

// serde's `skip_serializing_if` predicates are always called with `&T`.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_default_columns(v: &u16) -> bool {
    *v == AUTO_COLUMNS
}

/// Process-stable cache of the auto-resolved terminal
/// width. `terminal_size` issues a `TIOCGWINSZ` ioctl (or the Windows
/// console-handle equivalent) on every call; rendering paths (step lines,
/// help/about cards) call [`OutputConfig::resolve_columns`] per render, and
/// the value is stable for the lifetime of a single `ops <cmd>` — SIGWINCH
/// resizes within a single invocation are not observed, matching the
/// `TMPDIR_DISPLAY` and `OPS_TOML_MAX_BYTES` `OnceLock` discipline already
/// in use.
static AUTO_COLUMNS_CACHE: OnceLock<u16> = OnceLock::new();

fn probe_auto_columns() -> u16 {
    terminal_size::terminal_size().map_or(FALLBACK_COLUMNS, |(w, _)| scale_columns(w.0))
}

impl OutputConfig {
    /// Effective column width for rendering. When `columns` is the auto
    /// sentinel (`0`), probe the terminal once per process and cache the
    /// result; otherwise honour the pinned config value.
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
