//! Handler for `ops init --rust` (scaffold or `--check`) and `ops release-check`.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use indexmap::IndexMap;
use ops_core::config::Config;
use ops_core::ui::sanitise_to_string;
use ops_rust_foundation::{GitleaksPin, Outcome, Report, ServiceOptions, Written};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The cargo-dist program, which generates and checks release.yml.
const DIST: &str = "dist";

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
    /// Include the git hooks and the commit checks, whichever of the others is chosen.
    pub commits: bool,
}

/// Which config beyond the foundation a run covers.
#[derive(Debug, Clone, Copy)]
enum Scope {
    Foundation,
    /// With the dist program that generates and checks release.yml.
    Release(&'static str),
    Service(ServiceOptions, &'static str),
}

impl Scope {
    const fn of(opts: InitRust) -> Self {
        match (opts.service, opts.release) {
            (Some(service), _) => Self::Service(service, DIST),
            (None, true) => Self::Release(DIST),
            (None, false) => Self::Foundation,
        }
    }

    const fn flags(self) -> &'static str {
        match self {
            Self::Foundation => "--rust",
            Self::Release(_) => "--rust --release",
            Self::Service(..) => "--rust --service",
        }
    }
}

/// Run `ops init --rust`: scaffold or drift-check the Rust foundation files.
pub fn run_init_rust(opts: InitRust, config: &Config) -> anyhow::Result<ExitCode> {
    run_init_rust_to(
        &crate::cwd()?,
        opts,
        &config.foundation.waivers,
        config.cargo.workspaces(),
        &mut std::io::stdout().lock(),
    )
}

fn run_init_rust_to(
    root: &Path,
    opts: InitRust,
    waivers: &IndexMap<String, String>,
    workspaces: &[String],
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    let scope = Scope::of(opts);
    if !opts.commits {
        return if opts.check {
            run_check_to(root, waivers, workspaces, scope, w)
        } else {
            run_scaffold_to(root, opts.force, scope, w)
        };
    }
    if !opts.check {
        // A forced foundation scaffold replaces mise.toml whole.
        let pin = if opts.force { ops_rust_foundation::gitleaks_pin(root)? } else { None };
        let code = run_scaffold_to(root, opts.force, scope, w)?;
        run_commits_scaffold_to(root, opts.force, pin, waivers, w)?;
        return Ok(code);
    }
    let mut foundation = check_report(root, waivers, workspaces, scope)?;
    let mut commits = ops_rust_foundation::check_commits(root, waivers)?;
    foundation.keep_waivers_used_by(&commits);
    commits.keep_waivers_used_by(&foundation);
    render_report(&foundation, w)?;
    render_commits_report(&commits, w)?;
    Ok(exit_code(foundation.drift.is_empty() && commits.drift.is_empty()))
}

const fn exit_code(clean: bool) -> ExitCode {
    if clean {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Write the commit checks, then list what is still to do, such as a kept older ops pin.
fn run_commits_scaffold_to(
    root: &Path,
    force: bool,
    pin: Option<GitleaksPin>,
    waivers: &IndexMap<String, String>,
    w: &mut dyn Write,
) -> anyhow::Result<()> {
    render_written(&ops_rust_foundation::scaffold_commits(root, force, pin)?, w)?;
    for d in ops_rust_foundation::check_commits(root, waivers)?.drift {
        writeln!(
            w,
            "todo     {}: {}",
            sanitise_to_string(&d.location),
            sanitise_to_string(&d.message)
        )?;
    }
    writeln!(
        w,
        "Commit checks from ops {VERSION}. Run `ops hooks` once per clone to turn the git hooks \
         on, and check the files any time with `ops init --rust --commits --check`."
    )?;
    Ok(())
}

fn render_commits_report(report: &Report, w: &mut dyn Write) -> anyhow::Result<()> {
    render_entries(report, w)?;
    let waived = report.waived.len();
    match report.drift.len() {
        0 => writeln!(w, "Commit checks pass the ops {VERSION} rules ({waived} waived).")?,
        n => writeln!(
            w,
            "Commit checks: {n} problem(s). Fix them, reset the files with `ops init --rust \
             --commits --force`, or record why under [foundation.waivers] in .ops.toml."
        )?,
    }
    Ok(())
}

/// Run `ops release-check`; a repo without release config passes.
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

/// Under `--release` and `--service`, the scope's dist program writes
/// release.yml once the scaffold has written the config it is generated from.
fn run_scaffold_to(
    root: &Path,
    force: bool,
    scope: Scope,
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    let mut written = ops_rust_foundation::scaffold(root, force)?;
    match scope {
        Scope::Foundation => {}
        Scope::Release(_) => written.extend(ops_rust_foundation::scaffold_release(root, force)?),
        Scope::Service(options, _) => {
            written.extend(ops_rust_foundation::scaffold_service(root, force, options)?);
        }
    }
    render_written(&written, w)?;
    if !root.join("Cargo.lock").exists() {
        writeln!(
            w,
            "note     [cargo] locked = true runs cargo with --locked, which needs a Cargo.lock: \
             run `cargo generate-lockfile` and commit it"
        )?;
    }
    let code = match scope {
        Scope::Foundation => ExitCode::SUCCESS,
        Scope::Release(dist) | Scope::Service(_, dist) => {
            generate_release_yml(root, force, dist, w)?
        }
    };
    let flags = scope.flags();
    writeln!(
        w,
        "Rust foundation from ops {VERSION}. Check it any time with `ops init {flags} --check`."
    )?;
    Ok(code)
}

fn render_written(written: &[Written], w: &mut dyn Write) -> anyhow::Result<()> {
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
    Ok(())
}

/// Run `dist generate --mode=ci` when release.yml is missing, or always under
/// `--force`; an existing one is left for `--check` (`dist plan`) to judge.
fn generate_release_yml(
    root: &Path,
    force: bool,
    dist: &str,
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    let target = ops_rust_foundation::RELEASE_YML;
    let existed = root.join(target).symlink_metadata().is_ok();
    if existed && !force {
        writeln!(w, "kept     {target} (already present; --force regenerates it with dist)")?;
        return Ok(ExitCode::SUCCESS);
    }
    match ops_rust_foundation::dist_cli::generate(root, dist) {
        ops_rust_foundation::Generated::Written => {
            let verb = if existed { "replaced" } else { "created " };
            writeln!(w, "{verb} {target} (`{dist} generate --mode=ci`)")?;
            Ok(ExitCode::SUCCESS)
        }
        ops_rust_foundation::Generated::NoDist => {
            writeln!(
                w,
                "todo     {target}: `{dist}` is not installed; install cargo-dist at \
                 dist-workspace.toml's cargo-dist-version, then run `{dist} generate --mode=ci`"
            )?;
            Ok(ExitCode::SUCCESS)
        }
        ops_rust_foundation::Generated::Failed(why) => {
            writeln!(
                w,
                "failed   {target}: `{dist} generate --mode=ci` failed: {}",
                sanitise_to_string(&why)
            )?;
            Ok(ExitCode::FAILURE)
        }
    }
}

fn run_check_to(
    root: &Path,
    waivers: &IndexMap<String, String>,
    workspaces: &[String],
    scope: Scope,
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    let report = check_report(root, waivers, workspaces, scope)?;
    render_report(&report, w)?;
    Ok(exit_code(report.drift.is_empty()))
}

fn check_report(
    root: &Path,
    waivers: &IndexMap<String, String>,
    workspaces: &[String],
    scope: Scope,
) -> anyhow::Result<Report> {
    match scope {
        Scope::Foundation => ops_rust_foundation::check(root, waivers, workspaces),
        Scope::Release(dist) => {
            ops_rust_foundation::check_with_release(root, waivers, workspaces, Some(dist))
        }
        Scope::Service(_, dist) => {
            ops_rust_foundation::check_with_service(root, waivers, workspaces, Some(dist))
        }
    }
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

    /// A dist program that is never installed, so tests do not depend on
    /// whether the machine has cargo-dist.
    const NO_DIST: &str = "ops-test-no-such-dist";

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
        let text = output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w).map(drop));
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
        output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w).map(drop));
        let text = output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w).map(drop));
        assert!(
            text.contains("kept     deny.toml (already present; --force replaces it)"),
            "{text}"
        );
        assert!(!text.contains("created"), "{text}");
    }

    /// `ops init --rust --commits`, plus `--check` or `--force`.
    fn commits(
        dir: &tempfile::TempDir,
        flag: &str,
        waivers: &[(&str, &str)],
    ) -> (ExitCode, String) {
        let opts = InitRust {
            force: flag == "--force",
            check: flag == "--check",
            release: false,
            service: None,
            commits: true,
        };
        let waivers = waivers.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        let mut buf = Vec::new();
        let code = run_init_rust_to(dir.path(), opts, &waivers, &[], &mut buf).expect("command");
        (code, String::from_utf8(buf).expect("utf8"))
    }

    #[test]
    fn a_commits_scaffold_names_the_next_step_and_what_is_left_then_passes() {
        let dir = rust_project();
        std::fs::write(dir.path().join("mise.toml"), "[tools]\nops = \"0.107.0\"\n").expect("mise");
        let (_, text) = commits(&dir, "", &[]);
        assert!(text.contains("created  .githooks/pre-commit\n"), "{text}");
        assert!(text.contains("added    .ops.toml:commands.hooks\n"), "{text}");
        assert!(text.contains("todo     .githooks/commit-msg:ops: "), "{text}");
        assert!(text.contains("Run `ops hooks` once per clone"), "{text}");

        let (code, text) = commits(&dir, "--check", &[]);
        assert_eq!(code, ExitCode::FAILURE);
        assert!(text.contains("Commit checks: 1 problem(s)"), "{text}");

        assert_eq!(commits(&dir, "--force", &[]).0, ExitCode::SUCCESS);
        let (code, text) = commits(&dir, "--check", &[]);
        assert_eq!(code, ExitCode::SUCCESS, "{text}");

        let config = std::fs::read_to_string(dir.path().join(".ops.toml")).expect(".ops.toml");
        let table: toml::Table = config.parse().expect("parse");
        let section: ops_core::config::LintActionsSection =
            table["lint_actions"].clone().try_into().expect("[lint_actions]");
        assert_eq!(
            crate::lint_actions_cmd::run_lint_actions(dir.path(), &section.allow)
                .expect("lint-actions"),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn a_forced_commits_scaffold_keeps_the_repos_own_gitleaks_pin() {
        for (pin, alias) in [
            ("gitleaks = \"8.20.0\"", None),
            ("\"aqua:gitleaks/gitleaks\" = { version = \"8.20.0\" }", None),
            ("[tools.gitleaks]\nversion = \"8.20.0\"", Some("github:me/gitleaks")),
        ] {
            let dir = rust_project();
            let aliases = alias.map_or_else(String::new, |alias| {
                format!("[tool_alias]\ngitleaks = \"{alias}\"\n")
            });
            let mise = format!("[tools]\nops = \"0.107.0\"\n{pin}\n{aliases}");
            std::fs::write(dir.path().join("mise.toml"), &mise).expect("mise");
            assert_eq!(commits(&dir, "--force", &[]).0, ExitCode::SUCCESS);

            let text = std::fs::read_to_string(dir.path().join("mise.toml")).expect("mise");
            let after: toml::Table = text.parse().expect("parse");
            let before: toml::Table = mise.parse().expect("parse");
            let gitleaks = |mise: &toml::Table| {
                let tools = mise["tools"].as_table().expect("[tools]").clone();
                tools.into_iter().filter(|(key, _)| key.contains("gitleaks")).collect::<Vec<_>>()
            };
            assert_eq!(gitleaks(&after), gitleaks(&before), "{text}");
            let kept = after["tool_alias"].get("gitleaks").and_then(toml::Value::as_str);
            assert_eq!(kept, alias, "{text}");
            assert_ne!(after["tools"]["ops"], before["tools"]["ops"], "the rest is replaced");
            assert_eq!(commits(&dir, "--check", &[]).0, ExitCode::SUCCESS, "{text}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_forced_commits_scaffold_replaces_a_symlinked_mise_toml() {
        let dir = rust_project();
        let target = dir.path().join("elsewhere.toml");
        std::fs::write(&target, "[tools]\n").expect("target");
        let mise = dir.path().join("mise.toml");
        std::os::unix::fs::symlink(&target, &mise).expect("symlink");
        assert_eq!(commits(&dir, "--force", &[]).0, ExitCode::SUCCESS);
        assert!(!mise.is_symlink());
        assert_eq!(std::fs::read_to_string(&target).expect("target"), "[tools]\n");
        assert_eq!(commits(&dir, "--check", &[]).0, ExitCode::SUCCESS);
    }

    #[test]
    fn a_forced_command_loads_beside_its_old_extension() {
        for (rest, kept) in [("", false), ("help = \"Ours\"\n", true)] {
            let dir = rust_project();
            let config = format!(
                "[commands.commits]\ncommands = [\"a\"]\n[extend.commits]\ncommands = [\"b\"]\n{rest}"
            );
            std::fs::write(dir.path().join(".ops.toml"), config).expect(".ops.toml");
            assert_eq!(commits(&dir, "--force", &[]).0, ExitCode::SUCCESS);
            ops_core::config::load_config_at(dir.path()).expect("loads");
            let text = std::fs::read_to_string(dir.path().join(".ops.toml")).expect(".ops.toml");
            assert_eq!(text.contains("[extend.commits]"), kept, "{text}");
        }
    }

    #[test]
    fn a_waiver_either_check_uses_is_not_unused() {
        let dir = rust_project();
        assert_eq!(commits(&dir, "", &[]).0, ExitCode::SUCCESS);
        let mise = dir.path().join("mise.toml");
        let text = std::fs::read_to_string(&mise).expect("mise");
        let without: String = text.lines().filter(|l| !l.starts_with("gitleaks")).fold(
            String::new(),
            |mut out, line| {
                out.push_str(line);
                out.push('\n');
                out
            },
        );
        assert_ne!(without, text);
        std::fs::write(&mise, without).expect("mise");

        let waivers = [("mise.toml", "ours"), ("deny.toml", "stale")];
        let (code, text) = commits(&dir, "--check", &waivers);
        assert_eq!(code, ExitCode::SUCCESS, "{text}");
        assert!(text.contains("waived  mise.toml:tools.gitleaks: "), "{text}");
        assert!(!text.contains("unused  waiver mise.toml"), "{text}");
        assert_eq!(text.matches("unused  waiver deny.toml").count(), 1, "{text}");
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
        output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w).map(drop));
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
        let text =
            output(|w| run_scaffold_to(dir.path(), false, Scope::Release(NO_DIST), w).map(drop));
        assert!(text.contains("created  cog.toml\n"), "{text}");
        assert!(text.contains("created  .github/workflows/bump.yml\n"), "{text}");
        assert!(text.contains("created  .github/dist-build-setup.yml\n"), "{text}");
        assert!(text.contains("added    Cargo.toml:profile.dist\n"), "{text}");
        assert!(
            text.contains(&format!(
                "todo     .github/workflows/release.yml: `{NO_DIST}` is not installed"
            )),
            "{text}"
        );
        assert!(text.contains("`ops init --rust --release --check`"), "{text}");

        let mut buf = Vec::new();
        let code =
            run_check_to(dir.path(), &IndexMap::new(), &[], Scope::Release(NO_DIST), &mut buf)
                .expect("check");
        let text = String::from_utf8_lossy(&buf).into_owned();
        assert_eq!(code, ExitCode::FAILURE, "{text}");
        assert!(text.contains("drift   .github/workflows/release.yml: missing"), "{text}");

        // What dist generate leaves: the check hands it to `dist plan`.
        std::fs::write(dir.path().join(".github/workflows/release.yml"), "name: Release\n")
            .expect("release.yml");
        let mut buf = Vec::new();
        let code =
            run_check_to(dir.path(), &IndexMap::new(), &[], Scope::Release(NO_DIST), &mut buf)
                .expect("check");
        let text = String::from_utf8_lossy(&buf).into_owned();
        assert_eq!(code, ExitCode::FAILURE, "{text}");
        assert!(text.contains("release.yml: not checked"), "{text}");
        let mut buf = Vec::new();
        let code =
            run_check_to(dir.path(), &IndexMap::new(), &[], Scope::Release("true"), &mut buf)
                .expect("check");
        assert_eq!(code, ExitCode::SUCCESS, "{}", String::from_utf8_lossy(&buf));

        let mut buf = Vec::new();
        let code = run_release_check_to(dir.path(), &IndexMap::new(), &mut buf).expect("check");
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(String::from_utf8(buf).expect("utf8").contains("passes the ops"));
    }

    #[test]
    fn release_yml_is_generated_only_when_missing_or_forced() {
        let dir = rust_project();
        let text =
            output(|w| run_scaffold_to(dir.path(), false, Scope::Release("true"), w).map(drop));
        assert!(
            text.contains("created  .github/workflows/release.yml (`true generate --mode=ci`)"),
            "{text}"
        );
        std::fs::write(dir.path().join(".github/workflows/release.yml"), "name: Release\n")
            .expect("release.yml");
        let text =
            output(|w| run_scaffold_to(dir.path(), false, Scope::Release("true"), w).map(drop));
        assert!(text.contains("kept     .github/workflows/release.yml"), "{text}");
        let text =
            output(|w| run_scaffold_to(dir.path(), true, Scope::Release("true"), w).map(drop));
        assert!(text.contains("replaced .github/workflows/release.yml"), "{text}");
        let mut buf = Vec::new();
        let code =
            run_scaffold_to(dir.path(), true, Scope::Release("false"), &mut buf).expect("scaffold");
        assert_eq!(code, ExitCode::FAILURE);
        assert!(String::from_utf8_lossy(&buf).contains("failed   .github/workflows/release.yml"));
    }

    /// The scaffolded ci.yml calls forge by tag, so `--rust` alone adds the
    /// allow entry `ops lint-actions` needs.
    #[test]
    fn a_foundation_scaffold_writes_ci_yml_and_passes_lint_actions() {
        let dir = rust_project();
        let text = output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w).map(drop));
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

    #[test]
    fn a_release_scaffold_passes_lint_actions_with_its_own_ops_toml() {
        let dir = rust_project();
        let text =
            output(|w| run_scaffold_to(dir.path(), false, Scope::Release(NO_DIST), w).map(drop));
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

    #[test]
    fn a_service_scaffold_passes_its_check_and_lint_actions() {
        let dir = rust_project();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"svc\"\nversion = \"0.1.0\"\nauthors = [\"Ann <ann@example.com>\"]\n",
        )
        .expect("manifest");
        let scope = Scope::Service(ServiceOptions::default(), NO_DIST);
        let text = output(|w| run_scaffold_to(dir.path(), false, scope, w).map(drop));
        assert!(text.contains("created  .github/workflows/ci.yml\n"), "{text}");
        assert!(text.contains("created  Dockerfile\n"), "{text}");
        // What dist generate leaves; `true` stands in for a `dist plan` that passes.
        std::fs::write(dir.path().join(".github/workflows/release.yml"), "name: Release\n")
            .expect("release.yml");
        assert!(text.contains("created  packaging/deb/svc.service\n"), "{text}");
        assert!(text.contains("added    .github/workflows/ci.yml:jobs.deb\n"), "{text}");
        assert!(text.contains("`ops init --rust --service --check`"), "{text}");

        let mut buf = Vec::new();
        let code = run_check_to(
            dir.path(),
            &IndexMap::new(),
            &[],
            Scope::Service(ServiceOptions::default(), "true"),
            &mut buf,
        )
        .expect("check");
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
