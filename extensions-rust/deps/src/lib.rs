//! Deps extension: a dependency health report combining `cargo upgrade --dry-run`,
//! `cargo deny check` and `cargo machete`.
//!
//! `--check` is the CI gate: cargo-deny and (if installed) cargo-machete only, always
//! collected fresh, never writing the data cache.
//!
//! cargo-machete is optional because every `ops qa` runs `deps` first. Unused
//! dependencies only warn: machete greps rather than compiles, so it has false positives.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )
)]

mod format;
mod parse;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
mod types;

use anyhow::Context as _;
use ops_core::subprocess::RunError;
use ops_extension::{
    Context, DataField, DataProvider, DataProviderError, DataProviderSchema, ExtensionType,
};
use std::time::Duration;

// Parsers and report types stay crate-private so callers cannot bypass the
// format-drift guards in the `interpret_*_output` functions.
use format::build_report;
use parse::{categorize_upgrades, run_cargo_deny, run_cargo_machete, run_cargo_upgrade_dry_run};
use types::{
    AdvisoryEntry, BanEntry, DenyEntry, DenyResult, DepsReport, LicenseEntry, SourceEntry,
    UnusedDepEntry, UnusedDepsResult, UpgradeEntry, UpgradeResult,
};

/// Extension identifier in the engine's extension registry.
pub const NAME: &str = "deps";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str =
    "Dependency health: upgrades, advisories, licenses, bans, sources, unused deps";
/// CLI-facing short name (`deps`) used in commands and user-facing output.
pub const SHORTNAME: &str = "deps";
/// Registry key of the `deps` data provider.
pub const DATA_PROVIDER_NAME: &str = "deps";

/// A cargo subcommand we depend on.
pub(crate) struct CargoTool {
    pub(crate) subcommand: &'static str,
    pub(crate) install_crate: &'static str,
    pub(crate) probe_args: &'static [&'static str],
    /// Env vars removed from both the probe and the real run.
    pub(crate) strip_env: &'static [&'static str],
}

impl CargoTool {
    pub(crate) fn install_command(&self) -> String {
        format!("cargo install {}", self.install_crate)
    }

    pub(crate) fn not_installed_hint(&self) -> String {
        format!(
            "cargo {} is not installed. Install with: {}",
            self.subcommand,
            self.install_command()
        )
    }
}

/// [`ops_core::subprocess::run_cargo`] with `strip_env` removed from the child's environment.
pub(crate) fn run_cargo_tool(
    args: &[&str],
    strip_env: &[&str],
    working_dir: &std::path::Path,
    op_default: Duration,
    label: &str,
) -> Result<std::process::Output, RunError> {
    let mut cmd = std::process::Command::new(ops_core::subprocess::resolve_cargo_bin());
    cmd.args(args).current_dir(working_dir);
    for var in strip_env {
        cmd.env_remove(var);
    }
    ops_core::subprocess::run_with_timeout(
        &mut cmd,
        ops_core::subprocess::default_timeout(op_default),
        label,
    )
}

const CARGO_DENY: CargoTool = CargoTool {
    subcommand: "deny",
    install_crate: "cargo-deny",
    probe_args: &["deny", "--version"],
    strip_env: &[],
};

const REQUIRED_CARGO_TOOLS: &[CargoTool] = &[
    CargoTool {
        subcommand: "upgrade",
        install_crate: "cargo-edit",
        probe_args: &["upgrade", "--version"],
        strip_env: &[],
    },
    CARGO_DENY,
];

/// Optional: a missing cargo-machete skips the Unused Dependencies check.
pub(crate) const CARGO_MACHETE: CargoTool = CargoTool {
    subcommand: "machete",
    install_crate: "cargo-machete",
    probe_args: &["machete", "--version"],
    // machete detects a `cargo machete` invocation by `CARGO` set and `CARGO_PKG_NAME`
    // unset; a cargo-launched `ops` leaks the latter, so machete would read its args as
    // paths and exit 2.
    strip_env: &["CARGO_PKG_NAME"],
};

/// Bounded so a wedged registry, broken sccache shim or held `target/` lock cannot
/// stall the probe.
const CARGO_TOOL_PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// Probe for one tool by running its `--version` in `working_dir`, never the process
/// CWD; see [`ensure_tools`].
pub(crate) fn check_tool_in(tool: &CargoTool, working_dir: &std::path::Path) -> anyhow::Result<()> {
    if !probe_tool_in(tool, working_dir)? {
        anyhow::bail!(tool.not_installed_hint());
    }
    Ok(())
}

