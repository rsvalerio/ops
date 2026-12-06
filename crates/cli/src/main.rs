//! CLI entry point and orchestration for ops.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )
)]
// Tests mutate the process environment and probe processes through libc.
// Production unsafe is not covered: each site carries its own scoped
// `#[expect(unsafe_code)]`.
#![cfg_attr(test, allow(unsafe_code))]

// Force the linker to retain extension crates that only register via linkme
// distributed slices (no other symbols are referenced from the main binary).
#[cfg(feature = "stack-go")]
extern crate ops_about_go;
#[cfg(any(feature = "stack-java-maven", feature = "stack-java-gradle"))]
extern crate ops_about_java;
#[cfg(feature = "stack-node")]
extern crate ops_about_node;
#[cfg(feature = "stack-python")]
extern crate ops_about_python;
#[cfg(feature = "stack-rust")]
extern crate ops_about_rust;
#[cfg(feature = "stack-terraform")]
extern crate ops_about_terraform;
#[cfg(feature = "stack-rust")]
extern crate ops_cargo_toml;
#[cfg(feature = "stack-rust")]
extern crate ops_cargo_update;
extern crate ops_create_review_tasks;
#[cfg(feature = "stack-rust")]
extern crate ops_create_review_tasks_rust;
extern crate ops_git;
#[cfg(feature = "stack-rust")]
extern crate ops_metadata;
#[cfg(feature = "stack-rust")]
extern crate ops_rust_loc;
#[cfg(feature = "coverage")]
extern crate ops_test_coverage;
extern crate ops_text_fixers;
#[cfg(feature = "tokei")]
extern crate ops_tokei;

mod about_cmd;
mod args;
mod backlog_cmd;
mod cargo_check_cmd;
mod clippy_findings_cmd;
mod config_cmd;
mod doc_ids_cmd;
mod dry_run;
mod extension_cmd;
mod help;
mod hook_shared;
mod import_makefile_cmd;
mod init_cmd;
#[cfg(feature = "stack-rust")]
mod init_rust_cmd;
mod lint_actions_cmd;
mod lock_cmd;
mod msrv_cmd;
mod new_command_cmd;
mod pre_hook_cmd;
mod prompt;
mod registry;
mod row;
mod run_cmd;
mod sec_cmd;
mod subcommands;
mod theme_cmd;
mod tty;
mod workspace_check_cmd;

#[cfg(test)]
mod test_utils;
#[cfg(test)]
pub(crate) use test_utils::{canonical_root, CwdGuard};

use clap::FromArgMatches;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use args::{
    expand_backlog_task_shorthand, hide_irrelevant_commands, preprocess_args, Cli, CoreSubcommand,
};
use help::{is_toplevel_help, print_categorized_help};
#[cfg(feature = "stack-rust")]
use subcommands::run_deps;
use subcommands::{
    run_about, run_before_commit, run_before_push, run_check_json, run_check_yaml,
    run_end_of_file_fixer, run_extension, run_theme, run_trailing_whitespace,
};

/// Error sentinel that lets a fallible code path bubble a specific exit
/// code through `anyhow::Error`. Attach it via
/// `anyhow::Error::context(ExitCodeOverride(code))` (or `err.context(...)`)
/// and `main` will surface that code instead of the generic
/// `ExitCode::FAILURE`. Without this, e.g. an `Err(...)` that wants SIGINT
/// semantics (130) or SIGPIPE (141) silently collapses to exit 1, which
/// breaks shell scripts that distinguish cancellation from real failure.
/// Named constant for the SIGINT exit convention so the literal `130` is
/// not repeated at user-cancel call sites.
pub(crate) const SIGINT_EXIT: u8 = 130;

/// The shell's exit code for a death by `signo`: `128 + signo`
/// (130 for SIGINT, 143 for SIGTERM). Shared by the run and lock paths so
/// the convention lives in one place beside [`SIGINT_EXIT`]. The fallback
/// is unreachable for real signals (signo fits u8 and `128 + signo` fits
/// u8 for every defined signal) but keeps the total function.
pub(crate) fn shell_exit_code_for_signal(signo: i32) -> u8 {
    u8::try_from(signo).ok().and_then(|s: u8| s.checked_add(128)).unwrap_or(SIGINT_EXIT)
}

#[derive(Debug)]
pub(crate) struct ExitCodeOverride(pub u8);

impl std::fmt::Display for ExitCodeOverride {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "exit code override: {}", self.0)
    }
}

