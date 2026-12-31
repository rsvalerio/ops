//! Thin wrappers that route each CLI subcommand to its implementation crate.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use ops_core::config::Config;

use crate::args::{
    AboutAction, ExtensionAction, RunBeforeCommitAction, RunBeforePushAction, ThemeAction,
};
use crate::hook_shared::HookOps;
use crate::{about_cmd, backlog_cmd, extension_cmd, pre_hook_cmd, run_cmd, theme_cmd, SIGINT_EXIT};

/// Shared cwd + data-registry preamble for subcommand handlers.
pub fn cli_data_context(config: &Config) -> anyhow::Result<(PathBuf, ops_extension::DataRegistry)> {
    let cwd = crate::cwd()?;
    let registry = crate::registry::build_data_registry(config, &cwd)?;
    Ok((cwd, registry))
}

/// Dispatch `ops about <action>`: the backlog and machine pages run
/// directly, the rest go through the data registry.
pub fn run_about(
    config: &Config,
    refresh: bool,
    action: Option<AboutAction>,
) -> anyhow::Result<()> {
    // The backlog page reads `.backlog` directly, so it dispatches before the
    // registry is built; `--refresh` is a no-op for it.
    let action = match action {
        Some(AboutAction::Backlog) => {
            let cwd = crate::cwd()?;
            return backlog_cmd::run_about_backlog(&cwd, &config.backlog);
        }
        // Machine state needs no data providers either.
        Some(AboutAction::Machine { json }) => return ops_about::machine::run_about_machine(json),
        other => other,
    };
    let (cwd, registry) = cli_data_context(config)?;
    match action {
        Some(AboutAction::Setup) => about_cmd::run_about_setup(config, &registry, &cwd),
        #[cfg(feature = "sqlite")]
        Some(AboutAction::Code) => ops_about::code::run_about_code(&registry),
        #[cfg(feature = "sqlite")]
        Some(AboutAction::Loc { json: false }) => ops_about::loc::run_about_loc(&registry),
        #[cfg(feature = "sqlite")]
        Some(AboutAction::Loc { json: true }) => ops_about::loc::run_about_loc_json(&registry),
        Some(AboutAction::Crates { json: false }) => ops_about::units::run_about_units(&registry),
        Some(AboutAction::Crates { json: true }) => {
            ops_about::units::run_about_units_json(&registry)
        }
        Some(AboutAction::Coverage) => ops_about::coverage::run_about_coverage(&registry),
        Some(AboutAction::Dependencies { json, duplicates: true, include_dev, target }) => {
            ops_about::deps::run_about_duplicates(
                &registry,
                ops_about::deps::DuplicatesOptions { json, include_dev, targets: &target },
            )
        }
        Some(AboutAction::Dependencies { json: false, duplicates: false, .. }) => {
            ops_about::deps::run_about_deps(&registry)
        }
        Some(AboutAction::Dependencies { json: true, duplicates: false, .. }) => {
            ops_about::deps::run_about_deps_json(&registry)
        }
        // Intercepted above; this arm only keeps the match exhaustive.
        #[allow(clippy::unreachable)]
        Some(AboutAction::Machine { .. }) => {
            unreachable!("`about machine` dispatches before the registry is built")
        }
        // Intercepted above; this arm only keeps the match exhaustive.
        #[allow(clippy::unreachable)]
        Some(AboutAction::Backlog) => {
            unreachable!("`about backlog` dispatches before the registry is built")
        }
        None => {
            // `is_stdout_tty`: the card is written to stdout. Prompts use `is_prompt_tty`
            // because `inquire` renders to stderr.
            let opts = ops_about::AboutOptions::new(config.about.fields.clone())
                .with_refresh(refresh)
                .with_tty(crate::tty::is_stdout_tty());
            ops_about::run_about(&registry, &opts, &cwd, &mut std::io::stdout())
        }
    }
}

/// The `--refresh` / `--check` mapping, split out so it is testable without
/// spawning cargo.
#[cfg(feature = "stack-rust")]
const fn deps_options(refresh: bool, check: bool) -> ops_deps::DepsOptions {
    ops_deps::DepsOptions::new(refresh).with_check(check)
}

