//! Parallel exec orchestration: bounded mpsc channel, fail-fast cancellation,
//! `JoinSet` collection.

use super::abort::AbortSignal;
use super::events::PlanLifecycle;
use super::exec::{exec_standalone, resolution_failure, ExecTaskCtx};
use super::matrix::{run_matrix, Enclosing, MatrixRun};
use super::{CommandRunner, RunnerEvent, StepResult};
use ops_core::config::{CommandId, ExecCommandSpec};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::task::Id as TaskId;
use tracing::instrument;

/// Default cap on concurrent parallel exec tasks.
/// Overridable via `OPS_MAX_PARALLEL` so CI runners with tight FD or process
/// limits can dial it down.
const DEFAULT_MAX_PARALLEL: usize = 32;

/// Per-parallel-task event budget used to size the bounded event channel.
///
/// A burst that fills the channel makes the producer await on `send`,
/// back-pressuring chatty children instead of drifting toward OOM.
/// Overridable via `OPS_PARALLEL_EVENT_BUDGET`.
const DEFAULT_PARALLEL_EVENT_BUDGET_PER_TASK: usize = 256;

/// Hard ceiling on `OPS_MAX_PARALLEL`; rejects values that would defeat the resource bound.
pub const MAX_PARALLEL_CEILING: usize = 1024;

/// Hard ceiling on `OPS_PARALLEL_EVENT_BUDGET`.
const MAX_EVENT_BUDGET_CEILING: usize = 65_536;

/// Memoised so repeated dispatches skip the env lock and repeated fallback warnings.
static MAX_PARALLEL_CACHED: OnceLock<usize> = OnceLock::new();
static EVENT_BUDGET_CACHED: OnceLock<usize> = OnceLock::new();

/// Resolve [`DEFAULT_MAX_PARALLEL`] honoring `OPS_MAX_PARALLEL`; invalid, zero, or
/// above-ceiling values fall back with a `tracing::warn!`.
///
/// Memoised for the process lifetime; tests of the parse/clamp matrix call
/// [`resolve_env_usize`] directly to bypass the cache.
pub fn resolve_max_parallel() -> usize {
    *MAX_PARALLEL_CACHED.get_or_init(|| {
        resolve_env_usize("OPS_MAX_PARALLEL", DEFAULT_MAX_PARALLEL, MAX_PARALLEL_CEILING)
    })
}

/// Mpsc channel capacity: `min(steps_len, max_parallel) × event_budget`, floored
/// at `event_budget` so an empty plan still gets a non-zero capacity.
pub fn compute_channel_capacity(
    steps_len: usize,
    max_parallel: usize,
    event_budget: usize,
) -> usize {
    let live_producers = steps_len.min(max_parallel).max(1);
    live_producers.saturating_mul(event_budget)
}

/// Resolve [`DEFAULT_PARALLEL_EVENT_BUDGET_PER_TASK`] honoring
/// `OPS_PARALLEL_EVENT_BUDGET`; memoised like [`resolve_max_parallel`].
pub(super) fn resolve_event_budget() -> usize {
    *EVENT_BUDGET_CACHED.get_or_init(|| {
        resolve_env_usize(
            "OPS_PARALLEL_EVENT_BUDGET",
            DEFAULT_PARALLEL_EVENT_BUDGET_PER_TASK,
            MAX_EVENT_BUDGET_CEILING,
        )
    })
}

/// Split a parallel plan into ordered stage lengths: every exclusive step is
/// its own stage, and each run of consecutive non-exclusive steps shares one.
///
/// `[x, -, x, -, -]` → `[1, 1, 1, 2]`.
pub fn stage_lengths(exclusive: impl IntoIterator<Item = bool>) -> Vec<usize> {
    let mut lengths = Vec::new();
    let mut run = 0usize;
    for excl in exclusive {
        if excl {
            if run > 0 {
                lengths.push(run);
                run = 0;
            }
            lengths.push(1);
        } else {
            // Bounded by the plan length, so this is exactly `+= 1`.
            run = run.saturating_add(1);
        }
    }
    if run > 0 {
        lengths.push(run);
    }
    lengths
}

