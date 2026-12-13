//! Tests for the registry module through its public re-exports.

use super::*;
use crate::test_utils::capture_warnings;
use ops_core::config::{Config, ExtensionConfig};
use ops_extension::{CommandRegistry, DataRegistry};

#[test]
fn builtin_extensions_rejects_unknown_extension() {
    let config = Config {
        extensions: ExtensionConfig { enabled: Some(vec!["nonexistent-extension".to_string()]) },
        ..Default::default()
    };
    let result = builtin_extensions(&config, std::path::Path::new("."));
    assert!(result.is_err());
    let err = result.err().unwrap().to_string();
    assert!(err.contains("nonexistent-extension"));
    assert!(err.contains("not compiled in"));
}

#[test]
fn builtin_extensions_unknown_lists_available_in_sorted_order() {
    let config = Config {
        extensions: ExtensionConfig { enabled: Some(vec!["nonexistent-extension".to_string()]) },
        ..Default::default()
    };

    // A tempdir, not ".": parallel `CwdGuard` tests can change the cwd and so the
    // detected stack between the two calls.
    let workspace = tempfile::tempdir().expect("tempdir");
    let err1 = builtin_extensions(&config, workspace.path()).err().unwrap().to_string();
    let err2 = builtin_extensions(&config, workspace.path()).err().unwrap().to_string();
    assert_eq!(err1, err2, "available list must be deterministic across calls");

    let available_segment =
        err1.split("available: ").nth(1).expect("error contains `available:` segment");
    let names: Vec<&str> = available_segment.split(", ").collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted, "available list must be sorted alphabetically");
}

#[test]
fn builtin_extensions_empty_enabled_list() {
    let config =
        Config { extensions: ExtensionConfig { enabled: Some(vec![]) }, ..Default::default() };
    let result = builtin_extensions(&config, std::path::Path::new("."));
    assert!(result.is_ok());
    let exts = result.unwrap();
    assert!(exts.is_empty(), "empty enabled list should return no extensions");
}

#[test]
fn builtin_extensions_none_enabled_loads_all() {
    let config = Config::default();
    let exts = builtin_extensions(&config, std::path::Path::new("."))
        .expect("builtin_extensions must succeed for Config::default()");

    let names: Vec<&'static str> = exts.iter().map(|e| e.name()).collect();
    for n in &names {
        assert!(!n.is_empty(), "ext.name() must not be empty: {names:?}");
    }
    let unique: std::collections::HashSet<&&'static str> = names.iter().collect();
    assert_eq!(
        unique.len(),
        names.len(),
        "loaded extension names must be pairwise unique: {names:?}"
    );

    #[cfg(any(
        feature = "stack-rust",
        feature = "stack-node",
        feature = "stack-go",
        feature = "stack-python",
        feature = "stack-terraform",
        feature = "stack-java-maven",
        feature = "stack-java-gradle",
    ))]
    assert!(
        !exts.is_empty(),
        "at least one stack feature is enabled; loader must return its extensions"
    );
}

#[test]
fn collect_compiled_extensions_returns_entries() {
    let config = Config::default();
    let compiled = collect_compiled_extensions(&config, std::path::Path::new("."));
    let mut seen: std::collections::HashSet<&'static str> = std::collections::HashSet::new();
    for (name, ext) in &compiled {
        assert!(!name.is_empty(), "config_name must not be empty");
        assert!(!ext.name().is_empty(), "ext.name() must not be empty");
        assert!(
            seen.insert(name),
            "config_names must be unique across compiled-in extensions; saw {name:?} twice"
        );
    }
}

#[test]
fn collect_compiled_extensions_unfiltered_by_config() {
    let config =
        Config { extensions: ExtensionConfig { enabled: Some(vec![]) }, ..Default::default() };
    let compiled = collect_compiled_extensions(&config, std::path::Path::new("."));
    let filtered = builtin_extensions(&config, std::path::Path::new(".")).unwrap();
    assert!(filtered.is_empty(), "empty enabled list filters everything");
    assert!(
        compiled.len() >= filtered.len(),
        "compiled (unfiltered) must be a superset of filtered"
    );
    let compiled_names: std::collections::HashSet<&'static str> =
        compiled.iter().map(|(n, _)| *n).collect();
    for ext in &filtered {
        assert!(
            compiled_names.contains(ext.name()),
            "every filtered name must appear in compiled (unfiltered)"
        );
    }
}