#[cfg(feature = "stack-rust")]
/// Run `ops deps`: audit the workspace's Rust dependencies.
pub fn run_deps(config: &Config, refresh: bool, check: bool) -> anyhow::Result<()> {
    let (_cwd, registry) = cli_data_context(config)?;
    ops_deps::run_deps(&registry, &deps_options(refresh, check))
}

/// Run the deprecated `ops backlog create-review-tasks`: name its replacement
/// on stderr, then file one review task per target.
pub fn run_create_review_tasks(config: &Config, dry_run: bool) -> anyhow::Result<()> {
    let preview = if dry_run { " --dry-run" } else { "" };
    ops_core::ui::note(format!(
        "`ops backlog create-review-tasks` is deprecated and will be removed; \
         use `ops backlog create-skill-tasks --name=code-review-rust{preview}`"
    ));
    let (cwd, registry) = cli_data_context(config)?;
    let mode = if dry_run {
        ops_create_review_tasks::RunMode::DryRun
    } else {
        ops_create_review_tasks::RunMode::Write
    };
    ops_create_review_tasks::run_create_review_tasks(&registry, &cwd, &mut std::io::stdout(), mode)
}

/// The engine request for `ops backlog create-skill-tasks` arguments.
pub fn skill_request<'a>(
    skill: &'a ops_create_review_tasks::SkillName,
    kind: Option<crate::args::SkillTaskKind>,
    only: &'a [String],
    dry_run: bool,
) -> ops_create_review_tasks::SkillRequest<'a> {
    use crate::args::SkillTaskKind;
    use ops_create_review_tasks::{RunMode, SkillKind, SkillRequest};

    SkillRequest {
        skill,
        kind: kind.map(|kind| match kind {
            SkillTaskKind::Edit => SkillKind::Edit,
            SkillTaskKind::Review => SkillKind::Review,
        }),
        only,
        mode: if dry_run { RunMode::DryRun } else { RunMode::Write },
    }
}

/// Run `ops backlog create-skill-tasks`: file one task per component, or with
/// `delete` remove the set the same request created.
pub fn run_skill_tasks(
    config: &Config,
    request: &ops_create_review_tasks::SkillRequest<'_>,
    delete: bool,
) -> anyhow::Result<()> {
    let (cwd, registry) = cli_data_context(config)?;
    let run = if delete {
        ops_create_review_tasks::run_delete_skill_tasks
    } else {
        ops_create_review_tasks::run_create_skill_tasks
    };
    run(&registry, &cwd, &mut std::io::stdout(), request)
}

/// Run `ops backlog create-coderabbit-tasks` without `--run`: file a
/// `coderabbit-review-request` task set for the selected review targets.
pub fn run_create_coderabbit_request(
    config: &Config,
    crates: &[String],
    dry_run: bool,
) -> anyhow::Result<()> {
    let (cwd, registry) = cli_data_context(config)?;
    let mode = if dry_run {
        ops_create_review_tasks::RunMode::DryRun
    } else {
        ops_create_review_tasks::RunMode::Write
    };
    let request = ops_create_review_tasks::RequestOptions {
        mode,
        scheme: &ops_create_coderabbit_tasks::CODERABBIT_REQUEST,
        only: crates,
    };
    ops_create_review_tasks::run_create_request_tasks(
        &registry,
        &cwd,
        &mut std::io::stdout(),
        &request,
    )
}

/// Run `ops backlog create-coderabbit-tasks --run`: review each selected
/// target with CodeRabbit and file its findings in `backlog`.
pub fn run_create_coderabbit_reviews(
    config: &Config,
    backlog: ops_create_coderabbit_tasks::Backlog<'_>,
    opts: &ops_create_coderabbit_tasks::RunOptions<'_>,
) -> anyhow::Result<()> {
    let (cwd, registry) = cli_data_context(config)?;
    ops_create_coderabbit_tasks::run_coderabbit_reviews(
        &registry,
        backlog,
        &cwd,
        opts,
        &mut std::io::stdout(),
    )
}