/// Probe for one tool; `Ok(false)` when `cargo <sub> --version` exits non-zero.
/// A timeout or spawn failure is an error, so a wedged optional tool is not skipped.
pub(crate) fn probe_tool_in(
    tool: &CargoTool,
    working_dir: &std::path::Path,
) -> anyhow::Result<bool> {
    match run_cargo_tool(
        tool.probe_args,
        tool.strip_env,
        working_dir,
        CARGO_TOOL_PROBE_TIMEOUT,
        &format!("cargo {} --version", tool.subcommand),
    ) {
        Ok(output) => Ok(output.status.success()),
        Err(RunError::Timeout(t)) => anyhow::bail!(
            "cargo {} probe timed out after {}s; the cargo registry, an sccache wrapper, \
             or a sibling cargo build holding the target lock may be wedged",
            tool.subcommand,
            t.timeout.as_secs()
        ),
        Err(RunError::Io(e)) => {
            anyhow::bail!("failed to run cargo {}: {}", tool.subcommand, e)
        }
        Err(other) => anyhow::bail!("cargo {} probe failed: {}", tool.subcommand, other),
    }
}

/// Probe every tool in `REQUIRED_CARGO_TOOLS` from `working_dir`.
///
/// Cargo resolves workspace, config and toolchain from its spawn directory, so this
/// must be the directory the collection calls run in.
///
/// # Errors
///
/// If a required tool is not installed, naming its install command.
pub(crate) fn ensure_tools(working_dir: &std::path::Path) -> anyhow::Result<()> {
    for tool in REQUIRED_CARGO_TOOLS {
        check_tool_in(tool, working_dir)?;
    }
    Ok(())
}

/// An external binary `ops deps` spawns, as `ops explain --json` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExternalTool {
    /// The `PATH` executable; `cargo <sub>` resolves to `cargo-<sub>`.
    pub binary: String,
    /// How to install it.
    pub install: String,
    /// `ops deps` still runs without it, skipping only the check it backs.
    pub optional: bool,
}

/// Every external binary `ops deps` spawns, derived from the table `ensure_tools` probes.
#[must_use]
pub fn external_tools() -> Vec<ExternalTool> {
    let cargo_tool = |tool: &CargoTool, optional| ExternalTool {
        binary: format!("cargo-{}", tool.subcommand),
        install: tool.install_command(),
        optional,
    };
    std::iter::once(ExternalTool {
        binary: "cargo".to_string(),
        install: "rustup (https://rustup.rs)".to_string(),
        optional: false,
    })
    .chain(REQUIRED_CARGO_TOOLS.iter().map(|t| cargo_tool(t, false)))
    .chain(std::iter::once(cargo_tool(&CARGO_MACHETE, true)))
    .collect()
}

/// Build a [`Context`] from the user's `.ops.toml`; a malformed config degrades to
/// defaults with a warning.
///
/// # Errors
///
/// If the current working directory cannot be determined.
pub(crate) fn build_user_context() -> anyhow::Result<Context> {
    let cwd =
        std::env::current_dir().context("deps: failed to determine current working directory")?;
    let config = ops_core::config::load_config_or_default_at(&cwd, "deps");
    Ok(Context::new(std::sync::Arc::new(config), cwd))
}

/// Options for the deps command.
///
/// `#[non_exhaustive]` so new flags stay additive; construct via
/// [`DepsOptions::new`] or [`DepsOptions::default`].
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct DepsOptions {
    /// Re-collect instead of serving the cached payload (`--refresh`).
    pub refresh: bool,
    /// CI-safe check mode (`--check`); see the crate docs.
    pub check: bool,
}

impl DepsOptions {
    /// Options with `refresh` set as given and every other field defaulted.
    #[must_use]
    pub const fn new(refresh: bool) -> Self {
        Self { refresh, check: false }
    }

    /// Switch to the CI-safe check mode; see [`DepsOptions::check`].
    #[must_use]
    pub const fn with_check(mut self, check: bool) -> Self {
        self.check = check;
        self
    }
}

