//! Resolves the components a skill request covers, on any stack.

use std::collections::HashSet;
use std::path::Path;

use anyhow::Context as _;
use ops_about::units::{PROJECT_UNITS_PROVIDER, UnitRecord};
use ops_core::project_identity::ProjectUnit;
use ops_extension::{DataProviderError, DataRegistry};

use crate::{ReviewTarget, provider_context, try_fetch_review_targets};

/// Path of a component that is the whole project.
const ROOT_PATH: &str = ".";
/// Name of a whole-project component whose directory has none, such as `/`.
const UNNAMED_PROJECT: &str = "project";

/// The components of a project, and whether they had to be guessed.
#[derive(Debug)]
pub struct Components {
    /// One entry per component; never empty.
    pub targets: Vec<ReviewTarget>,
    /// The stack reported no component, so `targets` is the whole project.
    pub whole_project: bool,
}

/// `review_targets` when the stack registers it, else its `project_units`,
/// else the whole project as one component.
///
/// # Errors
///
/// A registered provider failed or returned a malformed payload.
pub fn resolve_components(
    registry: &DataRegistry,
    workspace_root: &Path,
) -> anyhow::Result<Components> {
    let targets = match try_fetch_review_targets(registry, workspace_root)? {
        Some(review) => review.targets,
        None => unit_targets(&fetch_units(registry, workspace_root)?),
    };
    if targets.is_empty() {
        return Ok(Components {
            targets: vec![project_target(workspace_root)],
            whole_project: true,
        });
    }
    Ok(Components { targets, whole_project: false })
}

/// The stack's project units; empty when it registers no provider.
fn fetch_units(registry: &DataRegistry, workspace_root: &Path) -> anyhow::Result<Vec<ProjectUnit>> {
    let mut ctx = provider_context(workspace_root);
    match registry.provide(PROJECT_UNITS_PROVIDER, &mut ctx) {
        Ok(payload) => serde_json::from_value(payload)
            .with_context(|| format!("decoding {PROJECT_UNITS_PROVIDER} payload")),
        Err(DataProviderError::NotFound(_)) => Ok(Vec::new()),
        Err(err) => {
            Err(anyhow::Error::new(err).context(format!("collecting {PROJECT_UNITS_PROVIDER}")))
        }
    }
}

/// Units inside the project, one per directory, uniquely named.
fn unit_targets(units: &[ProjectUnit]) -> Vec<ReviewTarget> {
    let mut seen = HashSet::new();
    let mut named: Vec<(String, String)> = units
        .iter()
        .map(UnitRecord::from_unit)
        .filter(|unit| unit.in_tree && seen.insert(unit.manifest_dir.clone()))
        .map(|unit| (unit.name, unit.manifest_dir))
        .collect();
    disambiguate_target_names(&mut named);
    named.into_iter().map(|(name, path)| ReviewTarget { name, path }).collect()
}

fn project_target(workspace_root: &Path) -> ReviewTarget {
    let name = workspace_root
        .file_name()
        .map_or_else(|| UNNAMED_PROJECT.to_string(), |name| name.to_string_lossy().into_owned());
    ReviewTarget { name, path: ROOT_PATH.to_string() }
}

/// Make every `(name, path)` target name unique by appending the path to names
/// that repeat; the name is the subtask's only identity.
pub fn disambiguate_target_names(targets: &mut [(String, String)]) {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut duplicates: HashSet<String> = HashSet::new();
    for (name, _) in targets.iter() {
        if !seen.insert(name.as_str()) {
            duplicates.insert(name.clone());
        }
    }
    for (name, path) in targets.iter_mut() {
        if duplicates.contains(name.as_str()) {
            *name = format!("{name} ({path})");
        }
    }
}

/// Fail unless every target is a directory inside the project. Providers build
/// paths from manifest text, which can name a missing or symlinked-out folder,
/// or be relative to a workspace root above `workspace_root`.
///
/// # Errors
///
/// `workspace_root` cannot be resolved, or a target is not such a directory.
pub fn require_target_dirs(targets: &[ReviewTarget], workspace_root: &Path) -> anyhow::Result<()> {
    let root = workspace_root
        .canonicalize()
        .with_context(|| format!("resolving {}", workspace_root.display()))?;
    for ReviewTarget { name, path } in targets {
        let resolved = root.join(path).canonicalize().ok().filter(|dir| dir.is_dir());
        match resolved {
            None => anyhow::bail!(
                "component {name:?} has no directory at {path:?} under {}; run this from the \
                 project root, or leave the component out with --component",
                root.display()
            ),
            Some(dir) if !dir.starts_with(&root) => anyhow::bail!(
                "component {name:?} at {path:?} resolves outside the project; leave it out with \
                 --component"
            ),
            Some(_) => {}
        }
    }
    Ok(())
}
