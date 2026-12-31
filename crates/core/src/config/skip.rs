//! `[skip.<composite>]` sections: drop steps from a composite at load time, each with its reason:
//!
//! ```toml
//! [skip.qa]
//! release-lint = "no cfg(debug_assertions) arms here"
//! ```
//!
//! [`apply`] runs after `[extend]`. A skip that drops nothing fails the load, so one that a
//! rename or a new default left behind cannot hide.

use std::path::Path;

use indexmap::IndexMap;

use super::{CommandSpec, CompositeCommandSpec, Config};

/// Step name → why the composite leaves it out.
pub type SkippedSteps = IndexMap<String, String>;

const fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// `help` without `step` in its comma-separated list, or with a note when no list names it.
fn help_without(help: &str, step: &str) -> String {
    for (start, _) in help.match_indices(step) {
        let (before, rest) = help.split_at(start);
        let Some(after) = rest.strip_prefix(step) else {
            continue;
        };
        if before.ends_with(is_name_char) || after.starts_with(is_name_char) {
            continue;
        }
        if let Some(after) = after.strip_prefix(", ") {
            return format!("{before}{after}");
        }
        if let Some(before) = before.strip_suffix(", ") {
            return format!("{before}{after}");
        }
        // The whole of what `[extend]` added.
        if let Some(before) = before.strip_suffix("; then ").filter(|_| after.is_empty()) {
            return before.to_owned();
        }
    }
    format!("{help}; skips {step}")
}

/// Drop each skipped step from `composite`.
///
/// # Errors
///
/// A reason is blank, or a step is not in the composite.
fn drop_steps(
    target: &str,
    composite: &mut CompositeCommandSpec,
    steps: &SkippedSteps,
) -> anyhow::Result<()> {
    for (step, reason) in steps {
        anyhow::ensure!(
            !reason.trim().is_empty(),
            "[skip.{target}] {step}: give the reason, as in `{step} = \"why\"`"
        );
        anyhow::ensure!(
            composite.commands.contains(step),
            "[skip.{target}] {step}: '{target}' has no such step (it runs {})",
            composite.commands.join(", ")
        );
        composite.commands.retain(|c| c != step);
        if let Some(help) = &mut composite.help {
            *help = help_without(help, step);
        }
    }
    Ok(())
}

/// Refuse a composite that a skip left without steps. Runs after `doctests`, which can drop the
/// last one.
///
/// # Errors
///
/// A `[skip.<target>]` composite has no step left.
pub(super) fn ensure_steps_left(config: &Config) -> anyhow::Result<()> {
    for target in config.skip.keys() {
        if let Some(CommandSpec::Composite(composite)) = config.commands.get(target) {
            anyhow::ensure!(
                !composite.commands.is_empty(),
                "[skip.{target}]: no step is left, so '{target}' would check nothing"
            );
        }
    }
    Ok(())
}