/// Run the deps command: check tools, collect data, print report.
///
/// With several `[cargo] workspaces`, reports each one and fails only after all have
/// run, naming those with issues.
///
/// # Errors
///
/// If a required tool is missing, a tool fails or its output does not parse, writing
/// fails, or any workspace's report has actionable issues.
pub fn run_deps(
    data_registry: &ops_extension::DataRegistry,
    opts: &DepsOptions,
) -> anyhow::Result<()> {
    let root = build_user_context()?;
    let workspaces = workspace_dirs(root.config());
    let mut failed = Vec::new();
    for workspace in &workspaces {
        // Via the builder: `refresh` changes cache semantics for every later provider.
        let mut ctx = Context::new(
            std::sync::Arc::clone(root.config_arc()),
            root.working_directory().join(workspace),
        );
        if opts.refresh {
            ctx = ctx.with_refresh();
        }
        let title = (workspaces.len() > 1).then_some(workspace.as_str());
        let issues = if opts.check {
            run_deps_check(&ctx, title)?
        } else {
            run_deps_report(ctx, title, data_registry)?
        };
        if issues {
            failed.push(workspace.as_str());
        }
    }
    match failed.as_slice() {
        [] => Ok(()),
        _ if workspaces.len() == 1 => anyhow::bail!("dependency issues found"),
        names => anyhow::bail!("dependency issues found in {}", names.join(", ")),
    }
}

/// The workspace directories `ops deps` reports on: `[cargo] workspaces`, or
/// the root alone when the list is unset or empty.
fn workspace_dirs(config: &ops_core::config::Config) -> Vec<String> {
    let listed = config.cargo.workspaces();
    if listed.is_empty() {
        vec![".".to_string()]
    } else {
        listed.to_vec()
    }
}

/// Retitle `report` with its workspace when `ops deps` covers several.
fn titled(
    mut report: ops_core::report::Report,
    workspace: Option<&str>,
) -> ops_core::report::Report {
    if let Some(workspace) = workspace {
        report.title = format!("{} ({workspace})", report.title);
    }
    report
}

/// The full `ops deps` report for one workspace; `Ok(true)` when it carries
/// actionable issues.
fn run_deps_report(
    mut ctx: Context,
    workspace: Option<&str>,
    data_registry: &ops_extension::DataRegistry,
) -> anyhow::Result<bool> {
    ensure_tools(ctx.working_directory())?;

    // Resolved before `get_or_provide` borrows `ctx` mutably.
    let columns = ctx.config().output.resolve_columns();
    let theme = ops_theme::resolve_theme(&ctx.config().output.theme, &ctx.config().themes)
        .map_err(|e| anyhow::anyhow!("deps: {e}"))?;

    // A cache written by an older `ops` may lack newer `DepsReport` fields; the error
    // must name the `--refresh` remedy.
    let value = ctx.get_or_provide(DATA_PROVIDER_NAME, data_registry).with_context(|| {
        format!("deps: the `{DATA_PROVIDER_NAME}` data provider failed to produce a report")
    })?;
    let report: DepsReport = serde_json::from_value(std::sync::Arc::unwrap_or_clone(value))
        .context(
            "deps: failed to decode the dependency report payload; it may have been written to \
             the data cache by an older `ops`. Re-run with `ops deps --refresh` to discard the \
             cached payload and re-collect it",
        )?;

    for line in theme.render_report(&titled(build_report(&report), workspace), columns) {
        println!("{line}");
    }
    Ok(has_issues(&report))
}

/// `ops deps --check` for one workspace; `Ok(true)` when it has actionable issues.
///
/// Collects straight from the tools so no cached payload is read or written, and
/// skips the upgrade scan, which needs cargo-edit and never gates.
fn run_deps_check(ctx: &Context, workspace: Option<&str>) -> anyhow::Result<bool> {
    let working_dir = ctx.working_directory();
    check_tool_in(&CARGO_DENY, working_dir)?;

    let columns = ctx.config().output.resolve_columns();
    let theme = ops_theme::resolve_theme(&ctx.config().output.theme, &ctx.config().themes)
        .map_err(|e| anyhow::anyhow!("deps: {e}"))?;

    let report = DepsReport {
        upgrades: UpgradeResult::default(),
        deny: run_cargo_deny(working_dir).context("cargo deny failed")?,
        unused: collect_unused(working_dir).context("cargo machete failed")?,
    };

    let rendered = titled(format::build_check_report(&report), workspace);
    for line in theme.render_report(&rendered, columns) {
        println!("{line}");
    }
    Ok(has_issues(&report))
}

/// Decide whether one cargo-deny severity string fails the gate.
///
/// Classifies through [`format::SeverityClass::classify`] so exit code and rendered
/// status cannot disagree. `relax_warning` is the bans-only policy treating duplicate
/// crates as informational. Unknown severities fail closed and warn once per gate
/// run via `warned_unknown`.
fn severity_is_actionable(severity: &str, relax_warning: bool, warned_unknown: &mut bool) -> bool {
    match format::SeverityClass::classify(severity) {
        format::SeverityClass::Error => true,
        format::SeverityClass::Warning => !relax_warning,
        format::SeverityClass::Info => false,
        format::SeverityClass::Unknown => {
            if !*warned_unknown {
                *warned_unknown = true;
                tracing::warn!(
                    severity = %severity,
                    "unknown cargo-deny severity treated as actionable (fail-closed); add it to SeverityClass::classify if it is benign"
                );
            }
            true
        }
    }
}