#[test]
fn extension_info_provides_metadata() {
    use ops_extension::{CommandRegistry, Extension, ExtensionInfo, ExtensionType};

    struct StubExt {
        name: &'static str,
    }
    impl Extension for StubExt {
        fn name(&self) -> &'static str {
            self.name
        }
        fn register_commands(&self, _registry: &mut CommandRegistry) {}
        fn info(&self) -> ExtensionInfo {
            let mut info = ExtensionInfo::new(self.name);
            info.shortname = self.name;
            info.description = "stub";
            info.types = ExtensionType::COMMAND;
            info
        }
    }

    let a = StubExt { name: "stub_a" };
    let b = StubExt { name: "stub_b" };
    let exts: Vec<&dyn Extension> = vec![&a, &b];
    let infos = collect_extension_info(&exts);

    assert!(
        !infos.is_empty(),
        "precondition: collect_extension_info must yield entries for the stubs"
    );
    assert_eq!(infos.len(), 2, "one ExtensionInfo per stub");
    for info in &infos {
        assert!(!info.name.is_empty(), "name should not be empty");
        assert!(!info.shortname.is_empty(), "shortname should not be empty");
        let _ = info.description;
        let _ = info.command_names;
        let _ = info.data_provider_name;
        assert!(
            info.types.is_datasource() || info.types.is_command(),
            "extension should be datasource or command type"
        );
    }
}

#[test]
fn register_extension_commands_detects_duplicate_command_id() {
    use ops_core::config::{CommandSpec, ExecCommandSpec};
    use ops_extension::{CommandRegistry, Extension};

    struct ExtA;
    impl Extension for ExtA {
        fn name(&self) -> &'static str {
            "ext_a"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry
                .insert("shared".into(), CommandSpec::Exec(ExecCommandSpec::new("echo", ["a"])));
        }
    }
    struct ExtB;
    impl Extension for ExtB {
        fn name(&self) -> &'static str {
            "ext_b"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry
                .insert("shared".into(), CommandSpec::Exec(ExecCommandSpec::new("echo", ["b"])));
        }
    }

    let a = ExtA;
    let b = ExtB;
    let exts: Vec<&dyn Extension> = vec![&a, &b];
    let mut registry = CommandRegistry::new();
    register_extension_commands(&exts, &mut registry);

    assert_eq!(registry.len(), 1, "duplicate id collapses to one entry");
    match registry.get("shared") {
        Some(CommandSpec::Exec(e)) => assert_eq!(e.args, vec!["b".to_string()]),
        other => panic!("expected exec spec, got {other:?}"),
    }
}

#[test]
fn register_extension_commands_warns_on_self_shadow() {
    use ops_core::config::{CommandSpec, ExecCommandSpec};
    use ops_extension::{CommandRegistry, Extension};

    struct DoubleRegisterExt;
    impl Extension for DoubleRegisterExt {
        fn name(&self) -> &'static str {
            "double_register"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry.insert(
                "lint".into(),
                CommandSpec::Exec(ExecCommandSpec::new("first", Vec::<String>::new())),
            );
            registry.insert(
                "lint".into(),
                CommandSpec::Exec(ExecCommandSpec::new("second", Vec::<String>::new())),
            );
        }
    }

    let ext = DoubleRegisterExt;
    let exts: Vec<&dyn Extension> = vec![&ext];
    let mut registry = CommandRegistry::new();
    let captured = capture_warnings(|| {
        register_extension_commands(&exts, &mut registry);
    });
    assert!(
        captured.contains("double_register") && captured.contains("lint"),
        "self-shadow warning must name extension and command id, got: {captured}"
    );
    assert_eq!(registry.len(), 1, "only the surviving entry remains");
}

