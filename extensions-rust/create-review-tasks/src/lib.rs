//! Rust stack implementation for the create-review-tasks system.
//!
//! Registers the `review_targets` provider; see `provider` for the supported project shapes.

pub(crate) mod provider;

/// Extension registry identifier.
const NAME: &str = "create-review-tasks-rust";
/// One-line description shown by `ops about` for this extension.
const DESCRIPTION: &str = "Rust review targets for create-review-tasks";
/// CLI-facing short name.
const SHORTNAME: &str = "create-review-tasks-rs";

/// Wires the Rust `review_targets` provider into the create-review-tasks engine.
pub struct CreateReviewTasksRustExtension;

ops_extension::impl_extension! {
    CreateReviewTasksRustExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ops_extension::ExtensionType::DATASOURCE,
    stack: Some(ops_core::stack::Stack::Rust),
    command_names: &[],
    data_provider_name: Some(ops_create_review_tasks::DATA_PROVIDER_NAME),
    register_commands: |_self, _registry| {},
    register_data_providers: |_self, registry| {
        let _ = registry.register(
            ops_create_review_tasks::DATA_PROVIDER_NAME,
            Box::new(provider::RustReviewTargetsProvider),
        );
    },
    factory: CREATE_REVIEW_TASKS_RUST_FACTORY = |_, _| {
        Some((NAME, Box::new(CreateReviewTasksRustExtension)))
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_extension::{Context, DataRegistry, Extension};

    /// Looked up under the engine's own key constant, so a drifting registration key fails
    /// with `NotFound`.
    #[test]
    fn extension_registers_the_review_targets_provider_under_the_engine_key() {
        let mut registry = DataRegistry::new();
        CreateReviewTasksRustExtension.register_data_providers(&mut registry);

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"solo\"\nversion = \"0.1.0\"\n",
        )
        .expect("root manifest");
        let mut ctx = Context::test_context(root.to_path_buf());
        let payload = registry
            .provide(ops_create_review_tasks::DATA_PROVIDER_NAME, &mut ctx)
            .expect("the engine's lookup key must resolve this provider");
        assert_eq!(payload["skill"], provider::SKILL_NAME);
        assert_eq!(payload["targets"][0]["name"], serde_json::json!("solo"), "got: {payload}");
        assert_eq!(payload["targets"][0]["path"], serde_json::json!("."));
    }
}
