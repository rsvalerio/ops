//! Workspace inheritance resolution for Cargo.toml manifests.

use std::collections::BTreeMap;

use crate::types::{
    CargoToml, DepSpec, DetailedDepSpec, InheritableField, InheritableString, InheritableVec,
    PublishSpec, ReadmeSpec,
};

/// Error during workspace inheritance resolution.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum InheritanceError {
    /// Dependency marked as `workspace = true` but not found in workspace.
    #[error("dependency '{name}' (in [{section}]) not found in workspace.dependencies")]
    MissingWorkspaceDependency {
        /// Name of the dependency declared with `workspace = true`.
        name: String,
        /// Manifest section the declaration appeared in.
        section: &'static str,
    },
}

impl CargoToml {
    /// Merges inherited dependencies (workspace = true) with workspace definitions.
    ///
    /// # Errors
    ///
    /// [`InheritanceError`] if a `workspace = true` dependency is missing from the workspace.
    pub fn resolve_inheritance(&mut self) -> Result<(), InheritanceError> {
        let Some(ws) = &self.workspace else {
            return Ok(());
        };

        let ws_deps = &ws.dependencies;

        resolve_deps_inheritance(&mut self.dependencies, ws_deps, "dependencies")?;
        resolve_deps_inheritance(&mut self.dev_dependencies, ws_deps, "dev-dependencies")?;
        resolve_deps_inheritance(&mut self.build_dependencies, ws_deps, "build-dependencies")?;

        Ok(())
    }

    /// Resolves package fields inherited from `workspace.package`.
    pub fn resolve_package_inheritance(&mut self) {
        let Some(pkg) = &mut self.package else {
            return;
        };
        let Some(ws) = &self.workspace else {
            return;
        };
        let Some(ws_pkg) = &ws.package else {
            return;
        };

        resolve_string_field(&mut pkg.version, ws_pkg.version.as_deref());
        resolve_string_field(&mut pkg.edition, ws_pkg.edition.as_deref());
        resolve_string_field(&mut pkg.rust_version, ws_pkg.rust_version.as_deref());
        resolve_string_field(&mut pkg.description, ws_pkg.description.as_deref());
        resolve_string_field(&mut pkg.documentation, ws_pkg.documentation.as_deref());
        resolve_string_field(&mut pkg.homepage, ws_pkg.homepage.as_deref());
        resolve_string_field(&mut pkg.repository, ws_pkg.repository.as_deref());
        resolve_string_field(&mut pkg.license, ws_pkg.license.as_deref());

        resolve_vec_field(&mut pkg.keywords, &ws_pkg.keywords);
        resolve_vec_field(&mut pkg.categories, &ws_pkg.categories);
        resolve_vec_field(&mut pkg.authors, &ws_pkg.authors);

        resolve_optional_string(&mut pkg.license_file, ws_pkg.license_file.as_deref());
        resolve_readme(&mut pkg.readme, ws_pkg.readme.as_ref());
        resolve_publish(&mut pkg.publish, &ws_pkg.publish);
    }
}

/// Resolve a `field.workspace = true` reference from the workspace value.
///
/// `workspace = false` (rejected by cargo) is left as-is so malformed manifests stay readable.
pub fn resolve_string_field(field: &mut InheritableString, ws_value: Option<&str>) {
    if matches!(field, InheritableField::Inherited { workspace: true }) {
        if let Some(v) = ws_value {
            *field = InheritableField::Value(v.to_string());
        }
    }
}

/// Like [`resolve_string_field`] for `Vec<String>` fields.
///
/// An empty workspace vec is indistinguishable from an undeclared one (serde default),
/// so it leaves the field `Inherited`.
pub fn resolve_vec_field(field: &mut InheritableVec, ws_value: &[String]) {
    if matches!(field, InheritableField::Inherited { workspace: true }) && !ws_value.is_empty() {
        *field = InheritableField::Value(ws_value.to_vec());
    }
}

/// Resolve `license-file = { workspace = true }` against the workspace's `license-file`.
pub fn resolve_optional_string(field: &mut Option<InheritableString>, ws_value: Option<&str>) {
    if let Some(inner) = field {
        resolve_string_field(inner, ws_value);
    }
}

/// Resolve `readme = { workspace = true }` against the workspace's `readme`.
pub fn resolve_readme(field: &mut Option<ReadmeSpec>, ws_value: Option<&ReadmeSpec>) {
    if matches!(field, Some(ReadmeSpec::Inherited { workspace: true })) {
        if let Some(v) = ws_value {
            *field = Some(v.clone());
        }
    }
}

/// Resolve `publish = { workspace = true }` against the workspace's `publish`.
///
/// Fails closed: an undeclared workspace `publish` parses as [`PublishSpec::None`]
/// (publishable), so it leaves the field `Inherited` and `is_publishable()` returns `None`.
pub fn resolve_publish(field: &mut PublishSpec, ws_value: &PublishSpec) {
    if matches!(field, PublishSpec::Inherited { workspace: true })
        && !matches!(ws_value, PublishSpec::None)
    {
        *field = ws_value.clone();
    }
}