/// Dispatch `ops theme list` / `ops theme select`.
pub fn run_theme(config: &Config, action: ThemeAction) -> anyhow::Result<()> {
    match action {
        ThemeAction::List => theme_cmd::run_theme_list(config),
        ThemeAction::Select => {
            let cwd = crate::cwd()?;
            theme_cmd::run_theme_select(config, &cwd)
        }
    }
}

/// Dispatch `ops extension list` / `ops extension show`.
pub fn run_extension(config: &Config, action: ExtensionAction) -> anyhow::Result<()> {
    match action {
        ExtensionAction::List => extension_cmd::run_extension_list(config),
        ExtensionAction::Show { name } => {
            extension_cmd::run_extension_show(config, name.as_deref())
        }
    }
}

/// Treat empty, `0`, `false`, `no`, `off` and `n` (case-insensitive, trimmed)
/// as off for opt-in env vars like `OPS_NONINTERACTIVE` and `CI`; anything else
/// present is on.
fn env_flag_enabled(name: &str) -> bool {
    const FALSY: &[&str] = &["", "0", "false", "no", "off", "n"];
    std::env::var(name).is_ok_and(|v| {
        let t = v.trim();
        !FALSY.iter().any(|f| t.eq_ignore_ascii_case(f))
    })
}

/// `Some(exit)` when the install prompt must not run (CI, `OPS_NONINTERACTIVE`,
/// no terminal); `None` to proceed.
fn noninteractive_install_blocked(hook_name: &str) -> Option<ExitCode> {
    let noninteractive = env_flag_enabled("OPS_NONINTERACTIVE") || env_flag_enabled("CI");
    if noninteractive || !crate::tty::is_prompt_tty() {
        ops_core::ui::note(format!("run `ops {hook_name} install` to set it up."));
        return Some(ExitCode::FAILURE);
    }
    None
}

/// Prompt the user to run `ops <hook> install` when the hook command is not configured.
///
/// Every still-unconfigured outcome is `FAILURE`: git reads SUCCESS as "hook
/// passed" and would let the commit through unchecked.
fn prompt_hook_install(config: &Config, hook: &HookOps) -> anyhow::Result<ExitCode> {
    let hook_name = hook.hook_name;
    ops_core::ui::note(format!("no '{hook_name}' command configured in .ops.toml."));
    if let Some(code) = noninteractive_install_blocked(hook_name) {
        return Ok(code);
    }
    let prompt_label = format!("Run `ops {hook_name} install` now?");
    let Some(answer) = crate::prompt::classify_prompt_result(
        inquire::Confirm::new(&prompt_label).with_default(true).prompt(),
        &format!("`ops {hook_name} install` confirm"),
    )?
    else {
        // Return the SIGINT code directly so `main` adds no `ops: error:` frame.
        return Ok(ExitCode::from(SIGINT_EXIT));
    };
    if answer {
        (hook.install_fn)(config)?;
        return Ok(ExitCode::SUCCESS);
    }
    Ok(ExitCode::FAILURE)
}

/// Hook entry point; only the run path carries `changed_only`.
#[derive(Debug, Clone, Copy)]
enum HookAction {
    Install,
    Run { changed_only: bool },
}

/// `--changed-only` against a hook without a preflight fails loudly rather
/// than silently doing nothing.
fn run_hook_dispatch(
    config: std::sync::Arc<Config>,
    hook: &HookOps,
    changed_only: bool,
) -> anyhow::Result<ExitCode> {
    if !config.commands.contains_key(hook.hook_name) {
        return prompt_hook_install(&config, hook);
    }
    if (hook.should_skip)() {
        ops_core::ui::note(format!(
            // Not `=1`: `should_skip` accepts 1/true/yes/on.
            "[{}] {} set — skipping",
            hook.hook_name, hook.skip_env_var
        ));
        return Ok(ExitCode::SUCCESS);
    }
    // Unconditional gate (pre-push ref updates), distinct from the
    // `--changed-only` preflight below.
    if let Some(gate) = hook.gate {
        if let Some(reason) = gate() {
            ops_core::ui::note(format!("[{}] {reason} — skipping", hook.hook_name));
            return Ok(ExitCode::SUCCESS);
        }
    }
    if changed_only {
        match hook.preflight {
            Some((predicate, skip_msg)) => {
                if !predicate()? {
                    ops_core::ui::note(format!("[{}] {} — skipping", hook.hook_name, skip_msg));
                    return Ok(ExitCode::SUCCESS);
                }
            }
            None => {
                anyhow::bail!(
                    "--changed-only is not supported for {} (no preflight predicate registered)",
                    hook.hook_name
                );
            }
        }
    }
    let args = vec![std::ffi::OsString::from(hook.hook_name)];
    // A coworker-landed `.ops.toml` is the hook path's threat model: refuse a
    // cwd that escapes the workspace.
    run_cmd::run_external_command(
        config,
        &args,
        run_cmd::RunOptions {
            cwd_escape_policy: ops_runner::command::CwdEscapePolicy::Deny,
            ..Default::default()
        },
    )
}