/// Wait for every dependency to finish; true when all of them succeeded.
async fn wait_for_deps(deps: Vec<watch::Receiver<bool>>) -> bool {
    let mut all_ok = true;
    for mut dep in deps {
        // Ok on the final value, Err on a sender dropped without one: either
        // way the dependency is over, and its value says how it went.
        let _ = dep.changed().await;
        all_ok &= *dep.borrow();
    }
    all_ok
}

/// Warn text for an explicit `0`, kept distinct from the parse-failure message.
pub const ZERO_NOT_ALLOWED_MSG: &str =
    "zero is not allowed; use 1 for sequential execution; falling back to default";

/// Parse a resource env knob: warn and fall back to `default` on bad input, clamp to `ceiling`.
pub(super) fn resolve_env_usize(var: &'static str, default: usize, ceiling: usize) -> usize {
    let Ok(raw) = std::env::var(var) else {
        return default;
    };
    // Empty (`OPS_MAX_PARALLEL=`) counts as unset, not a parse error.
    if raw.is_empty() {
        return default;
    }
    match raw.parse::<usize>() {
        Ok(0) => {
            // Zero is not a legal channel/semaphore size; tell operators to use `1`.
            tracing::warn!(env = var, default, "{ZERO_NOT_ALLOWED_MSG}");
            default
        }
        Err(_) => {
            tracing::warn!(
                env = var,
                value = ?raw,
                default,
                "unparseable value; falling back to default"
            );
            default
        }
        Ok(n) if n > ceiling => {
            tracing::warn!(
                env = var,
                requested = n,
                ceiling,
                "clamping to ceiling; the bounded contract is the knob's purpose"
            );
            ceiling
        }
        Ok(n) => n,
    }
}

impl CommandRunner {
    /// Collect results from a `JoinSet`, turning a panicked task into a failed `StepResult`.
    #[cfg(test)]
    pub(crate) async fn collect_join_results(
        join_set: tokio::task::JoinSet<StepResult>,
        id_map: &HashMap<TaskId, CommandId>,
    ) -> Vec<StepResult> {
        Self::collect_join_results_with_pre(Vec::new(), join_set, id_map).await
    }

    /// Merge results harvested during the events loop with what remains in the `JoinSet`.
    pub(crate) async fn collect_join_results_with_pre(
        pre: Vec<(TaskId, Result<StepResult, tokio::task::JoinError>)>,
        mut join_set: tokio::task::JoinSet<StepResult>,
        id_map: &HashMap<TaskId, CommandId>,
    ) -> Vec<StepResult> {
        let mut results = Vec::new();
        for (task_id, res) in pre {
            Self::push_one(&mut results, task_id, res, id_map);
        }
        // `join_next_with_id` lets a panicked task keep its `CommandId` via `id_map`.
        while let Some(res) = join_set.join_next_with_id().await {
            let (task_id, joined): (TaskId, Result<StepResult, tokio::task::JoinError>) = match res
            {
                Ok((tid, sr)) => (tid, Ok(sr)),
                Err(e) => (e.id(), Err(e)),
            };
            Self::push_one(&mut results, task_id, joined, id_map);
        }
        results
    }

    fn push_one(
        results: &mut Vec<StepResult>,
        _task_id: TaskId,
        res: Result<StepResult, tokio::task::JoinError>,
        id_map: &HashMap<TaskId, CommandId>,
    ) {
        match res {
            Ok(step_result) => results.push(step_result),
            Err(e) => {
                let cmd_id =
                    id_map.get(&e.id()).cloned().unwrap_or_else(|| CommandId::from("<panicked>"));
                // A fail_fast abort reports "cancelled", not "panicked".
                if e.is_cancelled() {
                    tracing::debug!(id = ?cmd_id.as_str(), "parallel task cancelled (fail_fast abort)");
                    results.push(StepResult::cancelled(cmd_id));
                } else {
                    // The panic payload can carry paths or user data that would leak into
                    // StepFailed / TAP output; surface a generic message instead.
                    tracing::debug!(id = ?cmd_id.as_str(), error = %e, "parallel task panicked (full payload)");
                    results.push(StepResult::failure(
                        cmd_id,
                        Duration::ZERO,
                        "task panicked".to_string(),
                    ));
                }
            }
        }
    }