#[test]
fn register_extension_commands_collision_with_pre_existing_omits_sentinel() {
    use ops_core::config::{CommandSpec, ExecCommandSpec};
    use ops_extension::{CommandRegistry, Extension};

    struct ExtA;
    impl Extension for ExtA {
        fn name(&self) -> &'static str {
            "ext_a"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry
                .insert("shared".into(), CommandSpec::Exec(ExecCommandSpec::new("echo", ["a"])));
        }
    }

    // Pre-seed as the wiring layer does for config-defined commands.
    let mut registry = CommandRegistry::new();
    registry.insert(
        "shared".into(),
        CommandSpec::Exec(ExecCommandSpec::new("config", Vec::<String>::new())),
    );

    let a = ExtA;
    let exts: Vec<&dyn Extension> = vec![&a];
    let captured = capture_warnings(|| {
        register_extension_commands(&exts, &mut registry);
    });
    assert!(
        captured.contains("ext_a") && captured.contains("shared"),
        "warning must still name the extension and command id, got: {captured}"
    );
    assert!(
        !captured.contains("<pre-existing>"),
        "WARN must not leak the internal sentinel string, got: {captured}"
    );
}

/// Seeded entries make this a real check: an empty registry would trivially stay empty.
#[test]
fn register_extension_commands_zero_extensions_preserves_existing_entries() {
    use ops_core::config::{CommandSpec, ExecCommandSpec};

    let mut registry = CommandRegistry::new();
    registry.insert("seed_a".into(), CommandSpec::Exec(ExecCommandSpec::new("echo", ["a"])));
    registry.insert("seed_b".into(), CommandSpec::Exec(ExecCommandSpec::new("echo", ["b"])));
    let before_len = registry.len();

    register_extension_commands(&[], &mut registry);

    assert_eq!(registry.len(), before_len, "zero extensions must not change registry length");
    match registry.get("seed_a") {
        Some(CommandSpec::Exec(e)) => assert_eq!(e.args, vec!["a".to_string()]),
        other => panic!("seed_a must survive untouched, got {other:?}"),
    }
    match registry.get("seed_b") {
        Some(CommandSpec::Exec(e)) => assert_eq!(e.args, vec!["b".to_string()]),
        other => panic!("seed_b must survive untouched, got {other:?}"),
    }
}

#[test]
fn register_extension_data_providers_warns_on_cross_extension_collision() {
    use ops_extension::{
        CommandRegistry, Context, DataProvider, DataProviderError, DataRegistry, Extension,
    };

    struct StubProvider(&'static str);
    impl DataProvider for StubProvider {
        fn name(&self) -> &'static str {
            self.0
        }
        fn provide(&self, _ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
            Ok(serde_json::Value::Null)
        }
    }

    struct ExtA;
    impl Extension for ExtA {
        fn name(&self) -> &'static str {
            "ext_a"
        }
        fn register_commands(&self, _registry: &mut CommandRegistry) {}
        fn register_data_providers(&self, registry: &mut DataRegistry) {
            let _ = registry.register("shared", Box::new(StubProvider("a")));
        }
    }
    struct ExtB;
    impl Extension for ExtB {
        fn name(&self) -> &'static str {
            "ext_b"
        }
        fn register_commands(&self, _registry: &mut CommandRegistry) {}
        fn register_data_providers(&self, registry: &mut DataRegistry) {
            let _ = registry.register("shared", Box::new(StubProvider("b")));
        }
    }

    let a = ExtA;
    let b = ExtB;
    let exts: Vec<&dyn Extension> = vec![&a, &b];
    let mut registry = DataRegistry::new();
    let logs = capture_warnings(|| {
        register_extension_data_providers(&exts, &mut registry);
    });
    assert!(
        logs.contains("ext_a") && logs.contains("ext_b") && logs.contains("shared"),
        "warning must name both extensions and the provider, got: {logs}"
    );
    let kept = registry.get("shared").expect("first-write-wins must keep the first registration");
    assert_eq!(kept.name(), "a", "first-write-wins must keep ExtA's provider, not ExtB's");
}

