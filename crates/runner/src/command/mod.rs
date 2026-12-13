//! Command execution engine: exec and composite commands, `RunnerEvent` stream.
//!
//! Commands resolve from config first, then stack defaults, extension
//! commands, and finally builtins.

mod abort;
mod build;
mod builtins;
mod events;
mod exec;
mod matrix;
mod parallel;
mod process_group;
mod resolve;
mod results;
mod secret_patterns;
mod sequential;

pub use build::CwdEscapePolicy;
use build::WorkspaceCanonicalCache;
pub use events::{OutputLine, RunnerEvent};
pub use parallel::stage_lengths;
pub use resolve::{CommandPlan, CommandSource};
pub use results::StepResult;
pub use secret_patterns::is_sensitive_env_key;
pub use secret_patterns::looks_like_secret_value;

/// Shared "id not found in any store" failure.
#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
#[error("unknown command: {0}")]
pub struct UnknownCommand(pub String);

impl UnknownCommand {
    /// Build from any string-like id.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

/// Typed failure for leaf-exec resolution, so callers can match on the
/// specific cause rather than inspecting an error string.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResolveExecError {
    /// The command id was not found in any source (config, stack, extension).
    #[error(transparent)]
    Unknown(#[from] UnknownCommand),
    /// The command exists but is a composite; leaf plans must be exec-only.
    #[error("internal error: composite in leaf plan: {0}")]
    CompositeInLeafPlan(String),
    /// The command is an unmaterialized `clone` declaration, only reachable
    /// through a `Config` built outside `load_config_at`.
    #[error("internal error: unmaterialized clone in leaf plan: {0}")]
    CloneInLeafPlan(String),
}

/// Typed failure for composite expansion, so callers can match on the
/// specific cause rather than inspecting an error string.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExpandError {
    /// A referenced id was not defined anywhere.
    #[error(transparent)]
    Unknown(#[from] UnknownCommand),
    /// A composite transitively references itself.
    #[error("cycle detected in composite command: {0}")]
    Cycle(String),
    /// Expansion exceeded the safety depth cap.
    #[error("composite expansion exceeded depth limit {max_depth} at command `{id}`")]
    DepthExceeded { id: String, max_depth: usize },
    /// A composite tree declares scheduling flags its flat stage cannot
    /// honour: a `parallel = false` group inside a parallel stage, or a
    /// `fail_fast` value that disagrees with the stage root's.
    #[error(
        "conflicting `{flag}` in the plan for `{root}`: `{root}` sets {flag} = {root_value}, \
         but `{conflicting}` sets {flag} = {conflicting_value}\n\
         composite commands are flattened into one plan and scheduled as a single unit, \
         so mixed `{flag}` values cannot both be honoured\n\
         fix: make them agree — set `{conflicting}.{flag} = {root_value}`, \
         or set `{root}.{flag} = {conflicting_value}`"
    )]
    ConflictingSchedule {
        /// The scheduling flag that disagrees: `parallel` or `fail_fast`.
        flag: &'static str,
        /// First composite visited in the stage (the parallel root).
        root: String,
        /// The value `root` declared for `flag`.
        root_value: bool,
        /// The composite that disagreed with `root`.
        conflicting: String,
        /// The value `conflicting` declared for `flag`.
        conflicting_value: bool,
    },
    /// A step's `after` names no command in any store.
    #[error("command `{step}`: `after` names unknown command `{after}`")]
    UnknownAfter { step: String, after: String },
    /// A step's `after` names a composite, which is never a step of the plan.
    #[error("command `{step}`: `after` names composite `{after}`; name its steps instead")]
    AfterComposite { step: String, after: String },
    /// `after` chains in one plan form a cycle (only for specs built outside the loader).
    #[error("`after` cycle among commands: {}", .steps.join(", "))]
    AfterCycle { steps: Vec<String> },
    /// A step's `after` names a step an `exclusive` barrier schedules later.
    #[error(
        "command `{step}`: `after` names `{after}`, but `{after}` runs in a later stage; \
         an exclusive step sits between them, so list `{after}` before that step"
    )]
    AfterLaterStage { step: String, after: String },
    /// A `[commands.<name>] clone` declaration reached the runner unmaterialized,
    /// only possible through a `Config` built outside `load_config_at`.
    #[error(
        "command `{0}` is an unmaterialized `clone` declaration; \
         ops resolves clones at config load time"
    )]
    UnmaterializedClone(String),
}

use exec::exec_command;
use indexmap::IndexMap;
use ops_core::config::{CommandId, CommandSpec, Config, ExecCommandSpec, OutputConfig};
use ops_core::expand::Variables;
use ops_core::stack::Stack;
use ops_extension::{DataProviderError, DataRegistry};
use std::path::PathBuf;
use std::sync::Arc;
use tracing::{debug, instrument};

