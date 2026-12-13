//! Command resolution, execution, dry-run preview, and display helpers.

mod dry_run;
mod explain;
mod plan;
#[cfg(test)]
mod tests;
mod tools;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ops_runner::command::StepResult;
use ops_runner::display::{DisplayOptions, ProgressDisplay};
use ops_runner::terminal::EchoGuard;

use crate::registry::{as_ext_refs, builtin_extensions, register_extension_commands};
use crate::{shell_exit_code_for_signal, ExitCodeOverride};

use dry_run::run_command_dry_run;
use plan::{build_display_map, log_step_results, plans_for_names, NamePlan};

/// Options for a top-level `run` invocation: named fields rather than
/// positional bools a call site could swap.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    pub dry_run: bool,
    pub verbose: bool,
    pub tap: Option<PathBuf>,
    /// `--junit <file>` `JUnit` XML report of the run's steps.
    pub junit: Option<PathBuf>,
    pub raw: bool,
    /// cwd-escape policy for the runner. Hook entry points set `Deny` so a landed
    /// `.ops.toml` cannot escape the workspace on the next commit.
    pub cwd_escape_policy: ops_runner::command::CwdEscapePolicy,
}

pub fn run_external_command(
    config: std::sync::Arc<ops_core::config::Config>,
    args: &[OsString],
    opts: RunOptions,
) -> anyhow::Result<ExitCode> {
    // Report non-UTF-8 argv entries instead of dropping them.
    let mut names: Vec<&str> = Vec::with_capacity(args.len());
    // `Debug` escapes the non-UTF-8 bytes this error reports.
    #[allow(clippy::unnecessary_debug_formatting)]
    for a in args {
        match a.to_str() {
            Some(s) => names.push(s),
            None => anyhow::bail!(
                "command name contains non-UTF-8 bytes: {a:?} — ops command names must be UTF-8"
            ),
        }
    }
    if names.is_empty() {
        anyhow::bail!("missing command name");
    }
    run_commands(config, &names, opts)
}

/// `ops explain <cmd>... [--json]`: resolve each name exactly as
/// `ops <cmd>...` would and print the plan. No step is ever executed.
///
/// # Errors
///
/// An unknown, cyclic or conflicting command, a step whose fields do not
/// expand, or a failed write to stdout.
pub fn run_explain(
    config: std::sync::Arc<ops_core::config::Config>,
    args: &crate::args::ExplainArgs,
) -> anyhow::Result<ExitCode> {
    let output = ExplainOutput::from_flags(args.json, args.tool_versions);
    run_explain_to(config, &args.commands, output, &mut std::io::stdout())
}

/// What `ops explain` prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExplainOutput {
    /// The human-readable plan.
    Text,
    /// The versioned JSON document. Spawns nothing.
    Json,
    /// The JSON document with each tool's `installedVersion` (`--tool-versions`).
    JsonWithToolVersions,
}

impl ExplainOutput {
    /// clap rejects `--tool-versions` without `--json`.
    const fn from_flags(json: bool, tool_versions: bool) -> Self {
        match (json, tool_versions) {
            (false, _) => Self::Text,
            (true, false) => Self::Json,
            (true, true) => Self::JsonWithToolVersions,
        }
    }
}

