//! Sequential plan execution: per-step exec dispatch and `run_plan` /
//! `run_plan_raw` / `run_raw` orchestration.

use super::events::PlanLifecycle;
use super::exec::{exec_command_raw, resolution_failure};
use super::matrix::{run_matrix_raw, MatrixRun};
use super::{CommandRunner, RunnerEvent, StepResult};
use ops_core::config::CommandId;
use std::time::Duration;
use tracing::{debug, instrument};

impl CommandRunner {
    /// Execute a single step in a sequential plan, returning the result and whether to stop.
    async fn execute_step(
        &self,
        id: &str,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> (StepResult, bool) {
        match self.resolve_exec_leaf(id) {
            Ok(e) => {
                let e = std::sync::Arc::new(e);
                let r = self.run_exec(id, &e, on_event).await;
                let should_stop = !r.success;
                (r, should_stop)
            }
            Err(err) => (resolution_failure(id, err.to_string(), on_event), true),
        }
    }

    /// Run a flat list of exec command IDs sequentially.
    /// When `fail_fast` is true, stop on first failure.
    #[instrument(skip(self, on_event))]
    pub async fn run_plan(
        &self,
        command_ids: &[CommandId],
        fail_fast: bool,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> Vec<StepResult> {
        let lifecycle = PlanLifecycle::begin(&self.row_ids(command_ids), on_event);
        let mut results = Vec::new();

        for id in command_ids {
            let (result, should_stop) = self.execute_step(id, on_event).await;
            results.push(result);
            if fail_fast && should_stop {
                break;
            }
        }

        lifecycle.finish(results.iter().all(|r| r.success), on_event);
        results
    }

    /// Run a flat list of exec command IDs sequentially with inherited stdio (raw mode).
    ///
    /// No events are emitted; callers must have already expanded away any
    /// composite `parallel` flag.
    #[instrument(skip(self))]
    pub async fn run_plan_raw(
        &self,
        command_ids: &[CommandId],
        fail_fast: bool,
    ) -> Vec<StepResult> {
        let mut results = Vec::new();
        for id in command_ids {
            let spec = match self.resolve_exec_leaf(id.as_str()) {
                Ok(spec) => spec,
                Err(err) => {
                    results.push(StepResult::failure(id.as_str(), Duration::ZERO, err.to_string()));
                    if fail_fast {
                        break;
                    }
                    continue;
                }
            };
            let result = match MatrixRun::prepare(id.as_str(), &spec) {
                Some(Ok(run)) => run_matrix_raw(run, &self.exec_env()).await,
                Some(Err(msg)) => StepResult::failure(id.as_str(), Duration::ZERO, msg),
                None => {
                    let spec = std::sync::Arc::new(spec);
                    exec_command_raw(id.as_str(), &spec, &self.exec_env()).await
                }
            };
            let should_stop = !result.success;
            results.push(result);
            if fail_fast && should_stop {
                break;
            }
        }
        results
    }

    /// Run a named command (single or composite) with inherited stdio (raw mode).
    ///
    /// Like [`CommandRunner::run`] without events; every stage runs sequentially.
    ///
    /// # Errors
    ///
    /// Only when plan expansion fails; build or spawn failures come back as a
    /// failed [`StepResult`].
    // `!Send`: the tree executor's `on_event` sink is backed by `indicatif`
    // state (docs/clippy.md layer 3), even for raw mode's no-op sink.
    #[allow(clippy::future_not_send)]
    pub async fn run_raw(&self, command_id: &str) -> anyhow::Result<Vec<StepResult>> {
        // An Exec root contributes `fail_fast = true`.
        let plan = self.expand_to_plan(command_id).map_err(anyhow::Error::from)?;
        debug!(command_id, steps = plan.leaf_ids().len(), "running command (raw)");
        Ok(self.run_plan_tree(&plan, true, &mut |_| {}).await)
    }
}