/// Apply every `[skip.<target>]` table to `config`, looking targets up in
/// `config.commands` then the detected stack's defaults.
///
/// # Errors
///
/// A target is not a defined composite, or as [`drop_steps`].
pub(super) fn apply(config: &mut Config, workspace_root: &Path) -> anyhow::Result<()> {
    if config.skip.is_empty() {
        return Ok(());
    }
    let stack = crate::stack::Stack::resolve(config.stack.as_deref(), workspace_root);
    let defaults = stack.map(|s| s.default_commands_ref());

    for (target, steps) in &config.skip {
        let not_composite = || {
            anyhow::anyhow!(
                "[skip.{target}]: '{target}' is not a composite (commands = [...]), so it has \
                 no steps to skip"
            )
        };
        if let Some(spec) = config.commands.get_mut(target) {
            let CommandSpec::Composite(composite) = spec else {
                return Err(not_composite());
            };
            drop_steps(target, composite, steps)?;
        } else if let Some(default) = defaults.and_then(|d| d.get(target)) {
            let CommandSpec::Composite(composite) = default else {
                return Err(not_composite());
            };
            let mut composite = composite.clone();
            drop_steps(target, &mut composite, steps)?;
            config.commands.insert(target.clone(), CommandSpec::Composite(composite));
            config.provenance.extended_stack_defaults.push(target.clone());
        } else {
            anyhow::bail!(
                "[skip.{target}]: no command named '{target}' \
                 (checked [commands] and the detected stack defaults)"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rust_workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        dir
    }

    fn config(toml: &str) -> Config {
        toml::from_str(toml).unwrap()
    }

    fn composite<'a>(config: &'a Config, name: &str) -> &'a CompositeCommandSpec {
        match config.commands.get(name) {
            Some(CommandSpec::Composite(c)) => c,
            other => panic!("{name} must be a materialized composite, got {other:?}"),
        }
    }

    #[test]
    fn drops_a_stack_default_step_and_names_it_no_more() {
        let dir = rust_workspace();
        let mut config = config("[skip.qa]\nrelease-lint = \"no release-only arms\"\n");
        apply(&mut config, dir.path()).unwrap();
        let qa = composite(&config, "qa");
        assert!(!qa.commands.iter().any(|c| c == "release-lint"), "{:?}", qa.commands);
        assert!(qa.commands.iter().any(|c| c == "default-features"), "{:?}", qa.commands);
        let help = qa.help.as_deref().unwrap();
        assert!(!help.contains("release-lint"), "{help}");
        assert_eq!(config.provenance.extended_stack_defaults, ["qa"]);
    }

    #[test]
    fn drops_a_step_extend_appended() {
        let dir = rust_workspace();
        let mut config = config(
            "[commands.all]\ncommands = [\"a\"]\n\n[extend.all]\ncommands = [\"b\"]\n\n\
             [skip.all]\na = \"slow\"\n",
        );
        super::super::extend::apply(&mut config, dir.path()).unwrap();
        apply(&mut config, dir.path()).unwrap();
        assert_eq!(composite(&config, "all").commands, ["b"]);
        assert!(
            config.provenance.extended_stack_defaults.is_empty(),
            "a config composite is no stack default: {:?}",
            config.provenance.extended_stack_defaults
        );
    }

    #[test]
    fn a_skip_that_cannot_apply_is_an_error_naming_the_section() {
        let dir = rust_workspace();
        for (toml, expected) in [
            ("[skip.qa]\nrelease-lint = \" \"\n", "give the reason"),
            ("[skip.qa]\nrelease-lnt = \"x\"\n", "has no such step"),
            ("[skip.nope]\na = \"x\"\n", "no command named 'nope'"),
            ("[skip.clippy]\na = \"x\"\n", "is not a composite"),
        ] {
            let err = apply(&mut config(toml), dir.path()).unwrap_err().to_string();
            assert!(err.contains(expected), "{toml}: {err}");
            assert!(err.starts_with("[skip."), "{err}");
        }
    }

    /// Canonical, because the loader refuses a path through a symlink such as macOS's `/var`.
    fn loadable_workspace() -> tempfile::TempDir {
        let dir = crate::test_utils::canonical_tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        dir
    }

    #[test]
    fn a_composite_left_without_steps_fails_the_load() {
        let dir = loadable_workspace();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
        let Some(CommandSpec::Composite(qa)) =
            crate::stack::Stack::Rust.default_commands_ref().get("qa")
        else {
            panic!("the rust stack has a qa composite");
        };
        // `doctests` drops `test-doc` from a crate with no library.
        let steps = qa.commands.iter().filter(|step| *step != "test-doc");
        let skips: Vec<String> = steps.map(|step| format!("{step} = \"x\"")).collect();
        for toml in [
            "[commands.one]\ncommands = [\"a\"]\n\n[skip.one]\na = \"x\"\n".to_owned(),
            format!("[skip.qa]\n{}\n", skips.join("\n")),
        ] {
            std::fs::write(dir.path().join(".ops.toml"), &toml).unwrap();
            let err = super::super::load_config_at(dir.path()).expect_err(&toml);
            assert!(format!("{err:#}").contains("no step is left"), "{err:#}");
        }
    }

    #[test]
    fn a_materialized_default_yields_its_alias_to_the_repos_own_command() {
        let dir = loadable_workspace();
        for own in ["[commands.verify-check]", "[commands.mine]\naliases = [\"verify-check\"]"] {
            let toml =
                format!("{own}\nprogram = \"true\"\n\n[skip.verify]\nlint-actions = \"x\"\n");
            std::fs::write(dir.path().join(".ops.toml"), &toml).unwrap();
            let config = super::super::load_config_at(dir.path()).expect(&toml);
            assert!(composite(&config, "verify").aliases.is_empty(), "{toml}");
        }
    }

    #[test]
    fn help_loses_only_the_whole_name() {
        for (help, step, expected) in [
            ("Run deps, test, test-doc, sec", "test", "Run deps, test-doc, sec"),
            ("Run doc-ids, doc in parallel", "doc", "Run doc-ids in parallel"),
            ("Run a, then b, c", "b", "Run a, then c"),
            ("Full gate", "sec", "Full gate; skips sec"),
            ("Run a; then b", "b", "Run a"),
            ("Run a; then b, c", "b", "Run a; then c"),
        ] {
            assert_eq!(help_without(help, step), expected, "{help} minus {step}");
        }
    }
}
