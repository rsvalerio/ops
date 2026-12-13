//! Rust stack implementation for the about system.
//!
//! Supplies Rust-specific data providers (identity, units, coverage,
//! dependencies); the generic `ops_about` crate renders the pages.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )
)]

// Modules are `pub(crate)`, so their `pub` items are already crate-internal;
// `clippy::redundant_pub_crate` denies re-spelling them `pub(crate)`.
pub(crate) mod coverage_provider;
pub(crate) mod deps_provider;
pub(crate) mod identity;
pub(crate) mod manifest;
pub(crate) mod manifest_cache;
pub(crate) mod members;
pub(crate) mod units;
pub(crate) mod workspace_root_cache;

/// Extension identifier in the engine's extension registry.
pub const NAME: &str = "about-rust";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str = "Rust project identity and about pages";
/// CLI-facing short name.
pub const SHORTNAME: &str = "about-rs";
/// Registry key of the `project_identity` data provider.
pub const DATA_PROVIDER_NAME: &str = "project_identity";

/// The resolved `[workspace].members` view shared by the about providers.
pub use members::resolved_workspace_members;

/// The spelling [`resolved_workspace_members`] emits for the workspace root.
pub use members::ROOT_MEMBER;

/// Guard rejecting absolute and `..` member paths.
pub use members::member_path_is_workspace_safe;
/// Reject-and-warn wrapper, so every surface logs the same breadcrumb shape.
pub use members::member_path_is_workspace_safe_or_warn;
pub use units::{read_crate_metadata, CrateMetadata};

/// Datasource extension supplying the Rust stack's about providers.
pub struct AboutRustExtension;

ops_extension::impl_extension! {
    AboutRustExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ops_extension::ExtensionType::DATASOURCE,
    stack: Some(ops_core::stack::Stack::Rust),
    command_names: &[],
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_commands: |_self, _registry| {},
    register_data_providers: |_self, registry| {
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(identity::RustIdentityProvider));
        let _ = registry.register(units::PROVIDER_NAME, Box::new(units::RustUnitsProvider));
        let _ = registry.register(
            coverage_provider::PROVIDER_NAME,
            Box::new(coverage_provider::RustCoverageProvider),
        );
        let _ = registry.register(
            deps_provider::PROVIDER_NAME,
            Box::new(deps_provider::RustDepsProvider),
        );
        let _ = registry.register(
            deps_provider::DUPLICATES_PROVIDER_NAME,
            Box::new(deps_provider::RustDuplicatesProvider { include_dev: false }),
        );
        let _ = registry.register(
            deps_provider::DUPLICATES_WITH_DEV_PROVIDER_NAME,
            Box::new(deps_provider::RustDuplicatesProvider { include_dev: true }),
        );
    },
    factory: ABOUT_RUST_FACTORY = |_, _| {
        Some((NAME, Box::new(AboutRustExtension)))
    },
}
