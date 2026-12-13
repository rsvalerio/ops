//! Audit-tracked extension registration for commands and data providers.
//!
//! Collision policy is asymmetric: commands are last-write-wins so a later extension can
//! override a generic one; data providers are first-write-wins so a later extension cannot
//! take over a content source an earlier one claimed. Every collision is warned about.

use super::discovery::{as_ext_refs, builtin_extensions, builtin_extensions_from};
use ops_core::config::Config;
use ops_extension::{CommandRegistry, DataRegistry, Extension};
use std::path::Path;
use tracing::debug;

/// Owner of a registry key, shared by the command and data-provider audits.
#[derive(Clone)]
pub(super) enum Owner {
    PreExisting,
    Extension(&'static str),
}

/// Seed the owner map with keys already in the registry as `PreExisting`.
/// Later extensions see each other through the in-loop inserts, not this snapshot.
pub(super) fn snapshot_initial_owners<I, K>(keys: I) -> std::collections::HashMap<K, Owner>
where
    I: IntoIterator<Item = K>,
    K: std::hash::Hash + Eq,
{
    let mut owners = std::collections::HashMap::new();
    for k in keys {
        owners.entry(k).or_insert(Owner::PreExisting);
    }
    owners
}

/// Collision-resolution policy on duplicate keys.
#[derive(Clone, Copy)]
enum InsertPolicy {
    LastWriteWins,
    FirstWriteWins,
}

/// Per-policy warn messages for the shared audit pipeline.
struct AuditPolicy {
    policy: InsertPolicy,
    kind_field: &'static str,
    in_ext_duplicate: &'static str,
    cross_ext_collision: &'static str,
    pre_existing_collision: &'static str,
}

const COMMAND_AUDIT: AuditPolicy = AuditPolicy {
    policy: InsertPolicy::LastWriteWins,
    kind_field: "command",
    in_ext_duplicate:
        "extension registered the same command id more than once; the later registration shadows the earlier within this extension",
    cross_ext_collision:
        "duplicate command registration; the later extension shadows the earlier one",
    pre_existing_collision:
        "extension command shadows an entry already present in the registry (e.g. a config-defined command)",
};

const DATA_PROVIDER_AUDIT: AuditPolicy = AuditPolicy {
    policy: InsertPolicy::FirstWriteWins,
    kind_field: "provider",
    in_ext_duplicate:
        "extension registered the same data provider name more than once; first-write-wins keeps the earlier registration within this extension and the later ones are dropped",
    cross_ext_collision:
        "duplicate data provider registration; first-write-wins keeps the earlier extension's provider and the later one is dropped",
    pre_existing_collision:
        "extension data provider would shadow an entry already present in the registry; first-write-wins keeps the existing one",
};

/// Classify one (key, `ext_name`) against `owners` and warn on collisions.
/// Returns `true` if the caller should install the entry.
fn classify_and_warn_collision(
    owners: &mut std::collections::HashMap<String, Owner>,
    key: &str,
    ext_name: &'static str,
    audit: &AuditPolicy,
) -> bool {
    // Look up before allocating the owned key. `map_or_else` would need two `&mut owners`
    // borrows at once, which the borrow checker rejects.
    #[allow(clippy::option_if_let_else)]
    if let Some(prev) = owners.get_mut(key) {
        match prev {
            Owner::Extension(prev_name) if *prev_name != ext_name => {
                tracing::warn!(
                    target: "ops::registry",
                    kind = %audit.kind_field,
                    key = %key,
                    first = %prev_name,
                    second = %ext_name,
                    "{}",
                    audit.cross_ext_collision,
                );
                match audit.policy {
                    InsertPolicy::LastWriteWins => {
                        *prev = Owner::Extension(ext_name);
                        true
                    }
                    InsertPolicy::FirstWriteWins => false,
                }
            }
            Owner::PreExisting => {
                tracing::warn!(
                    target: "ops::registry",
                    kind = %audit.kind_field,
                    key = %key,
                    second = %ext_name,
                    "{}",
                    audit.pre_existing_collision,
                );
                match audit.policy {
                    InsertPolicy::LastWriteWins => {
                        *prev = Owner::Extension(ext_name);
                        true
                    }
                    InsertPolicy::FirstWriteWins => false,
                }
            }
            Owner::Extension(_) => {
                // Same-extension duplicates are drained upstream by `take_duplicate_inserts`.
                debug_assert!(
                    false,
                    "in-extension duplicates must be drained upstream via take_duplicate_inserts (kind={}, key={}, extension={})",
                    audit.kind_field, key, ext_name,
                );
                matches!(audit.policy, InsertPolicy::LastWriteWins)
            }
        }
    } else {
        owners.insert(key.to_string(), Owner::Extension(ext_name));
        true
    }
}

/// Warn on each in-extension duplicate drained from `take_duplicate_inserts`.
fn warn_in_extension_duplicates<I, T>(duplicates: I, ext_name: &'static str, audit: &AuditPolicy)
where
    I: IntoIterator<Item = T>,
    T: std::fmt::Display,
{
    for dup in duplicates {
        tracing::warn!(
            target: "ops::registry",
            kind = %audit.kind_field,
            key = %dup,
            extension = ext_name,
            "{}",
            audit.in_ext_duplicate,
        );
    }
}

/// Collect all commands from registered extensions into a registry —
/// **last-write-wins** on duplicate command ids.
pub fn register_extension_commands(extensions: &[&dyn Extension], registry: &mut CommandRegistry) {
    let mut owners = snapshot_initial_owners(registry.keys().map(std::string::ToString::to_string));
    for ext in extensions {
        debug!(extension = ext.name(), action = "commands", "registering");
        let mut local = CommandRegistry::new();
        ext.register_commands(&mut local);
        warn_in_extension_duplicates(local.take_duplicate_inserts(), ext.name(), &COMMAND_AUDIT);
        for (id, spec) in local {
            if classify_and_warn_collision(&mut owners, id.as_ref(), ext.name(), &COMMAND_AUDIT) {
                registry.insert(id, spec);
            }
        }
    }
}

/// Collect all data providers from registered extensions —
/// **first-write-wins** on duplicate provider names.
pub fn register_extension_data_providers(
    extensions: &[&dyn Extension],
    registry: &mut DataRegistry,
) {
    let mut owners =
        snapshot_initial_owners(registry.provider_names().into_iter().map(str::to_string));
    for ext in extensions {
        debug!(extension = ext.name(), action = "data_providers", "registering");
        let mut local = DataRegistry::new();
        ext.register_data_providers(&mut local);
        warn_in_extension_duplicates(
            local.take_duplicate_inserts(),
            ext.name(),
            &DATA_PROVIDER_AUDIT,
        );
        for (name, provider) in local {
            if classify_and_warn_collision(&mut owners, &name, ext.name(), &DATA_PROVIDER_AUDIT) {
                // `true` means `name` is unowned, so `register` returns `None`.
                let _ = registry.register(name, provider);
            }
        }
    }
}

/// Build a `DataRegistry` from all enabled extensions in one call.
pub fn build_data_registry(config: &Config, workspace_root: &Path) -> anyhow::Result<DataRegistry> {
    let exts = builtin_extensions(config, workspace_root)?;
    let mut registry = DataRegistry::new();
    register_extension_data_providers(&as_ext_refs(&exts), &mut registry);
    Ok(registry)
}

/// Same as [`build_data_registry`] but consumes a pre-collected `compiled` vector.
pub fn build_data_registry_from(
    compiled: Vec<(&'static str, Box<dyn Extension>)>,
    config: &Config,
    workspace_root: &Path,
) -> anyhow::Result<DataRegistry> {
    let exts = builtin_extensions_from(compiled, config, workspace_root)?;
    let mut registry = DataRegistry::new();
    register_extension_data_providers(&as_ext_refs(&exts), &mut registry);
    Ok(registry)
}
