//! Handler for `ops init --rust` (scaffold or `--check`) and `ops release-check`.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use anyhow::Context;
use indexmap::IndexMap;
use ops_core::config::Config;
use ops_core::ui::sanitise_to_string;
use ops_rust_foundation::{AptRepository, Outcome, Report, ServiceOptions, Written};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The cargo-dist program, which generates and checks release.yml.
const DIST: &str = "dist";

/// The `ops init --rust` flags this handler reads.
#[derive(Debug, Clone, Copy)]
pub struct InitRust<'a> {
    /// Replace existing files and tables with the templates.
    pub force: bool,
    /// Write nothing; report drift.
    pub check: bool,
    /// Include the release config.
    pub release: bool,
    /// Include the service config, and with it the release config.
    pub service: Option<ServiceOptions>,
    /// Publish the `.deb` to this apt repository instead of forge's default.
    pub apt_repository: Option<&'a AptRepository>,
    /// Also write the wrapper around forge's commit checks.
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
    const fn of(opts: InitRust<'_>) -> Self {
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
            Self::Service(ServiceOptions { container: false, .. }, _) => "--rust --service",
            Self::Service(..) => "--rust --service --container",
        }
    }
}

/// What a scaffold writes besides its scope's files.
#[derive(Debug, Clone, Copy, Default)]
struct Extras<'a> {
    apt: Option<&'a AptRepository>,
    commits: bool,
}

