use super::*;
use ops_core::config::Config;
use ops_extension::DataProviderError;
use std::sync::Arc;

fn test_context(working_dir: PathBuf) -> Context {
    Context::new(Arc::new(Config::empty()), working_dir)
}

#[test]
fn provider_parses_real_cargo_toml() {
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let provider = CargoTomlProvider::with_root(workspace_root.clone());
    let mut ctx = test_context(workspace_root);

    let value = provider.provide(&mut ctx).expect("should provide");
    let manifest: CargoToml =
        serde_json::from_value(value).expect("should deserialize to CargoToml");

    assert_eq!(manifest.package_name(), Some("ops-cargo-toml"));
}

#[test]
fn provider_missing_cargo_toml() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let provider = CargoTomlProvider::with_root(temp_dir.path().canonicalize().unwrap());
    let mut ctx = test_context(temp_dir.path().canonicalize().unwrap());

    let err = provider.provide(&mut ctx).unwrap_err();
    assert!(
        matches!(err, DataProviderError::ComputationFailed(_)),
        "expected ComputationFailed for missing file, got: {err:?}"
    );
}

#[test]
fn provider_invalid_toml() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let cargo_toml = temp_dir.path().join("Cargo.toml");
    std::fs::write(&cargo_toml, "not valid toml [[[").expect("write invalid toml");

    let provider = CargoTomlProvider::with_root(temp_dir.path().canonicalize().unwrap());
    let mut ctx = test_context(temp_dir.path().canonicalize().unwrap());

    let err = provider.provide(&mut ctx).unwrap_err();
    assert!(
        matches!(err, DataProviderError::ComputationFailed(_)),
        "expected ComputationFailed for invalid TOML, got: {err:?}"
    );
}

/// Unix-only: the mechanism is DAC mode bits. The guard skips as root.
#[cfg(unix)]
#[test]
fn provider_unreadable_file_returns_error() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let cargo_toml = temp_dir.path().join("Cargo.toml");
    std::fs::write(&cargo_toml, "[package]\nname = \"test\"\nversion = \"0.1.0\"")
        .expect("write cargo toml");

    let Some(_guard) = PermGuard::deny_all(&cargo_toml, |p| std::fs::read(p).map(|_| ())) else {
        skip_no_dac_enforcement("provider_unreadable_file_returns_error");
        return;
    };

    let provider = CargoTomlProvider::with_root(temp_dir.path().canonicalize().unwrap());
    let mut ctx = test_context(temp_dir.path().canonicalize().unwrap());

    let err = provider.provide(&mut ctx).unwrap_err();
    assert!(
        matches!(err, DataProviderError::ComputationFailed(_)),
        "expected ComputationFailed for an unreadable manifest, got: {err:?}"
    );
}

const FULLY_POPULATED_MANIFEST: &str = r#"
[package]
name = "member"
version = "0.1.0"
edition = "2021"
authors = ["Alice"]
description = "A crate"
repository = "https://example.com/repo"
license = "MIT"

[dependencies]
serde = "1.0"

[dev-dependencies]
tempfile = "3"

[build-dependencies]
cc = "1"

[workspace]
members = ["."]

[workspace.dependencies]
serde = "1.0"
"#;

/// Checks the emitted JSON keys, not just the schema list: a schema that listed
/// `dev-dependencies` once stayed green while serde emitted `dev_dependencies`.
#[test]
fn provider_schema_names_match_serialized_manifest() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    std::fs::write(temp_dir.path().join("Cargo.toml"), FULLY_POPULATED_MANIFEST)
        .expect("write cargo toml");

    let provider = CargoTomlProvider::with_root(temp_dir.path().canonicalize().unwrap());
    let mut ctx = test_context(temp_dir.path().canonicalize().unwrap());
    let value = provider.provide(&mut ctx).expect("should provide");

    let schema = provider.schema();
    assert!(!schema.fields.is_empty());

    for field in &schema.fields {
        // Dotted names are a path into the emitted JSON (`Package.version` →
        // `["package"]["version"]`).
        let mut cursor = &value;
        let mut walked = String::new();
        for (i, segment) in field.name.split('.').enumerate() {
            let key = if i == 0 { segment.to_ascii_lowercase() } else { segment.to_string() };
            walked.push('/');
            walked.push_str(&key);
            cursor = cursor.get(&key).unwrap_or_else(|| {
                panic!(
                    "schema field {:?} is not a key in the emitted JSON (missing at {walked}); \
                     schema and serde spelling have drifted",
                    field.name
                )
            });
        }
        assert!(
            !cursor.is_null(),
            "schema field {:?} serialised as null for a manifest that populates it",
            field.name
        );
    }
}