impl std::error::Error for ExitCodeOverride {}

fn extract_exit_code_override(err: &anyhow::Error) -> Option<u8> {
    // anyhow surfaces context values via `downcast_ref` on the error itself,
    // not via the `chain()` iterator (which only walks `std::error::Error`
    // sources). Check the top-level error first, then walk any nested
    // anyhow::Error sources for completeness.
    if let Some(o) = err.downcast_ref::<ExitCodeOverride>() {
        return Some(o.0);
    }
    err.chain().find_map(|cause| cause.downcast_ref::<ExitCodeOverride>()).map(|o| o.0)
}

fn exit_code_for_error(err: &anyhow::Error) -> ExitCode {
    extract_exit_code_override(err).map_or(ExitCode::FAILURE, ExitCode::from)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            // A cancelled prompt is not a failure: render it as a note and
            // exit SIGINT_EXIT, so a wrapper script can tell "the user backed
            // out" from "the command broke". See `prompt::PromptCancelled`.
            if let Some(cancel) = prompt::cancellation_of(&e) {
                ops_core::ui::note(cancel.to_string());
            } else {
                ops_core::ui::error(format!("{e:#}"));
            }
            exit_code_for_error(&e)
        }
    }
}

fn parse_log_level<W: io::Write>(
    raw: Option<&str>,
    warn: &mut W,
) -> tracing_subscriber::filter::Directive {
    // Treat unset and empty/whitespace-only the same.
    // `OPS_LOG_LEVEL=` (e.g. `${LEVEL:-}` with `LEVEL` unset) maps to
    // `Ok("")`, which would otherwise trip the directive parser and print a
    // spurious "invalid OPS_LOG_LEVEL=''" warning on every CI run. Mirrors
    // the empty-string handling in `env_flag_enabled` (subcommands.rs).
    let Some(v) = raw.filter(|s| !s.trim().is_empty()) else {
        return tracing_subscriber::filter::LevelFilter::INFO.into();
    };
    // Bare `info`/`debug`/etc. is the documented form. Anything else (target
    // directives like `ops=debug`) falls through to Directive parse so we
    // do not narrow accepted syntax.
    if let Ok(level) = v.parse::<tracing_subscriber::filter::LevelFilter>() {
        return level.into();
    }
    match v.parse::<tracing_subscriber::filter::Directive>() {
        Ok(d) => d,
        Err(e) => {
            // The tracing subscriber is not yet registered when init_logging
            // runs, so any tracing::* event is dropped — write directly.
            //
            // The writeln result is intentionally discarded: if stderr is
            // unwritable (closed pipe, broken consumer), the user has already
            // lost the diagnostic channel — propagating the write error up
            // would abort startup over a secondary concern (the log level is
            // still correctly defaulted to INFO below).
            let _ = writeln!(
                warn,
                "ops: warning: invalid OPS_LOG_LEVEL='{v}': {e}; falling back to info"
            );
            tracing_subscriber::filter::LevelFilter::INFO.into()
        }
    }
}

// `"tokei=error"` is a string literal in a directive grammar that accepts
// it; there is no runtime input to report on (docs/clippy.md layer 3).
#[allow(clippy::expect_used)]
fn init_logging() {
    let raw = std::env::var("OPS_LOG_LEVEL").ok();
    let log_level = parse_log_level(raw.as_deref(), &mut io::stderr());
    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(io::stderr))
        .with(
            EnvFilter::from_default_env()
                .add_directive(log_level)
                .add_directive("tokei=error".parse().expect("static directive is valid")),
        )
        .init();
}