/// Run `ops init --rust`: scaffold or drift-check the Rust foundation files.
pub fn run_init_rust(opts: InitRust<'_>, config: &Config) -> anyhow::Result<ExitCode> {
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
        let extras = Extras { apt: opts.apt_repository, commits: opts.commits };
        scaffold_to(&cwd, opts.force, Scope::of(opts), extras, &mut out)
    }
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
        writeln!(
            w,
            "Release config: no cog.toml, dist-workspace.toml or [bump], nothing to check."
        )?;
        return Ok(ExitCode::SUCCESS);
    }
    let report = ops_rust_foundation::check_release(root, waivers)?;
    render_entries(&report, w)?;
    let waived = report.waived.len();
    match report.drift.len() {
        0 => writeln!(
            w,
            "Release config passes the ops {VERSION} release checks ({waived} waived)."
        )?,
        n => writeln!(
            w,
            "Release config: {n} problem(s) a release would hit only after the bump has \
             tagged. Fix them, or record why under [foundation.waivers] in .ops.toml."
        )?,
    }
    Ok(if report.drift.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// Under `--release` and `--service`, the scope's dist program writes
/// release.yml once the scaffold has written the config it is generated from.
fn write_scaffold(
    root: &Path,
    force: bool,
    scope: Scope,
    apt: Option<&AptRepository>,
) -> anyhow::Result<Vec<Written>> {
    let mut written = ops_rust_foundation::scaffold(root, force)?;
    match scope {
        Scope::Foundation => {}
        Scope::Release(_) => {
            written.extend(ops_rust_foundation::scaffold_release(root, force, apt)?);
        }
        Scope::Service(options, _) => {
            let service = ops_rust_foundation::scaffold_service(root, force, options, apt)?;
            written.extend(service);
        }
    }
    Ok(written)
}

fn scaffold_to(
    root: &Path,
    force: bool,
    scope: Scope,
    extras: Extras<'_>,
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    match scope {
        Scope::Foundation => {}
        Scope::Release(_) => ops_rust_foundation::plan_release_scaffold(root, force)?,
        Scope::Service(options, _) => ops_rust_foundation::plan_service(root, force, options)?,
    }
    // The foundation replaces ci.yml and the service adds its job back, so a failure between them
    // would leave CI without it. Once both are done, ci.yml matches the new spec and stays.
    let ci = root.join(ops_rust_foundation::CI_WORKFLOW.path);
    let before = if force && matches!(scope, Scope::Service(..)) {
        ops_core::text::read_capped_to_string(&ci).ok()
    } else {
        None
    };
    let mut written = match (write_scaffold(root, force, scope, extras.apt), before) {
        (Err(e), Some(before)) => {
            ops_core::config::atomic_write(&ci, before.as_bytes())
                .with_context(|| format!("restoring ci.yml after: {e:#}"))?;
            return Err(e);
        }
        (written, _) => written?,
    };
    if extras.commits {
        written.extend(ops_rust_foundation::scaffold_commits(root, force)?);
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
    if !root.join("Cargo.lock").exists() {
        writeln!(
            w,
            "note     no Cargo.lock: run `cargo generate-lockfile` and commit it. Until then ops \
             runs cargo without --locked, or fails where `[cargo] locked = true` asks for it"
        )?;
    }
    if !matches!(scope, Scope::Foundation) && ops_rust_foundation::releases_with_cog(root) {
        writeln!(
            w,
            "note     cog.toml: cocogitto still releases this repo. Delete the file to release \
             with `ops bump` and the [bump] table"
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
    let report = match scope {
        Scope::Foundation => ops_rust_foundation::check(root, waivers, workspaces)?,
        Scope::Release(dist) => {
            ops_rust_foundation::check_with_release(root, waivers, workspaces, Some(dist))?
        }
        Scope::Service(options, dist) => ops_rust_foundation::check_with_service(
            root,
            waivers,
            workspaces,
            Some(dist),
            options.container,
        )?,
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

    /// A dist program that is never installed, so tests do not depend on
    /// whether the machine has cargo-dist.
    const NO_DIST: &str = "ops-test-no-such-dist";

    fn run_scaffold_to(
        root: &Path,
        force: bool,
        scope: Scope,
        w: &mut dyn Write,
    ) -> anyhow::Result<ExitCode> {
        scaffold_to(root, force, scope, Extras::default(), w)
    }

    fn rust_project() -> tempfile::TempDir {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"p\"\nversion = \"0.1.0\"\n",
        )
        .expect("manifest");
        std::fs::create_dir(dir.path().join("src")).expect("mkdir");
        std::fs::write(dir.path().join("src/main.rs"), "").expect("main.rs");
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
        assert!(text.contains("added    .ops.toml:bump\n"), "{text}");
        assert!(!text.contains("cog.toml"), "{text}");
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
        let options = ServiceOptions { container: true, ..ServiceOptions::default() };
        let scope = Scope::Service(options, NO_DIST);
        let text = output(|w| run_scaffold_to(dir.path(), false, scope, w).map(drop));
        assert!(text.contains("created  .github/workflows/ci.yml\n"), "{text}");
        assert!(text.contains("created  Dockerfile\n"), "{text}");
        // What dist generate leaves; `true` stands in for a `dist plan` that passes.
        std::fs::write(dir.path().join(".github/workflows/release.yml"), "name: Release\n")
            .expect("release.yml");
        assert!(text.contains("created  packaging/deb/svc.service\n"), "{text}");
        assert!(text.contains("added    .github/workflows/ci.yml:jobs.deb\n"), "{text}");
        assert!(text.contains("`ops init --rust --service --container --check`"), "{text}");

        let mut buf = Vec::new();
        let code = run_check_to(
            dir.path(),
            &IndexMap::new(),
            &[],
            Scope::Service(options, "true"),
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
    fn a_release_scaffold_keeps_cog_toml_and_says_what_deleting_it_does() {
        let dir = rust_project();
        std::fs::write(dir.path().join("cog.toml"), "tag_prefix = \"v\"\n").expect("cog.toml");
        let text =
            output(|w| run_scaffold_to(dir.path(), true, Scope::Release(NO_DIST), w).map(drop));
        assert!(text.contains("added    .ops.toml:bump\n"), "{text}");
        assert!(text.contains("note     cog.toml: cocogitto still releases this repo"), "{text}");
        let cog = std::fs::read_to_string(dir.path().join("cog.toml")).expect("cog.toml");
        assert_eq!(cog, "tag_prefix = \"v\"\n");
    }

    #[test]
    fn a_refused_service_scaffold_leaves_ci_yml_alone() {
        let dir = rust_project();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"svc\"\nversion = \"0.1.0\"\n",
        )
        .expect("manifest");
        let image = ServiceOptions { container: true, ..ServiceOptions::default() };
        output(|w| run_scaffold_to(dir.path(), false, Scope::Service(image, NO_DIST), w).map(drop));
        let ci = dir.path().join(".github/workflows/ci.yml");
        let before = std::fs::read_to_string(&ci).expect("ci.yml");
        let scope = Scope::Service(ServiceOptions::default(), NO_DIST);
        assert!(run_scaffold_to(dir.path(), true, scope, &mut Vec::new()).is_err());
        assert_eq!(std::fs::read_to_string(&ci).expect("ci.yml"), before);

        std::fs::write(dir.path().join(".ops.toml"), "extend = \"x\"\n").expect(".ops.toml");
        let scope = Scope::Service(image, NO_DIST);
        assert!(run_scaffold_to(dir.path(), true, scope, &mut Vec::new()).is_err());
        assert_eq!(std::fs::read_to_string(&ci).expect("ci.yml"), before);
    }

    /// Found only once the service scaffold runs, after the foundation replaced ci.yml.
    #[test]
    fn a_forced_service_scaffold_that_fails_midway_puts_ci_yml_back() {
        let dir = rust_project();
        let manifest = "[package]\nname = \"svc\"\nversion = \"0.1.0\"\n";
        std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("manifest");
        let scope = Scope::Service(ServiceOptions::default(), NO_DIST);
        output(|w| run_scaffold_to(dir.path(), false, scope, w).map(drop));
        let ci = dir.path().join(".github/workflows/ci.yml");
        let before = std::fs::read_to_string(&ci).expect("ci.yml");
        std::fs::remove_dir_all(dir.path().join("packaging")).expect("rm");
        std::fs::write(dir.path().join("packaging"), "a file, not a directory").expect("write");
        assert!(run_scaffold_to(dir.path(), true, scope, &mut Vec::new()).is_err());
        assert_eq!(std::fs::read_to_string(&ci).expect("ci.yml"), before);
    }

    #[test]
    fn a_failed_commits_wrapper_keeps_the_ci_yml_that_matches_the_new_spec() {
        let dir = rust_project();
        let manifest = "[package]\nname = \"svc\"\nversion = \"0.1.0\"\n";
        std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("manifest");
        let scope = Scope::Service(ServiceOptions::default(), NO_DIST);
        output(|w| run_scaffold_to(dir.path(), false, scope, w).map(drop));
        std::fs::write(dir.path().join("Cargo.toml"), manifest.replace("svc", "next"))
            .expect("manifest");
        std::fs::create_dir(dir.path().join(".github/workflows/commits.yml")).expect("mkdir");
        let extras = Extras { commits: true, apt: None };
        assert!(scaffold_to(dir.path(), true, scope, extras, &mut Vec::new()).is_err());
        let ci = std::fs::read_to_string(dir.path().join(".github/workflows/ci.yml"));
        assert!(ci.expect("ci.yml").contains("target/dist/next"));
    }

    #[test]
    fn a_ci_yml_that_cannot_take_the_deb_job_stops_the_scaffold_before_it_writes() {
        let dir = rust_project();
        let manifest = "[package]\nname = \"svc\"\nversion = \"0.1.0\"\n";
        std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("manifest");
        std::fs::create_dir_all(dir.path().join(".github/workflows")).expect("mkdir");
        std::fs::write(
            dir.path().join(".github/workflows/ci.yml"),
            "jobs:\n  rust:\n    runs-on: x\nname: CI\n",
        )
        .expect("ci.yml");
        let scope = Scope::Service(ServiceOptions::default(), NO_DIST);
        assert!(run_scaffold_to(dir.path(), false, scope, &mut Vec::new()).is_err());
        assert!(!dir.path().join("clippy.toml").exists());
    }

    #[test]
    fn the_commit_checks_are_written_only_when_asked_for_and_pass_lint_actions() {
        let dir = rust_project();
        let commits = dir.path().join(".github/workflows/commits.yml");
        output(|w| run_scaffold_to(dir.path(), false, Scope::Foundation, w).map(drop));
        assert!(!commits.exists());
        let extras = Extras { commits: true, apt: None };
        let text =
            output(|w| scaffold_to(dir.path(), false, Scope::Foundation, extras, w).map(drop));
        assert!(text.contains("created  .github/workflows/commits.yml\n"), "{text}");
        assert!(commits.is_file());
        assert_eq!(
            crate::lint_actions_cmd::run_lint_actions(dir.path(), &["rsvalerio/forge/".to_owned()])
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