/// The read side accepts both spellings, so round-tripped provider JSON and
/// hand-written `snake_case` payloads both parse.
#[test]
fn provider_dependency_sections_round_trip_in_both_spellings() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    std::fs::write(temp_dir.path().join("Cargo.toml"), FULLY_POPULATED_MANIFEST)
        .expect("write cargo toml");

    let provider = CargoTomlProvider::with_root(temp_dir.path().canonicalize().unwrap());
    let mut ctx = test_context(temp_dir.path().canonicalize().unwrap());
    let value = provider.provide(&mut ctx).expect("should provide");

    assert!(
        value.get("dev-dependencies").is_some(),
        "serialised key must match the documented kebab-case spelling"
    );
    assert!(
        value.get("dev_dependencies").is_none(),
        "the Rust field name must not leak into the wire format"
    );

    let round_tripped: CargoToml =
        serde_json::from_value(value).expect("provider JSON must deserialize back");
    assert!(round_tripped.dev_dependencies.contains_key("tempfile"));
    assert!(round_tripped.build_dependencies.contains_key("cc"));

    let snake: CargoToml = serde_json::from_value(serde_json::json!({
        "dev_dependencies": { "tempfile": "3" },
        "build_dependencies": { "cc": "1" },
    }))
    .expect("snake_case payload must still deserialize");
    assert!(snake.dev_dependencies.contains_key("tempfile"));
    assert!(snake.build_dependencies.contains_key("cc"));
}

#[test]
fn provider_kebab_case_keys_serialize_in_cargo_spelling() {
    let toml = r#"
[package]
name = "member"
version = "0.1.0"
rust-version = "1.80"
license-file = "LICENSE"
default-run = "member-cli"

[dependencies]
serde = { version = "1", default-features = false }

[workspace]
members = ["a"]
default-members = ["a"]

[workspace.package]
rust-version = "1.80"
license-file = "LICENSE"
"#;
    let manifest = CargoToml::parse(toml).expect("should parse");
    let value = serde_json::to_value(&manifest).expect("should serialize");

    let package = &value["package"];
    let workspace = &value["workspace"];
    let ws_package = &workspace["package"];
    let serde_dep = &value["dependencies"]["serde"];
    for (object, kebab, snake) in [
        (package, "rust-version", "rust_version"),
        (package, "license-file", "license_file"),
        (package, "default-run", "default_run"),
        (workspace, "default-members", "default_members"),
        (ws_package, "rust-version", "rust_version"),
        (ws_package, "license-file", "license_file"),
        (serde_dep, "default-features", "default_features"),
    ] {
        assert!(object.get(kebab).is_some_and(|v| !v.is_null()), "missing `{kebab}` in {object}");
        assert!(object.get(snake).is_none(), "Rust name `{snake}` leaked into {object}");
    }

    let round_tripped: CargoToml =
        serde_json::from_value(value).expect("provider JSON must deserialize back");
    let pkg = round_tripped.package.as_ref().expect("package");
    assert_eq!(pkg.rust_version.as_str(), Some("1.80"));
    assert_eq!(pkg.default_run.as_deref(), Some("member-cli"));
    assert!(!round_tripped.dependencies["serde"].uses_default_features());

    let snake: CargoToml = serde_json::from_value(serde_json::json!({
        "package": { "name": "m", "rust_version": "1.70", "default_run": "x" },
        "workspace": { "default_members": ["a"] },
    }))
    .expect("snake_case payload must still deserialize");
    let pkg = snake.package.as_ref().expect("package");
    assert_eq!(pkg.rust_version.as_str(), Some("1.70"));
    assert_eq!(pkg.default_run.as_deref(), Some("x"));
    assert_eq!(snake.workspace.expect("workspace").default_members, vec!["a"]);
}

#[test]
fn provider_resolve_root_auto_discovers() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let cargo_toml = temp_dir.path().join("Cargo.toml");
    std::fs::write(&cargo_toml, "[package]\nname = \"test\"\nversion = \"0.1.0\"")
        .expect("write cargo toml");

    let subdir = temp_dir.path().join("src");
    std::fs::create_dir_all(&subdir).expect("create subdir");

    let provider = CargoTomlProvider::new();
    let mut ctx = test_context(subdir);

    let value = provider.provide(&mut ctx).expect("should provide");
    let manifest: CargoToml = serde_json::from_value(value).expect("should deserialize");
    assert_eq!(manifest.package_name(), Some("test"));
}