/// Runs commands from config; emits `RunnerEvent` stream.
pub struct CommandRunner {
    pub(super) config: Arc<Config>,
    // Arc-wrapped so parallel spawns share it by refcount bump.
    pub(super) cwd: Arc<PathBuf>,
    pub(super) vars: Arc<Variables>,
    pub(super) stack_commands: IndexMap<CommandId, CommandSpec>,
    pub(super) extension_commands: IndexMap<CommandId, CommandSpec>,
    /// Always-available commands mirroring clap subcommands; lowest priority so
    /// config / stack / extension entries can shadow them.
    pub(super) builtin_commands: IndexMap<CommandId, CommandSpec>,
    /// `alias → canonical` map over the non-config stores; rebuilt when
    /// `register_commands` mutates the extension store.
    pub(super) non_config_alias_map: std::collections::HashMap<String, String>,
    pub(super) data_registry: DataRegistry,
    /// Per-runner data cache; persisting it lets transitive provider results
    /// survive across `query_data` calls.
    pub(super) data_context: ops_extension::Context,
    pub(super) detected_stack: Option<Stack>,
    /// Cwd-escape policy for every spawn; hook entry points use `Deny` so a
    /// coworker-landed `.ops.toml` cannot escape the workspace.
    pub(super) cwd_escape_policy: CwdEscapePolicy,
    /// Bounded, runner-scoped `canonicalize(workspace)` cache; the spawn path
    /// shares it via `exec_env`, so invalidation reaches every escape check.
    pub(super) workspace_cache: Arc<WorkspaceCanonicalCache>,
}

impl CommandRunner {
    #[must_use]
    pub fn new(config: Config, cwd: PathBuf) -> Self {
        Self::from_arc_config(Arc::new(config), cwd)
    }