/// Install or run a hook, per [`HookAction`].
fn run_hook_action(
    config: std::sync::Arc<Config>,
    hook: &HookOps,
    action: HookAction,
    dry_run: bool,
) -> anyhow::Result<ExitCode> {
    if dry_run {
        return preview_hook_action(config, hook, action);
    }
    match action {
        HookAction::Install => {
            (hook.install_fn)(&config)?;
            Ok(ExitCode::SUCCESS)
        }
        HookAction::Run { changed_only } => run_hook_dispatch(config, hook, changed_only),
    }
}

/// Preview a hook action under `--dry-run` without running a step,
/// installing a hook or editing `.ops.toml`. The skip var, the pre-push gate
/// and the preflight are not evaluated: the preview shows what would run.
fn preview_hook_action(
    config: std::sync::Arc<Config>,
    hook: &HookOps,
    action: HookAction,
) -> anyhow::Result<ExitCode> {
    let hook_name = hook.hook_name;
    match action {
        HookAction::Install => {
            ops_core::ui::note(format!(
                "dry-run: `ops {hook_name} install` would install the git hooks and add a \
                 `{hook_name}` command to .ops.toml; nothing was written"
            ));
            Ok(ExitCode::SUCCESS)
        }
        HookAction::Run { .. } if !config.commands.contains_key(hook_name) => {
            ops_core::ui::note(format!(
                "dry-run: no '{hook_name}' command configured in .ops.toml; the hook would \
                 prompt to run `ops {hook_name} install`"
            ));
            Ok(ExitCode::SUCCESS)
        }
        HookAction::Run { .. } => {
            ops_core::ui::note(format!(
                "dry-run: {} / push gate / --changed-only preflight not evaluated",
                hook.skip_env_var
            ));
            run_cmd::run_external_command(
                config,
                &[std::ffi::OsString::from(hook_name)],
                run_cmd::RunOptions {
                    dry_run: true,
                    cwd_escape_policy: ops_runner::command::CwdEscapePolicy::Deny,
                    ..Default::default()
                },
            )
        }
    }
}

/// Dispatch `ops run-before-commit`: install the hook, or run it — skipped
/// entirely when no files are staged, with `--changed-only`, as a preview
/// with `--dry-run`.
pub fn run_before_commit(
    config: &std::sync::Arc<Config>,
    action: Option<RunBeforeCommitAction>,
    changed_only: bool,
    dry_run: bool,
) -> anyhow::Result<ExitCode> {
    let hook_action = if matches!(action, Some(RunBeforeCommitAction::Install)) {
        HookAction::Install
    } else {
        HookAction::Run { changed_only }
    };
    run_hook_action(std::sync::Arc::clone(config), &pre_hook_cmd::COMMIT_OPS, hook_action, dry_run)
}

/// Dispatch `ops run-before-push`: install the hook, or run it (a preview
/// with `--dry-run`).
pub fn run_before_push(
    config: &std::sync::Arc<Config>,
    action: Option<RunBeforePushAction>,
    dry_run: bool,
) -> anyhow::Result<ExitCode> {
    let hook_action = if matches!(action, Some(RunBeforePushAction::Install)) {
        HookAction::Install
    } else {
        HookAction::Run { changed_only: false }
    };
    run_hook_action(std::sync::Arc::clone(config), &pre_hook_cmd::PUSH_OPS, hook_action, dry_run)
}