fn resolve_deps_inheritance(
    deps: &mut BTreeMap<String, DepSpec>,
    ws_deps: &BTreeMap<String, DepSpec>,
    section: &'static str,
) -> Result<(), InheritanceError> {
    for (name, dep) in deps {
        if dep.is_workspace_inherited() {
            *dep = resolve_dep_from_workspace(name, dep, ws_deps, section)?;
        }
    }
    Ok(())
}

/// Resolve a single dependency marked `workspace = true` from the workspace table.
///
/// Local source fields (`version`, `path`, `git`, ...) are dropped rather than rejected
/// as cargo does: ops reads manifests for reporting, not building.
fn resolve_dep_from_workspace(
    name: &str,
    local: &DepSpec,
    ws_deps: &BTreeMap<String, DepSpec>,
    section: &'static str,
) -> Result<DepSpec, InheritanceError> {
    let ws_dep = ws_deps.get(name).ok_or_else(|| InheritanceError::MissingWorkspaceDependency {
        name: name.to_string(),
        section,
    })?;

    let resolved = match ws_dep {
        DepSpec::Simple(v) => resolve_from_simple_dep(v, local),
        DepSpec::Detailed(d) => resolve_from_detailed_dep(d, local),
    };

    Ok(DepSpec::Detailed(resolved))
}

/// Resolve a member dep against a workspace dep given as a bare version string.
fn resolve_from_simple_dep(version: &str, local: &DepSpec) -> DetailedDepSpec {
    let (local_features, local_optional, local_default_features) = extract_local_overrides(local);
    DetailedDepSpec {
        version: Some(version.to_string()),
        features: local_features,
        optional: local_optional,
        default_features: inherit_default_features(local_default_features, None),
        ..DetailedDepSpec::default()
    }
}

/// Merge a workspace `DetailedDepSpec` with a local override as cargo does: features
/// are unioned, `optional` is OR-ed (keeping a malformed workspace `optional = true`
/// visible), and `default_features` follows [`inherit_default_features`].
///
/// The literal is exhaustive on purpose so a new cargo dependency key must be
/// propagated here rather than defaulted away.
fn resolve_from_detailed_dep(ws: &DetailedDepSpec, local: &DepSpec) -> DetailedDepSpec {
    let (local_features, local_optional, local_default_features) = extract_local_overrides(local);
    DetailedDepSpec {
        version: ws.version.clone(),
        path: ws.path.clone(),
        git: ws.git.clone(),
        branch: ws.branch.clone(),
        tag: ws.tag.clone(),
        rev: ws.rev.clone(),
        features: merge_features(&ws.features, &local_features),
        optional: ws.optional || local_optional,
        default_features: inherit_default_features(local_default_features, ws.default_features),
        workspace: None,
        package: ws.package.clone(),
        target: ws.target.clone(),
    }
}

/// Cargo's `default-features` precedence for an inherited dependency: only an explicit
/// member `true` overrides the workspace value (`None` means the key was not written).
fn inherit_default_features(local: Option<bool>, ws: Option<bool>) -> Option<bool> {
    if local == Some(true) {
        Some(true)
    } else {
        ws
    }
}

fn extract_local_overrides(local: &DepSpec) -> (Vec<String>, bool, Option<bool>) {
    match local {
        DepSpec::Simple(_) => (vec![], false, None),
        DepSpec::Detailed(d) => {
            if d.version.is_some() || d.path.is_some() || d.git.is_some() {
                tracing::debug!(
                    version = ?d.version,
                    path = ?d.path,
                    git = ?d.git,
                    "workspace-inherited dep has local source overrides that will be discarded"
                );
            }
            (d.features.clone(), d.optional, d.default_features)
        }
    }
}

fn merge_features(base: &[String], additional: &[String]) -> Vec<String> {
    // Feature lists are tiny, so a linear scan beats hashing; order-preserving.
    let mut merged = base.to_vec();
    for f in additional {
        if !merged.iter().any(|m| m == f) {
            merged.push(f.clone());
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_string_field_workspace_false_is_ignored() {
        let mut field: InheritableString = InheritableField::Inherited { workspace: false };
        resolve_string_field(&mut field, Some("1.0.0"));
        assert_eq!(
            field,
            InheritableField::Inherited { workspace: false },
            "workspace=false should not pull in a value"
        );
    }

    #[test]
    fn resolve_vec_field_empty_ws_leaves_inherited_unchanged() {
        let mut field: InheritableVec = InheritableField::Inherited { workspace: true };
        resolve_vec_field(&mut field, &[]);
        assert_eq!(
            field,
            InheritableField::Inherited { workspace: true },
            "an empty workspace vec should not substitute"
        );
    }

    #[test]
    fn resolve_vec_field_non_empty_ws_substitutes() {
        let mut field: InheritableVec = InheritableField::Inherited { workspace: true };
        resolve_vec_field(&mut field, &["cli".to_string(), "tool".to_string()]);
        assert_eq!(
            field,
            InheritableField::Value(vec!["cli".to_string(), "tool".to_string()]),
            "a non-empty workspace vec should substitute"
        );
    }

    #[test]
    fn resolve_string_field_workspace_true_substitutes() {
        let mut field: InheritableString = InheritableField::Inherited { workspace: true };
        resolve_string_field(&mut field, Some("1.0.0"));
        assert_eq!(
            field,
            InheritableField::Value("1.0.0".to_string()),
            "workspace=true should substitute"
        );
    }
}
