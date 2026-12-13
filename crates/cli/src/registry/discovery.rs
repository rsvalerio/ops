//! Compiled-in extension discovery and stack/config filtering.

use ops_core::config::Config;
use ops_core::stack::Stack;
use ops_extension::Extension;
#[cfg(test)]
use ops_extension::ExtensionInfo;
use std::collections::BTreeMap;
use std::path::Path;
use tracing::{debug, warn};

/// Resolves the active stack from config override or auto-detection.
pub fn resolve_stack(config: &Config, workspace_root: &Path) -> Option<Stack> {
    Stack::resolve(config.stack.as_deref(), workspace_root)
}

/// Returns all compiled-in extensions as (`config_name`, extension) pairs, in
/// a deterministic order, unfiltered by config or stack.
pub fn collect_compiled_extensions(
    config: &Config,
    workspace_root: &Path,
) -> Vec<(&'static str, Box<dyn Extension>)> {
    // Log declining factories so `RUST_LOG=ops=debug` explains an inactive extension;
    // `slot` is a link-order index, not a stable identifier.
    let probed: Vec<(&'static str, Box<dyn Extension>)> = ops_extension::EXTENSION_REGISTRY
        .iter()
        .enumerate()
        .filter_map(|(slot, factory)| {
            let pair = factory(config, workspace_root);
            if pair.is_none() {
                debug!(
                    slot,
                    "extension factory declined to construct (returned None); compiled in but inactive"
                );
            }
            pair
        })
        .collect();
    // Linker order is unspecified and dedup is last-write-wins, so sort to make the
    // collision winner stable across builds.
    ops_extension::sort_compiled_extensions(probed)
}

/// Collect all built-in extensions, filtered by stack and then by `extensions.enabled`.
///
/// # Errors
///
/// Returns an error if any enabled extension is unavailable.
pub fn builtin_extensions(
    config: &Config,
    workspace_root: &Path,
) -> anyhow::Result<Vec<Box<dyn Extension>>> {
    let compiled = collect_compiled_extensions(config, workspace_root);
    builtin_extensions_from(compiled, config, workspace_root)
}

/// Same as [`builtin_extensions`] but consumes a pre-collected `compiled` vector,
/// so callers that already probed the factories don't probe twice.
pub fn builtin_extensions_from(
    compiled: Vec<(&'static str, Box<dyn Extension>)>,
    config: &Config,
    workspace_root: &Path,
) -> anyhow::Result<Vec<Box<dyn Extension>>> {
    let stack = resolve_stack(config, workspace_root);
    let compiled_names: std::collections::BTreeSet<&'static str> =
        compiled.iter().map(|(n, _)| *n).collect();
    let stack_filtered = filter_by_stack(compiled, stack);
    let available = dedup_compiled_extensions(stack_filtered);

    if let Some(s) = stack {
        debug!(stack = ?s, "stack resolved");
    } else {
        debug!("no stack detected, loading generic extensions only");
    }

    select_enabled(available, &compiled_names, stack, config.extensions.enabled.as_deref())
}

/// Generic extensions (`stack() == None`) always pass; stack-specific ones only on a match.
fn filter_by_stack(
    compiled: Vec<(&'static str, Box<dyn Extension>)>,
    detected: Option<Stack>,
) -> Vec<(&'static str, Box<dyn Extension>)> {
    compiled
        .into_iter()
        .filter(|(_, ext)| ext.stack().is_none_or(|ext_stack| detected == Some(ext_stack)))
        .collect()
}

/// Validate `enabled` against what is available, aggregating every missing entry and
/// distinguishing "stack-filtered" from "not compiled in".
fn select_enabled(
    mut available: std::collections::BTreeMap<&'static str, Box<dyn Extension>>,
    compiled_names: &std::collections::BTreeSet<&'static str>,
    detected_stack: Option<Stack>,
    enabled: Option<&[String]>,
) -> anyhow::Result<Vec<Box<dyn Extension>>> {
    let Some(enabled) = enabled else {
        let exts: Vec<Box<dyn Extension>> = available.into_values().collect();
        debug!(count = exts.len(), "stack-filtered extensions loaded");
        return Ok(exts);
    };

    let mut missing_not_compiled: Vec<&str> = Vec::new();
    let mut missing_stack_filtered: Vec<&str> = Vec::new();
    for name in enabled {
        if !available.contains_key(name.as_str()) {
            if compiled_names.contains(name.as_str()) {
                missing_stack_filtered.push(name.as_str());
            } else {
                missing_not_compiled.push(name.as_str());
            }
        }
    }
    if !missing_not_compiled.is_empty() || !missing_stack_filtered.is_empty() {
        let mut available_names: Vec<&'static str> = available.keys().copied().collect();
        available_names.sort_unstable();
        let stack_label = detected_stack
            .map_or_else(|| "no stack detected".to_string(), |s| s.as_str().to_string());
        let mut parts: Vec<String> = Vec::new();
        if !missing_not_compiled.is_empty() {
            parts.push(format!("not compiled in: {}", missing_not_compiled.join(", ")));
        }
        if !missing_stack_filtered.is_empty() {
            parts.push(format!(
                "compiled in but disabled for the current stack ({stack_label}): {}",
                missing_stack_filtered.join(", ")
            ));
        }
        anyhow::bail!(
            "extensions enabled in config but unavailable — {}; available: {}",
            parts.join("; "),
            available_names.join(", ")
        );
    }
    let exts: Vec<Box<dyn Extension>> =
        enabled.iter().filter_map(|name| available.remove(name.as_str())).collect();
    debug!(count = exts.len(), "extensions loaded from config");
    Ok(exts)
}

/// Collapse pairs into a map, warning on each duplicate `config_name`.
///
/// Last-write-wins, which is only deterministic because the input is sorted by
/// `ops_extension::sort_compiled_extensions`; other callers must sort the same way.
pub(super) fn dedup_compiled_extensions(
    pairs: Vec<(&'static str, Box<dyn Extension>)>,
) -> BTreeMap<&'static str, Box<dyn Extension>> {
    let mut available: BTreeMap<&'static str, Box<dyn Extension>> = BTreeMap::new();
    for (name, ext) in pairs {
        let new_ext_name = ext.name();
        if let Some(prev) = available.insert(name, ext) {
            warn!(
                config_name = name,
                first = prev.name(),
                second = new_ext_name,
                "duplicate compiled-in extension config_name; last-write-wins, the earlier extension is dropped"
            );
        }
    }
    available
}

/// Convert boxed extensions to trait-object references.
pub fn as_ext_refs(exts: &[Box<dyn Extension>]) -> Vec<&dyn Extension> {
    exts.iter().map(std::convert::AsRef::as_ref).collect()
}

/// Collect metadata/info for all extensions.
#[cfg(test)]
pub fn collect_extension_info(extensions: &[&dyn Extension]) -> Vec<ExtensionInfo> {
    extensions.iter().map(|e| e.info()).collect()
}