#[test]
fn register_extension_commands_pins_last_write_wins() {
    use ops_core::config::{CommandSpec, ExecCommandSpec};
    use ops_extension::{CommandRegistry, Extension};

    struct ExtA;
    impl Extension for ExtA {
        fn name(&self) -> &'static str {
            "ext_a"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry.insert(
                "shared".into(),
                CommandSpec::Exec(ExecCommandSpec::new("first", Vec::<String>::new())),
            );
        }
    }
    struct ExtB;
    impl Extension for ExtB {
        fn name(&self) -> &'static str {
            "ext_b"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry.insert(
                "shared".into(),
                CommandSpec::Exec(ExecCommandSpec::new("second", Vec::<String>::new())),
            );
        }
    }

    let a = ExtA;
    let b = ExtB;
    let exts: Vec<&dyn Extension> = vec![&a, &b];
    let mut registry = CommandRegistry::new();
    register_extension_commands(&exts, &mut registry);
    match registry.get("shared") {
        Some(CommandSpec::Exec(e)) => {
            assert_eq!(e.program, "second", "last-write-wins must keep ExtB's command, not ExtA's");
        }
        other => panic!("expected exec spec, got {other:?}"),
    }
}

#[test]
fn register_extension_data_providers_warns_on_in_extension_duplicate() {
    use ops_extension::{
        CommandRegistry, Context, DataProvider, DataProviderError, DataRegistry, Extension,
    };

    struct StubProvider;
    impl DataProvider for StubProvider {
        fn name(&self) -> &'static str {
            "stub"
        }
        fn provide(&self, _ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
            Ok(serde_json::Value::Null)
        }
    }

    struct DoubleRegisterExt;
    impl Extension for DoubleRegisterExt {
        fn name(&self) -> &'static str {
            "double_register"
        }
        fn register_commands(&self, _registry: &mut CommandRegistry) {}
        fn register_data_providers(&self, registry: &mut DataRegistry) {
            let _ = registry.register("provider_x", Box::new(StubProvider));
            let _ = registry.register("provider_x", Box::new(StubProvider));
        }
    }

    let ext = DoubleRegisterExt;
    let exts: Vec<&dyn Extension> = vec![&ext];
    let mut registry = DataRegistry::new();
    let logs = capture_warnings(|| {
        register_extension_data_providers(&exts, &mut registry);
    });
    assert!(
        logs.contains("double_register") && logs.contains("provider_x"),
        "in-extension duplicate warning must name the extension and provider, got: {logs}"
    );
    assert_eq!(
        registry.provider_names(),
        vec!["provider_x".to_string()],
        "registry must contain exactly the surviving provider"
    );
    assert!(
        registry.get("provider_x").is_some(),
        "first-write-wins must keep the first registration"
    );
}

#[test]
fn register_extension_data_providers_empty_inputs() {
    let mut registry = DataRegistry::new();
    register_extension_data_providers(&[], &mut registry);
    assert!(
        registry.provider_names().is_empty(),
        "registry must remain empty when no extensions register, got: {:?}",
        registry.provider_names()
    );
    assert!(registry.get("any_name").is_none(), "an unregistered name must resolve to None");
}

#[test]
fn register_extension_commands_aggregates_across_multiple_extensions() {
    use ops_core::config::{CommandSpec, ExecCommandSpec};
    use ops_extension::{CommandRegistry, Extension};

    struct ExtA;
    impl Extension for ExtA {
        fn name(&self) -> &'static str {
            "ext_a"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry
                .insert("a_only".into(), CommandSpec::Exec(ExecCommandSpec::new("echo", ["a"])));
        }
    }
    struct ExtB;
    impl Extension for ExtB {
        fn name(&self) -> &'static str {
            "ext_b"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry
                .insert("b_only".into(), CommandSpec::Exec(ExecCommandSpec::new("echo", ["b"])));
        }
    }

    let a = ExtA;
    let b = ExtB;
    let ext_refs: Vec<&dyn Extension> = vec![&a, &b];

    let mut combined = CommandRegistry::new();
    register_extension_commands(&ext_refs, &mut combined);

    assert_eq!(combined.len(), 2, "aggregation must preserve both non-colliding command ids");
    assert!(combined.get("a_only").is_some(), "ext_a contribution kept");
    assert!(combined.get("b_only").is_some(), "ext_b contribution kept");
}