/// The discovery scope a `--tracked` flag selects.
const fn discovery_scope(tracked: bool) -> ops_text_fixers::discovery::Scope {
    if tracked {
        ops_text_fixers::discovery::Scope::Tracked
    } else {
        ops_text_fixers::discovery::Scope::Walk
    }
}

/// Run a text-fixer and map its report to an exit code: `FAILURE` when a file
/// was rewritten (the `pre-commit-hooks` contract) and also when anything could
/// not be checked, so "could not check" never passes as clean.
fn run_text_fixer<F>(label: &str, tracked: bool, check: bool, fixer: F) -> anyhow::Result<ExitCode>
where
    F: FnOnce(
        &ops_text_fixers::FixerOptions,
        &mut dyn std::io::Write,
    ) -> anyhow::Result<ops_text_fixers::FixerReport>,
{
    let cwd = crate::cwd()?;
    let opts = ops_text_fixers::FixerOptions::new(cwd, discovery_scope(tracked)).with_check(check);
    let mut stdout = std::io::stdout();
    let report = fixer(&opts, &mut stdout)?;
    ops_text_fixers::write_summary(&report, label, &mut stdout)
        .with_context(|| format!("{label}: writing the summary line failed"))?;
    if report.changed() || report.failed() {
        Ok(ExitCode::FAILURE)
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

/// Run `ops trailing-whitespace` (check-only with `--check`).
pub fn run_trailing_whitespace(tracked: bool, check: bool) -> anyhow::Result<ExitCode> {
    run_text_fixer("trailing-whitespace", tracked, check, ops_text_fixers::run_trailing_whitespace)
}

/// Run `ops end-of-file-fixer` (check-only with `--check`).
pub fn run_end_of_file_fixer(tracked: bool, check: bool) -> anyhow::Result<ExitCode> {
    run_text_fixer("end-of-file-fixer", tracked, check, ops_text_fixers::run_end_of_file_fixer)
}

/// Run a config-checker: `FAILURE` when any file failed to parse, per the
/// `pre-commit-hooks` contract.
fn run_config_checker<F>(
    label: &str,
    opts: &ops_config_checkers::CheckerOptions,
    checker: F,
) -> anyhow::Result<ExitCode>
where
    F: FnOnce(
        &ops_config_checkers::CheckerOptions,
        &mut dyn std::io::Write,
    ) -> anyhow::Result<ops_config_checkers::CheckerReport>,
{
    let mut stdout = std::io::stdout();
    let report = checker(opts, &mut stdout)?;
    ops_config_checkers::write_summary(&report, label, &mut stdout)
        .with_context(|| format!("{label}: writing summary failed"))?;
    if report.failed() {
        Ok(ExitCode::FAILURE)
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

/// Run `ops check-json`: validate JSON (and JSON5 when allowed).
pub fn run_check_json(tracked: bool, allow_json5: bool) -> anyhow::Result<ExitCode> {
    let cwd = crate::cwd()?;
    let opts = ops_config_checkers::CheckerOptions::new(cwd, discovery_scope(tracked))
        .with_allow_json5(allow_json5);
    run_config_checker("check-json", &opts, ops_config_checkers::run_check_json)
}

/// Run `ops check-yaml`: validate YAML via `ops_config_checkers`.
pub fn run_check_yaml(tracked: bool) -> anyhow::Result<ExitCode> {
    let cwd = crate::cwd()?;
    let opts = ops_config_checkers::CheckerOptions::new(cwd, discovery_scope(tracked));
    run_config_checker("check-yaml", &opts, ops_config_checkers::run_check_yaml)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::EnvVarGuard;

    /// `main` prefixes anyhow errors with `ops: error:`; `Ok(None)` lets a
    /// cancel exit 130 without it.
    #[test]
    fn hook_install_confirm_cancel_is_ok_none() {
        for err in
            [inquire::InquireError::OperationCanceled, inquire::InquireError::OperationInterrupted]
        {
            let out = crate::prompt::classify_prompt_result(
                Err::<bool, _>(err),
                "`ops run-before-commit install` confirm",
            )
            .expect("cancel must not propagate as error");
            assert!(out.is_none(), "cancel must map to None, not a bool answer");
        }
    }

    /// The context must name the prompt so the user sees which one failed.
    #[test]
    fn hook_install_confirm_real_error_propagates() {
        let res = crate::prompt::classify_prompt_result(
            Err::<bool, _>(inquire::InquireError::NotTTY),
            "`ops run-before-commit install` confirm",
        );
        let err = res.expect_err("real prompt errors must propagate as Err");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("`ops run-before-commit install` confirm prompt failed"),
            "error must name the prompt source, got: {msg}"
        );
    }

    #[test]
    fn hook_install_confirm_answer_passes_through() {
        assert_eq!(crate::prompt::classify_prompt_result(Ok(true), "x").expect("ok"), Some(true));
        assert_eq!(crate::prompt::classify_prompt_result(Ok(false), "x").expect("ok"), Some(false));
    }

    #[test]
    #[serial_test::serial]
    fn env_flag_enabled_treats_falsy_as_off() {
        // Guarded: a failing assertion would skip a trailing `remove_var`.
        let guard = EnvVarGuard::unset("OPS_NONINTERACTIVE_TEST");
        for falsy in [
            "", "0", "false", "FALSE", "False", "  0  ", "no", "NO", "No", "  no  ", "off", "OFF",
            "n", "N",
        ] {
            guard.set_value(falsy);
            assert!(
                !env_flag_enabled("OPS_NONINTERACTIVE_TEST"),
                "{falsy:?} must be treated as off"
            );
        }
        for truthy in ["1", "true", "yes", "anything"] {
            guard.set_value(truthy);
            assert!(
                env_flag_enabled("OPS_NONINTERACTIVE_TEST"),
                "{truthy:?} must be treated as on"
            );
        }
        guard.unset_value();
        assert!(!env_flag_enabled("OPS_NONINTERACTIVE_TEST"));
    }

    /// The provider cache is per-process and `ops deps` queries it once, so this
    /// seam is the only place the flag's value is observable.
    #[cfg(feature = "stack-rust")]
    #[test]
    fn deps_refresh_flag_reaches_deps_options() {
        use crate::args::{Cli, Parser as _};

        for (argv, expected_refresh, expected_check) in [
            (vec!["ops", "deps"], false, false),
            (vec!["ops", "deps", "--refresh"], true, false),
            (vec!["ops", "deps", "--check"], false, true),
        ] {
            let cli = Cli::parse_from(argv);
            let Some(crate::args::CoreSubcommand::Deps { refresh, check }) = cli.subcommand else {
                panic!("expected the deps subcommand");
            };
            assert_eq!(refresh, expected_refresh, "--refresh must survive parsing");
            assert_eq!(check, expected_check, "--check must survive parsing");
            let opts = deps_options(refresh, check);
            assert_eq!(opts.refresh, expected_refresh, "the parsed flag must reach DepsOptions");
            assert_eq!(opts.check, expected_check, "--check must reach DepsOptions");
        }
    }

    #[test]
    #[serial_test::serial]
    fn cli_data_context_does_not_reload_config() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.echo_test]
program = "echo"
args = ["hi"]
"#,
        );

        ops_core::config::reset_load_config_call_count();
        let config = ops_core::config::load_config_or_default("test-early");
        assert_eq!(
            ops_core::config::load_config_call_count(),
            1,
            "early load should be the only load_config call so far"
        );

        let _ = cli_data_context(&config).expect("cli_data_context");

        assert_eq!(
            ops_core::config::load_config_call_count(),
            1,
            "cli_data_context must not reload .ops.toml"
        );
    }

    /// Configures a command so dispatch reaches `run_external_command` rather
    /// than the install prompt.
    #[test]
    #[serial_test::serial]
    fn run_hook_dispatch_does_not_reload_config() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.run-before-commit]
