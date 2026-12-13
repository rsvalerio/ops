//! Extension trait, type flags, info, and registries.

use crate::data::DataRegistry;
use indexmap::IndexMap;
use ops_core::config::{CommandId, CommandSpec, Config};
pub use ops_core::stack::Stack;
use std::path::Path;

/// Factory that creates an extension from config and workspace root; `None` means its
/// prerequisites are unmet (wrong stack, missing tool, disabled) and it stays inactive.
///
/// The returned `&'static str` is the config name (the `extensions.enabled` key). It should
/// equal [`Extension::name`], which diagnostics report, but nothing checks that;
/// `impl_extension!` derives both from one constant.
pub type ExtensionFactory = fn(&Config, &Path) -> Option<(&'static str, Box<dyn Extension>)>;

/// Link-time slice of all extension factories, filled by `impl_extension!`'s `factory:` arm.
///
/// `linkme` slot order is unspecified and can change between builds with no source change:
/// resolve `config_name` collisions through [`sort_compiled_extensions`], never by position.
/// Config names are not checked for uniqueness.
#[linkme::distributed_slice]
pub static EXTENSION_REGISTRY: [ExtensionFactory];

/// Impose a deterministic total order on probed extension factory results.
///
/// Consumers collapse the pairs into a map, so without sorting by
/// `(config_name, Extension::name())` link order would pick the collision winner.
#[must_use]
pub fn sort_compiled_extensions(
    mut pairs: Vec<(&'static str, Box<dyn Extension>)>,
) -> Vec<(&'static str, Box<dyn Extension>)> {
    pairs.sort_by(|(a_config, a_ext), (b_config, b_ext)| {
        a_config.cmp(b_config).then_with(|| a_ext.name().cmp(b_ext.name()))
    });
    pairs
}

bitflags::bitflags! {
    /// Capability flags an extension declares: data source, command, or both.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct ExtensionType: u8 {
        /// The extension registers one or more data providers.
        const DATASOURCE = 0b01;
        /// The extension registers one or more commands.
        const COMMAND    = 0b10;
    }
}

impl ExtensionType {
    /// Returns `true` when the `DATASOURCE` flag is set.
    #[must_use]
    pub const fn is_datasource(self) -> bool {
        self.contains(Self::DATASOURCE)
    }

    /// Returns `true` when the `COMMAND` flag is set.
    #[must_use]
    pub const fn is_command(self) -> bool {
        self.contains(Self::COMMAND)
    }
}

/// Metadata describing an extension.
///
/// `#[non_exhaustive]` so adding a field is not a `SemVer` break; construct it
/// outside this crate via [`ExtensionInfo::new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExtensionInfo {
    pub name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub types: ExtensionType,
    pub command_names: &'static [&'static str],
    pub data_provider_name: Option<&'static str>,
    pub stack: Option<Stack>,
}

impl ExtensionInfo {
    /// Build an `ExtensionInfo` from `name` with every other field empty.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            shortname: name,
            description: "",
            types: ExtensionType::empty(),
            command_names: &[],
            data_provider_name: None,
            stack: None,
        }
    }
}

/// Registry of command ID → `CommandSpec` (from config + extensions), in insertion order.
///
/// [`CommandRegistry::insert`] records re-inserted keys so the CLI can warn when one
/// extension registers the same id twice instead of silently dropping the first.
#[derive(Debug, Default)]
pub struct CommandRegistry {
    inner: IndexMap<CommandId, CommandSpec>,
    duplicate_inserts: Vec<CommandId>,
}

// Manual `Clone`: the duplicate-insert audit trail is per-instance; copying it would
// make a clone report phantom warnings.
impl Clone for CommandRegistry {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone(), duplicate_inserts: Vec::new() }
    }
}

