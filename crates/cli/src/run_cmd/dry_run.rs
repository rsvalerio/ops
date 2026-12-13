//! Dry-run: resolve and print commands without executing.

use std::io::Write;
use std::process::ExitCode;

use ops_core::config::CommandSpec;
use ops_core::ui::sanitise_to_string;
use ops_runner::command::{is_sensitive_env_key, looks_like_secret_value};

/// Preview commands without executing.
pub fn run_command_dry_run(
    runner: &ops_runner::command::CommandRunner,
    name: &str,
) -> anyhow::Result<ExitCode> {
    run_command_dry_run_to(runner, name, &mut std::io::stdout())
}

/// Render the dry-run preview of one named command to `w`.
pub fn run_command_dry_run_to(
    runner: &ops_runner::command::CommandRunner,
    name: &str,
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    let leaf_ids = runner.expand_to_leaves(name).map_err(anyhow::Error::from)?;

    // Names and leaf ids are `.ops.toml` keys, which may hold control characters;
    // sanitise them so a key cannot repaint the terminal.
    writeln!(w, "Command: {}", sanitise_to_string(name))?;
    writeln!(w, "Resolved to {} step(s):", leaf_ids.len())?;

    for (i, id) in leaf_ids.iter().enumerate() {
        writeln!(w, "\n  [{}] {}", i.saturating_add(1), sanitise_to_string(id))?;
        match runner.resolve(id) {
            Some(CommandSpec::Exec(e)) if e.strategy.is_some() => {
                print_matrix_spec(w, id, e, runner.variables())?;
            }
            Some(CommandSpec::Exec(e)) => print_exec_spec(w, e, runner.variables())?,
            Some(CommandSpec::Composite(_)) => {
                writeln!(w, "      (composite - should have been expanded)")?;
            }
            // Unmaterialized clones never reach the runner on the load path;
            // say so rather than printing a misleading "(unknown command)".
            Some(CommandSpec::Clone(_)) => {
                writeln!(w, "      (unmaterialized clone - should have been resolved at load)")?;
            }
            None => {
                writeln!(w, "      (unknown command)")?;
            }
        }
    }

    Ok(ExitCode::SUCCESS)
}

/// Preview a matrix's schedule, then every cell's expanded program and args.
fn print_matrix_spec(
    w: &mut dyn Write,
    name: &str,
    e: &ops_core::config::ExecCommandSpec,
    vars: &ops_core::expand::Variables,
) -> anyhow::Result<()> {
    let cells = e.matrix_cells(name)?;
    if let Some(strategy) = &e.strategy {
        let max_parallel =
            strategy.max_parallel.map_or_else(|| "unbounded".to_string(), |n| n.to_string());
        writeln!(
            w,
            "      matrix:  {} cell(s), max_parallel = {max_parallel}, fail_fast = {}",
            cells.len(),
            strategy.fail_fast
        )?;
    }
    for cell in &cells {
        writeln!(w, "\n    - {}", sanitise_to_string(&cell.id))?;
        print_exec_spec(w, &cell.spec, vars)?;
    }
    Ok(())
}

/// Render one exec step's expanded program, args, env and cwd.
pub fn print_exec_spec(
    w: &mut dyn Write,
    e: &ops_core::config::ExecCommandSpec,
    vars: &ops_core::expand::Variables,
) -> anyhow::Result<()> {
    // Strict expansion, so a non-UTF-8 var errors here instead of showing a literal `${VAR}`.
    if let Some(wrap) = e.expanded_wrap_display(vars)? {
        writeln!(w, "      wrap:    {}", sanitise_to_string(&wrap))?;
    }
    writeln!(w, "      program: {}", sanitise_to_string(&vars.try_expand(&e.program)?))?;
    if let Some(args) = e.expanded_args_display(vars)? {
        writeln!(w, "      args:    {}", sanitise_to_string(&args))?;
    }
    if !e.env.is_empty() {
        writeln!(w, "      env:")?;
        for (k, v) in &e.env {
            // Known misses when the key name is not sensitive: short tokens, hex-only
            // strings, URLs whose path is the secret, base32 seeds.
            let display_val = sanitise_to_string(&env_display_value(k, v, vars)?);
            writeln!(w, "        {}={}", sanitise_to_string(k), display_val)?;
        }
    }
    if let Some(cwd) = &e.cwd {
        // The spawn uses the same lossy path; annotate so the user knows it is approximate.
        let lossy = cwd.to_string_lossy();
        let expanded = vars.try_expand(&lossy)?;
        if cwd.to_str().is_some() {
            writeln!(w, "      cwd:     {}", sanitise_to_string(&expanded))?;
        } else {
            writeln!(
                w,
                "      cwd:     {} (non-UTF-8 path; lossy preview)",
                sanitise_to_string(&expanded)
            )?;
        }
    }
    if let Some(timeout) = e.timeout_secs {
        writeln!(w, "      timeout: {timeout}s")?;
    }
    if !e.after.is_empty() {
        writeln!(w, "      after:   {}", sanitise_to_string(&e.after.join(", ")))?;
    }
    Ok(())
}

/// An env value as previews show it: `${VAR}`-expanded, or redacted when the
/// key or the expanded value looks sensitive. Shared with `ops explain`.
///
/// # Errors
///
/// The value references a variable that does not expand.
pub(super) fn env_display_value(
    key: &str,
    value: &str,
    vars: &ops_core::expand::Variables,
) -> anyhow::Result<String> {
    let expanded = vars.try_expand(value)?;
    Ok(if is_sensitive_env_key(key) || looks_like_secret_value(&expanded) {
        "***REDACTED***".to_string()
    } else {
        expanded.into_owned()
    })
}
