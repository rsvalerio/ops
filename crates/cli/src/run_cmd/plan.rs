//! Plan assembly: plan-tree expansion, display-map construction, step logging.

use ops_core::config::CommandSpec;
use ops_runner::command::{CommandPlan, StepResult};

/// One named command's own execution plan.
///
/// Each name keeps its own composite tree's `parallel` / `fail_fast`; folding
/// names into one flat plan would let one parallel name run every other name's
/// steps concurrently.
#[derive(Debug, Clone)]
pub struct NamePlan {
    /// The name exactly as the user invoked it, for diagnostics.
    pub name: String,
    /// This name's expanded plan tree.
    pub plan: CommandPlan,
}

/// Expand each named command into its own plan tree.
///
/// An empty `names` slice is an error: an empty plan would run nothing and
/// report success.
pub fn plans_for_names(
    runner: &ops_runner::command::CommandRunner,
    names: &[&str],
) -> anyhow::Result<Vec<NamePlan>> {
    if names.is_empty() {
        anyhow::bail!(
            "plans_for_names called with empty names slice — refusing to plan zero commands \
             (this would otherwise execute zero steps and report success, masking an \
             upstream filtering bug)"
        );
    }
    // Expand every name up front so an unknown or cyclic name fails the whole run
    // before any name executes.
    let mut plans = Vec::with_capacity(names.len());
    for name in names {
        let plan = runner.expand_to_plan(name).map_err(anyhow::Error::from)?;
        plans.push(NamePlan { name: (*name).to_string(), plan });
    }
    Ok(plans)
}

/// The display string for command `id` in plan rows.
pub fn display_cmd_for(runner: &ops_runner::command::CommandRunner, id: &str) -> String {
    // Exhaustive match: a new `CommandSpec` variant must fail to compile here.
    match runner.resolve(id) {
        Some(CommandSpec::Exec(e)) => e.display_cmd().into_owned(),
        Some(CommandSpec::Composite(c)) => c.commands.join(", "),
        // Unmaterialized clones never reach the runner on the load path;
        // fall back to the id rather than panicking in a display row.
        Some(CommandSpec::Clone(_)) | None => id.to_string(),
    }
}

/// Build a display map from command IDs to their display strings.
pub fn build_display_map(
    runner: &ops_runner::command::CommandRunner,
    leaf_ids: &[ops_core::config::CommandId],
) -> std::collections::HashMap<String, String> {
    leaf_ids.iter().map(|id| (id.to_string(), display_cmd_for(runner, id))).collect()
}

/// Log step results at debug level.
pub fn log_step_results(results: &[StepResult]) {
    for r in results {
        tracing::debug!(
            id = %r.id,
            success = r.success,
            duration_ms = u64::try_from(r.duration.as_millis()).unwrap_or(u64::MAX),
            stdout_len = r.stdout.len(),
            stderr_len = r.stderr.len(),
            message = ?r.message,
            "step result",
        );
    }
}