fn run_explain_to(
    config: std::sync::Arc<ops_core::config::Config>,
    names: &[String],
    output: ExplainOutput,
    w: &mut dyn std::io::Write,
) -> anyhow::Result<ExitCode> {
    let runner = build_runner(config, ops_runner::command::CwdEscapePolicy::WarnAndAllow)?;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let plans = plans_for_names(&runner, &names)?;
    match output {
        ExplainOutput::Text => explain::write_text(&runner, &plans, w)?,
        ExplainOutput::Json => explain::write_json(&runner, &plans, None, w)?,
        ExplainOutput::JsonWithToolVersions => {
            explain::write_json(&runner, &plans, Some(&tools::installed_version), w)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Shares the `Arc<Config>` from `main` rather than deep-cloning it.
fn build_runner(
    config: std::sync::Arc<ops_core::config::Config>,
    cwd_escape_policy: ops_runner::command::CwdEscapePolicy,
) -> anyhow::Result<ops_runner::command::CommandRunner> {
    let cwd = crate::cwd()?;
    let mut runner = ops_runner::command::CommandRunner::from_arc_config(config, cwd);
    runner.set_cwd_escape_policy(cwd_escape_policy);
    setup_extensions(&mut runner)?;
    Ok(runner)
}

/// Create a tokio Runtime, run the async closure on it, and return the result.
/// The context ties EMFILE/ENOMEM startup failures back to the `ops` run.
fn run_with_runtime<F, T>(f: F) -> anyhow::Result<T>
where
    F: std::future::Future<Output = anyhow::Result<T>>,
{
    // Paths that have not analysed the plan keep the multi-thread runtime;
    // callers that proved the plan sequential pass `Sequential`.
    run_with_runtime_kind(RuntimeKind::MultiThread, f)
}

/// Which runtime flavour the run path needs. Sequential runs skip the
/// worker pool's startup cost; the parallel path needs `MultiThread`.
#[derive(Clone, Copy)]
enum RuntimeKind {
    Sequential,
    MultiThread,
}

fn run_with_runtime_kind<F, T>(kind: RuntimeKind, f: F) -> anyhow::Result<T>
where
    F: std::future::Future<Output = anyhow::Result<T>>,
{
    use anyhow::Context as _;
    let rt = match kind {
        RuntimeKind::Sequential => {
            tokio::runtime::Builder::new_current_thread().enable_all().build()
        }
        RuntimeKind::MultiThread => tokio::runtime::Runtime::new(),
    };
    rt.context("failed to start tokio runtime for command execution")?.block_on(f)
}

fn run_commands(
    config: std::sync::Arc<ops_core::config::Config>,
    names: &[&str],
    opts: RunOptions,
) -> anyhow::Result<ExitCode> {
    let RunOptions { dry_run, verbose, tap, junit, raw, cwd_escape_policy } = opts;
    let runner = build_runner(config, cwd_escape_policy)?;

    // A command's own `raw = true` makes the whole invocation raw, as `--raw` does.
    let config_raw = names.iter().any(|n| command_tree_is_raw(&runner, n));
    if config_raw && !raw {
        tracing::debug!(
            "raw mode forced by a command's `raw = true`; the progress display, --tap and --junit are bypassed"
        );
    }

    if dry_run {
        // A preview ignores --raw/--tap/--verbose; say so. Keyed off the CLI flag
        // only: a config `raw = true` was not typed, so there is nothing to warn about.
        emit_dry_run_warnings(raw, tap.is_some(), verbose);
        if junit.is_some() {
            tracing::warn!(
                "--junit is ignored under --dry-run; the dry-run preview never executes children, \
                 so no JUnit report will be written"
            );
        }
        for name in names {
            // The per-command `ExitCode` is always `SUCCESS` here.
            let _ = run_command_dry_run(&runner, name)?;
        }
        return Ok(ExitCode::SUCCESS);
    }

    let raw = raw || config_raw;

    let plans = plans_for_names(&runner, names)?;

    let results = if raw {
        run_commands_raw(&runner, &plans, tap.as_deref(), junit.is_some(), verbose)?
    } else {
        run_commands_with_display(&runner, &plans, tap.as_deref(), junit, verbose)?
    };
    Ok(summarize(&results))
}

/// Visit every command spec reachable from `name` through composite
/// children, cycle-safe; `visit` returns `Break` to stop early.
fn walk_command_tree(
    runner: &ops_runner::command::CommandRunner,
    name: &str,
    mut visit: impl FnMut(&ops_core::config::CommandSpec) -> std::ops::ControlFlow<()>,
) {
    let mut visited: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut stack: Vec<&str> = vec![name];
    while let Some(current) = stack.pop() {
        if !visited.insert(current) {
            continue;
        }
        let Some(spec) = runner.resolve(current) else { continue };
        let children = match spec {
            ops_core::config::CommandSpec::Composite(c) => Some(&c.commands),
            _ => None,
        };
        if visit(spec).is_break() {
            return;
        }
        if let Some(children) = children {
            for child in children {
                if !visited.contains(child.as_str()) {
                    stack.push(child.as_str());
                }
            }
        }
    }
}

/// Whether `name` or any command in its composite tree sets `raw = true`.
/// Walks the tree, not the expanded plan: raw mode is decided before planning.
fn command_tree_is_raw(runner: &ops_runner::command::CommandRunner, name: &str) -> bool {
    let mut raw = false;
    walk_command_tree(runner, name, |spec| {
        if spec.raw() {
            raw = true;
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    });
    raw
}

/// Run each named command as its own plan, one after another.
///
/// Scheduling flags are per-name and never merged. A failed plan whose
/// effective `fail_fast` is true stops the names after it, the same rule as
/// steps inside one plan.
// `on_event` holds non-`Send` `indicatif` state (docs/clippy.md layer 3).
#[allow(clippy::future_not_send)]
async fn run_name_plans(
    runner: &ops_runner::command::CommandRunner,
    plans: &[NamePlan],
    raw: bool,
    on_event: &mut impl FnMut(ops_runner::command::RunnerEvent),
) -> Vec<StepResult> {
    for plan in plans {
        tracing::debug!(
            name = %plan.name,
            steps = plan.plan.leaf_ids().len(),
            any_parallel = plan.plan.any_parallel(),
            fail_fast = plan.plan.effective_fail_fast(),
            "running named command plan"
        );
    }
    runner.run_named_plans(plans.iter().map(|p| &p.plan), raw, on_event).await
}

/// One display lifecycle for the whole named sequence: each stage's own
/// `PlanStarted` / `RunFinished` are dropped and one outer pair is emitted, so
/// the display and its summary see a single run.
// `on_event` holds non-`Send` `indicatif` state (docs/clippy.md layer 3).
#[allow(clippy::future_not_send)]
async fn run_named_sequence_lifecycle(
    runner: &ops_runner::command::CommandRunner,
    plans: &[NamePlan],
    on_event: &mut impl FnMut(ops_runner::command::RunnerEvent),
) -> Vec<StepResult> {
    // Rows, not leaves — a matrix leaf renders one row per cell.
    let leaf_ids: Vec<ops_core::config::CommandId> =
        plans.iter().flat_map(|p| p.plan.leaf_ids()).collect();
    let command_ids = runner.row_ids(&leaf_ids);
    let start = std::time::Instant::now();
    on_event(ops_runner::command::RunnerEvent::PlanStarted { command_ids });
    let results = run_name_plans(runner, plans, false, &mut |event| match event {
        // The outer bookends above replace the per-stage pair.
        ops_runner::command::RunnerEvent::PlanStarted { .. }
        | ops_runner::command::RunnerEvent::RunFinished { .. } => {}
        _ => on_event(event),
    })
    .await;
    let success = results.iter().all(|r| r.success);
    on_event(ops_runner::command::RunnerEvent::RunFinished {
        duration_secs: start.elapsed().as_secs_f64(),
        success,
    });
    results
}

fn run_commands_raw(
    runner: &ops_runner::command::CommandRunner,
    plans: &[NamePlan],
    tap: Option<&Path>,
    has_junit: bool,
    verbose: bool,
) -> anyhow::Result<Vec<StepResult>> {
    emit_raw_warnings(RawFlagConflicts {
        any_parallel: plans.iter().any(|p| p.plan.any_parallel()),
        has_tap: tap.is_some(),
        has_junit,
        verbose,
    });
    // Raw mode has no EchoGuard, but SIGTERM must still cancel the plan: unlike
    // Ctrl-C it does not reach raw children through the tty.
    let outcome = run_with_runtime(async {
        Ok(run_until_signal(run_name_plans(runner, plans, true, &mut |_| {})).await)
    })?;
    match outcome {
        PlanOutcome::Completed(results) => {
            log_step_results(&results);
            Ok(results)
        }
        PlanOutcome::Interrupted(signo) => Err(interrupted_error(signo)),
    }
}

/// Messages for `--dry-run` combined with flags a preview ignores; returned
/// rather than logged so tests can assert them.
fn dry_run_overrides_messages(raw: bool, has_tap: bool, verbose: bool) -> Vec<&'static str> {
    let mut msgs = Vec::new();
    if raw {
        msgs.push(
            "--raw is ignored under --dry-run; the dry-run preview never executes children, \
             so raw-mode stdio inheritance is not exercised",
        );
    }
    if has_tap {
        msgs.push(
            "--tap is ignored under --dry-run; the dry-run preview never executes children, \
             so no tap file will be written",
        );
    }
    // Dry-run spawns nothing, so `--verbose` has no stderr to show.
    if verbose {
        msgs.push(
            "--verbose is ignored under --dry-run; the dry-run preview never executes children, \
             so there is no stderr tail to enhance",
        );
    }
    msgs
}

fn emit_dry_run_warnings(raw: bool, has_tap: bool, verbose: bool) {
    for m in dry_run_overrides_messages(raw, has_tap, verbose) {
        tracing::warn!("{m}");
    }
}

/// The flag combinations raw mode can contradict.
#[derive(Debug, Clone, Copy, Default)]
struct RawFlagConflicts {
    any_parallel: bool,
    has_tap: bool,
    has_junit: bool,
    verbose: bool,
}

/// Warnings for raw mode (`--raw`, or a command's `raw = true`) combined with
/// incompatible flags. `--junit` needs this as well as clap's `conflicts_with`,
/// which cannot see a config `raw = true`.
fn emit_raw_warnings(c: RawFlagConflicts) {
    if c.any_parallel {
        tracing::warn!("--raw forces sequential execution; composite `parallel = true` is ignored");
    }
    // Child stdio is inherited, so there is no stream to tap.
    if c.has_tap {
        tracing::warn!(
            "--tap is ignored under --raw because raw mode inherits child stdio; no tap file will be written"
        );
    }
    if c.has_junit {
        tracing::warn!(
            "--junit is ignored under --raw because raw mode inherits child stdio; no JUnit report will be written"
        );
    }
    // Raw mode never buffers stderr, so `-v` has nothing to act on.
    if c.verbose {
        tracing::warn!(
            "--verbose is ignored under --raw because raw mode inherits child stdio directly; \
             there is no buffered stderr tail to expand"
        );
    }
}

/// Outcome of a plan raced against the shutdown signals.
enum PlanOutcome<T> {
    Completed(T),
    /// The run was cut short by `signo`; the plan future has been dropped.
    Interrupted(i32),
}

/// Run `plan` until it finishes or the process is asked to stop.
///
/// The runner's cleanup (`EchoGuard`, child process-group kill) is `Drop`-based
/// and a signal death skips `Drop`; racing the plan against SIGINT/SIGTERM drops
/// the plan future instead, and the caller exits `128 + signo`.
async fn run_until_signal<F, T>(plan: F) -> PlanOutcome<T>
where
    F: std::future::Future<Output = T>,
{
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        // If registration fails, fall back to simply awaiting the plan.
        let handlers = signal(SignalKind::terminate()).and_then(|term| {
            let int = signal(SignalKind::interrupt())?;
            Ok((term, int))
        });
        let (mut term, mut interrupt) = match handlers {
            Ok(h) => h,
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    "could not install the SIGTERM/SIGINT shutdown handler; \
                     children will not be cleaned up if this run is signalled"
                );
                return PlanOutcome::Completed(plan.await);
            }
        };
        // Restore inside the arms: `select!` drops the losing plan future only once
        // the whole expression finishes.
        tokio::select! {
            value = plan => PlanOutcome::Completed(value),
            _ = term.recv() => {
                restore_default_shutdown_dispositions();
                PlanOutcome::Interrupted(SIGTERM_SIGNO)
            }
            _ = interrupt.recv() => {
                restore_default_shutdown_dispositions();
                PlanOutcome::Interrupted(SIGINT_SIGNO)
            }
        }
    }
    #[cfg(not(unix))]
    {
        PlanOutcome::Completed(plan.await)
    }
}

