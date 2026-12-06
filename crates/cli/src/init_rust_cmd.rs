//! Handler for `ops init --rust [--release|--service]`, `ops init --rust
//! [--release|--service] --check` and `ops release-check`.
//!
//! The templates, the scaffold and the semantic drift check live in
//! `ops-rust-foundation`; this module resolves the project root, feeds in the
//! `[foundation.waivers]` from `.ops.toml`, and renders the report.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use indexmap::IndexMap;
use ops_core::config::Config;
use ops_core::ui::sanitise_to_string;
use ops_rust_foundation::{Outcome, Report, ServiceOptions};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The `ops init --rust` flags this handler reads.
#[derive(Debug, Clone, Copy)]
pub struct InitRust {
    /// Replace existing files and tables with the templates.
    pub force: bool,
    /// Write nothing; report drift.
    pub check: bool,
    /// Include the release config.
    pub release: bool,
    /// Include the service config, and with it the release config.
    pub service: Option<ServiceOptions>,
}

/// Which config beyond the foundation a run covers.
#[derive(Debug, Clone, Copy)]
enum Scope {
    Foundation,
    Release,
    Service(ServiceOptions),
}

impl Scope {
    const fn of(opts: InitRust) -> Self {
        match (opts.service, opts.release) {
            (Some(service), _) => Self::Service(service),
            (None, true) => Self::Release,
            (None, false) => Self::Foundation,
        }
    }

    const fn flags(self) -> &'static str {
        match self {
            Self::Foundation => "--rust",
            Self::Release => "--rust --release",
            Self::Service(_) => "--rust --service",
        }
    }
}

/// Run `ops init --rust` / `ops init --rust --check`: scaffold or
/// drift-check the Rust foundation files via `ops_rust_foundation`, plus
/// the release config under `--release`.
pub fn run_init_rust(opts: InitRust, config: &Config) -> anyhow::Result<ExitCode> {
    let cwd = crate::cwd()?;
    let mut out = std::io::stdout().lock();
    if opts.check {
        run_check_to(
            &cwd,
            &config.foundation.waivers,
            config.cargo.workspaces(),
            Scope::of(opts),
            &mut out,
        )
    } else {
        run_scaffold_to(&cwd, opts.force, Scope::of(opts), &mut out)?;
        Ok(ExitCode::SUCCESS)
    }
}

/// Run `ops release-check`: the static release rules, or nothing when the
/// repo has no release config.
pub fn run_release_check(config: &Config) -> anyhow::Result<ExitCode> {
    run_release_check_to(&crate::cwd()?, &config.foundation.waivers, &mut std::io::stdout().lock())
}