/// Returns true if the report contains any actionable issues.
///
/// Duplicate-crate bans and unused `[licenses]` allowances at `warning` are
/// informational, unused dependencies never gate (machete is heuristic), and unknown
/// severities fail closed.
fn has_issues(report: &DepsReport) -> bool {
    let warned_unknown = &mut false;
    report
        .deny
        .advisories
        .iter()
        .any(|e| severity_is_actionable(&e.severity, false, warned_unknown))
        || report
            .deny
            .licenses
            .iter()
            .any(|e| severity_is_actionable(&e.severity, false, warned_unknown))
        || report
            .deny
            .unused_license_allowances
            .iter()
            .any(|e| severity_is_actionable(&e.severity, true, warned_unknown))
        || report
            .deny
            .bans
            .iter()
            .any(|e| severity_is_actionable(&e.severity, true, warned_unknown))
        || report
            .deny
            .sources
            .iter()
            .any(|e| severity_is_actionable(&e.severity, false, warned_unknown))
}

/// The `deps` extension; built only through the registered extension factory.
#[non_exhaustive]
pub struct DepsExtension;

ops_extension::impl_extension! {
    DepsExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::DATASOURCE | ExtensionType::COMMAND,
    stack: Some(ops_core::stack::Stack::Rust),
    command_names: &["deps"],
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_commands: |_self, registry| {
        // The absolute current_exe() binary, so a PATH shim cannot stand in for `ops`.
        // Read-only, so it opts out of the default exclusivity.
        let mut spec = ops_core::config::ExecCommandSpec::ops_subcommand("deps");
        spec.exclusive = false;
        registry.insert("deps".into(), ops_core::config::CommandSpec::Exec(spec));
    },
    register_data_providers: |_self, registry| {
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(DepsProvider));
    },
    factory: DEPS_FACTORY = |_, _| {
        Some((NAME, Box::new(DepsExtension)))
    },
}

/// Run the optional unused-dependencies check, or record that it was skipped
/// because cargo-machete is not installed.
fn collect_unused(working_dir: &std::path::Path) -> anyhow::Result<UnusedDepsResult> {
    if !probe_tool_in(&CARGO_MACHETE, working_dir)? {
        return Ok(UnusedDepsResult::NotInstalled);
    }
    Ok(UnusedDepsResult::Checked { entries: run_cargo_machete(working_dir)? })
}

/// Data provider for the dependency health report, served under [`DATA_PROVIDER_NAME`].
pub(crate) struct DepsProvider;

impl DataProvider for DepsProvider {
    fn name(&self) -> &'static str {
        DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let upgrade_entries = run_cargo_upgrade_dry_run(ctx.working_directory())
            .context("cargo upgrade failed")
            .map_err(DataProviderError::from)?;

        let upgrades = categorize_upgrades(upgrade_entries);

        let deny = run_cargo_deny(ctx.working_directory())
            .context("cargo deny failed")
            .map_err(DataProviderError::from)?;

        let unused = collect_unused(ctx.working_directory())
            .context("cargo machete failed")
            .map_err(DataProviderError::from)?;

        let report = DepsReport { upgrades, deny, unused };
        serde_json::to_value(&report).map_err(DataProviderError::from)
    }

    fn schema(&self) -> DataProviderSchema {
        DataProviderSchema::new(
            DESCRIPTION,
            vec![
                DataField::new(
                    "upgrades.compatible",
                    "Vec<UpgradeEntry>",
                    "Semver-compatible upgrades available",
                ),
                DataField::new(
                    "upgrades.incompatible",
                    "Vec<UpgradeEntry>",
                    "Breaking (incompatible) upgrades available",
                ),
                DataField::new(
                    "deny.advisories",
                    "Vec<AdvisoryEntry>",
                    "Security advisories from RustSec",
                ),
                DataField::new("deny.licenses", "Vec<LicenseEntry>", "License compliance issues"),
                DataField::new(
                    "deny.unused_license_allowances",
                    "Vec<LicenseEntry>",
                    "Allowed licenses in deny.toml that no dependency uses",
                ),
                DataField::new("deny.bans", "Vec<BanEntry>", "Banned or duplicate crate issues"),
                DataField::new("deny.sources", "Vec<SourceEntry>", "Source trust issues"),
                DataField::new(
                    "unused",
                    "UnusedDepsResult",
                    "Unused dependencies from cargo-machete, or `not_installed` when skipped",
                ),
            ],
        )
    }
}
