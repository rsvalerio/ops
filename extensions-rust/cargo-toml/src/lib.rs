//! Cargo.toml extension: parses manifest files and provides structured data to other extensions.
//!
//! A data-source-only extension: it registers no commands, only the `cargo_toml` data provider.
//!
//! # Usage
//!
//! ```ignore
//! use ops_extension::{Context, DataRegistry};
//! use ops_cargo_toml::CargoToml;
//!
//! fn my_extension_logic(ctx: &mut Context, registry: &DataRegistry) -> Result<(), anyhow::Error> {
//!     // Get cached Cargo.toml data
//!     let value = ctx.get_or_provide("cargo_toml", registry)?;
//!     let manifest: CargoToml = serde_json::from_value((*value).clone())?;
//!
//!     if let Some(pkg) = &manifest.package {
//!         println!("Package: {} v{}", pkg.name, pkg.version.as_str().unwrap_or(""));
//!     }
//!     Ok(())
//! }
//! ```
//!
//! Dependencies with `workspace = true` are resolved from `[workspace.dependencies]`
//! by the provider, or by calling [`CargoToml::resolve_inheritance`] after parsing.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )
)]

mod inheritance;
mod nested;
#[cfg(test)]
mod tests;
mod types;
mod workspace_root;

pub use inheritance::InheritanceError;
pub use nested::{nested_workspaces, normalize_dir, NestedWorkspace, MAX_DEPTH};
// `Inheritable*` are re-exported because they are the declared types of public
// `Package` fields. Resolvers in private modules stay `pub` (not `pub(crate)`)
// because `clippy::redundant_pub_crate` is enabled workspace-wide.
pub use types::{
    CargoToml, DepSpec, DetailedDepSpec, InheritableField, InheritableString, InheritableVec,
    Package, ParseError, PublishSpec, ReadmeSpec, Workspace, WorkspacePackage,
};
pub use workspace_root::{
    find_workspace_root, find_workspace_root_strict, find_workspace_root_strict_with_depth,
    find_workspace_root_with_depth, FindWorkspaceRootError, MAX_ANCESTOR_DEPTH,
};

use anyhow::Context as _;
use ops_core::text::read_capped_to_string;
use ops_extension::{Context, DataProvider, DataProviderError, DataProviderSchema, ExtensionType};
use std::path::{Path, PathBuf};

/// Extension identifier in the engine's extension registry.
pub const NAME: &str = "cargo-toml";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str = "Cargo.toml manifest parser and workspace data provider";
/// CLI-facing short name (`cargo`) used in commands and user-facing output.
pub const SHORTNAME: &str = "cargo";
/// Registry key of the `cargo_toml` data provider; underscored, unlike [`NAME`].
pub const DATA_PROVIDER_NAME: &str = ops_extension::provider_names::CARGO_TOML;

/// Extension that provides Cargo.toml parsing capabilities.
///
/// # Example
///
/// ```
/// use ops_cargo_toml::CargoTomlExtension;
/// use std::path::PathBuf;
///
/// // Auto-discover from current directory
/// let ext = CargoTomlExtension::new();
///
/// // Or specify explicit root
/// let ext = CargoTomlExtension::with_root(PathBuf::from("/path/to/workspace"));
/// ```
#[derive(Debug)]
pub struct CargoTomlExtension {
    root: Option<PathBuf>,
}

impl CargoTomlExtension {
    /// Create extension that auto-discovers workspace root from working directory.
    #[must_use]
    pub const fn new() -> Self {
        Self { root: None }
    }

    /// Create extension with an explicit workspace root path.
    #[must_use]
    pub const fn with_root(root: PathBuf) -> Self {
        Self { root: Some(root) }
    }
}

impl Default for CargoTomlExtension {
    fn default() -> Self {
        Self::new()
    }
}

ops_extension::impl_extension! {
    CargoTomlExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::DATASOURCE,
    stack: Some(ops_core::stack::Stack::Rust),
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_data_providers: |this, registry| {
        let provider = this
            .root
            .as_ref()
            .map_or_else(CargoTomlProvider::new, |p| CargoTomlProvider::with_root(p.clone()));
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(provider));
    },
    factory: CARGO_TOML_FACTORY = |_, _| {
        Some((NAME, Box::new(CargoTomlExtension::new())))
    },
}

/// Data provider that parses Cargo.toml and returns structured JSON.
///
/// Returns fresh data on each call; consumers cache via `Context::get_or_provide()`.
#[derive(Debug)]
pub struct CargoTomlProvider {
    root: Option<PathBuf>,
}

