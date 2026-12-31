//! `[cargo.feature_sets]`: lint and test a package with each listed feature set alone, which the
//! all-features and default-features gates never build:
//!
//! ```toml
//! [cargo.feature_sets]
//! my-app = ["server", "cli", "worker,metrics"]
//! ```
//!
//! [`apply`] generates `features-lint` and `features-test`, each a matrix with a cell per set, and
//! adds them to the default `qa` and `qa-next`. It runs before clones, `[extend]` and `[skip]`, so
//! all three reach the generated commands.

use std::path::Path;

use indexmap::IndexMap;

use super::workspaces::is_default_copy;
use super::{CommandSpec, CompositeCommandSpec, Config, ExecCommandSpec, Matrix, Strategy};

const LINT: &str = "features-lint";
const TEST: &str = "features-test";

/// The Rust stack composites that gain the two commands.
const COMPOSITES: &[&str] = &["qa", "qa-next"];

/// Refuse a name cargo would read as a flag or as two names, or ops as a `${VAR}`.
fn is_name(name: &str, punctuation: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_alphanumeric() || punctuation.contains(c))
}

/// One matrix entry per package and feature set.
fn matrix(feature_sets: &IndexMap<String, Vec<String>>) -> anyhow::Result<Matrix> {
    let mut include = Vec::new();
    for (package, sets) in feature_sets {
        anyhow::ensure!(
            is_name(package, "-_"),
            "[cargo.feature_sets]: {package:?} is not a package name"
        );
        anyhow::ensure!(
            !sets.is_empty(),
            "[cargo.feature_sets] {package}: the list is empty; name a feature set or drop the key"
        );
        for set in sets {
            anyhow::ensure!(
                set.split([',', '/']).all(|feature| is_name(feature, "-_+.")),
                "[cargo.feature_sets] {package}: {set:?} is not a feature, or features joined by \
                 ',' without spaces"
            );
            include.push(IndexMap::from([
                ("package".to_string(), package.clone()),
                ("features".to_string(), set.clone()),
            ]));
        }
    }
    Ok(Matrix { include, ..Matrix::default() })
}

fn command(args: &[&str], matrix: &Matrix, help: &str, category: &str) -> CommandSpec {
    let mut exec = ExecCommandSpec::new("cargo", args.iter().copied());
    exec.help = Some(help.to_string());
    exec.category = Some(category.to_string());
    let mut strategy = Strategy::new(matrix.clone());
    // The cells share one target directory, whose lock cargo holds while it builds.
    strategy.max_parallel = Some(1);
    exec.strategy = Some(strategy);
    CommandSpec::Exec(exec)
}

fn add_steps(composite: &mut CompositeCommandSpec) {
    for step in [LINT, TEST] {
        composite.commands.push(step.to_string());
        if let Some(help) = &mut composite.help {
            help.push_str(", ");
            help.push_str(step);
        }
    }
}