    /// Spawn parallel tasks into a `JoinSet`, returning the receiver and abort flag.
    ///
    /// Each task waits on its `deps` before taking a permit, so a waiting step cannot
    /// starve its dependencies; under `fail_fast` a failed dependency cancels it.
    pub(crate) fn spawn_parallel_tasks(
        steps: Vec<(CommandId, ExecCommandSpec)>,
        deps: &[Vec<usize>],
        fail_fast: bool,
        env: &super::exec::ExecEnv,
    ) -> (
        mpsc::Receiver<RunnerEvent>,
        Arc<AbortSignal>,
        tokio::task::JoinSet<StepResult>,
        HashMap<TaskId, CommandId>,
    ) {
        let max_parallel = resolve_max_parallel();
        let event_budget = resolve_event_budget();
        // Bounded so chatty children back-pressure instead of growing the buffer
        // until OOM; sized by live producers, not the raw knob.
        let capacity = compute_channel_capacity(steps.len(), max_parallel, event_budget);
        tracing::debug!(
            steps = steps.len(),
            max_parallel,
            event_budget,
            capacity,
            "spawn_parallel_tasks: sized mpsc channel"
        );
        let (tx, rx) = mpsc::channel(capacity);
        let abort = Arc::new(AbortSignal::new());
        let semaphore = Arc::new(tokio::sync::Semaphore::new(max_parallel));
        let mut join_set = tokio::task::JoinSet::new();
        let mut id_map: HashMap<TaskId, CommandId> = HashMap::new();
        // One "finished" signal per step; the sender lives in the task, so a
        // panic or abort still wakes dependents, who then see `false`.
        let (done_txs, done_rxs): (Vec<_>, Vec<_>) =
            steps.iter().map(|_| watch::channel(false)).unzip();
        let gates = (0..steps.len()).map(|at| -> Vec<watch::Receiver<bool>> {
            deps.get(at)
                .into_iter()
                .flatten()
                .filter_map(|&dep| done_rxs.get(dep).cloned())
                .collect()
        });
        let gates: Vec<_> = gates.collect();
        for (((id, spec), done), gate) in steps.into_iter().zip(done_txs).zip(gates) {
            // A matrix step is one task that runs its own cells.
            let matrix = MatrixRun::prepare(id.as_str(), &spec);
            let spec = Arc::new(spec);
            let tx = tx.clone();
            let abort = Arc::clone(&abort);
            let env = env.clone();
            let sem = Arc::clone(&semaphore);
            let task_id = id.clone();
            let cmd_id = id.clone();
            let handle = join_set.spawn(async move {
                if !wait_for_deps(gate).await && fail_fast {
                    return StepResult::cancelled(task_id);
                }
                let result = async {
                // Closing is impossible while children hold the Arc; fail descriptively
                // rather than `expect` if that ever changes.
                let Ok(permit) = sem.acquire().await else {
                    return StepResult::failure(
                        task_id.as_str(),
                        Duration::ZERO,
                        "internal error: parallel semaphore closed before task could acquire a permit"
                            .to_string(),
                    );
                };
                // Held until the step ends, except by a matrix step, whose cells take
                // their own permits from this semaphore.
                match matrix {
                    None => exec_standalone(id, spec, ExecTaskCtx { env, tx, abort }).await,
                    Some(Ok(run)) => {
                        drop(permit);
                        let budget = Arc::clone(&sem);
                        run_matrix(run, env, tx, Some(Enclosing { abort, budget })).await
                    }
                    Some(Err(message)) => {
                        let _ = tx
                            .send(RunnerEvent::StepFailed {
                                id: id.clone(),
                                duration_secs: 0.0,
                                message: message.clone(),
                                display_cmd: None,
                            })
                            .await;
                        StepResult::failure(id, Duration::ZERO, message)
                    }
                }
                }
                .await;
                done.send_replace(result.success);
                result
            });
            // JoinError carries the task `Id`, so map it back to the `CommandId`.
            id_map.insert(handle.id(), cmd_id);
        }
        drop(tx);
        (rx, abort, join_set, id_map)
    }