#[test]
fn extension_types_methods_work() {
    use ops_extension::ExtensionType;

    let both = ExtensionType::DATASOURCE | ExtensionType::COMMAND;
    assert!(both.is_datasource());
    assert!(both.is_command());

    let ds = ExtensionType::DATASOURCE;
    assert!(ds.is_datasource());
    assert!(!ds.is_command());

    let cmd = ExtensionType::COMMAND;
    assert!(!cmd.is_datasource());
    assert!(cmd.is_command());
}

#[test]
fn dedup_compiled_extensions_warns_on_duplicate_config_name() {
    use ops_extension::{CommandRegistry, Extension};

    struct ExtA;
    impl Extension for ExtA {
        fn name(&self) -> &'static str {
            "ext_a"
        }
        fn register_commands(&self, _registry: &mut CommandRegistry) {}
    }

    struct ExtB;
    impl Extension for ExtB {
        fn name(&self) -> &'static str {
            "ext_b"
        }
        fn register_commands(&self, _registry: &mut CommandRegistry) {}
    }

    let pairs: Vec<(&'static str, Box<dyn Extension>)> =
        vec![("shared", Box::new(ExtA)), ("shared", Box::new(ExtB))];

    let mut map_holder = None;
    let captured = capture_warnings(|| {
        map_holder = Some(super::discovery::dedup_compiled_extensions(pairs));
    });
    let map = map_holder.unwrap();

    assert_eq!(map.len(), 1, "duplicate config_name collapses to one entry");
    assert_eq!(
        map.get("shared").unwrap().name(),
        "ext_b",
        "last-write-wins: the second extension survives"
    );
    assert!(
        captured.contains("shared"),
        "warning must name the colliding config_name, got: {captured}"
    );
    assert!(
        captured.contains("ext_a") && captured.contains("ext_b"),
        "warning must name both extension slots, got: {captured}"
    );
    assert!(
        captured.contains("duplicate compiled-in extension"),
        "warning must describe the issue, got: {captured}"
    );
}

/// Hermetic: stub extensions instead of whatever is linked into this build.
#[test]
fn dedup_then_register_pins_command_winner_across_invocations() {
    use ops_core::config::{CommandSpec, ExecCommandSpec};
    use ops_extension::{CommandRegistry, Extension};

    struct ExtA;
    impl Extension for ExtA {
        fn name(&self) -> &'static str {
            "ext_a"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry.insert(
                "build".into(),
                CommandSpec::Exec(ExecCommandSpec::new("from_a", Vec::<String>::new())),
            );
        }
    }
    struct ExtB;
    impl Extension for ExtB {
        fn name(&self) -> &'static str {
            "ext_b"
        }
        fn register_commands(&self, registry: &mut CommandRegistry) {
            registry.insert(
                "build".into(),
                CommandSpec::Exec(ExecCommandSpec::new("from_b", Vec::<String>::new())),
            );
        }
    }

    // "alpha" < "beta", so ExtB writes last and must win.
    let expected_winner = "from_b";
    for i in 0..100 {
        let pairs: Vec<(&'static str, Box<dyn Extension>)> =
            vec![("alpha", Box::new(ExtA)), ("beta", Box::new(ExtB))];
        let map = super::discovery::dedup_compiled_extensions(pairs);
        let exts: Vec<Box<dyn Extension>> = map.into_values().collect();
        let ext_refs = as_ext_refs(&exts);
        let mut registry = CommandRegistry::new();
        register_extension_commands(&ext_refs, &mut registry);
        match registry.get("build") {
            Some(CommandSpec::Exec(e)) => assert_eq!(
                e.program, expected_winner,
                "iteration {i}: command-id collision winner must be stable across invocations"
            ),
            other => panic!("iteration {i}: expected exec spec, got {other:?}"),
        }
    }
}
