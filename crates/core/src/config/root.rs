//! The root [`Config`] type: its fields, construction, and validation.
//!
//! Command-spec validation lives here because cycle and unknown-reference
//! checks need the whole command map.

use super::commands::CommandSpec;
use super::sections::{
    AboutConfig, BacklogSection, BumpSection, CargoSection, DataConfig, ExtensionConfig,
    FoundationSection, LintActionsSection, OutputConfig,
};
use super::theme_types::ThemeConfig;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Maximum composite expansion depth; mirrors the runner's `MAX_DEPTH` so
/// configs accepted at load time are also accepted at run time.
pub const MAX_COMPOSITE_DEPTH: usize = 100;

/// Root configuration structure.
///
/// `Default` is test-only so a production path cannot silently fall back to
/// a blank `Config`; use [`Config::empty`] explicitly instead.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub output: OutputConfig,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub commands: IndexMap<String, CommandSpec>,
    /// `[extend.<target>]` sections, applied after every layer has merged and
    /// kept so diagnostics can show what was declared.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub extend: IndexMap<String, super::extend::ExtendEntry>,
    /// `[skip.<composite>]` tables: steps left out of a composite, each with its reason.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub skip: IndexMap<String, super::skip::SkippedSteps>,
    #[serde(default, skip_serializing_if = "DataConfig::is_default")]
    pub data: DataConfig,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub themes: IndexMap<String, ThemeConfig>,
    #[serde(default, skip_serializing_if = "ExtensionConfig::is_default")]
    pub extensions: ExtensionConfig,
    #[serde(default, skip_serializing_if = "AboutConfig::is_default")]
    pub about: AboutConfig,
    /// `[backlog]`; when empty the CLI falls back to `backlog.config.yml`.
    #[serde(default, skip_serializing_if = "BacklogSection::is_default")]
    pub backlog: BacklogSection,
    /// `[foundation]` — waivers for the Rust foundation check.
    #[serde(default, skip_serializing_if = "FoundationSection::is_default")]
    pub foundation: FoundationSection,
    /// `[lint_actions]` — the allow-list for `ops lint-actions`.
    #[serde(default, skip_serializing_if = "LintActionsSection::is_default")]
    pub lint_actions: LintActionsSection,
    /// `[bump]` — commit types and release tags.
    #[serde(default, skip_serializing_if = "BumpSection::is_default")]
    pub bump: BumpSection,
    /// `[cargo]` switches for the cargo commands ops runs.
    #[serde(default, skip_serializing_if = "CargoSection::is_default")]
    pub cargo: CargoSection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<String>,
    /// Where `clone` / `[extend]` entries came from, for plan output.
    /// Runtime-only: never read from or written to a config file.
    #[serde(skip)]
    pub provenance: CommandProvenance,
}

/// Where the loader's `clone`, `[extend]` and `[skip]` passes put a `commands` entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandProvenance {
    /// Clone name → what it was cloned from.
    pub clones: IndexMap<String, CloneOrigin>,
    /// Stack defaults a loader pass changed and copied into `commands`.
    pub extended_stack_defaults: Vec<String>,
}

/// One materialized `clone = "<source>"` declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloneOrigin {
    /// The cloned command's name.
    pub source: String,
    /// Whether the declaration set its own `exclusive`.
    pub exclusive_overridden: bool,
}

/// Mutable state threaded through [`Config::walk_composite`].
///
/// `visiting` is the current DFS path (cycle signal), cleared between roots;
/// `validated` memoises each fully validated node's subtree height and is
/// never cleared, which keeps the walk linear.
#[derive(Debug, Default)]
pub struct CompositeWalk<'a> {
    visiting: std::collections::HashSet<&'a str>,
    validated: std::collections::HashMap<&'a str, usize>,
}

#[cfg(test)]
impl CompositeWalk<'_> {
    /// Whether the DFS path set is empty.
    pub fn path_is_empty(&self) -> bool {
        self.visiting.is_empty()
    }
}