/// Restore the kernel's default disposition for `SIGINT` / `SIGTERM`.
///
/// So a second signal exits hard while teardown is slow instead of feeding a
/// stream nobody reads. That death skips `EchoGuard`'s `Drop`, so the terminal
/// may keep `ECHO` cleared.
#[cfg(unix)]
#[expect(unsafe_code, reason = "libc::signal FFI; see the SAFETY comment")]
fn restore_default_shutdown_dispositions() {
    // SAFETY: `signal(2)` with `SIG_DFL` only resets this process's disposition
    // for two signals and dereferences nothing; the old handler is never reinstalled.
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_DFL);
        libc::signal(libc::SIGTERM, libc::SIG_DFL);
    }
}

/// POSIX signal numbers the `128 + signo` exit code is derived from.
#[cfg(unix)]
const SIGINT_SIGNO: i32 = 2;
#[cfg(unix)]
const SIGTERM_SIGNO: i32 = 15;

/// Turn an interrupted run into the error `main` renders, carrying the
/// `128 + signo` exit code via [`ExitCodeOverride`].
fn interrupted_error(signo: i32) -> anyhow::Error {
    anyhow::anyhow!("run interrupted by signal {signo}; in-flight commands were cancelled")
        .context(ExitCodeOverride(shell_exit_code_for_signal(signo)))
}