    /// Construct a runner from an already-shared `Arc<Config>`.
    pub fn from_arc_config(config: Arc<Config>, cwd: PathBuf) -> Self {
        let detected_stack = Stack::resolve(config.stack.as_deref(), &cwd);

        let stack_commands: IndexMap<CommandId, CommandSpec> =
            detected_stack.map_or_else(IndexMap::new, |stack| {
                let defaults = stack.default_commands();
                debug!(
                    stack = stack.as_str(),
                    command_count = defaults.len(),
                    "loaded stack default commands"
                );
                defaults.into_iter().map(|(k, v)| (CommandId::from(k), v)).collect()
            });

        // A non-UTF-8 root must not lossy-render into OPS_ROOT. The constructor is
        // infallible, so fall back to `Variables::poisoned`, which fails every
        // `try_expand` (an empty set would leave `$OPS_ROOT` literal).
        let vars = match Variables::from_env(&cwd) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(
                    var = %e.var_name,
                    cause = %e.cause,
                    "Variables::from_env failed; every $OPS_ROOT expansion will surface this error"
                );
                Variables::poisoned(e)
            }
        };
        let extension_commands = IndexMap::new();
        let builtin_commands = builtins::builtin_commands();
        let non_config_alias_map = resolve::build_alias_map(
            std::iter::once(&stack_commands)
                .chain(std::iter::once(&extension_commands))
                .chain(std::iter::once(&builtin_commands)),
        );

        let cwd = Arc::new(cwd);
        let data_context =
            ops_extension::Context::from_cwd_arc(Arc::clone(&config), Arc::clone(&cwd));

        Self {
            config,
            cwd,
            vars: Arc::new(vars),
            stack_commands,
            extension_commands,
            builtin_commands,
            non_config_alias_map,
            data_registry: DataRegistry::new(),
            data_context,
            detected_stack,
            cwd_escape_policy: CwdEscapePolicy::WarnAndAllow,
            workspace_cache: Arc::new(WorkspaceCanonicalCache::new()),
        }
    }

    /// Forget the cached canonicalization for `workspace`, picking up a later symlink swap.
    pub fn invalidate_workspace_cache(&self, workspace: &std::path::Path) {
        self.workspace_cache.invalidate(workspace);
    }

    /// Drop every cached workspace canonicalization, for embedders that know
    /// the layout has changed wholesale.
    pub fn clear_workspace_cache(&self) {
        self.workspace_cache.clear();
    }

    /// Set the cwd-escape policy for every spawn this runner orchestrates.
    pub const fn set_cwd_escape_policy(&mut self, policy: CwdEscapePolicy) {
        self.cwd_escape_policy = policy;
    }

    /// Merge one `(id, spec)` into the non-config alias map, pruning aliases the
    /// id's previous spec owned so the map never points at a stale claim.
    fn merge_alias_for(&mut self, id: &CommandId, new_spec: &CommandSpec) {
        use std::collections::hash_map::Entry;
        if let Some(old_spec) = self.extension_commands.get(id) {
            for old_alias in old_spec.aliases() {
                if let Entry::Occupied(occ) =
                    self.non_config_alias_map.entry(old_alias.as_str().to_string())
                {
                    if occ.get() == id.as_str() {
                        occ.remove();
                    }
                }
            }
        }
        for alias in new_spec.aliases() {
            // Warn when a config alias silently shadows this one at lookup time.
            if let Some(config_owner) = self.config.resolve_alias(alias.as_str()) {
                if config_owner != id.as_str() {
                    tracing::warn!(
                        alias = ?alias,
                        config_owner = ?config_owner,
                        new = ?id.as_str(),
                        "alias collision: extension/stack alias shadowed by config alias of same name"
                    );
                }
            }
            match self.non_config_alias_map.entry(alias.clone()) {
                Entry::Occupied(mut occ) => {
                    if occ.get() != id.as_str() {
                        tracing::warn!(
                            alias = ?alias,
                            existing = ?occ.get(),
                            new = ?id.as_str(),
                            "alias collision: later store overrides earlier"
                        );
                    }
                    occ.insert(id.to_string());
                }
                Entry::Vacant(vac) => {
                    vac.insert(id.to_string());
                }
            }
        }
    }

    /// Full config (for extensions that need data path, etc.).
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Working directory (e.g. for resolving DB path).
    #[must_use]
    pub fn working_directory(&self) -> &std::path::Path {
        &self.cwd
    }

    /// Output/theme config for formatting step lines.
    #[must_use]
    pub fn output_config(&self) -> &OutputConfig {
        &self.config.output
    }

    /// Variable expansion context for command specs.
    #[must_use]
    pub fn variables(&self) -> &Variables {
        &self.vars
    }

    /// Detected or configured stack.
    #[must_use]
    pub const fn stack(&self) -> Option<Stack> {
        self.detected_stack
    }

    /// Replace the internal data registry (e.g. with one populated by extensions).
    ///
    /// Also drops `data_context` entries cached against the outgoing registry.
    pub fn register_data_providers(&mut self, registry: DataRegistry) {
        self.data_registry = registry;
        self.data_context.clear_provider_results();
    }

    /// Query cached data or compute via provider.
    ///
    /// # Errors
    ///
    /// Whatever the named provider returns; see [`ops_extension::Context::get_or_provide`].
    pub fn query_data(&mut self, name: &str) -> Result<Arc<serde_json::Value>, DataProviderError> {
        self.data_context.get_or_provide(name, &self.data_registry)
    }

    /// Register commands from extensions (merged with config commands).
    ///
    /// A duplicate id logs a warning so CLI shadowing is never silent.
    pub fn register_commands(
        &mut self,
        commands: impl IntoIterator<Item = (CommandId, CommandSpec)>,
    ) {
        for (id, spec) in commands {
            if self.extension_commands.contains_key(&id) {
                tracing::warn!(
                    command = ?id.as_str(),
                    "duplicate extension command registration; later registration shadows earlier"
                );
            }
            // Merge before the insert so the outgoing spec's aliases can be pruned.
            self.merge_alias_for(&id, &spec);
            self.extension_commands.insert(id, spec);
        }
    }

    /// Bundle the runner-scoped execution handles for the spawn paths.
    fn exec_env(&self) -> exec::ExecEnv {
        exec::ExecEnv {
            cwd: Arc::clone(&self.cwd),
            vars: Arc::clone(&self.vars),
            policy: self.cwd_escape_policy,
            workspace_cache: Arc::clone(&self.workspace_cache),
        }
    }

    /// Run a single exec command; returns result and can stream output via callback.
    #[instrument(skip(self, on_event), fields(id = ?id))]
    pub async fn run_exec(
        &self,
        id: &str,
        spec: &std::sync::Arc<ExecCommandSpec>,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> StepResult {
        // A matrix command runs its cells as this one step.
        if let Some(prepared) = matrix::MatrixRun::prepare(id, spec) {
            return match prepared {
                Ok(run) => self.run_matrix_step(run, on_event).await,
                Err(msg) => exec::resolution_failure(id, msg, on_event),
            };
        }
        exec_command(id, spec, &self.exec_env(), on_event).await
    }

    /// Run a matrix step outside a parallel batch: the cell driver sends its
    /// events down a channel that this task drains into `on_event`
    /// concurrently, so the non-`Send` display sink never crosses a spawn.
    async fn run_matrix_step(
        &self,
        run: matrix::MatrixRun,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> StepResult {
        let (tx, mut rx) = tokio::sync::mpsc::channel(parallel::compute_channel_capacity(
            1,
            1,
            parallel::resolve_event_budget(),
        ));
        let driver = matrix::run_matrix(run, self.exec_env(), tx, None);
        let pump = async {
            while let Some(ev) = rx.recv().await {
                on_event(ev);
            }
        };
        let (result, ()) = tokio::join!(driver, pump);
        result
    }

    /// The progress rows `leaf_ids` render as: one per matrix cell, one per other leaf.
    #[must_use]
    pub fn row_ids(&self, leaf_ids: &[CommandId]) -> Vec<CommandId> {
        let mut rows = Vec::with_capacity(leaf_ids.len());
        for id in leaf_ids {
            match self.resolve(id) {
                Some(CommandSpec::Exec(spec)) => match matrix::MatrixRun::prepare(id, spec) {
                    Some(Ok(run)) => rows.extend(run.cell_ids().cloned()),
                    // A malformed matrix fails as the step itself.
                    Some(Err(_)) | None => rows.push(id.clone()),
                },
                _ => rows.push(id.clone()),
            }
        }
        rows
    }

    /// Run a named command (single or composite); returns step results.
    ///
    /// # Errors
    ///
    /// Only when plan expansion fails: `command_id` resolves to nothing, or
    /// composite expansion fails (unknown reference, cycle, depth limit,
    /// conflicting schedule flags, bad `after`). A step that cannot be built
    /// or spawned does not return `Err`: it comes back inside `Ok` as a
    /// [`StepResult`] with `success == false`, so check every result.
    // Same `!Send` reasoning as `run_plan_parallel`.
    #[allow(clippy::future_not_send)]
    pub async fn run(
        &self,
        command_id: &str,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> anyhow::Result<Vec<StepResult>> {
        // `expand_to_plan` yields both the plan and each stage's scheduling flags.
        let plan = self.expand_to_plan(command_id).map_err(anyhow::Error::from)?;
        debug!(command_id, steps = plan.leaf_ids().len(), "running command");
        Ok(self.run_plan_tree(&plan, false, on_event).await)
    }

    /// Run one expanded [`CommandPlan`] tree.
    ///
    /// A sequence stops after a failing child when both it and the child are fail-fast.
    // Same `!Send` reasoning as `run_plan_parallel`.
    #[allow(clippy::future_not_send)]
    pub async fn run_plan_tree(
        &self,
        tree: &CommandPlan,
        raw: bool,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> Vec<StepResult> {
        match tree {
            CommandPlan::Stage { leaf_ids, parallel, fail_fast } => {
                if raw {
                    self.run_plan_raw(leaf_ids, *fail_fast).await
                } else if *parallel {
                    self.run_plan_parallel(leaf_ids, *fail_fast, on_event).await
                } else {
                    self.run_plan(leaf_ids, *fail_fast, on_event).await
                }
            }
            CommandPlan::Sequence { children, fail_fast } => {
                self.run_plan_sequence(children.iter(), *fail_fast, raw, on_event).await
            }
        }
    }

    /// Run each named command's plan one after another.
    ///
    /// Scheduling is per-name, never merged; the invocation sequence is an
    /// implicit fail-fast group.
    // Same `!Send` reasoning as `run_plan_parallel`.
    #[allow(clippy::future_not_send)]
    pub async fn run_named_plans<'a, I>(
        &self,
        trees: I,
        raw: bool,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> Vec<StepResult>
    where
        I: IntoIterator<Item = &'a CommandPlan>,
    {
        self.run_plan_sequence(trees.into_iter(), true, raw, on_event).await
    }

    /// Shared body of every ordered run: children in order, stopping after
    /// a failing child when `own_fail_fast` and the failing child's own
    /// effective fail-fast both say so.
    // Same `!Send` reasoning as `run_plan_parallel`.
    #[allow(clippy::future_not_send)]
    async fn run_plan_sequence<'a, I>(
        &self,
        children: I,
        own_fail_fast: bool,
        raw: bool,
        on_event: &mut impl FnMut(RunnerEvent),
    ) -> Vec<StepResult>
    where
        I: Iterator<Item = &'a CommandPlan>,
    {
        let mut all = Vec::new();
        for child in children {
            // Async recursion (a sequence child may be a sequence) requires boxing.
            let results = Box::pin(self.run_plan_tree(child, raw, on_event)).await;
            let failed = results.iter().any(|r| !r.success);
            all.extend(results);
            if failed && own_fail_fast && child.effective_fail_fast() {
                tracing::debug!(
                    fail_fast = true,
                    "failing entry stops the entries after it under fail_fast"
                );
                break;
            }
        }
        all
    }
}

#[cfg(test)]
mod tests;