impl CommandRegistry {
    /// Creates an empty registry with a cleared duplicate-insert audit trail.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a command, returning the value it replaced, if any.
    ///
    /// Last-write-wins so config `[commands.*]` can shadow extension commands (unlike
    /// first-write-wins [`crate::DataRegistry::register`]). Each re-insert is recorded
    /// for [`Self::take_duplicate_inserts`].
    pub fn insert(&mut self, id: CommandId, spec: CommandSpec) -> Option<CommandSpec> {
        match self.inner.entry(id) {
            indexmap::map::Entry::Occupied(mut occupied) => {
                self.duplicate_inserts.push(occupied.key().clone());
                Some(occupied.insert(spec))
            }
            indexmap::map::Entry::Vacant(vacant) => {
                vacant.insert(spec);
                None
            }
        }
    }

    /// Drain ids that were re-inserted since the last drain.
    pub fn take_duplicate_inserts(&mut self) -> Vec<CommandId> {
        std::mem::take(&mut self.duplicate_inserts)
    }
}

// Only `Deref`, not `DerefMut`, so mutations cannot bypass the audit trail in `insert`.
// The `IndexMap` target is public API: insertion order drives `--list` ordering.
impl std::ops::Deref for CommandRegistry {
    type Target = IndexMap<CommandId, CommandSpec>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl IntoIterator for CommandRegistry {
    type Item = (CommandId, CommandSpec);
    type IntoIter = indexmap::map::IntoIter<CommandId, CommandSpec>;
    /// Consumes the registry in insertion order, dropping the duplicate-insert audit trail.
    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_iter()
    }
}

impl<'a> IntoIterator for &'a CommandRegistry {
    type Item = (&'a CommandId, &'a CommandSpec);
    type IntoIter = indexmap::map::Iter<'a, CommandId, CommandSpec>;
    /// Iterates in registration order (config commands first), which `--list` relies on.
    fn into_iter(self) -> Self::IntoIter {
        self.inner.iter()
    }
}

impl FromIterator<(CommandId, CommandSpec)> for CommandRegistry {
    /// Warns on each duplicate id here, since `collect()` callers never see the audit trail.
    fn from_iter<I: IntoIterator<Item = (CommandId, CommandSpec)>>(iter: I) -> Self {
        let mut reg = Self::new();
        for (id, spec) in iter {
            reg.insert(id, spec);
        }
        for dup in reg.take_duplicate_inserts() {
            tracing::warn!(
                command_id = %dup.as_str(),
                "CommandRegistry::from_iter: duplicate command id; later spec overrode earlier — \
                 collect/from_iter drained audit trail in place of explicit insert callers"
            );
        }
        reg
    }
}

/// Extension: registers commands and/or data providers.
pub trait Extension: Send + Sync {
    /// The extension's unique registry identifier (e.g. `"about-rust"`).
    fn name(&self) -> &'static str;

    /// One-line human-readable description for listings; empty by default.
    fn description(&self) -> &'static str {
        ""
    }

    /// Short display name for compact output; defaults to [`Extension::name`].
    fn shortname(&self) -> &'static str {
        self.name()
    }

    /// Capability flags (datasource, command, both); empty by default.
    fn types(&self) -> ExtensionType {
        ExtensionType::empty()
    }

    /// Command ids this extension registers, for listings only; keep in sync with `register_commands`.
    fn command_names(&self) -> &'static [&'static str] {
        &[]
    }

    /// Name of the single data provider this extension registers, if any.
    fn data_provider_name(&self) -> Option<&'static str> {
        None
    }

    /// Toolchain stack this extension is specific to; `None` means stack-agnostic.
    fn stack(&self) -> Option<Stack> {
        None
    }

    /// Aggregates the accessor methods into an [`ExtensionInfo`] snapshot.
    fn info(&self) -> ExtensionInfo {
        ExtensionInfo {
            name: self.name(),
            shortname: self.shortname(),
            description: self.description(),
            types: self.types(),
            command_names: self.command_names(),
            data_provider_name: self.data_provider_name(),
            stack: self.stack(),
        }
    }

    /// Registers the extension's commands (last-write-wins; see [`CommandRegistry::insert`]).
    fn register_commands(&self, registry: &mut CommandRegistry);

    /// Registers data providers (first-write-wins; see [`DataRegistry::register`]); default none.
    fn register_data_providers(&self, _registry: &mut DataRegistry) {}
}