    /// For each step of a batch, the earlier positions its `after` names.
    ///
    /// Only backward edges count, so no batch can deadlock.
    fn batch_deps(&self, steps: &[(CommandId, ExecCommandSpec)]) -> Vec<Vec<usize>> {
        steps
            .iter()
            .enumerate()
            .map(|(at, (_, spec))| {
                if spec.after.is_empty() {
                    return Vec::new();
                }
                let after = self.after_ids(spec);
                let earlier = steps.iter().take(at).enumerate();
                earlier
                    .filter(|(_, (id, _))| after.contains(&id.as_str()))
                    .map(|(dep, _)| dep)
                    .collect()
            })
            .collect()
    }

    /// Run a flat list of exec command IDs in parallel; events sent via channel. When `fail_fast` is true, abort flag is set on first failure.
    // `!Send` because `on_event` is backed by non-`Send` `indicatif` state; the
    // runner runs on a current-thread runtime (docs/clippy.md layer 3).
    #[allow(clippy::future_not_send)]
    #[instrument(skip(self, on_event))]
    pub async fn run_plan_parallel(
        &self,
        command_ids: &[CommandId],
        fail_fast: bool,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> Vec<StepResult> {
        // Orchestration only pays off with two or more tasks to overlap.
        if command_ids.len() <= 1 {
            return self.run_plan(command_ids, fail_fast, on_event).await;
        }
        let lifecycle = PlanLifecycle::begin(&self.row_ids(command_ids), on_event);

        let steps = match self.resolve_exec_specs(command_ids) {
            Ok(s) => s,
            Err(id) => {
                let msg = format!("internal error: composite in leaf plan: {id}");
                let results = vec![resolution_failure(&id, msg, on_event)];
                lifecycle.finish(results.iter().all(|r| r.success), on_event);
                return results;
            }
        };

        let results = if steps.iter().any(|(_, spec)| spec.exclusive) {
            self.run_stages(steps, fail_fast, on_event).await
        } else {
            self.run_parallel_batch(command_ids, steps, fail_fast, on_event).await
        };

        lifecycle.finish(results.iter().all(|r| r.success), on_event);
        results
    }

    /// Run `steps` as ordered stages split at every `exclusive` step; under
    /// `fail_fast` a failing stage stops later stages from starting.
    /// The caller owns the plan's `PlanStarted` / `RunFinished` pair.
    // Same `!Send` reasoning as `run_plan_parallel`.
    #[allow(clippy::future_not_send)]
    async fn run_stages(
        &self,
        steps: Vec<(CommandId, ExecCommandSpec)>,
        fail_fast: bool,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> Vec<StepResult> {
        let lengths = stage_lengths(steps.iter().map(|(_, spec)| spec.exclusive));
        let mut results = Vec::with_capacity(steps.len());
        let mut steps = steps.into_iter();
        for len in lengths {
            let batch: Vec<_> = steps.by_ref().take(len).collect();
            let stage_results = match <[_; 1]>::try_from(batch) {
                // A lone step gains nothing from the channel/JoinSet orchestration.
                Ok([(id, spec)]) => {
                    vec![self.run_exec(id.as_str(), &Arc::new(spec), on_event).await]
                }
                Err(batch) => {
                    let ids: Vec<CommandId> = batch.iter().map(|(id, _)| id.clone()).collect();
                    self.run_parallel_batch(&ids, batch, fail_fast, on_event).await
                }
            };
            let failed = stage_results.iter().any(|r| !r.success);
            results.extend(stage_results);
            if fail_fast && failed {
                break;
            }
        }
        results
    }

    /// Run `steps` concurrently. `command_ids` must be the ids of `steps`, in
    /// order. Emits step events only; the caller owns the plan lifecycle.
    // Same `!Send` reasoning as `run_plan_parallel`.
    #[allow(clippy::future_not_send)]
    async fn run_parallel_batch(
        &self,
        command_ids: &[CommandId],
        steps: Vec<(CommandId, ExecCommandSpec)>,
        fail_fast: bool,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> Vec<StepResult> {
        // A matrix step renders one row per cell; cell failures must not trip
        // the plan's fail_fast.
        let rows = self.row_ids(command_ids);
        let step_ids: HashSet<&CommandId> = command_ids.iter().collect();
        let matrix_cells: HashSet<CommandId> =
            rows.iter().filter(|row| !step_ids.contains(row)).cloned().collect();
        let deps = self.batch_deps(&steps);
        let (rx, abort, mut join_set, id_map) =
            Self::spawn_parallel_tasks(steps, &deps, fail_fast, &self.exec_env());
        // Count terminal events per id (not a set: a composite may fan the same
        // leaf twice) so orphans aborted before their terminal event get a
        // synthetic `StepSkipped`.
        let mut terminal_counts: std::collections::HashMap<CommandId, usize> =
            std::collections::HashMap::new();
        let mut harvested: Vec<(TaskId, Result<StepResult, tokio::task::JoinError>)> = Vec::new();
        {
            let on_event_inner: &mut dyn FnMut(RunnerEvent) = on_event;
            let mut wrapped = |ev: RunnerEvent| {
                match &ev {
                    RunnerEvent::StepFinished { id, .. }
                    | RunnerEvent::StepFailed { id, .. }
                    | RunnerEvent::StepSkipped { id, .. } => {
                        // Bounded by the spawned-task count, so this is exactly `+= 1`.
                        let seen = terminal_counts.entry(id.clone()).or_insert(0);
                        *seen = seen.saturating_add(1);
                    }
                    _ => {}
                }
                on_event_inner(ev);
            };
            // The inner variant observes panicked siblings so they trip fail_fast.
            Self::handle_parallel_events_with_cancel_inner(
                rx,
                fail_fast,
                abort,
                &mut join_set,
                &mut wrapped,
                &mut harvested,
                &matrix_cells,
            )
            .await;
        }
        // Each row consumes one observed terminal event or gets a synthetic
        // `StepSkipped`, so terminal events equal rows even when ids repeat.
        for id in &rows {
            let entry = terminal_counts.entry(id.clone()).or_insert(0);
            if *entry > 0 {
                // Guarded by `*entry > 0`, so this is exactly `-= 1`.
                *entry = entry.saturating_sub(1);
            } else {
                on_event(RunnerEvent::StepSkipped { id: id.clone(), display_cmd: None });
            }
        }
        Self::collect_join_results_with_pre(harvested, join_set, &id_map).await
    }

    /// Drain events, flipping `abort` on first failure under `fail_fast`.
    #[cfg(test)]
    pub(crate) async fn handle_parallel_events(
        rx: mpsc::Receiver<RunnerEvent>,
        fail_fast: bool,
        abort: Arc<AbortSignal>,
        on_event: &mut impl FnMut(RunnerEvent),
    ) {
        let mut empty: tokio::task::JoinSet<StepResult> = tokio::task::JoinSet::new();
        Self::handle_parallel_events_with_cancel(rx, fail_fast, abort, &mut empty, on_event).await;
    }

    /// Drain events, and on first failure under `fail_fast` abort in-flight tasks;
    /// also polls the `JoinSet` so a panicking task trips it too.
    #[cfg(test)]
    pub(crate) async fn handle_parallel_events_with_cancel(
        rx: mpsc::Receiver<RunnerEvent>,
        fail_fast: bool,
        abort: Arc<AbortSignal>,
        join_set: &mut tokio::task::JoinSet<StepResult>,
        on_event: &mut impl FnMut(RunnerEvent),
    ) {
        let mut empty: Vec<(tokio::task::Id, Result<StepResult, tokio::task::JoinError>)> =
            Vec::new();
        Self::handle_parallel_events_with_cancel_inner(
            rx,
            fail_fast,
            abort,
            join_set,
            on_event,
            &mut empty,
            &HashSet::new(),
        )
        .await;
        for (_, r) in empty {
            drop(r);
        }
    }

    /// Event loop that also drains finished tasks so panics trip `fail_fast`,
    /// appending them to `harvested_results`.
    ///
    /// A failing cell in `matrix_cells` does not trip `fail_fast`: cells answer to
    /// their own `strategy.fail_fast`, and the matrix step's aggregate result does.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn handle_parallel_events_with_cancel_inner(
        mut rx: mpsc::Receiver<RunnerEvent>,
        fail_fast: bool,
        abort: Arc<AbortSignal>,
        join_set: &mut tokio::task::JoinSet<StepResult>,
        on_event: &mut impl FnMut(RunnerEvent),
        harvested_results: &mut Vec<(tokio::task::Id, Result<StepResult, tokio::task::JoinError>)>,
        matrix_cells: &HashSet<CommandId>,
    ) {
        let mut cancelled = false;
        let mut rx_open = true;
        loop {
            // Harvest already-finished tasks before parking: a panicking task emits no
            // `StepFailed`, and a permanently busy event channel could leave the `select!`
            // join arm unpolled. `try_join_next_with_id` never yields.
            while let Some(joined) = join_set.try_join_next_with_id() {
                Self::harvest_joined(
                    Some(joined),
                    fail_fast,
                    &abort,
                    join_set,
                    &mut cancelled,
                    harvested_results,
                );
            }
            // Checked after the pre-drain, which may empty the JoinSet; a `select!`
            // with both arms disabled panics.
            if !rx_open && join_set.is_empty() {
                break;
            }
            // No `biased`: top-to-bottom polling would starve the join arm for tasks
            // finishing while the select is parked.
            tokio::select! {
                ev = rx.recv(), if rx_open => {
                    match ev {
                        Some(ev) => {
                            if let RunnerEvent::StepFailed { id, .. } = &ev {
                                if fail_fast && !cancelled && !matrix_cells.contains(id) {
                                    abort.set();
                                    join_set.abort_all();
                                    cancelled = true;
                                }
                            }
                            on_event(ev);
                        }
                        None => {
                            rx_open = false;
                        }
                    }
                }
                joined = join_set.join_next_with_id(), if !join_set.is_empty() => {
                    Self::harvest_joined(
                        joined,
                        fail_fast,
                        &abort,
                        join_set,
                        &mut cancelled,
                        harvested_results,
                    );
                }
            }
        }
    }

    /// Record one joined task, tripping `fail_fast` on a failure or panic.
    // Bundling these into a struct would only satisfy the lint; `join_set` and
    // `harvested_results` are borrowed mutably at both call sites.
    #[allow(clippy::too_many_arguments)]
    fn harvest_joined(
        joined: Option<Result<(tokio::task::Id, StepResult), tokio::task::JoinError>>,
        fail_fast: bool,
        abort: &Arc<AbortSignal>,
        join_set: &mut tokio::task::JoinSet<StepResult>,
        cancelled: &mut bool,
        harvested_results: &mut Vec<(tokio::task::Id, Result<StepResult, tokio::task::JoinError>)>,
    ) {
        match joined {
            Some(Ok((task_id, result))) => {
                // A matrix step emits no `StepFailed` of its own, so its aggregate
                // result trips fail_fast.
                if !result.success && fail_fast && !*cancelled {
                    abort.set();
                    join_set.abort_all();
                    *cancelled = true;
                }
                harvested_results.push((task_id, Ok(result)));
            }
            Some(Err(join_err)) => {
                // A non-cancellation JoinError is a panic; trip fail_fast.
                if !join_err.is_cancelled() && fail_fast && !*cancelled {
                    abort.set();
                    join_set.abort_all();
                    *cancelled = true;
                }
                harvested_results.push((join_err.id(), Err(join_err)));
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod resolve_tests {
    use super::*;

    #[test]
    fn channel_capacity_clamped_to_steps_len_for_small_plan() {
        // 2 producers max ⇒ 2 × 256 = 512, not 32 × 256 = 8192.
        assert_eq!(compute_channel_capacity(2, 32, 256), 512);
    }

    #[test]
    fn channel_capacity_capped_at_max_parallel_for_large_plan() {
        assert_eq!(compute_channel_capacity(64, 32, 256), 32 * 256);
    }

    /// `mpsc::channel` panics on a capacity of 0.
    #[test]
    fn channel_capacity_empty_plan_has_floor() {
        assert_eq!(compute_channel_capacity(0, 32, 256), 256);
    }

    /// Calls the pure helper because `resolve_max_parallel` memoises.
    #[serial_test::serial(env_output_cap)]
    #[test]
    fn resolve_max_parallel_clamps_above_ceiling() {
        let prev = std::env::var_os("OPS_MAX_PARALLEL");
        // SAFETY: serialised via `serial_test`; no concurrent env readers.
        unsafe { std::env::set_var("OPS_MAX_PARALLEL", "5000") };
        let resolved =
            resolve_env_usize("OPS_MAX_PARALLEL", DEFAULT_MAX_PARALLEL, MAX_PARALLEL_CEILING);
        match prev {
            Some(v) => unsafe { std::env::set_var("OPS_MAX_PARALLEL", v) },
            None => unsafe { std::env::remove_var("OPS_MAX_PARALLEL") },
        }
        assert_eq!(
            resolved, MAX_PARALLEL_CEILING,
            "OPS_MAX_PARALLEL=5000 must clamp to {MAX_PARALLEL_CEILING}, not pass through; the peak-RSS warning depends on this"
        );
    }

    #[serial_test::serial(env_output_cap)]
    #[test]
    fn resolve_max_parallel_falls_back_on_zero_or_unparseable() {
        let prev = std::env::var_os("OPS_MAX_PARALLEL");
        unsafe { std::env::set_var("OPS_MAX_PARALLEL", "junk") };
        let resolved_junk =
            resolve_env_usize("OPS_MAX_PARALLEL", DEFAULT_MAX_PARALLEL, MAX_PARALLEL_CEILING);
        unsafe { std::env::set_var("OPS_MAX_PARALLEL", "0") };
        let resolved_zero =
            resolve_env_usize("OPS_MAX_PARALLEL", DEFAULT_MAX_PARALLEL, MAX_PARALLEL_CEILING);
        match prev {
            Some(v) => unsafe { std::env::set_var("OPS_MAX_PARALLEL", v) },
            None => unsafe { std::env::remove_var("OPS_MAX_PARALLEL") },
        }
        assert_eq!(resolved_junk, DEFAULT_MAX_PARALLEL);
        assert_eq!(resolved_zero, DEFAULT_MAX_PARALLEL);
    }

    #[serial_test::serial(env_output_cap)]
    #[test]
    fn resolve_max_parallel_is_memoised_across_env_mutation() {
        let prev = std::env::var_os("OPS_MAX_PARALLEL");
        // SAFETY: tests serialised via `serial_test`.
        unsafe { std::env::remove_var("OPS_MAX_PARALLEL") };
        let first = resolve_max_parallel();
        unsafe { std::env::set_var("OPS_MAX_PARALLEL", "1") };
        let second = resolve_max_parallel();
        match prev {
            Some(v) => unsafe { std::env::set_var("OPS_MAX_PARALLEL", v) },
            None => unsafe { std::env::remove_var("OPS_MAX_PARALLEL") },
        }
        assert_eq!(
            first, second,
            "second resolve_max_parallel must observe the memoised first-call value, ignoring the post-cache env mutation"
        );
    }

    #[test]
    fn zero_warn_message_distinguishes_sequential_intent() {
        assert!(
            ZERO_NOT_ALLOWED_MSG.contains("zero is not allowed"),
            "operators must learn that 0 is rejected, not silently accepted: {ZERO_NOT_ALLOWED_MSG}"
        );
        assert!(
            ZERO_NOT_ALLOWED_MSG.contains("1 for sequential"),
            "the message must steer operators to the correct value (1) for sequential execution: {ZERO_NOT_ALLOWED_MSG}"
        );
        assert!(
            !ZERO_NOT_ALLOWED_MSG.contains("unparseable"),
            "the zero-case message must not conflate with the parse-error path: {ZERO_NOT_ALLOWED_MSG}"
        );
    }

    #[serial_test::serial(env_output_cap)]
    #[test]
    fn resolve_max_parallel_treats_empty_as_unset() {
        let prev = std::env::var_os("OPS_MAX_PARALLEL");
        // SAFETY: tests serialised via `serial_test`.
        unsafe { std::env::set_var("OPS_MAX_PARALLEL", "") };
        // Bypass the memoising resolver; its cache may already be populated.
        let resolved =
            resolve_env_usize("OPS_MAX_PARALLEL", DEFAULT_MAX_PARALLEL, MAX_PARALLEL_CEILING);
        match prev {
            Some(v) => unsafe { std::env::set_var("OPS_MAX_PARALLEL", v) },
            None => unsafe { std::env::remove_var("OPS_MAX_PARALLEL") },
        }
        assert_eq!(
            resolved, DEFAULT_MAX_PARALLEL,
            "an explicitly-empty OPS_MAX_PARALLEL must behave like unset, not trip the parse-error fallback"
        );
    }
}
