//! `[commands.<name>] clone = "<source>"`: define a command as a copy of an
//! existing one (typically a stack default) at load time.
//!
//! A clone tracks its source's flags; `args` beside `clone` appends before `--`:
//!
//! ```toml
//! [commands.fuzz-clippy]
//! clone = "clippy"
//! args = ["--manifest-path", "fuzz/Cargo.toml"]
//! ```
//!
//! Clones materialize before `[extend]`, so a clone never inherits its source's
//! extends while `[extend.<clone>]` applies to the copy. Extension-registered
//! commands cannot be sources; chains resolve in order and cycles are errors.

use std::path::Path;

use super::commands::{CloneCommandSpec, CommandSpec};
use super::Config;

/// Replace every `clone = "<source>"` declaration with a concrete copy of its source.
///
/// # Errors
///
/// If a source is defined nowhere, a cycle exists, the clone names a stack
/// default, or an exec-only override is set beside a composite source.
pub(super) fn apply(config: &mut Config, workspace_root: &Path) -> anyhow::Result<()> {
    let mut pending: Vec<String> = config
        .commands
        .iter()
        .filter(|(_, spec)| matches!(spec, CommandSpec::Clone(_)))
        .map(|(name, _)| name.clone())
        .collect();
    if pending.is_empty() {
        return Ok(());
    }
    let stack = crate::stack::Stack::resolve(config.stack.as_deref(), workspace_root);
    let defaults = stack.map(|s| s.default_commands_ref());

    // Fixpoint for clone-of-clone chains: a pass with no progress means every
    // remaining source is a pending clone, i.e. a cycle.
    while !pending.is_empty() {
        let mut progressed = false;
        let mut still_pending: Vec<(String, String)> = Vec::new();
        for name in &pending {
            let Some(CommandSpec::Clone(decl)) = config.commands.get(name) else {
                // Already materialized this pass as another clone's source.
                continue;
            };
            let decl = decl.clone();
            match resolve_source(config, defaults, name, decl.clone_source())? {
                Resolved::Spec(spec) => {
                    let materialized = materialize(name, &decl, &spec)?;
                    // Unlike a plain `[commands]` shadow, a clone over a stack
                    // default is almost certainly a naming mistake.
                    if defaults.is_some_and(|d| d.contains_key(name)) {
                        anyhow::bail!(
                            "command '{name}': clone target '{name}' is a stack-default \
                             command name; rename the clone or override the default with \
                             [commands.{name}] directly (clone of '{source}')",
                            source = decl.clone_source()
                        );
                    }
                    config.commands.insert(name.clone(), materialized);
                    config.provenance.clones.insert(
                        name.clone(),
                        super::CloneOrigin {
                            source: decl.clone_source().to_string(),
                            exclusive_overridden: decl.exclusive.is_some(),
                        },
                    );
                    progressed = true;
                }
                Resolved::PendingClone => {
                    still_pending.push((name.clone(), decl.clone_source().to_string()));
                }
            }
        }
        if still_pending.is_empty() {
            return Ok(());
        }
        if !progressed {
            // Non-empty here; `if let` avoids an `expect`.
            if let Some((name, source)) = still_pending.first() {
                anyhow::bail!(
                    "command '{name}': clone cycle — '{name}' clones '{source}', which is \
                     itself a clone that never resolved"
                );
            }
        }
        pending = still_pending.into_iter().map(|(name, _)| name).collect();
    }
    Ok(())
}

/// Where a clone declaration's source resolved to.
enum Resolved {
    /// A concrete (non-clone) spec; boxed since `CommandSpec` is large.
    Spec(Box<CommandSpec>),
    /// The source is itself an unmaterialized clone; retry on a later pass.
    PendingClone,
}