fn run() -> anyhow::Result<ExitCode> {
    init_logging();

    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let effective_args = expand_backlog_task_shorthand(preprocess_args(args));

    // Load config early so stack detection and help output can use it.
    //
    // A malformed `.ops.toml` previously degraded silently to
    // `Config::default()`, hiding the real cause behind downstream
    // "unknown command" errors. The shared helper logs to `tracing::warn!`
    // *and* surfaces a user-visible note so `ops --help` / `ops init` still
    // work without hiding the parse diagnostic.
    //
    // Wrap the loaded config in an Arc once at the top-level entry so
    // `dispatch` and the run-path (build_runner →
    // CommandRunner::from_arc_config) can share one allocation. Eliminates
    // the per-invocation deep clone in build_runner.
    // Capture the workspace root at the CLI boundary so the config loader
    // is not implicitly coupled to the live process cwd.
    let cwd = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            ops_core::ui::error(format!("could not determine working directory: {e}"));
            return Ok(ExitCode::FAILURE);
        }
    };
    let early_config: std::sync::Arc<ops_core::config::Config> =
        std::sync::Arc::new(ops_core::config::load_config_or_default_at(&cwd, "early"));
    let detected_stack = ops_core::stack::Stack::resolve(early_config.stack.as_deref(), &cwd);

    // The process-wide cached tree (see `args::command_tree`) covers the
    // derive walk once; cheap `clap::Command::clone` covers the rare case
    // where both `run()` and `dispatch()` need a consumed copy (parse path
    // followed by a `None`-subcommand help render).
    let built_cmd = hide_irrelevant_commands(crate::args::command_tree().clone(), detected_stack);

    // If the user asked for top-level help (`ops -h` / `ops --help`), show
    // help with dynamic commands included and exit.  We intercept before clap
    // parsing because dynamic subcommands cannot be registered at parse time
    // (they would shadow the `External` catch-all).
    if is_toplevel_help(&effective_args) {
        let long = effective_args.iter().any(|a| a == "--help");
        print_categorized_help(built_cmd, &early_config, detected_stack, long);
        return Ok(ExitCode::SUCCESS);
    }

    let parse_cmd = built_cmd.clone();
    let mut matches = parse_cmd.get_matches_from(effective_args);
    let cli = Cli::from_arg_matches_mut(&mut matches).unwrap_or_else(|e: clap::Error| e.exit());
    // `--raw` promises no ops output of its own, so the shadowing warning
    // waits for the parsed flag.
    if !cli.raw {
        args::warn_shadowed_config_commands(&early_config);
    }

    dispatch(cli, &early_config, detected_stack, built_cmd)
}

fn dispatch(
    cli: Cli,
    early_config: &std::sync::Arc<ops_core::config::Config>,
    detected_stack: Option<ops_core::stack::Stack>,
    built_cmd: clap::Command,
) -> anyhow::Result<ExitCode> {
    // The same Config loaded once in `run()` is threaded
    // through every handler so a single CLI invocation reads `.ops.toml`
    // exactly once. Previously dispatch -> handler -> `load_config_and_cwd`
    // re-loaded the file with a stricter (hard-error) policy than the
    // early `load_config_or_default("early")`, so a malformed manifest
    // could succeed `--help` and bail later in the same run.
    //
    // A builtin that cannot preview refuses the global `--dry-run` here,
    // before it writes or spawns anything.
    if let Some(sub) = &cli.subcommand {
        dry_run::refuse_unpreviewable(sub, cli.dry_run)?;
    }
    match cli.subcommand {
        Some(CoreSubcommand::Init(args)) => return run_init(&args, early_config),
        Some(CoreSubcommand::Config { action }) => return config_cmd::run_config(&cwd()?, &action),
        Some(CoreSubcommand::Theme { action }) => run_theme(early_config, action)?,
        Some(CoreSubcommand::Backlog { action }) => {
            let cwd = cwd()?;
            backlog_cmd::run_backlog(&cwd, early_config, action, cli.dry_run)?;
        }
        Some(CoreSubcommand::Lock(args)) => return run_lock(args),
        Some(CoreSubcommand::Extension { action }) => run_extension(early_config, action)?,
        Some(CoreSubcommand::NewCommand) => new_command_cmd::run_new_command(&cwd()?)?,
        Some(CoreSubcommand::ImportMakefile { file }) => {
            let cwd = cwd()?;
            // Forward the exit code: Esc at the picker is a user cancel
            // surfaced as SIGINT_EXIT (130), not a hard error.
            return import_makefile_cmd::run_import_makefile(&cwd, file);
        }
        Some(CoreSubcommand::RunBeforeCommit { changed_only, action }) => {
            return run_before_commit(early_config, action, changed_only, cli.dry_run)
        }
        Some(CoreSubcommand::RunBeforePush { action }) => {
            return run_before_push(early_config, action, cli.dry_run);
        }
        Some(CoreSubcommand::About { refresh, action }) => {
            run_about(early_config, refresh, action)?;
        }
        #[cfg(feature = "stack-rust")]
        Some(CoreSubcommand::Deps { refresh, check }) => {
            run_deps(early_config, refresh, check)?;
        }
        #[cfg(feature = "stack-terraform")]
        Some(CoreSubcommand::Plans(opts)) => return ops_tfplan::run_plan_pipeline(&opts),
        Some(CoreSubcommand::TrailingWhitespace { tracked, check }) => {
            return run_trailing_whitespace(tracked, check);
        }
        Some(CoreSubcommand::EndOfFileFixer { tracked, check }) => {
            return run_end_of_file_fixer(tracked, check);
        }
        Some(CoreSubcommand::CheckJson { tracked, allow_json5 }) => {
            return run_check_json(tracked, allow_json5);
        }
        Some(CoreSubcommand::CheckYaml { tracked }) => {
            return run_check_yaml(tracked);
        }
        Some(
            sub @ (CoreSubcommand::Sec { .. }
            | CoreSubcommand::ClippyFindings(_)
            | CoreSubcommand::Msrv { .. }
            | CoreSubcommand::Foundation
            | CoreSubcommand::ReleaseCheck
            | CoreSubcommand::Semver
            | CoreSubcommand::FeatureMatrix
            | CoreSubcommand::DocIds
            | CoreSubcommand::CheckWorkspaces
            | CoreSubcommand::LintActions { .. }),
        ) => return run_check(sub, early_config, cli.dry_run),
        Some(CoreSubcommand::Explain(args)) => {
            return run_cmd::run_explain(std::sync::Arc::clone(early_config), &args);
        }
        Some(CoreSubcommand::External(args)) => {
            return run_cmd::run_external_command(
                std::sync::Arc::clone(early_config),
                &args,
                run_cmd::RunOptions {
                    dry_run: cli.dry_run,
                    verbose: cli.verbose,
                    tap: cli.tap,
                    junit: cli.junit,
                    raw: cli.raw,
                    ..Default::default()
                },
            )
        }
        None => {
            // Reuse the pre-built command tree from `run()` instead of
            // re-walking the clap derive metadata.
            print_categorized_help(built_cmd, early_config, detected_stack, false);
        }
    }

    Ok(ExitCode::SUCCESS)
}

