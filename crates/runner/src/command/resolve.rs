//! Command resolution across the config / stack / extension / builtin stores,
//! alias resolution, and composite expansion into plan trees.

use super::{CommandRunner, ExpandError, ResolveExecError, UnknownCommand};
use indexmap::IndexMap;
use ops_core::config::{CommandId, CommandSpec, ExecCommandSpec};

/// One command's execution plan after composite expansion.
///
/// A tree, so each group keeps its own scheduling: [`CommandPlan::Stage`] is
/// one flat plan (a `parallel = true` group's subtree, or a lone exec leaf);
/// [`CommandPlan::Sequence`] is a `parallel = false` group whose entries run
/// one after another, each under its own schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPlan {
    /// A flat plan: `leaf_ids` run sequentially, or in exclusive-split stages
    /// when `parallel`. `fail_fast` is what every composite in the subtree
    /// agreed on (`true` for an exec-only stage).
    Stage { leaf_ids: Vec<CommandId>, parallel: bool, fail_fast: bool },
    /// A sequential group's entries, in order. `fail_fast` is the group's own
    /// declaration: when true, a failing entry whose
    /// [`effective_fail_fast`](CommandPlan::effective_fail_fast) is true stops
    /// the entries after it.
    Sequence { children: Vec<Self>, fail_fast: bool },
}

impl CommandPlan {
    /// The group's own `fail_fast` declaration.
    #[must_use]
    pub const fn fail_fast(&self) -> bool {
        match self {
            Self::Stage { fail_fast, .. } | Self::Sequence { fail_fast, .. } => *fail_fast,
        }
    }

    /// `fail_fast` as a parent sees it: the node's own declaration AND every
    /// descendant's, so one `fail_fast = false` anywhere disables it tree-wide.
    #[must_use]
    pub fn effective_fail_fast(&self) -> bool {
        match self {
            Self::Stage { .. } => self.fail_fast(),
            Self::Sequence { children, .. } => {
                self.fail_fast() && children.iter().all(Self::effective_fail_fast)
            }
        }
    }

    /// Every exec leaf in execution order (left-to-right over the tree).
    #[must_use]
    pub fn leaf_ids(&self) -> Vec<CommandId> {
        match self {
            Self::Stage { leaf_ids, .. } => leaf_ids.clone(),
            Self::Sequence { children, .. } => children.iter().flat_map(Self::leaf_ids).collect(),
        }
    }

    /// Whether any stage in the tree declares `parallel = true`.
    #[must_use]
    pub fn any_parallel(&self) -> bool {
        match self {
            Self::Stage { parallel, .. } => *parallel,
            Self::Sequence { children, .. } => children.iter().any(Self::any_parallel),
        }
    }

    /// Whether the tree needs a multi-thread runtime: only a parallel stage with
    /// more than one leaf fans out (a 1-leaf stage takes the sequential path).
    #[must_use]
    pub fn needs_worker_threads(&self) -> bool {
        match self {
            Self::Stage { leaf_ids, parallel, .. } => *parallel && leaf_ids.len() > 1,
            Self::Sequence { children, .. } => children.iter().any(Self::needs_worker_threads),
        }
    }
}

/// Which command store a resolved command lives in, in priority order: each
/// shadows the ones after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSource {
    /// `Config::commands`, including entries `clone` / `[extend]` materialized.
    Config,
    /// The detected stack's default commands.
    Stack,
    /// Registered by a compiled-in extension.
    Extension,
    /// An always-available builtin mirroring a clap subcommand.
    Builtin,
}

/// Walk state shared across the whole expansion, so cycle detection and the
/// depth budget span sequential and flat recursion alike.
struct PlanCtx<'a> {
    visited: std::collections::HashSet<&'a str>,
    depth: usize,
    max_depth: usize,
}