/// Look up a clone's source in `config.commands`, then the stack defaults.
///
/// # Errors
///
/// If the source is defined nowhere, naming the clone and the source.
fn resolve_source(
    config: &Config,
    defaults: Option<&indexmap::IndexMap<String, CommandSpec>>,
    name: &str,
    source: &str,
) -> anyhow::Result<Resolved> {
    match config.commands.get(source) {
        Some(spec @ (CommandSpec::Exec(_) | CommandSpec::Composite(_))) => {
            Ok(Resolved::Spec(Box::new(spec.clone())))
        }
        Some(CommandSpec::Clone(_)) => Ok(Resolved::PendingClone),
        None => {
            if let Some(spec) = defaults.and_then(|d| d.get(source)) {
                Ok(Resolved::Spec(Box::new(spec.clone())))
            } else {
                anyhow::bail!(
                    "command '{name}': no command named '{source}' to clone \
                     (checked [commands] and the detected stack defaults)"
                );
            }
        }
    }
}

/// Copy `source` and apply the declaration's overrides: given fields replace
/// wholesale, `args` appends before `--`, and aliases are never inherited.
///
/// # Errors
///
/// If an exec-only override is set beside a composite source.
fn materialize(
    name: &str,
    decl: &CloneCommandSpec,
    source: &CommandSpec,
) -> anyhow::Result<CommandSpec> {
    let spec = match source {
        CommandSpec::Exec(e) => {
            let mut copy = e.clone();
            super::extend::append_exec_args(&mut copy.args, &decl.args);
            copy.help = decl.help.clone().or(copy.help);
            // Aliases are identity: inheriting them would collide at
            // `validate_aliases` or redirect the source's alias to the clone.
            copy.aliases.clone_from(&decl.aliases);
            copy.category = decl.category.clone().or(copy.category);
            if let Some(env) = &decl.env {
                copy.env.clone_from(env);
            }
            if decl.cwd.is_some() {
                copy.cwd.clone_from(&decl.cwd);
            }
            if decl.timeout_secs.is_some() {
                copy.timeout_secs = decl.timeout_secs;
            }
            if let Some(exclusive) = decl.exclusive {
                copy.exclusive = exclusive;
            }
            if let Some(raw) = decl.raw {
                copy.raw = raw;
            }
            if decl.strategy.is_some() {
                copy.strategy.clone_from(&decl.strategy);
            }
            if let Some(after) = &decl.after {
                copy.after.clone_from(after);
            }
            if let Some(wrap) = &decl.wrap {
                copy.wrap.clone_from(wrap);
            }
            CommandSpec::Exec(copy)
        }
        CommandSpec::Composite(c) => {
            for (field, is_set) in [
                ("args", !decl.args.is_empty()),
                ("env", decl.env.is_some()),
                ("cwd", decl.cwd.is_some()),
                ("timeout_secs", decl.timeout_secs.is_some()),
                ("exclusive", decl.exclusive.is_some()),
                ("strategy", decl.strategy.is_some()),
                ("after", decl.after.is_some()),
                ("wrap", decl.wrap.is_some()),
            ] {
                if is_set {
                    anyhow::bail!(
                        "command '{name}': clone of composite '{source_name}' sets \
                         `{field}`, which only exec commands take",
                        source_name = decl.clone_source()
                    );
                }
            }
            let mut copy = c.clone();
            copy.help = decl.help.clone().or(copy.help);
            // Aliases are never inherited (see the exec branch).
            copy.aliases.clone_from(&decl.aliases);
            copy.category = decl.category.clone().or(copy.category);
            // `raw` is the one behavioural override a composite clone takes:
            // both variants carry the field.
            if let Some(raw) = decl.raw {
                copy.raw = raw;
            }
            CommandSpec::Composite(copy)
        }
        // `apply` only passes specs `resolve_source` deemed concrete;
        // reaching here means those two functions have drifted apart.
        CommandSpec::Clone(_) => {
            anyhow::bail!(
                "command '{name}': internal error — clone source '{}' was not \
                 materialized before copying",
                decl.clone_source()
            );
        }
    };
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        CloneCommandSpec, CommandSpec, CompositeCommandSpec, Config, ExecCommandSpec,
    };

    /// A workspace root that detects as the rust stack, so `clippy`, `fmt`
    /// and `verify` exist as stack defaults.
    fn rust_workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        dir
    }

    fn config_with_clone(name: &str, decl: CloneCommandSpec) -> Config {
        let mut config = Config::empty();
        config.commands.insert(name.to_string(), CommandSpec::Clone(decl));
        config
    }

    #[test]
    fn clones_stack_default_exec() {
        let dir = rust_workspace();
        let mut config = config_with_clone("fuzz-clippy", CloneCommandSpec::new("clippy"));
        apply(&mut config, dir.path()).expect("clone must apply");

        let Some(CommandSpec::Exec(fuzz_clippy)) = config.commands.get("fuzz-clippy") else {
            panic!("clone must materialize as a config exec");
        };
        let default = crate::stack::Stack::Rust
            .default_commands_ref()
            .get("clippy")
            .and_then(|s| match s {
                CommandSpec::Exec(e) => Some(e.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(fuzz_clippy.program, default.program, "clone copies the source program");
        assert_eq!(fuzz_clippy.args, default.args, "clone copies the source args");
    }

    #[test]
    fn clone_records_provenance() {
        let dir = rust_workspace();
        let mut decl = CloneCommandSpec::new("clippy");
        decl.exclusive = Some(true);
        let mut config = config_with_clone("fuzz-clippy", decl);
        config
            .commands
            .insert("fuzz-build".to_string(), CommandSpec::Clone(CloneCommandSpec::new("build")));
        apply(&mut config, dir.path()).expect("clone must apply");

        assert_eq!(
            config.provenance.clones.get("fuzz-clippy"),
            Some(&super::super::CloneOrigin {
                source: "clippy".to_string(),
                exclusive_overridden: true,
            })
        );
        assert_eq!(
            config.provenance.clones.get("fuzz-build"),
            Some(&super::super::CloneOrigin {
                source: "build".to_string(),
                exclusive_overridden: false,
            })
        );
    }

    #[test]
    fn clones_stack_default_composite() {
        let dir = rust_workspace();
        let mut config = config_with_clone("my-verify", CloneCommandSpec::new("verify"));
        apply(&mut config, dir.path()).expect("clone must apply");

        let Some(CommandSpec::Composite(my_verify)) = config.commands.get("my-verify") else {
            panic!("clone must materialize as a config composite");
        };
        assert!(!my_verify.commands.is_empty(), "clone copies the source command list");
    }

    /// Stack defaults are memoized process-wide; cloning must copy, not mutate.
    #[test]
    fn cloning_does_not_mutate_the_stack_default_cache() {
        let dir = rust_workspace();
        let mut config = config_with_clone("fuzz-fmt", CloneCommandSpec::new("fmt"));
        apply(&mut config, dir.path()).unwrap();

        let cached = crate::stack::Stack::Rust.default_commands_ref();
        let Some(CommandSpec::Exec(fmt)) = cached.get("fmt") else {
            panic!("rust fmt must be an exec");
        };
        assert_ne!(
            fmt.args.last().map(String::as_str),
            Some("--manifest-path"),
            "the memoized stack default must not be mutated by clone"
        );
    }

    #[test]
    fn scalar_overrides_apply_to_the_copy() {
        let dir = rust_workspace();
        let mut decl = CloneCommandSpec::new("fmt");
        decl.help = Some("Format the fuzz targets".to_string());
        decl.timeout_secs = Some(120);
        decl.exclusive = Some(true);
        let mut config = config_with_clone("fuzz-fmt", decl);
        apply(&mut config, dir.path()).unwrap();

        let Some(CommandSpec::Exec(fmt)) = config.commands.get("fuzz-fmt") else {
            panic!("clone must materialize");
        };
        assert_eq!(fmt.help.as_deref(), Some("Format the fuzz targets"));
        assert_eq!(fmt.timeout_secs, Some(120));
        assert!(fmt.exclusive);
    }

    #[test]
    fn raw_overrides_apply_to_exec_and_composite_copies() {
        let dir = rust_workspace();
        let mut exec_decl = CloneCommandSpec::new("fmt");
        exec_decl.raw = Some(true);
        let mut config = config_with_clone("fuzz-fmt", exec_decl);
        let mut composite_decl = CloneCommandSpec::new("verify");
        composite_decl.raw = Some(true);
        config.commands.insert("my-verify".to_string(), CommandSpec::Clone(composite_decl));
        apply(&mut config, dir.path()).unwrap();

        let Some(CommandSpec::Exec(fmt)) = config.commands.get("fuzz-fmt") else {
            panic!("exec clone must materialize");
        };
        assert!(fmt.raw, "raw = true must override the source's default");
        let Some(CommandSpec::Composite(verify)) = config.commands.get("my-verify") else {
            panic!("composite clone must materialize");
        };
        assert!(verify.raw, "raw = true must override a composite source's");
    }

    /// Pinned at the [`CommandSpec`] deserialization layer, where the discriminator lives.
    #[test]
    fn payload_fields_beside_clone_are_parse_errors() {
        for toml in [
            "[commands.x]\nclone = \"clippy\"\nprogram = \"cargo\"\n",
            "[commands.x]\nclone = \"verify\"\ncommands = [\"fmt\"]\n",
        ] {
            let err = toml::from_str::<crate::config::Config>(toml)
                .expect_err("payload beside clone must be a parse error");
            let msg = err.to_string();
            assert!(msg.contains("[extend.<name>]"), "error must point at [extend.<name>]: {msg}");
        }
    }

    /// The inline form of `[extend.<name>] args`.
    #[test]
    fn args_beside_clone_parse() {
        let config: crate::config::Config =
            toml::from_str("[commands.x]\nclone = \"clippy\"\nargs = [\"--locked\"]\n")
                .expect("args beside clone must parse");
        let Some(CommandSpec::Clone(decl)) = config.commands.get("x") else {
            panic!("must parse as a clone declaration");
        };
        assert_eq!(decl.args, vec!["--locked".to_string()]);
    }

    #[test]
    fn args_beside_clone_append_before_separator() {
        let dir = rust_workspace();
        let mut decl = CloneCommandSpec::new("clippy");
        decl.args = vec!["--manifest-path".to_string(), "fuzz/Cargo.toml".to_string()];
        let mut config = config_with_clone("fuzz-clippy", decl);
        apply(&mut config, dir.path()).expect("clone must apply");

        let Some(CommandSpec::Exec(fuzz_clippy)) = config.commands.get("fuzz-clippy") else {
            panic!("clone must materialize as a config exec");
        };
        let Some(CommandSpec::Exec(default)) =
            crate::stack::Stack::Rust.default_commands_ref().get("clippy")
        else {
            panic!("rust clippy default must be exec");
        };
        let mut expected = default.args.clone();
        crate::config::extend::append_exec_args(
            &mut expected,
            &["--manifest-path".to_string(), "fuzz/Cargo.toml".to_string()],
        );
        assert_eq!(
            fuzz_clippy.args, expected,
            "source args are kept and the inline args land before `--`"
        );
    }

    #[test]
    fn args_on_composite_clone_error() {
        let dir = rust_workspace();
        let mut decl = CloneCommandSpec::new("verify");
        decl.args = vec!["--locked".to_string()];
        let mut config = config_with_clone("my-verify", decl);
        let err = apply(&mut config, dir.path()).expect_err("args on a composite must error");
        let msg = format!("{err:#}");
        assert!(msg.contains("`args`"), "error must name the field: {msg}");
        assert!(msg.contains("verify"), "error must name the source: {msg}");
    }

    #[test]
    fn unknown_source_errors_naming_both_names() {
        let dir = rust_workspace();
        let mut config = config_with_clone("fuzz-clippy", CloneCommandSpec::new("nope"));
        let err = apply(&mut config, dir.path()).expect_err("unknown source must error");
        let msg = format!("{err:#}");
        assert!(msg.contains("fuzz-clippy"), "error must name the clone: {msg}");
        assert!(msg.contains("nope"), "error must name the source: {msg}");
    }

    #[test]
    fn cloning_into_a_stack_default_name_errors() {
        let dir = rust_workspace();
        let mut config = config_with_clone("fmt", CloneCommandSpec::new("clippy"));
        let err = apply(&mut config, dir.path()).expect_err("clone over a default must error");
        let msg = format!("{err:#}");
        assert!(msg.contains("stack-default"), "error must say why: {msg}");
        assert!(msg.contains("'fmt'"), "error must name the target: {msg}");
        assert!(msg.contains("'clippy'"), "error must name the source: {msg}");
    }

    #[test]
    fn clone_cycles_error() {
        let dir = rust_workspace();
        let mut config = config_with_clone("a", CloneCommandSpec::new("a"));
        let err = apply(&mut config, dir.path()).expect_err("self-clone must error");
        assert!(
            format!("{err:#}").contains("cycle"),
            "self-clone must be reported as a cycle: {err:#}"
        );

        let mut config = Config::empty();
        config.commands.insert("a".to_string(), CommandSpec::Clone(CloneCommandSpec::new("b")));
        config.commands.insert("b".to_string(), CommandSpec::Clone(CloneCommandSpec::new("a")));
        let err = apply(&mut config, dir.path()).expect_err("clone cycle must error");
        let msg = format!("{err:#}");
        assert!(msg.contains("cycle"), "error must say cycle: {msg}");
        assert!(msg.contains("'a'"), "error must name one clone: {msg}");
        assert!(msg.contains("'b'"), "error must name the other: {msg}");
    }

    #[test]
    fn clone_chain_resolves_in_order() {
        let dir = rust_workspace();
        let mut config = Config::empty();
        config
            .commands
            .insert("b".to_string(), CommandSpec::Clone(CloneCommandSpec::new("clippy")));
        config.commands.insert("a".to_string(), CommandSpec::Clone(CloneCommandSpec::new("b")));
        apply(&mut config, dir.path()).expect("chain must resolve");

        assert!(
            matches!(config.commands.get("b"), Some(CommandSpec::Exec(_))),
            "b must materialize"
        );
        assert!(
            matches!(config.commands.get("a"), Some(CommandSpec::Exec(_))),
            "a must materialize from the concrete b"
        );
    }

    #[test]
    fn wrap_and_after_override_the_copy() {
        let dir = rust_workspace();
        let mut decl = CloneCommandSpec::new("clippy");
        decl.wrap = Some(vec!["./with-services.sh".to_string(), "--".to_string()]);
        decl.after = Some(vec!["build".to_string()]);
        decl.args = vec!["--locked".to_string()];
        let mut config = config_with_clone("clippy-all", decl);
        apply(&mut config, dir.path()).expect("clone must apply");

        let Some(CommandSpec::Exec(spec)) = config.commands.get("clippy-all") else {
            panic!("clone must materialize");
        };
        assert_eq!(spec.wrap, ["./with-services.sh", "--"]);
        assert_eq!(spec.after, ["build"]);
        assert_eq!(spec.program, "cargo", "the wrapped command stays the source's");
        assert_eq!(spec.spawn_program(), "./with-services.sh");
    }

    #[test]
    fn empty_wrap_and_after_clear_the_copy() {
        let dir = rust_workspace();
        let mut source = ExecCommandSpec::new("cargo", ["test"]);
        source.wrap = vec!["./with-services.sh".to_string()];
        source.after = vec!["build".to_string()];
        let mut decl = CloneCommandSpec::new("my-test");
        decl.wrap = Some(Vec::new());
        decl.after = Some(Vec::new());
        let mut config = config_with_clone("plain-test", decl);
        config.commands.insert("my-test".to_string(), CommandSpec::Exec(source));
        apply(&mut config, dir.path()).expect("clone must apply");

        let Some(CommandSpec::Exec(spec)) = config.commands.get("plain-test") else {
            panic!("clone must materialize");
        };
        assert!(spec.wrap.is_empty() && spec.after.is_empty());
    }

    #[test]
    fn wrap_and_after_on_composite_clone_error() {
        let dir = rust_workspace();
        let mut decl = CloneCommandSpec::new("verify");
        decl.wrap = Some(vec!["./with-services.sh".to_string()]);
        let mut config = config_with_clone("my-verify", decl);
        let err = apply(&mut config, dir.path()).expect_err("wrap on a composite must error");
        assert!(format!("{err:#}").contains("`wrap`"), "{err:#}");

        let mut decl = CloneCommandSpec::new("verify");
        decl.after = Some(vec!["build".to_string()]);
        let mut config = config_with_clone("my-verify", decl);
        let err = apply(&mut config, dir.path()).expect_err("after on a composite must error");
        assert!(format!("{err:#}").contains("`after`"), "{err:#}");
    }

    #[test]
    fn exec_overrides_on_composite_clone_error() {
        let dir = rust_workspace();
        let mut decl = CloneCommandSpec::new("verify");
        decl.timeout_secs = Some(60);
        let mut config = config_with_clone("my-verify", decl);
        let err = apply(&mut config, dir.path()).expect_err("exec override must error");
        let msg = format!("{err:#}");
        assert!(msg.contains("timeout_secs"), "error must name the field: {msg}");
        assert!(msg.contains("verify"), "error must name the source: {msg}");
    }

    /// `extend::apply` has not run yet, so the clone must not carry `--locked`.
    #[test]
    fn clone_copies_the_pre_extend_source() {
        let dir = rust_workspace();
        let mut config = config_with_clone("fuzz-clippy", CloneCommandSpec::new("clippy"));
        config.extend.insert(
            "clippy".to_string(),
            crate::config::ExtendEntry { args: vec!["--locked".to_string()], ..Default::default() },
        );
        apply(&mut config, dir.path()).expect("clone must apply");

        let Some(CommandSpec::Exec(fuzz_clippy)) = config.commands.get("fuzz-clippy") else {
            panic!("clone must materialize");
        };
        assert!(
            !fuzz_clippy.args.contains(&"--locked".to_string()),
            "the clone must copy the pre-extend source, got {:?}",
            fuzz_clippy.args
        );
    }

    #[test]
    fn config_defined_source_wins_over_stack_default() {
        let dir = rust_workspace();
        let mut config = config_with_clone("my-doc", CloneCommandSpec::new("doc"));
        config.commands.insert(
            "doc".to_string(),
            CommandSpec::Exec(ExecCommandSpec::new("echo", ["from-config"])),
        );
        apply(&mut config, dir.path()).unwrap();

        let Some(CommandSpec::Exec(doc)) = config.commands.get("my-doc") else {
            panic!("clone must materialize");
        };
        assert_eq!(doc.program, "echo", "the local doc must win as the source");
    }

    #[test]
    fn apply_without_clones_is_a_no_op() {
        let dir = rust_workspace();
        let mut config = Config::empty();
        config.commands.insert(
            "plain".to_string(),
            CommandSpec::Composite(CompositeCommandSpec::new(["fmt"])),
        );
        apply(&mut config, dir.path()).expect("no clones must be a no-op");
        assert_eq!(config.commands.len(), 1);
    }

    /// An inherited alias would fail `validate_aliases` or redirect the source's alias.
    #[test]
    fn clone_does_not_inherit_source_aliases() {
        let dir = rust_workspace();
        let mut config = Config::empty();
        let mut source = ExecCommandSpec::new("cargo", ["fmt"]);
        source.aliases = vec!["fmt-alias".to_string()];
        config.commands.insert("my-fmt".to_string(), CommandSpec::Exec(source));
        config
            .commands
            .insert("plain-clone".to_string(), CommandSpec::Clone(CloneCommandSpec::new("my-fmt")));
        let mut decl = CloneCommandSpec::new("my-fmt");
        decl.aliases = vec!["variant".to_string()];
        config.commands.insert("aliased-clone".to_string(), CommandSpec::Clone(decl));
        apply(&mut config, dir.path()).expect("clones must apply");

        let Some(CommandSpec::Exec(plain)) = config.commands.get("plain-clone") else {
            panic!("plain clone must materialize");
        };
        assert!(
            plain.aliases.is_empty(),
            "a clone with no aliases declared must not inherit the source's: {:?}",
            plain.aliases
        );
        let Some(CommandSpec::Exec(aliased)) = config.commands.get("aliased-clone") else {
            panic!("aliased clone must materialize");
        };
        assert_eq!(
            aliased.aliases,
            vec!["variant".to_string()],
            "declared aliases replace, they do not add to the source's"
        );

        config.validate().expect("source and clone may share no alias, so validate passes");
    }
}