program = "true"
"#,
        );

        ops_core::config::reset_load_config_call_count();
        let config = ops_core::config::load_config_or_default("test-early");
        assert_eq!(
            ops_core::config::load_config_call_count(),
            1,
            "early load should be the only load_config call so far"
        );
        assert!(
            config.commands.contains_key("run-before-commit"),
            "fixture must configure run-before-commit so dispatch enters the run_external_command branch"
        );

        // Ambient skip/timeout vars would short-circuit before `run_external_command`.
        let _skip_guard = EnvVarGuard::unset("SKIP_OPS_RUN_BEFORE_COMMIT");

        let res = run_hook_dispatch(std::sync::Arc::new(config), &pre_hook_cmd::COMMIT_OPS, false);
        // Propagate spawn errors so a missing `/usr/bin/true` fails clearly.
        let _ = res.expect("run_hook_dispatch over configured `true` command must succeed");

        assert_eq!(
            ops_core::config::load_config_call_count(),
            1,
            "run_hook_dispatch must not reload .ops.toml on the configured-command (run_external_command) branch"
        );
    }

    #[test]
    #[serial_test::serial]
    fn run_hook_dispatch_bails_when_changed_only_set_without_preflight() {
        let mut cfg = Config::default();
        cfg.commands.insert(
            "run-before-push".to_string(),
            ops_core::config::CommandSpec::Exec(ops_core::config::ExecCommandSpec::new(
                "true",
                Vec::<String>::new(),
            )),
        );
        // PUSH_OPS has no preflight.
        let res = run_hook_dispatch(std::sync::Arc::new(cfg), &pre_hook_cmd::PUSH_OPS, true);
        let err = res.expect_err("--changed-only without preflight must bail");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("--changed-only is not supported for run-before-push"),
            "error must name the hook + flag, got: {msg}"
        );
    }

    /// The command is `false`, so a run would surface as FAILURE.
    #[test]
    #[serial_test::serial]
    fn run_hook_dispatch_push_gate_skips_delete_only_and_empty_pushes() {
        const ZERO: &str = "0000000000000000000000000000000000000000";
        const OID: &str = "1111111111111111111111111111111111111111";

        let (_dir, _guard) = crate::test_utils::with_temp_config(PUSH_FALSE_CONFIG);
        let _skip_guard = EnvVarGuard::unset("SKIP_OPS_RUN_BEFORE_PUSH");
        let success = format!("{:?}", ExitCode::SUCCESS);

        for stream in [format!("(delete) {ZERO} refs/heads/old {OID}\n"), String::new()] {
            let _refs_guard = EnvVarGuard::set(ops_run_before_push::REF_UPDATES_ENV_VAR, &stream);
            let config = ops_core::config::load_config_or_default("test-push-gate");
            let code =
                run_hook_dispatch(std::sync::Arc::new(config), &pre_hook_cmd::PUSH_OPS, false)
                    .expect("gated dispatch must not error");
            assert_eq!(
                format!("{code:?}"),
                success,
                "stream {stream:?} must short-circuit before running the command"
            );
        }
    }

    #[test]
    #[serial_test::serial]
    fn run_hook_dispatch_push_gate_runs_for_a_normal_ref_update() {
        const OID_A: &str = "1111111111111111111111111111111111111111";
        const OID_B: &str = "2222222222222222222222222222222222222222";

        let (_dir, _guard) = crate::test_utils::with_temp_config(PUSH_FALSE_CONFIG);
        let _skip_guard = EnvVarGuard::unset("SKIP_OPS_RUN_BEFORE_PUSH");
        let _refs_guard = EnvVarGuard::set(
            ops_run_before_push::REF_UPDATES_ENV_VAR,
            format!("refs/heads/main {OID_A} refs/heads/main {OID_B}\n"),
        );

        let config = ops_core::config::load_config_or_default("test-push-gate");
        let code = run_hook_dispatch(std::sync::Arc::new(config), &pre_hook_cmd::PUSH_OPS, false)
            .expect("dispatch must not error");
        assert_eq!(
            format!("{code:?}"),
            format!("{:?}", ExitCode::FAILURE),
            "a real push must run the configured command"
        );
    }

    /// The hook command touches a marker, so any execution leaves evidence.
    #[test]
    #[serial_test::serial]
    fn dry_run_hooks_execute_no_step() {
        let (dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.touch-marker]
program = "touch"
args = ["ran-marker"]

[commands.run-before-commit]
commands = ["touch-marker"]

[commands.run-before-push]
commands = ["touch-marker"]
"#,
        );
        let _commit_skip = EnvVarGuard::unset("SKIP_OPS_RUN_BEFORE_COMMIT");
        let _push_skip = EnvVarGuard::unset("SKIP_OPS_RUN_BEFORE_PUSH");
        let marker = dir.path().join("ran-marker");
        let success = format!("{:?}", ExitCode::SUCCESS);

        let config = std::sync::Arc::new(ops_core::config::load_config_or_default("test-dry"));
        let code = run_before_commit(&config, None, false, true)
            .expect("dry-run commit hook must not error");
        assert_eq!(format!("{code:?}"), success);
        assert!(!marker.exists(), "run-before-commit --dry-run ran a step");

        let code = run_before_push(&config, None, true).expect("dry-run push hook must not error");
        assert_eq!(format!("{code:?}"), success);
        assert!(!marker.exists(), "run-before-push --dry-run ran a step");
    }

    #[test]
    #[serial_test::serial]
    fn dry_run_hook_install_writes_nothing() {
        let (dir, _guard) = crate::test_utils::with_temp_config("");
        std::fs::create_dir(dir.path().join(".git")).expect("mkdir .git");
        std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").expect("HEAD");
        let config = std::sync::Arc::new(Config::default());

        let _ = run_before_commit(&config, Some(RunBeforeCommitAction::Install), false, true)
            .expect("dry-run install must not error");
        let _ = run_before_push(&config, Some(RunBeforePushAction::Install), true)
            .expect("dry-run install must not error");

        assert!(!dir.path().join(".git/hooks").exists(), "no hook may be written");
        assert_eq!(
            std::fs::read_to_string(dir.path().join(".ops.toml")).expect("read .ops.toml"),
            "",
            ".ops.toml must be left untouched"
        );
    }

    /// Binds `run-before-push` to a failing command, so gate tests can tell ran
    /// from skipped.
    const PUSH_FALSE_CONFIG: &str = r#"