fn run_release_check_to(
    root: &Path,
    waivers: &IndexMap<String, String>,
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    if !ops_rust_foundation::has_release_config(root) {
        writeln!(w, "Release config: no cog.toml or dist-workspace.toml, nothing to check.")?;
        return Ok(ExitCode::SUCCESS);
    }
    let report = ops_rust_foundation::check_release(root, waivers)?;
    render_entries(&report, w)?;
    let waived = report.waived.len();
    match report.drift.len() {
        0 => writeln!(w, "Release config passes the ops {VERSION} release checks ({waived} waived).")?,
        n => writeln!(
            w,
            "Release config: {n} problem(s) a release would hit only after the bump has              tagged. Fix them, or record why under [foundation.waivers] in .ops.toml."
        )?,
    }
    Ok(if report.drift.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn run_scaffold_to(
    root: &Path,
    force: bool,
    scope: Scope,
    w: &mut dyn Write,
) -> anyhow::Result<()> {
    let mut written = ops_rust_foundation::scaffold(root, force)?;
    match scope {
        Scope::Foundation => {}
        Scope::Release => written.extend(ops_rust_foundation::scaffold_release(root, force)?),
        Scope::Service(options) => {
            written.extend(ops_rust_foundation::scaffold_service(root, force, options)?);
        }
    }
    for written in written {
        let target = sanitise_to_string(&written.target);
        match written.outcome {
            Outcome::Created => writeln!(w, "created  {target}")?,
            Outcome::Replaced => writeln!(w, "replaced {target}")?,
            Outcome::Added => writeln!(w, "added    {target}")?,
            Outcome::Kept => {
                writeln!(w, "kept     {target} (already present; --force replaces it)")?;
            }
        }
    }
    let flags = scope.flags();
    writeln!(
        w,
        "Rust foundation from ops {VERSION}. Check it any time with `ops init {flags} --check`."
    )?;
    Ok(())
}

fn run_check_to(
    root: &Path,
    waivers: &IndexMap<String, String>,
    workspaces: &[String],
    scope: Scope,
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    let report = match scope {
        Scope::Foundation => ops_rust_foundation::check(root, waivers, workspaces)?,
        Scope::Release => ops_rust_foundation::check_with_release(root, waivers, workspaces)?,
        Scope::Service(_) => ops_rust_foundation::check_with_service(root, waivers, workspaces)?,
    };
    render_report(&report, w)?;
    Ok(if report.drift.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// One line per drift, waived drift and unused waiver.
fn render_entries(report: &Report, w: &mut dyn Write) -> anyhow::Result<()> {
    for d in &report.drift {
        writeln!(
            w,
            "drift   {}: {}",
            sanitise_to_string(&d.location),
            sanitise_to_string(&d.message)
        )?;
    }
    for (d, reason) in &report.waived {
        writeln!(
            w,
            "waived  {}: {} ({})",
            sanitise_to_string(&d.location),
            sanitise_to_string(&d.message),
            sanitise_to_string(reason)
        )?;
    }
    for key in &report.unused_waivers {
        writeln!(
            w,
            "unused  waiver {}: matches no drift, remove it from [foundation.waivers]",
            sanitise_to_string(key)
        )?;
    }
    Ok(())
}

fn render_report(report: &Report, w: &mut dyn Write) -> anyhow::Result<()> {
    render_entries(report, w)?;
    let waived = report.waived.len();
    match report.drift.len() {
        0 => writeln!(w, "Rust foundation matches the ops {VERSION} templates ({waived} waived).")?,
        n => writeln!(
            w,
            "Rust foundation: {n} drift(s) from the ops {VERSION} templates. Fix them, reset a \
             file with `ops init --rust --force`, or record why under [foundation.waivers] in \
             .ops.toml."
        )?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rust_project() -> tempfile::TempDir {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"p\"\nversion = \"0.1.0\"\n",
        )
        .expect("manifest");
        dir
    }

    fn output(f: impl FnOnce(&mut Vec<u8>) -> anyhow::Result<()>) -> String {
        let mut buf = Vec::new();
        f(&mut buf).expect("command");
        String::from_utf8(buf).expect("utf8")
    }

    #[test]
    fn scaffold_reports_each_target_then_check_passes() {
        let dir = rust_project();
        let text = output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w));
        assert!(text.contains("created  clippy.toml\n"), "{text}");
        assert!(text.contains("added    Cargo.toml:lints\n"), "{text}");

        let mut buf = Vec::new();
        let code = run_check_to(dir.path(), &IndexMap::new(), &[], Scope::Foundation, &mut buf)
            .expect("check");
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(String::from_utf8(buf).expect("utf8").contains("matches the ops"));
    }

    #[test]
    fn a_second_scaffold_keeps_everything() {
        let dir = rust_project();
        output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w));
        let text = output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w));
        assert!(
            text.contains("kept     deny.toml (already present; --force replaces it)"),
            "{text}"
        );
        assert!(!text.contains("created"), "{text}");
    }

    #[test]
    fn check_fails_on_drift_and_names_the_escape_hatches() {
        let dir = rust_project();
        let mut buf = Vec::new();
        let code = run_check_to(dir.path(), &IndexMap::new(), &[], Scope::Foundation, &mut buf)
            .expect("check");
        let text = String::from_utf8(buf).expect("utf8");
        assert_eq!(code, ExitCode::FAILURE);
        assert!(text.contains("drift   clippy.toml: missing\n"), "{text}");
        assert!(text.contains("[foundation.waivers]"), "{text}");
    }

    #[test]
    fn waived_and_unused_waivers_are_listed() {
        let dir = rust_project();
        output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w));
        std::fs::remove_file(dir.path().join("rustfmt.toml")).expect("rm");
        let waivers = IndexMap::from([
            ("rustfmt.toml".to_owned(), "keeps rustfmt defaults".to_owned()),
            ("deny.toml:nope".to_owned(), "stale".to_owned()),
        ]);
        let mut buf = Vec::new();
        let code =
            run_check_to(dir.path(), &waivers, &[], Scope::Foundation, &mut buf).expect("check");
        let text = String::from_utf8(buf).expect("utf8");
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(text.contains("waived  rustfmt.toml: missing (keeps rustfmt defaults)"), "{text}");
        assert!(text.contains("unused  waiver deny.toml:nope"), "{text}");
        assert!(text.contains("(1 waived)"), "{text}");
    }

    #[test]
    fn release_scaffold_reports_its_targets_then_the_release_check_passes() {
        let dir = rust_project();
        let text = output(|w| run_scaffold_to(dir.path(), false, Scope::Release, w));
        assert!(text.contains("created  cog.toml\n"), "{text}");
        assert!(text.contains("created  .github/workflows/bump.yml\n"), "{text}");
        assert!(text.contains("added    Cargo.toml:profile.dist\n"), "{text}");
        assert!(text.contains("`ops init --rust --release --check`"), "{text}");

        let mut buf = Vec::new();
        let code = run_check_to(dir.path(), &IndexMap::new(), &[], Scope::Release, &mut buf)
            .expect("check");
        assert_eq!(code, ExitCode::SUCCESS, "{}", String::from_utf8_lossy(&buf));

        let mut buf = Vec::new();
        let code = run_release_check_to(dir.path(), &IndexMap::new(), &mut buf).expect("check");
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(String::from_utf8(buf).expect("utf8").contains("passes the ops"));
    }

    /// The scaffolded ci.yml calls forge by tag, so `--rust` alone adds the
    /// allow entry `ops lint-actions` needs.
    #[test]
    fn a_foundation_scaffold_writes_ci_yml_and_passes_lint_actions() {
        let dir = rust_project();
        let text = output(|w| run_scaffold_to(dir.path(), false, false, w));
        assert!(text.contains("created  .github/workflows/ci.yml\n"), "{text}");
        assert!(text.contains("created  .ops.toml:lint_actions.allow\n"), "{text}");

        let ops_toml = std::fs::read_to_string(dir.path().join(".ops.toml")).expect(".ops.toml");
        let table: toml::Table = toml::from_str(&ops_toml).expect("parse .ops.toml");
        let section: ops_core::config::LintActionsSection =
            table["lint_actions"].clone().try_into().expect("[lint_actions]");
        assert_eq!(
            crate::lint_actions_cmd::run_lint_actions(dir.path(), &section.allow)
                .expect("lint-actions"),
            ExitCode::SUCCESS
        );
    }

    /// The scaffolded wrappers call forge by tag, so the repo passes
    /// `ops lint-actions` only through the allow entry the scaffold adds.
    #[test]
    fn a_release_scaffold_passes_lint_actions_with_its_own_ops_toml() {
        let dir = rust_project();
        let text = output(|w| run_scaffold_to(dir.path(), false, Scope::Release, w));
        assert!(text.contains("created  .ops.toml:lint_actions.allow\n"), "{text}");

        let ops_toml = std::fs::read_to_string(dir.path().join(".ops.toml")).expect(".ops.toml");
        let table: toml::Table = toml::from_str(&ops_toml).expect("parse .ops.toml");
        let section: ops_core::config::LintActionsSection =
            table["lint_actions"].clone().try_into().expect("[lint_actions]");
        assert_eq!(
            crate::lint_actions_cmd::run_lint_actions(dir.path(), &section.allow)
                .expect("lint-actions"),
            ExitCode::SUCCESS
        );
        assert_eq!(
            crate::lint_actions_cmd::run_lint_actions(dir.path(), &[]).expect("lint-actions"),
            ExitCode::FAILURE,
            "the wrappers need the allow entry"
        );
    }

    /// The test puts ci.yml in the shape `ops init --rust` writes it, `jobs:`
    /// last, so the deb job has somewhere to go.
    #[test]
    fn a_service_scaffold_passes_its_check_and_lint_actions() {
        let dir = rust_project();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"svc\"\nversion = \"0.1.0\"\nauthors = [\"Ann <ann@example.com>\"]\n",
        )
        .expect("manifest");
        let workflows = dir.path().join(".github/workflows");
        std::fs::create_dir_all(&workflows).expect("workflows dir");
        std::fs::write(
            workflows.join("ci.yml"),
            "name: CI\non: [push]\npermissions:\n  contents: read\njobs:\n  rust:\n    \
             uses: rsvalerio/forge/.github/workflows/rust-ci.yml@v1\n",
        )
        .expect("ci.yml");
        let scope = Scope::Service(ServiceOptions::default());
        let text = output(|w| run_scaffold_to(dir.path(), false, scope, w));
        assert!(text.contains("created  Dockerfile\n"), "{text}");
        assert!(text.contains("created  packaging/deb/svc.service\n"), "{text}");
        assert!(text.contains("added    .github/workflows/ci.yml:jobs.deb\n"), "{text}");
        assert!(text.contains("`ops init --rust --service --check`"), "{text}");

        let mut buf = Vec::new();
        let code = run_check_to(dir.path(), &IndexMap::new(), &[], scope, &mut buf).expect("check");
        assert_eq!(code, ExitCode::SUCCESS, "{}", String::from_utf8_lossy(&buf));

        let ops_toml = std::fs::read_to_string(dir.path().join(".ops.toml")).expect(".ops.toml");
        let table: toml::Table = toml::from_str(&ops_toml).expect("parse .ops.toml");
        let section: ops_core::config::LintActionsSection =
            table["lint_actions"].clone().try_into().expect("[lint_actions]");
        assert_eq!(
            crate::lint_actions_cmd::run_lint_actions(dir.path(), &section.allow)
                .expect("lint-actions"),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn the_release_check_skips_a_repo_without_release_config() {
        let dir = rust_project();
        let mut buf = Vec::new();
        let code = run_release_check_to(dir.path(), &IndexMap::new(), &mut buf).expect("check");
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(String::from_utf8(buf).expect("utf8").contains("nothing to check"));
    }

    #[test]
    fn the_release_check_fails_and_names_the_fix() {
        let dir = rust_project();
        std::fs::write(dir.path().join("dist-workspace.toml"), "[dist]\n").expect("dist");
        let mut buf = Vec::new();
        let code = run_release_check_to(dir.path(), &IndexMap::new(), &mut buf).expect("check");
        let text = String::from_utf8(buf).expect("utf8");
        assert_eq!(code, ExitCode::FAILURE);
        assert!(text.contains("drift   Cargo.toml:profile.dist: missing"), "{text}");
        assert!(text.contains("[foundation.waivers]"), "{text}");
    }

    #[test]
    fn hostile_keys_are_escaped_in_the_report() {
        let report = Report {
            drift: vec![ops_rust_foundation::Drift {
                location: "clippy.toml:a\u{1b}[31m\nb".to_owned(),
                message: "missing".to_owned(),
            }],
            ..Report::default()
        };
        let text = output(|w| render_report(&report, w));
        assert!(!text.contains('\u{1b}'), "{text:?}");
        assert_eq!(text.lines().count(), 2, "{text:?}");
    }
}