impl Config {
    /// A blank `Config` for the load-failure fallback and init scaffolding.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            output: OutputConfig::default(),
            commands: IndexMap::default(),
            extend: IndexMap::default(),
            skip: IndexMap::default(),
            data: DataConfig::default(),
            themes: IndexMap::default(),
            extensions: ExtensionConfig::default(),
            about: AboutConfig::default(),
            backlog: BacklogSection::default(),
            foundation: FoundationSection::default(),
            lint_actions: LintActionsSection::default(),
            bump: BumpSection::default(),
            cargo: CargoSection::default(),
            stack: None,
            provenance: CommandProvenance::default(),
        }
    }

    /// Drop from each materialized stack default the aliases that the config's own commands use as
    /// a name or an alias. They already win at dispatch, but [`Config::validate`] would refuse
    /// the pair once the default sits beside them.
    pub(super) fn yield_default_aliases(&mut self) {
        let defaults = &self.provenance.extended_stack_defaults;
        let taken: std::collections::HashSet<String> = self
            .commands
            .iter()
            .filter(|(name, _)| !defaults.contains(name))
            .flat_map(|(name, spec)| std::iter::once(name).chain(spec.aliases()))
            .cloned()
            .collect();
        for name in defaults {
            let aliases = match self.commands.get_mut(name) {
                Some(CommandSpec::Exec(e)) => &mut e.aliases,
                Some(CommandSpec::Composite(c)) => &mut c.aliases,
                Some(CommandSpec::Clone(_)) | None => continue,
            };
            aliases.retain(|alias| !taken.contains(alias));
        }
    }

    /// Validate all command specs; run by the loader on every invocation.
    ///
    /// Composite reference, cycle and depth checks are not run here: they need
    /// stack and extension command names the loader does not have (see
    /// [`Config::validate_commands`]); the runner re-checks them at dispatch.
    ///
    /// # Errors
    ///
    /// If an exec spec or theme is invalid, an `after` chain cycles, or alias
    /// hygiene fails.
    pub fn validate(&self) -> anyhow::Result<()> {
        for (name, spec) in &self.commands {
            if let CommandSpec::Exec(exec) = spec {
                exec.validate(name)?;
            }
            // The loader materializes clones before validate, so a Clone variant here
            // came from a document that bypassed the loader.
            if let CommandSpec::Clone(decl) = spec {
                anyhow::bail!(
                    "command '{name}': clone of '{}' was not materialized; ops resolves \
                     clones at config load time",
                    decl.clone_source()
                );
            }
        }
        // An unbounded theme `left_pad` would reach `" ".repeat(n)` and abort.
        for (name, theme) in &self.themes {
            theme.validate(name)?;
        }
        self.validate_after()?;
        let own_names: std::collections::HashSet<&str> =
            self.commands.keys().map(String::as_str).collect();
        self.validate_aliases(&own_names)
    }

    /// Validate exec specs and composite references against `config.commands`
    /// plus `externals` (stack defaults and extension command ids).
    /// # Errors
    ///
    /// If any exec spec is invalid, a composite references an unknown command,
    /// a composite cycles, expansion exceeds [`MAX_COMPOSITE_DEPTH`], or an
    /// alias collides with a command name or with another command's alias.
    pub fn validate_commands(&self, externals: &[&str]) -> anyhow::Result<()> {
        self.validate()?;

        let known: std::collections::HashSet<&str> =
            self.commands.keys().map(String::as_str).chain(externals.iter().copied()).collect();

        // `validated` is carried across sibling roots, keeping the pass O(V+E).
        let mut state = CompositeWalk::default();
        for (name, spec) in &self.commands {
            if let CommandSpec::Composite(_) = spec {
                state.visiting.clear();
                self.walk_composite(name, &known, &mut state, 0)?;
            }
        }

        self.validate_aliases(&known)
    }

    /// Reject `after` cycles, using an explicit stack so a long chain cannot
    /// overflow. Names the config does not define carry no `after`, so they
    /// are skipped.
    fn validate_after(&self) -> anyhow::Result<()> {
        let canonical = |name: &'_ str| -> Option<&str> {
            self.commands
                .get_key_value(name)
                .map(|(key, _)| key.as_str())
                .or_else(|| self.resolve_alias(name))
        };
        let edges: std::collections::HashMap<&str, Vec<&str>> = self
            .commands
            .iter()
            .filter_map(|(name, spec)| match spec {
                CommandSpec::Exec(e) if !e.after.is_empty() => {
                    Some((name.as_str(), e.after.iter().filter_map(|a| canonical(a)).collect()))
                }
                _ => None,
            })
            .collect();
        let deps = |name: &str| edges.get(name).map_or(&[][..], Vec::as_slice).iter();

        let mut finished: std::collections::HashSet<&str> = std::collections::HashSet::new();
        let mut on_path: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for name in self.commands.keys().map(String::as_str) {
            if !edges.contains_key(name) || finished.contains(name) {
                continue;
            }
            on_path.insert(name);
            let mut path = vec![(name, deps(name))];
            while let Some((node, pending)) = path.last_mut() {
                let node = *node;
                let Some(&next) = pending.next() else {
                    on_path.remove(node);
                    finished.insert(node);
                    path.pop();
                    continue;
                };
                if finished.contains(next) {
                    continue;
                }
                if !on_path.insert(next) {
                    let cycle: Vec<&str> = path
                        .iter()
                        .map(|(step, _)| *step)
                        .skip_while(|step| *step != next)
                        .chain(std::iter::once(next))
                        .collect();
                    anyhow::bail!("command '{next}': `after` cycle: {}", cycle.join(" after "));
                }
                path.push((next, deps(next)));
            }
        }
        Ok(())
    }

    /// Alias hygiene.
    ///
    /// Dispatch matches the literal name before aliases, so an alias equal to
    /// a command name is dead; two commands sharing an alias resolve by config
    /// order. A narrower `known` only misses external names, never false-positives.
    ///
    /// # Errors
    ///
    /// If an alias collides with a name in `known`, or two commands declare
    /// the same alias.
    /// # Errors
    ///
    /// If an alias collides with a name in `known`, or two commands declare
    /// the same alias.
    fn validate_aliases(&self, known: &std::collections::HashSet<&str>) -> anyhow::Result<()> {
        let mut alias_owner: std::collections::HashMap<&str, &str> =
            std::collections::HashMap::new();
        for (name, spec) in &self.commands {
            for alias in spec.aliases() {
                let alias_str = alias.as_str();
                if known.contains(alias_str) {
                    anyhow::bail!(
                        "command '{name}': alias '{alias_str}' collides with an existing \
                         command name; the alias would be silently dead because the literal \
                         name takes precedence at dispatch"
                    );
                }
                if let Some(prior) = alias_owner.insert(alias_str, name.as_str()) {
                    anyhow::bail!(
                        "alias '{alias_str}' is declared by both commands '{prior}' and \
                         '{name}'; alias resolution would silently pick whichever command \
                         appears first in config order"
                    );
                }
            }
        }
        Ok(())
    }

    /// Recursive composite walker.
    ///
    /// If this call inserted `name` into `visiting` it removes it on every exit
    /// path. Dropping the `validated` memo makes shared subtrees exponential
    /// (a repo-supplied diamond chain hangs `ops`) while tests still pass.
    pub(crate) fn walk_composite<'a>(
        &'a self,
        name: &'a str,
        known: &std::collections::HashSet<&'a str>,
        state: &mut CompositeWalk<'a>,
        depth: usize,
    ) -> anyhow::Result<usize> {
        // The memo stores subtree height, since depth is measured from the root we
        // entered by: a node validated shallow can still exceed the limit deeper.
        if let Some(&height) = state.validated.get(name) {
            if depth.saturating_add(height) > MAX_COMPOSITE_DEPTH {
                anyhow::bail!(
                    "command '{name}': composite expansion exceeded depth limit {MAX_COMPOSITE_DEPTH}"
                );
            }
            return Ok(height);
        }
        if depth > MAX_COMPOSITE_DEPTH {
            anyhow::bail!(
                "command '{name}': composite expansion exceeded depth limit {MAX_COMPOSITE_DEPTH}"
            );
        }
        if !state.visiting.insert(name) {
            // The prior insertion belongs to an ancestor frame, which removes it.
            anyhow::bail!("command '{name}': cycle detected in composite command");
        }
        // Single result binding so the `remove` below runs on every path.
        let mut result: anyhow::Result<usize> = Ok(0);
        let mut height = 0usize;
        if let Some(CommandSpec::Composite(c)) = self.commands.get(name) {
            for sub in &c.commands {
                let sub_str = sub.as_str();
                if !known.contains(sub_str) {
                    result = Err(anyhow::anyhow!(
                        "command '{name}': references unknown command '{sub_str}'"
                    ));
                    break;
                }
                // Externals are opaque here; their own validation covers their cycles.
                if let Some(CommandSpec::Composite(_)) = self.commands.get(sub_str) {
                    let next = depth.saturating_add(1);
                    match self.walk_composite(sub_str, known, state, next) {
                        Ok(child_height) => {
                            height = height.max(child_height.saturating_add(1));
                        }
                        Err(e) => {
                            result = Err(e);
                            break;
                        }
                    }
                }
            }
        }
        state.visiting.remove(name);
        if result.is_ok() {
            // Only a fully validated subtree is memoised, so errors surface from every root.
            state.validated.insert(name, height);
            result = Ok(height);
        }
        result
    }

    /// Find the canonical command name for an alias.
    #[must_use]
    pub fn resolve_alias(&self, alias: &str) -> Option<&str> {
        for (name, spec) in &self.commands {
            if spec.aliases().iter().any(|a| a == alias) {
                return Some(name.as_str());
            }
        }
        None
    }
}

/// Test-only; production uses [`Config::empty`] or the loader.
#[cfg(any(test, feature = "test-support"))]
impl Default for Config {
    fn default() -> Self {
        Self::empty()
    }
}