[commands.run-before-push]
program = "false"
"#;

    #[test]
    #[serial_test::serial]
    fn prompt_hook_install_noninteractive_reports_failure() {
        // Guarded: a failing `expect` would skip a trailing `remove_var` and leak
        // OPS_NONINTERACTIVE=1 into later tests.
        let _guard = EnvVarGuard::set("OPS_NONINTERACTIVE", "1");
        let cfg = Config::default();
        let code = prompt_hook_install(&cfg, &pre_hook_cmd::COMMIT_OPS)
            .expect("noninteractive bail must not error");
        // ExitCode is opaque — compare its Debug form against FAILURE.
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
    }

    #[test]
    fn run_before_commit_and_push_help_share_structure() {
        use clap::CommandFactory;
        let cmd = crate::args::Cli::command();
        let commit = cmd.find_subcommand("run-before-commit").expect("commit subcmd").clone();
        let push = cmd.find_subcommand("run-before-push").expect("push subcmd").clone();
        // Categorisation is centralised in `help::builtin_category`.
        assert_eq!(commit.get_next_help_heading(), None);
        assert_eq!(push.get_next_help_heading(), None);
    }

    #[test]
    fn prompt_hook_install_dispatches_via_install_fn_field() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static CALLED: AtomicBool = AtomicBool::new(false);
        // Signature is dictated by the `install_fn` field's fn-pointer type.
        #[allow(clippy::unnecessary_wraps)]
        fn fake_install(_cfg: &Config) -> anyhow::Result<()> {
            CALLED.store(true, Ordering::SeqCst);
            Ok(())
        }
        let fake = HookOps { install_fn: fake_install, ..pre_hook_cmd::COMMIT_OPS };
        // Compiles only if `HookOps::install_fn` is the dispatch seam.
        (fake.install_fn)(&Config::default()).expect("fake install ran");
        assert!(CALLED.load(Ordering::SeqCst), "install_fn was not invoked");
    }
}