/// `ops lock`: dispatch to status / break, or run the command under the
/// named lock and forward its exit code.
/// `ops init`: `.ops.toml` by default, the Rust foundation under `--rust`.
fn run_init(args: &args::InitArgs, config: &ops_core::config::Config) -> anyhow::Result<ExitCode> {
    #[cfg(feature = "stack-rust")]
    if args.rust {
        return init_rust_cmd::run_init_rust(
            init_rust_cmd::InitRust {
                force: args.force,
                check: args.check,
                release: args.release,
                service: args.service.then(|| ops_rust_foundation::ServiceOptions {
                    port: args.port.unwrap_or(ops_rust_foundation::DEFAULT_PORT),
                }),
            },
            config,
        );
    }
    #[cfg(not(feature = "stack-rust"))]
    let _ = config;
    let sections =
        ops_core::config::InitSections::from_flags(args.output, args.themes, args.commands);
    init_cmd::run_init(args.force, &sections)?;
    Ok(ExitCode::SUCCESS)
}

/// The built-in checks: each reads the tree and reports through its exit code.
fn run_check(
    sub: CoreSubcommand,
    config: &ops_core::config::Config,
    dry_run: bool,
) -> anyhow::Result<ExitCode> {
    match sub {
        CoreSubcommand::Sec { skip, force, no_default_skips, no_dev_deps, repo } => {
            let overrides = sec_cmd::SecOverrides {
                skip: skip.iter().map(|s| s.to_scan()).collect(),
                force: force.iter().map(|s| s.to_scan()).collect(),
                no_default_skips,
                no_dev_deps,
                repo,
            };
            sec_cmd::run_sec(&cwd()?, dry_run, &overrides)
        }
        CoreSubcommand::ClippyFindings(args) => run_clippy_findings(args, dry_run),
        CoreSubcommand::Msrv { install } => msrv_cmd::run_msrv(&cwd()?, install, dry_run),
        CoreSubcommand::Foundation => run_foundation(config),
        CoreSubcommand::ReleaseCheck => run_release_check(config),
        CoreSubcommand::Semver => {
            cargo_check_cmd::run_cargo_check(&cargo_check_cmd::SEMVER, &cwd()?, dry_run)
        }
        CoreSubcommand::FeatureMatrix => {
            cargo_check_cmd::run_cargo_check(&cargo_check_cmd::FEATURE_MATRIX, &cwd()?, dry_run)
        }
        CoreSubcommand::DocIds => doc_ids_cmd::run_doc_ids(&cwd()?, &mut std::io::stdout().lock()),
        CoreSubcommand::CheckWorkspaces => workspace_check_cmd::run_workspace_check(
            &cwd()?,
            &config.cargo,
            &mut std::io::stdout().lock(),
        ),
        CoreSubcommand::LintActions { mut allow } => {
            allow.extend(config.lint_actions.allow.iter().cloned());
            lint_actions_cmd::run_lint_actions(&cwd()?, &allow)
        }
        other => anyhow::bail!("not a built-in check: {other:?}"),
    }
}