fn run_commands_with_display(
    runner: &ops_runner::command::CommandRunner,
    plans: &[NamePlan],
    tap: Option<&Path>,
    junit: Option<PathBuf>,
    verbose: bool,
) -> anyhow::Result<Vec<StepResult>> {
    // One display for every name's steps: the map covers all leaves of all plans.
    let all_leaf_ids: Vec<ops_core::config::CommandId> =
        plans.iter().flat_map(|p| p.plan.leaf_ids()).collect();
    // A matrix cell's row id is its label (`name [key=value]`), which
    // `display_cmd_for` falls back to since no command has that name.
    let display_map = build_display_map(runner, &runner.row_ids(&all_leaf_ids));
    let mut display = ProgressDisplay::new(
        DisplayOptions::new(
            runner.output_config(),
            display_map,
            &runner.config().themes,
            tap.map(PathBuf::from),
            verbose,
        )
        .with_junit(junit),
    )?;

    let echo_guard = EchoGuard::disable_echo();
    // Worker threads only pay off for a parallel stage with >= 2 leaves.
    let kind = if plans.iter().any(|p| p.plan.needs_worker_threads()) {
        RuntimeKind::MultiThread
    } else {
        RuntimeKind::Sequential
    };
    // Inside the signal race, so a signal drops the plan and its process-group teardown runs.
    let outcome = run_with_runtime_kind(kind, async {
        Ok(run_until_signal(run_named_sequence_lifecycle(runner, plans, &mut |event| {
            display.handle_event(event);
        }))
        .await)
    })?;
    // Restore the terminal on *both* paths — on the signal path this is the
    // destructor that would otherwise never have run.
    drop(echo_guard);
    match outcome {
        PlanOutcome::Completed(results) => {
            log_step_results(&results);
            Ok(results)
        }
        PlanOutcome::Interrupted(signo) => Err(interrupted_error(signo)),
    }
}