impl CargoTomlProvider {
    /// Create provider that auto-discovers workspace root.
    #[must_use]
    pub const fn new() -> Self {
        Self { root: None }
    }

    /// Create provider with an explicit workspace root path.
    #[must_use]
    pub const fn with_root(root: PathBuf) -> Self {
        Self { root: Some(root) }
    }

    /// Uses the strict [`find_workspace_root_strict`] walk, like every in-repo consumer
    /// that resolves a root itself, so all agree on the root for a working directory.
    fn resolve_root(&self, working_dir: &Path) -> Result<PathBuf, anyhow::Error> {
        if let Some(root) = &self.root {
            return Ok(root.clone());
        }
        find_workspace_root_strict(working_dir).with_context(|| {
            format!("resolving cargo_toml workspace root from {}", working_dir.display())
        })
    }
}

impl Default for CargoTomlProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl CargoTomlProvider {
    /// Produce the typed `CargoToml`, skipping the JSON round-trip of [`DataProvider::provide`].
    ///
    /// # Errors
    ///
    /// [`DataProviderError`] if the root cannot be found, or `Cargo.toml` cannot be
    /// read (including the byte cap), parsed or inheritance-resolved.
    pub fn provide_typed(&self, ctx: &mut Context) -> Result<CargoToml, DataProviderError> {
        let root = self.resolve_root(ctx.working_directory())?;
        let cargo_toml = root.join("Cargo.toml");

        // Byte-cap the manifest read so an adversarial workspace cannot OOM
        // `ops` via an oversized or `/dev/zero` Cargo.toml.
        let content = read_capped_to_string(&cargo_toml)
            .with_context(|| format!("reading {}", cargo_toml.display()))?;

        let mut manifest: CargoToml = toml::from_str(&content)
            .with_context(|| format!("parsing {}", cargo_toml.display()))?;

        manifest.resolve_inheritance().context("resolving workspace inheritance")?;

        manifest.resolve_package_inheritance();

        Ok(manifest)
    }
}

impl DataProvider for CargoTomlProvider {
    fn name(&self) -> &'static str {
        DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let manifest = self.provide_typed(ctx)?;
        Ok(serde_json::to_value(&manifest)?)
    }

    /// Dotted names are paths into the JSON [`DataProvider::provide`] returns;
    /// `provider_schema_names_match_serialized_manifest` holds the two together.
    fn schema(&self) -> DataProviderSchema {
        use ops_extension::data_field;
        DataProviderSchema::new(
            "Cargo.toml manifest data (parsed from workspace root). A DepSpec \
             value is either a version string (\"1.0\") or a detailed table \
             with version/path/git/features/optional/default-features.",
            vec![
                data_field!(
                    "package",
                    "Option<Package>",
                    "Root package definition (None for virtual workspaces)"
                ),
                data_field!("workspace", "Option<Workspace>", "Workspace configuration"),
                data_field!(
                    "dependencies",
                    "Map<String, DepSpec>",
                    "Package dependencies"
                ),
                data_field!(
                    "dev-dependencies",
                    "Map<String, DepSpec>",
                    "Development dependencies"
                ),
                data_field!(
                    "build-dependencies",
                    "Map<String, DepSpec>",
                    "Build dependencies"
                ),
                data_field!("Package.name", "String", "Package name"),
                data_field!(
                    "Package.version",
                    "InheritableField<String>",
                    "Package version: a string, {\"workspace\": true} when unresolved, or null when the key is absent"
                ),
                data_field!(
                    "Package.edition",
                    "InheritableField<String>",
                    "Rust edition (e.g., 2021); string, {\"workspace\": true}, or null"
                ),
                data_field!(
                    "Package.license",
                    "InheritableField<String>",
                    "License identifier; string, {\"workspace\": true}, or null"
                ),
                data_field!(
                    "Package.description",
                    "InheritableField<String>",
                    "Package description; string, {\"workspace\": true}, or null"
                ),
                data_field!(
                    "Package.repository",
                    "InheritableField<String>",
                    "Repository URL; string, {\"workspace\": true}, or null"
                ),
                data_field!(
                    "Package.authors",
                    "InheritableField<Vec<String>>",
                    "Package authors; array of strings, {\"workspace\": true}, or null"
                ),
                data_field!("Workspace.members", "Vec<String>", "Workspace member paths"),
                data_field!(
                    "Workspace.dependencies",
                    "Map<String, DepSpec>",
                    "Shared workspace dependencies"
                ),
            ],
        )
    }
}