#[test]
fn provider_resolve_root_auto_discover_fails_without_cargo_toml() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let provider = CargoTomlProvider::new();
    let mut ctx = test_context(temp_dir.path().canonicalize().unwrap());

    let err = provider.provide(&mut ctx).unwrap_err();
    assert!(
        matches!(err, DataProviderError::ComputationFailed(_)),
        "expected ComputationFailed, got: {err:?}"
    );
    let outermost: &(dyn std::error::Error + 'static) = &err;
    let root_err = std::iter::successors(Some(outermost), |e| e.source())
        .find_map(|e| e.downcast_ref::<FindWorkspaceRootError>())
        .unwrap_or_else(|| panic!("no FindWorkspaceRootError in the chain of {err:?}"));
    assert!(root_err.is_not_found(), "expected the not-found case, got: {root_err:?}");
    assert!(
        format!("{err:#}").contains("resolving cargo_toml workspace root"),
        "missing the resolve-root context: {err:#}"
    );
}

#[test]
fn provider_resolves_inheritance_in_output() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let cargo_toml = temp_dir.path().join("Cargo.toml");
    std::fs::write(
        &cargo_toml,
        r#"
[package]
name = "member"
version = { workspace = true }
edition = { workspace = true }

[dependencies]
serde = { workspace = true }

[workspace]
members = []

[workspace.package]
version = "2.0.0"
edition = "2024"

[workspace.dependencies]
serde = "1.0"
"#,
    )
    .expect("write cargo toml");

    let provider = CargoTomlProvider::with_root(temp_dir.path().canonicalize().unwrap());
    let mut ctx = test_context(temp_dir.path().canonicalize().unwrap());

    let value = provider.provide(&mut ctx).expect("should provide");
    let manifest: CargoToml = serde_json::from_value(value).expect("should deserialize");

    assert_eq!(manifest.dependencies["serde"].version(), Some("1.0"));
    assert_eq!(manifest.package.as_ref().unwrap().version.as_str(), Some("2.0.0"));
    assert_eq!(manifest.package.as_ref().unwrap().edition.as_str(), Some("2024"));
}

/// The `linkme`-registered, auto-discovering provider must use the strict walk.
/// Here `legit/Cargo.toml` symlinks into an attacker tree: lenient returns
/// `legit`, strict reports `NotFound`, and the provider must fail.
#[cfg(unix)]
#[test]
fn auto_discovering_provider_uses_the_strict_root_walk() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let real_root = std::fs::canonicalize(tmp.path()).expect("canonicalize tempdir");

    let attacker = real_root.join("attacker");
    std::fs::create_dir(&attacker).expect("attacker dir");
    let planted = attacker.join("Cargo.toml");
    std::fs::write(&planted, "[workspace]\nmembers = []\n").expect("planted manifest");

    let legit = real_root.join("legit");
    std::fs::create_dir(&legit).expect("legit dir");
    std::os::unix::fs::symlink(&planted, legit.join("Cargo.toml")).expect("symlinked manifest");

    let lenient = crate::workspace_root::find_workspace_root(&legit)
        .expect("lenient walk returns its first-seen fallback");
    assert_eq!(lenient, legit, "lenient walk resolves to the symlink-manifested directory");

    let provider = CargoTomlProvider::new();
    let mut ctx = test_context(legit);
    let err = provider.provide(&mut ctx).expect_err("strict walk finds no root");
    assert!(
        matches!(err, DataProviderError::ComputationFailed(_)),
        "expected ComputationFailed, got: {err:?}"
    );
    let rendered = format!("{err:#}");
    assert!(
        rendered.contains("no Cargo.toml found"),
        "error should surface the strict walk's NotFound, got: {rendered}"
    );
}

/// Strict changes which candidates are skipped, not whether a real root is found.
#[test]
fn auto_discovering_provider_finds_the_workspace_root_from_a_member() {
    let member_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let provider = CargoTomlProvider::new();
    let mut ctx = test_context(member_dir);

    let value = provider.provide(&mut ctx).expect("auto-discovery provides");
    let manifest: CargoToml =
        serde_json::from_value(value).expect("should deserialize to CargoToml");
    assert!(
        manifest.workspace.as_ref().is_some_and(|w| !w.members.is_empty()),
        "the resolved root must be the real workspace root, not the member manifest"
    );
}