/// `ops foundation`: `ops init --rust --check` under a name composites can list.
#[cfg(feature = "stack-rust")]
fn run_foundation(config: &ops_core::config::Config) -> anyhow::Result<ExitCode> {
    init_rust_cmd::run_init_rust(
        init_rust_cmd::InitRust { force: false, check: true, release: false, service: None },
        config,
    )
}

/// `ops release-check`: the static release rules, under `[foundation.waivers]`.
#[cfg(feature = "stack-rust")]
fn run_release_check(config: &ops_core::config::Config) -> anyhow::Result<ExitCode> {
    init_rust_cmd::run_release_check(config)
}

/// The templates are compiled in with `stack-rust`. The subcommand stays so a
/// composite naming the builtin gets this error rather than an unknown command
/// that would re-invoke itself.
#[cfg(not(feature = "stack-rust"))]
fn run_foundation(_config: &ops_core::config::Config) -> anyhow::Result<ExitCode> {
    anyhow::bail!("`ops foundation` needs an ops built with the stack-rust feature")
}

#[cfg(not(feature = "stack-rust"))]
fn run_release_check(_config: &ops_core::config::Config) -> anyhow::Result<ExitCode> {
    anyhow::bail!("`ops release-check` needs an ops built with the stack-rust feature")
}

fn run_clippy_findings(args: args::ClippyFindingsArgs, dry_run: bool) -> anyhow::Result<ExitCode> {
    let opts = clippy_findings_cmd::SurveyOptions::from_flags(
        args.no_locked,
        args.no_all_features,
        args.no_default_features,
        args.features,
    );
    let schema = clippy_findings_cmd::SchemaVersion::from_number(args.schema_version)
        .ok_or_else(|| anyhow::anyhow!("unsupported --schema-version {}", args.schema_version))?;
    clippy_findings_cmd::run_clippy_findings(&cwd()?, &opts, schema, &args.lint_flags, dry_run)
}

fn run_lock(args: args::LockArgs) -> anyhow::Result<ExitCode> {
    let cwd = cwd()?;
    match args.action {
        Some(args::LockAction::Status { name }) => {
            let dir = lock_cmd::locks_dir(&cwd)?;
            lock_cmd::status_to(&dir, name.as_deref(), &mut io::stdout())?;
            Ok(ExitCode::SUCCESS)
        }
        Some(args::LockAction::Break { name }) => {
            let dir = lock_cmd::locks_dir(&cwd)?;
            lock_cmd::break_to(&dir, &name, &mut io::stdout())?;
            Ok(ExitCode::SUCCESS)
        }
        None => {
            // clap enforces `name` when no subcommand is given.
            let name = args.name.unwrap_or_default();
            lock_cmd::run_locked(
                &cwd,
                &name,
                &args.command,
                args.timeout.map(std::time::Duration::from_secs),
            )
        }
    }
}

/// CLI-level cwd lookup. The pre-resolved `Config` is threaded by the
/// caller — we only need the current directory at the handler boundary.
///
/// Attach an anyhow context so a failing `current_dir()`
/// (deleted cwd, permission denied on a parent component, very long path)
/// surfaces with the operation name rather than a bare
/// `No such file or directory (os error 2)`. This helper is routed through
/// by every CLI subcommand that needs cwd, so the context applies workspace-
/// wide.
pub(crate) fn cwd() -> anyhow::Result<PathBuf> {
    use anyhow::Context as _;
    std::env::current_dir().context("failed to read current working directory")
}

#[cfg(test)]
mod cwd_tests {
    use super::cwd;