/// Flag-aggregation state for one `parallel = true` group's subtree: every
/// composite in it must agree on both flags.
struct FlatFlags<'a> {
    /// Whether a leaf declared `after`, which the stage must then honour.
    any_after: bool,
    /// `(name, value)` of the flat plan's root composite's `parallel`.
    parallel_decl: Option<(&'a str, bool)>,
    /// Same, for `fail_fast`.
    fail_fast_decl: Option<(&'a str, bool)>,
    fail_fast_disabled: bool,
}

/// Enforce that every composite in one flat stage agrees on a scheduling
/// flag, rejecting any disagreement with the first declaration.
///
/// The walk is depth-first from the parallel root, so the first declaration
/// is the root's: matching it proves whole-stage agreement, and the error
/// names the root the user invoked.
fn check_schedule_flag<'a>(
    decl: &mut Option<(&'a str, bool)>,
    flag: &'static str,
    name: &'a str,
    value: bool,
) -> Result<(), ExpandError> {
    match *decl {
        None => {
            *decl = Some((name, value));
            Ok(())
        }
        Some((root, root_value)) if root_value != value => {
            tracing::warn!(
                flag = %flag,
                root = ?root,
                root_value,
                conflicting = ?name,
                conflicting_value = value,
                "rejecting composite plan with conflicting scheduling flags"
            );
            Err(ExpandError::ConflictingSchedule {
                flag,
                root: root.to_string(),
                root_value,
                conflicting: name.to_string(),
                conflicting_value: value,
            })
        }
        Some(_) => Ok(()),
    }
}

/// Depth-budget check shared by the sequential and flat walks.
fn depth_guard(id: &str, ctx: &PlanCtx<'_>) -> Option<ExpandError> {
    if ctx.depth > ctx.max_depth {
        tracing::warn!(
            id = ?id,
            depth = ctx.depth,
            max_depth = ctx.max_depth,
            "composite expansion depth limit exceeded"
        );
        return Some(ExpandError::DepthExceeded { id: id.to_string(), max_depth: ctx.max_depth });
    }
    None
}

// Counts store walks, pinning that `canonical_with_spec` resolves in one
// traversal (counting is exact where timing is load-dependent).
// Thread-local because tests run in parallel threads and also resolve.
#[cfg(test)]
thread_local! {
    static STORE_WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn record_store_walk() {
    // Bounded by one test thread's walks, so this equals `+ 1`.
    STORE_WALKS.with(|c| c.set(c.get().saturating_add(1)));
}

#[cfg(test)]
pub(super) fn store_walk_count() -> usize {
    STORE_WALKS.with(std::cell::Cell::get)
}

impl CommandRunner {
    /// Iterator over all command keys across config → stack → extension.
    pub(super) fn all_command_keys(&self) -> impl Iterator<Item = &str> {
        self.config
            .commands
            .keys()
            .map(std::string::String::as_str)
            .chain(self.stack_commands.keys().map(ops_core::config::CommandId::as_str))
            .chain(self.extension_commands.keys().map(ops_core::config::CommandId::as_str))
            .chain(self.builtin_commands.keys().map(ops_core::config::CommandId::as_str))
    }

    /// The command stores in resolution priority order: the one definition of
    /// store precedence, walked by every lookup via [`Self::lookup_in`].
    const STORE_ORDER: [CommandSource; 4] = [
        CommandSource::Config,
        CommandSource::Stack,
        CommandSource::Extension,
        CommandSource::Builtin,
    ];

    /// The `id` entry of one store, as `(canonical_key, spec)`.
    fn store_entry(&self, source: CommandSource, id: &str) -> Option<(&str, &CommandSpec)> {
        match source {
            CommandSource::Config => {
                self.config.commands.get_key_value(id).map(|(k, v)| (k.as_str(), v))
            }
            CommandSource::Stack => {
                self.stack_commands.get_key_value(id).map(|(k, v)| (k.as_str(), v))
            }
            CommandSource::Extension => {
                self.extension_commands.get_key_value(id).map(|(k, v)| (k.as_str(), v))
            }
            CommandSource::Builtin => {
                self.builtin_commands.get_key_value(id).map(|(k, v)| (k.as_str(), v))
            }
        }
    }

    /// First entry for `id` across `stores`, taken in order.
    fn lookup_in(
        &self,
        stores: &[CommandSource],
        id: &str,
    ) -> Option<(&str, &CommandSpec, CommandSource)> {
        stores.iter().find_map(|&source| {
            self.store_entry(source, id).map(|(name, spec)| (name, spec, source))
        })
    }

    /// Resolve a command by ID or alias.
    #[must_use]
    pub fn resolve(&self, id: &str) -> Option<&CommandSpec> {
        self.canonical_with_spec(id).map(|(_, spec)| spec)
    }

    /// Resolve a command id (or alias) to its `(canonical_name, spec)` pair in
    /// a single walk, so composite expansion does not traverse the stores twice
    /// per node.
    pub(super) fn canonical_with_spec<'a>(
        &'a self,
        id: &str,
    ) -> Option<(&'a str, &'a CommandSpec)> {
        self.canonical_entry(id).map(|(name, spec, _)| (name, spec))
    }

    /// The single resolution walk: the id across every store, then a config
    /// alias, then a non-config alias.
    fn canonical_entry(&self, id: &str) -> Option<(&str, &CommandSpec, CommandSource)> {
        #[cfg(test)]
        record_store_walk();
        if let Some(entry) = self.lookup_in(&Self::STORE_ORDER, id) {
            return Some(entry);
        }
        // A config alias is looked up in every store: an orphan alias whose
        // config entry was removed still resolves to a same-named command.
        if let Some(entry) =
            self.config.resolve_alias(id).and_then(|name| self.lookup_in(&Self::STORE_ORDER, name))
        {
            return Some(entry);
        }
        // Non-config aliases name commands of the non-config stores only.
        let name = self.non_config_alias_map.get(id)?;
        self.lookup_in(&Self::STORE_ORDER[1..], name)
    }

    /// Resolve `id` (or an alias) to its canonical name and source store, via
    /// the same lookup expansion uses.
    #[must_use]
    pub fn locate(&self, id: &str) -> Option<(&str, CommandSource)> {
        self.canonical_entry(id).map(|(name, _, source)| (name, source))
    }

    /// List all available command IDs, sorted and deduplicated.
    pub fn list_command_ids(&self) -> Vec<CommandId> {
        let ids: std::collections::BTreeSet<&str> = self.all_command_keys().collect();
        ids.into_iter().map(CommandId::from).collect()
    }

    /// Expand to a flat list of exec-only command IDs, in execution order.
    ///
    /// # Errors
    ///
    /// [`ExpandError`] if `id` is unknown, the composite tree cycles, or
    /// expansion exceeds the depth limit.
    pub fn expand_to_leaves(&self, id: &str) -> Result<Vec<CommandId>, ExpandError> {
        Ok(self.expand_to_plan(id)?.leaf_ids())
    }

    /// Expand a named command into a [`CommandPlan`] tree.
    ///
    /// One walk produces both the structure and every stage's scheduling flags,
    /// so the steps and their schedule cannot drift apart.
    ///
    /// # Errors
    ///
    /// [`ExpandError`] if `id` is unknown, the composite tree cycles, expansion
    /// exceeds the depth limit, a parallel group contains a sequential one or
    /// conflicting `fail_fast` values, or any `after` entry in any command is
    /// invalid (the loader cannot check that: it never sees the extension and
    /// builtin stores).
    pub fn expand_to_plan(&self, id: &str) -> Result<CommandPlan, ExpandError> {
        /// Guards against pathologically deep nesting; real configs use 2-5 levels
        /// and cycles are caught separately.
        const MAX_DEPTH: usize = 100;
        self.check_after_names()?;
        let mut ctx =
            PlanCtx { visited: std::collections::HashSet::new(), depth: 0, max_depth: MAX_DEPTH };
        self.expand_node(id, &mut ctx)
    }

    /// Expand one plan-tree node: an exec leaf becomes a one-leaf stage, a
    /// parallel group one flat stage, a sequential group a sequence.
    fn expand_node<'a>(
        &'a self,
        id: &str,
        ctx: &mut PlanCtx<'a>,
    ) -> Result<CommandPlan, ExpandError> {
        if let Some(err) = depth_guard(id, ctx) {
            return Err(err);
        }
        let (canonical, spec) = self
            .canonical_with_spec(id)
            .ok_or_else(|| ExpandError::Unknown(UnknownCommand::new(id)))?;
        match spec {
            CommandSpec::Exec(_) => Ok(CommandPlan::Stage {
                leaf_ids: vec![CommandId::from(canonical)],
                parallel: false,
                fail_fast: true,
            }),
            CommandSpec::Composite(c) => {
                // Track only the active recursion stack, so a diamond DAG does not
                // raise a false-positive cycle on its second visit to a shared node.
                if !ctx.visited.insert(canonical) {
                    return Err(ExpandError::Cycle(canonical.to_string()));
                }
                // The depth guard above keeps depth far below `usize::MAX`, and the
                // decrement follows the increment, so saturating ops are exact here.
                ctx.depth = ctx.depth.saturating_add(1);
                let plan = if c.parallel {
                    // Seed the agreement checks with the root's values so a
                    // disagreement names this group.
                    let mut flat = FlatFlags {
                        any_after: false,
                        parallel_decl: Some((canonical, true)),
                        fail_fast_decl: Some((canonical, c.fail_fast)),
                        fail_fast_disabled: !c.fail_fast,
                    };
                    let mut leaf_ids = self.expand_flat(&c.commands, ctx, &mut flat)?;
                    if flat.any_after {
                        leaf_ids = self.order_by_after(&leaf_ids)?;
                    }
                    CommandPlan::Stage {
                        leaf_ids,
                        parallel: true,
                        fail_fast: !flat.fail_fast_disabled,
                    }
                } else {
                    // Each entry runs as its own plan under its own schedule, as
                    // command-line names do.
                    let mut children = Vec::with_capacity(c.commands.len());
                    for sub in &c.commands {
                        children.push(self.expand_node(sub, ctx)?);
                    }
                    CommandPlan::Sequence { children, fail_fast: c.fail_fast }
                };
                ctx.depth = ctx.depth.saturating_sub(1);
                ctx.visited.remove(canonical);
                Ok(plan)
            }
            // Clones are materialized at load; this fires only for a Config
            // built outside the loader.
            CommandSpec::Clone(_) => Err(ExpandError::UnmaterializedClone(canonical.to_string())),
        }
    }

    /// Flatten one `parallel = true` group's entries into a single leaf list.
    fn expand_flat<'a>(
        &'a self,
        subs: &[String],
        ctx: &mut PlanCtx<'a>,
        flat: &mut FlatFlags<'a>,
    ) -> Result<Vec<CommandId>, ExpandError> {
        let mut out = Vec::new();
        for sub in subs {
            out.extend(self.expand_flat_node(sub, ctx, flat)?);
        }
        Ok(out)
    }

    fn expand_flat_node<'a>(
        &'a self,
        id: &str,
        ctx: &mut PlanCtx<'a>,
        flat: &mut FlatFlags<'a>,
    ) -> Result<Vec<CommandId>, ExpandError> {
        if let Some(err) = depth_guard(id, ctx) {
            return Err(err);
        }
        let (canonical, spec) = self
            .canonical_with_spec(id)
            .ok_or_else(|| ExpandError::Unknown(UnknownCommand::new(id)))?;
        match spec {
            CommandSpec::Exec(e) => {
                flat.any_after |= !e.after.is_empty();
                Ok(vec![CommandId::from(canonical)])
            }
            CommandSpec::Composite(c) => {
                if !ctx.visited.insert(canonical) {
                    return Err(ExpandError::Cycle(canonical.to_string()));
                }
                // A nested sequential group is rejected: running its steps
                // concurrently would break its declared order. Checked before
                // recursing so the error names the shallowest offender.
                check_schedule_flag(&mut flat.parallel_decl, "parallel", canonical, c.parallel)?;
                check_schedule_flag(&mut flat.fail_fast_decl, "fail_fast", canonical, c.fail_fast)?;
                if !c.fail_fast {
                    flat.fail_fast_disabled = true;
                }
                let mut out = Vec::new();
                ctx.depth = ctx.depth.saturating_add(1);
                for sub in &c.commands {
                    out.extend(self.expand_flat_node(sub, ctx, flat)?);
                }
                ctx.depth = ctx.depth.saturating_sub(1);
                ctx.visited.remove(canonical);
                Ok(out)
            }
            CommandSpec::Clone(_) => Err(ExpandError::UnmaterializedClone(canonical.to_string())),
        }
    }

    /// Check every `after` entry in every store names an exec command.
    ///
    /// Runs only on plan expansion, the one path with the extension and builtin
    /// stores, so a typo stays silent until the first `ops <cmd>`, `--dry-run`
    /// or `ops explain` (documented in `docs/configuration.md`).
    fn check_after_names(&self) -> Result<(), ExpandError> {
        let configured = self.config.commands.iter().map(|(k, v)| (k.as_str(), v));
        let stored = [&self.stack_commands, &self.extension_commands, &self.builtin_commands]
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.as_str(), v));
        for (step, spec) in configured.chain(stored) {
            let CommandSpec::Exec(e) = spec else { continue };
            for after in &e.after {
                match self.canonical_with_spec(after) {
                    Some((_, CommandSpec::Exec(_))) => {}
                    Some(_) => {
                        return Err(ExpandError::AfterComposite {
                            step: step.to_string(),
                            after: after.clone(),
                        })
                    }
                    None => {
                        return Err(ExpandError::UnknownAfter {
                            step: step.to_string(),
                            after: after.clone(),
                        })
                    }
                }
            }
        }
        Ok(())
    }

    /// `spec`'s `after` entries as canonical command names.
    #[must_use]
    pub fn after_ids(&self, spec: &ExecCommandSpec) -> Vec<&str> {
        spec.after
            .iter()
            .filter_map(|name| self.canonical_with_spec(name))
            .map(|(canonical, _)| canonical)
            .collect()
    }

    /// Reorder a parallel stage's leaves so each follows the steps it runs
    /// `after`, otherwise keeping list order.
    ///
    /// Steps move only within their run of non-exclusive steps, so stage
    /// boundaries stay as [`super::parallel::stage_lengths`] says. Listing
    /// dependencies first keeps `--raw` and the batch scheduler (which wires only
    /// backward edges) correct.
    ///
    /// # Errors
    ///
    /// [`ExpandError::AfterLaterStage`] when a dependency sits behind an
    /// exclusive step, [`ExpandError::AfterCycle`] when no order exists.
    fn order_by_after(&self, leaves: &[CommandId]) -> Result<Vec<CommandId>, ExpandError> {
        use std::collections::{BTreeSet, HashMap};

        let specs: Vec<Option<&ExecCommandSpec>> = leaves
            .iter()
            .map(|id| match self.resolve(id) {
                Some(CommandSpec::Exec(e)) => Some(e),
                _ => None,
            })
            .collect();
        let lengths =
            super::parallel::stage_lengths(specs.iter().map(|e| e.is_some_and(|e| e.exclusive)));
        let stage_of: Vec<usize> = lengths
            .into_iter()
            .enumerate()
            .flat_map(|(stage, len)| std::iter::repeat_n(stage, len))
            .collect();
        let mut positions: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, id) in leaves.iter().enumerate() {
            positions.entry(id.as_str()).or_default().push(at);
        }

        // Kahn's algorithm, always taking the earliest ready position: every
        // edge stays inside one stage, so stages cannot interleave.
        let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); leaves.len()];
        let mut blockers: Vec<usize> = vec![0; leaves.len()];
        let stages = leaves.iter().zip(&specs).zip(&stage_of);
        for (at, ((id, spec), stage)) in stages.enumerate() {
            let Some(spec) = spec else { continue };
            for after in self.after_ids(spec) {
                let found = positions.get(after).map_or(&[][..], Vec::as_slice);
                for &dep in found {
                    match stage_of.get(dep).map(|dep_stage| dep_stage.cmp(stage)) {
                        Some(std::cmp::Ordering::Greater) => {
                            return Err(ExpandError::AfterLaterStage {
                                step: id.to_string(),
                                after: after.to_string(),
                            })
                        }
                        Some(std::cmp::Ordering::Equal) => {
                            if let (Some(out), Some(count)) =
                                (dependents.get_mut(dep), blockers.get_mut(at))
                            {
                                out.push(at);
                                *count = count.saturating_add(1);
                            }
                        }
                        Some(std::cmp::Ordering::Less) | None => {}
                    }
                }
            }
        }
        let mut ready: BTreeSet<usize> = blockers
            .iter()
            .enumerate()
            .filter(|(_, count)| **count == 0)
            .map(|(at, _)| at)
            .collect();
        let mut order = Vec::with_capacity(leaves.len());
        while let Some(at) = ready.pop_first() {
            order.push(at);
            for &next in dependents.get(at).map_or(&[][..], Vec::as_slice) {
                if let Some(count) = blockers.get_mut(next) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
        if order.len() != leaves.len() {
            let steps = leaves
                .iter()
                .zip(&blockers)
                .filter(|(_, count)| **count > 0)
                .map(|(id, _)| id.to_string())
                .collect();
            return Err(ExpandError::AfterCycle { steps });
        }
        Ok(order.into_iter().filter_map(|at| leaves.get(at).cloned()).collect())
    }

    /// Resolve a leaf ID to an owned [`ExecCommandSpec`], with a typed
    /// [`ResolveExecError`] shared by the sequential and raw paths.
    pub(super) fn resolve_exec_leaf(&self, id: &str) -> Result<ExecCommandSpec, ResolveExecError> {
        match self.resolve(id) {
            Some(CommandSpec::Exec(e)) => Ok(e.clone()),
            Some(CommandSpec::Composite(_)) => {
                Err(ResolveExecError::CompositeInLeafPlan(id.to_string()))
            }
            Some(CommandSpec::Clone(_)) => Err(ResolveExecError::CloneInLeafPlan(id.to_string())),
            None => Err(ResolveExecError::Unknown(UnknownCommand::new(id))),
        }
    }

    /// Resolve command IDs to exec specs; `Err` carries the offending ID.
    pub(super) fn resolve_exec_specs(
        &self,
        command_ids: &[CommandId],
    ) -> Result<Vec<(CommandId, ExecCommandSpec)>, CommandId> {
        let mut steps = Vec::with_capacity(command_ids.len());
        for id in command_ids {
            match self.resolve(id) {
                // Owned specs are needed to move into spawned tasks.
                Some(CommandSpec::Exec(e)) => steps.push((id.clone(), e.clone())),
                _ => return Err(id.clone()),
            }
        }
        Ok(steps)
    }
}

/// Build an `alias → canonical_name` map from the stores in order; later
/// stores override earlier ones, and collisions are logged.
pub(super) fn build_alias_map<'a, I>(stores: I) -> std::collections::HashMap<String, String>
where
    I: IntoIterator<Item = &'a IndexMap<CommandId, CommandSpec>>,
{
    let mut map = std::collections::HashMap::new();
    for store in stores {
        for (name, spec) in store {
            for alias in spec.aliases() {
                if let Some(existing) = map.get(alias.as_str()) {
                    tracing::warn!(
                        alias = ?alias,
                        existing = ?existing,
                        new = ?name.as_str(),
                        "alias collision: later store overrides earlier"
                    );
                }
                map.insert(alias.clone(), name.to_string());
            }
        }
    }
    map
}