/// Apply `[cargo.feature_sets]` to `config`. A command or composite the config defines itself is
/// left alone.
///
/// # Errors
///
/// A package or feature name is malformed, or a package lists no feature set.
pub(super) fn apply(config: &mut Config, workspace_root: &Path) -> anyhow::Result<()> {
    let Some(feature_sets) = config.cargo.feature_sets.as_ref().filter(|sets| !sets.is_empty())
    else {
        return Ok(());
    };
    let matrix = matrix(feature_sets)?;
    let stack = crate::stack::Stack::resolve(config.stack.as_deref(), workspace_root);
    if stack != Some(crate::stack::Stack::Rust) {
        return Ok(());
    }

    let lint = command(
        &[
            "clippy",
            "--package",
            "${matrix.package}",
            "--all-targets",
            "--no-default-features",
            "--features",
            "${matrix.features}",
            "--",
            "-D",
            "warnings",
        ],
        &matrix,
        "Clippy each [cargo.feature_sets] entry alone (-D warnings)",
        "Code Quality",
    );
    let test = command(
        &[
            "test",
            "--package",
            "${matrix.package}",
            "--no-default-features",
            "--features",
            "${matrix.features}",
        ],
        &matrix,
        "Test each [cargo.feature_sets] entry alone",
        "Code Quality",
    );
    for (name, spec) in [(LINT, lint), (TEST, test)] {
        config.commands.entry(name.to_string()).or_insert(spec);
    }

    let defaults = crate::stack::Stack::Rust.default_commands_ref();
    for &name in COMPOSITES {
        let Some(CommandSpec::Composite(default)) = defaults.get(name) else {
            continue;
        };
        match config.commands.get(name) {
            Some(CommandSpec::Composite(own)) if is_default_copy(own, default) => {}
            Some(_) => continue,
            None => {}
        }
        let mut composite = default.clone();
        add_steps(&mut composite);
        config.commands.insert(name.to_string(), CommandSpec::Composite(composite));
        config.provenance.extended_stack_defaults.push(name.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `locked` is set so the developer's global config cannot change the args.
    const SETS: &str =
        "[cargo]\nlocked = true\n[cargo.feature_sets]\nmy-app = [\"server\", \"cli,tls\"]\n";

    fn load(ops_toml: &str) -> anyhow::Result<Config> {
        let dir = crate::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "[workspace]\n").expect("write");
        std::fs::write(dir.path().join("Cargo.lock"), "").expect("write");
        std::fs::write(dir.path().join(".ops.toml"), ops_toml).expect("write");
        crate::config::load_config_at(dir.path())
    }

    fn steps<'a>(config: &'a Config, name: &str) -> &'a [String] {
        match config.commands.get(name) {
            Some(CommandSpec::Composite(c)) => &c.commands,
            other => panic!("{name} must be a composite, got {other:?}"),
        }
    }

    fn cell_args(config: &Config, name: &str) -> Vec<String> {
        let Some(CommandSpec::Exec(exec)) = config.commands.get(name) else {
            panic!("{name} must be an exec command");
        };
        exec.matrix_cells(name)
            .expect("cells")
            .iter()
            .map(|cell| cell.spec.args.join(" "))
            .collect()
    }

    #[test]
    #[serial_test::serial]
    fn each_set_is_linted_and_tested_alone() {
        let config = load(SETS).expect("load");
        assert_eq!(
            cell_args(&config, LINT),
            [
                "clippy --package my-app --all-targets --no-default-features --features server \
                 --locked -- -D warnings",
                "clippy --package my-app --all-targets --no-default-features --features cli,tls \
                 --locked -- -D warnings",
            ]
        );
        assert_eq!(
            cell_args(&config, TEST),
            [
                "test --package my-app --no-default-features --features server --locked",
                "test --package my-app --no-default-features --features cli,tls --locked",
            ]
        );
    }

    #[test]
    fn both_qa_composites_end_with_the_two_commands() {
        let config = load(SETS).expect("load");
        for name in COMPOSITES {
            assert!(steps(&config, name).ends_with(&[LINT.into(), TEST.into()]), "{name}");
            let Some(CommandSpec::Composite(c)) = config.commands.get(*name) else {
                panic!("{name}");
            };
            let help = c.help.as_deref().unwrap_or_default();
            assert!(help.ends_with("msrv-install, features-lint, features-test"), "{help}");
        }
    }

    #[test]
    fn without_the_table_nothing_changes() {
        for ops_toml in ["", "[cargo.feature_sets]\n"] {
            let config = load(ops_toml).expect("load");
            for name in [LINT, TEST] {
                assert!(!config.commands.contains_key(name), "{ops_toml:?}: {name}");
            }
            for name in COMPOSITES {
                if let Some(CommandSpec::Composite(c)) = config.commands.get(*name) {
                    assert!(!c.commands.iter().any(|s| s == LINT), "{ops_toml:?}: {name}");
                }
            }
        }
    }

    /// `[extend.qa]` may still name a gate the default already runs.
    #[test]
    #[serial_test::serial]
    fn extend_and_skip_reach_the_generated_steps() {
        let config = load(&format!(
            "{SETS}[extend.qa]\ncommands = [\"release-lint\", \"features-lint\", \"mine\"]\n\
             [commands.mine]\nprogram = \"true\"\n\
             [extend.features-lint]\nargs = [\"--quiet\"]\n\
             [skip.qa]\nfeatures-test = \"covered by mine\"\n"
        ))
        .expect("load");
        let qa = steps(&config, "qa");
        for once in ["release-lint", LINT, "mine"] {
            assert_eq!(qa.iter().filter(|s| *s == once).count(), 1, "{once}: {qa:?}");
        }
        assert!(!qa.iter().any(|s| s == TEST), "{qa:?}");
        assert!(cell_args(&config, LINT)[0].contains("--quiet --locked -- -D"));
    }

    #[test]
    fn a_clone_copies_what_was_generated() {
        let config = load(&format!(
            "{SETS}[commands.ci-qa]\nclone = \"qa\"\n[commands.lint]\nclone = \"features-lint\"\n"
        ))
        .expect("load");
        assert!(steps(&config, "ci-qa").ends_with(&[LINT.into(), TEST.into()]));
        assert_eq!(cell_args(&config, "lint").len(), 2);
    }

    #[test]
    fn a_command_the_config_defines_is_kept() {
        let config = load(&format!(
            "{SETS}[commands.features-test]\nprogram = \"true\"\n\
             [commands.qa]\ncommands = [\"deps\"]\n"
        ))
        .expect("load");
        assert_eq!(steps(&config, "qa"), ["deps"]);
        assert!(steps(&config, "qa-next").iter().any(|s| s == TEST));
        let Some(CommandSpec::Exec(own)) = config.commands.get(TEST) else {
            panic!("exec");
        };
        assert_eq!(own.program, "true");
    }

    /// `ops init --commands` writes such a copy; the later passes must still know it for one.
    #[test]
    fn a_verbatim_copy_of_the_default_gains_the_steps() {
        let mut config = Config::empty();
        config.stack = Some("rust".into());
        config.cargo.feature_sets =
            Some(IndexMap::from([("my-app".to_string(), vec!["server".to_string()])]));
        let default =
            crate::stack::Stack::Rust.default_commands_ref().get("qa").cloned().expect("qa");
        config.commands.insert("qa".into(), default);
        apply(&mut config, Path::new(".")).expect("apply");
        assert!(steps(&config, "qa").iter().any(|s| s == LINT));
        assert!(config.provenance.extended_stack_defaults.iter().any(|n| n == "qa"));
    }

    #[test]
    fn malformed_names_are_refused() {
        for (table, named) in [
            ("my-app = []", "the list is empty"),
            ("my-app = [\"\"]", "\"\""),
            ("my-app = [\"a b\"]", "a b"),
            ("my-app = [\"a,,b\"]", "a,,b"),
            ("my-app = [\"a//b\"]", "a//b"),
            ("my-app = [\"--all-features\"]", "--all-features"),
            ("my-app = [\"${HOME}\"]", "HOME"),
            ("\"--workspace\" = [\"a\"]", "not a package name"),
        ] {
            let err = load(&format!("[cargo.feature_sets]\n{table}\n")).expect_err(table);
            let text = format!("{err:#}");
            assert!(text.contains("[cargo.feature_sets]") && text.contains(named), "{text}");
        }
    }
}