fn summarize(results: &[StepResult]) -> ExitCode {
    if results.iter().all(|r| r.success) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn setup_extensions(runner: &mut ops_runner::command::CommandRunner) -> anyhow::Result<()> {
    let exts = builtin_extensions(runner.config(), runner.working_directory())?;
    let ext_refs = as_ext_refs(&exts);
    let mut cmd_registry = ops_extension::CommandRegistry::new();
    register_extension_commands(&ext_refs, &mut cmd_registry);
    runner.register_commands(cmd_registry);
    let mut data_registry = ops_extension::DataRegistry::new();
    crate::registry::register_extension_data_providers(&ext_refs, &mut data_registry);
    runner.register_data_providers(data_registry);
    Ok(())
}

/// Delegates to `run_commands` with a one-element slice.
#[cfg(test)]
fn run_command(
    config: std::sync::Arc<ops_core::config::Config>,
    name: &str,
    opts: RunOptions,
) -> anyhow::Result<ExitCode> {
    run_commands(config, &[name], opts)
}

/// Lets the raw-mode parallel-warning tests exercise the single-leaf path.
#[cfg(test)]
fn run_command_raw(
    runner: &ops_runner::command::CommandRunner,
    name: &str,
    has_tap: bool,
    verbose: bool,
) -> anyhow::Result<bool> {
    emit_raw_warnings(RawFlagConflicts {
        any_parallel: composite_tree_has_parallel(runner, name),
        has_tap,
        verbose,
        ..RawFlagConflicts::default()
    });
    let results: Vec<StepResult> = run_with_runtime(async { runner.run_raw(name).await })?;
    log_step_results(&results);
    Ok(results.iter().all(|r| r.success))
}

#[cfg(test)]
pub fn composite_tree_has_parallel(
    runner: &ops_runner::command::CommandRunner,
    name: &str,
) -> bool {
    composite_tree_flags(runner, name).0
}

/// Whether any node in the composite tree rooted at `name` has
/// `parallel = true` (first) or `fail_fast = false` (second).
#[cfg(test)]
pub fn composite_tree_flags(
    runner: &ops_runner::command::CommandRunner,
    name: &str,
) -> (bool, bool) {
    let (mut has_parallel, mut fail_fast_disabled) = (false, false);
    walk_command_tree(runner, name, |spec| {
        if let ops_core::config::CommandSpec::Composite(c) = spec {
            has_parallel |= c.parallel;
            fail_fast_disabled |= !c.fail_fast;
            if has_parallel && fail_fast_disabled {
                return std::ops::ControlFlow::Break(());
            }
        }
        std::ops::ControlFlow::Continue(())
    });
    (has_parallel, fail_fast_disabled)
}