    /// When `std::env::current_dir()` fails, the error surfaced to the
    /// user must carry the `failed to read current working directory`
    /// context rather than a bare `No such file or directory (os error 2)`.
    /// Reproduce a failing `current_dir()` by cwd'ing into a tempdir and
    /// removing it from under ourselves. Linux/macOS only — Windows does
    /// not let you remove the active cwd, so the failure mode does not
    /// exist in this form.
    #[cfg(unix)]
    #[test]
    fn cwd_attaches_context_when_current_dir_fails() {
        // Acquire the process-wide CWD mutex via CwdGuard so this test does
        // not race with other CWD-dependent tests; the guard's drop restores
        // a valid cwd even though we delete the tempdir mid-test.
        let dir = tempfile::tempdir().expect("tempdir");
        let _guard = crate::CwdGuard::new(dir.path()).expect("CwdGuard");
        std::fs::remove_dir(dir.path()).expect("remove cwd");

        let err = cwd().expect_err("current_dir() must fail when cwd is gone");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("failed to read current working directory"),
            "error must carry the cwd context, got: {msg}"
        );
    }
}

#[cfg(test)]
mod exit_code_tests {
    use super::{extract_exit_code_override, ExitCodeOverride};

    #[test]
    fn override_surfaces_specific_code() {
        let err = anyhow::anyhow!("cancelled").context(ExitCodeOverride(130));
        assert_eq!(extract_exit_code_override(&err), Some(130));
    }

    #[test]
    fn no_override_returns_none() {
        let err = anyhow::anyhow!("boom");
        assert_eq!(extract_exit_code_override(&err), None);
    }

    #[test]
    fn override_works_through_nested_context() {
        let err =
            anyhow::anyhow!("io").context(ExitCodeOverride(141)).context("while writing output");
        assert_eq!(extract_exit_code_override(&err), Some(141));
    }
}

#[cfg(test)]
mod log_level_tests {
    use super::parse_log_level;

    #[test]
    fn invalid_value_writes_visible_warning() {
        let mut buf: Vec<u8> = Vec::new();
        let bad = "!!not-a-level!!";
        let _ = parse_log_level(Some(bad), &mut buf);
        let out = String::from_utf8(buf).unwrap();
        assert!(out.contains("invalid OPS_LOG_LEVEL"), "got: {out}");
        assert!(out.contains(bad), "should include offending value: {out}");
    }

    #[test]
    fn valid_value_writes_nothing() {
        let mut buf: Vec<u8> = Vec::new();
        let _ = parse_log_level(Some("debug"), &mut buf);
        assert!(buf.is_empty(), "no warning for valid level");
    }

    #[test]
    fn unset_writes_nothing() {
        let mut buf: Vec<u8> = Vec::new();
        let _ = parse_log_level(None, &mut buf);
        assert!(buf.is_empty(), "no warning when unset");
    }

    /// `OPS_LOG_LEVEL=` (set to empty) and
    /// `OPS_LOG_LEVEL="   "` (whitespace only) must be treated the same as
    /// unset. Without this, a CI matrix that uses `${LEVEL:-}` prints
    /// `ops: warning: invalid OPS_LOG_LEVEL=''` on every invocation, drowning
    /// real typos in the same channel.
    #[test]
    fn empty_string_writes_nothing() {
        let mut buf: Vec<u8> = Vec::new();
        let _ = parse_log_level(Some(""), &mut buf);
        assert!(buf.is_empty(), "no warning for empty OPS_LOG_LEVEL, got: {buf:?}");
    }

    #[test]
    fn whitespace_only_writes_nothing() {
        let mut buf: Vec<u8> = Vec::new();
        let _ = parse_log_level(Some("   "), &mut buf);
        assert!(buf.is_empty(), "no warning for whitespace-only OPS_LOG_LEVEL, got: {buf:?}");
    }

    #[test]
    fn empty_and_whitespace_return_info_default() {
        for v in [Some(""), Some("   "), Some("\t\n"), None] {
            let mut buf: Vec<u8> = Vec::new();
            let directive = parse_log_level(v, &mut buf);
            let s = format!("{directive}");
            assert!(s.contains("info"), "{v:?} must yield INFO default, got: {s}");
        }
    }

    #[test]
    fn failed_write_still_returns_info_fallback() {
        struct FailingWriter;
        impl std::io::Write for FailingWriter {
            fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "broken"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "broken"))
            }
        }
        let directive = parse_log_level(Some("!!bad!!"), &mut FailingWriter);
        // The returned directive should still be the INFO fallback despite
        // the writeln failure — the swallow is documented and intentional.
        let s = format!("{directive}");
        assert!(s.contains("info"), "expected INFO fallback directive, got: {s}");
    }
}
