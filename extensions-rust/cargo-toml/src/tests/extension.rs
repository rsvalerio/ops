use super::*;
use ops_core::config::Config;
use ops_extension::{DataRegistry, Extension};
use std::sync::Arc;

ops_extension::test_datasource_extension!(
    CargoTomlExtension::new(),
    name: "cargo-toml",
    data_provider: "cargo_toml"
);

/// The registered provider must parse the manifest at the configured root;
/// `about` and `create-review-tasks` rely on it instead of auto-discovery.
#[test]
fn extension_with_root_propagates_to_provider() {
    let root_dir = tempfile::tempdir().expect("create root temp dir");
    std::fs::write(
        root_dir.path().join("Cargo.toml"),
        r#"[package]
name = "test-crate"
version = "0.1.0"
"#,
    )
    .expect("write cargo toml");

    // A different tree as cwd: auto-discovery would resolve here.
    let cwd_dir = tempfile::tempdir().expect("create cwd temp dir");
    std::fs::write(
        cwd_dir.path().join("Cargo.toml"),
        r#"[package]
name = "wrong-crate"
version = "9.9.9"
"#,
    )
    .expect("write decoy cargo toml");

    let ext = CargoTomlExtension::with_root(root_dir.path().canonicalize().unwrap());
    let mut registry = DataRegistry::new();
    ext.register_data_providers(&mut registry);

    let provider = registry.get("cargo_toml").expect("provider registered");
    let mut ctx = Context::new(Arc::new(Config::empty()), cwd_dir.path().canonicalize().unwrap());
    let value = provider.provide(&mut ctx).expect("provider should provide");
    let manifest: CargoToml = serde_json::from_value(value).expect("should deserialize");

    assert_eq!(
        manifest.package_name(),
        Some("test-crate"),
        "the configured root must win over the context working directory"
    );
    assert_ne!(manifest.package_name(), Some("wrong-crate"));
}

/// Companion: with no configured root, registration auto-discovers from cwd.
#[test]
fn extension_without_root_auto_discovers_from_working_directory() {
    let cwd_dir = tempfile::tempdir().expect("create cwd temp dir");
    std::fs::write(
        cwd_dir.path().join("Cargo.toml"),
        r#"[package]
name = "discovered-crate"
version = "0.1.0"
"#,
    )
    .expect("write cargo toml");

    let ext = CargoTomlExtension::new();
    let mut registry = DataRegistry::new();
    ext.register_data_providers(&mut registry);

    let provider = registry.get("cargo_toml").expect("provider registered");
    let mut ctx = Context::new(Arc::new(Config::empty()), cwd_dir.path().canonicalize().unwrap());
    let value = provider.provide(&mut ctx).expect("provider should provide");
    let manifest: CargoToml = serde_json::from_value(value).expect("should deserialize");

    assert_eq!(manifest.package_name(), Some("discovered-crate"));
}
