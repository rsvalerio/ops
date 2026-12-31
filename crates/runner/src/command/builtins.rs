//! Built-in commands that always resolve, regardless of stack/config/extensions.
//!
//! They mirror clap-level subcommands so composites can name them (`commands =
//! ["end-of-file-fixer"]`); each re-invokes the current `ops` binary via
//! [`ExecCommandSpec::ops_subcommand`], keeping one execution path.

use indexmap::IndexMap;
use ops_core::config::{CommandId, CommandSpec, ExecCommandSpec};

/// Build the always-available builtin command store.
///
/// Read-only builtins may overlap other steps; the fixers (write files),
/// `msrv`/`semver`/`feature-matrix` (compile into `target/`) and `sec` (see
/// [`read_only`]) stay exclusive.
pub(super) fn builtin_commands() -> IndexMap<CommandId, CommandSpec> {
    let mut map = IndexMap::new();
    map.insert(
        CommandId::from("end-of-file-fixer"),
        CommandSpec::Exec(builtin_exec("end-of-file-fixer", &["eof"])),
    );
    map.insert(
        CommandId::from("trailing-whitespace"),
        CommandSpec::Exec(builtin_exec("trailing-whitespace", &["tw"])),
    );
    for fixer in ["end-of-file-fixer", "trailing-whitespace"] {
        let mut check = ExecCommandSpec::ops_subcommand_check(fixer);
        check.category = Some("Code Quality".to_string());
        map.insert(CommandId::from(format!("{fixer}-check")), CommandSpec::Exec(check));
    }
    map.insert(
        CommandId::from("check-json"),
        CommandSpec::Exec(read_only(builtin_exec("check-json", &[]))),
    );
    map.insert(
        CommandId::from("check-yaml"),
        CommandSpec::Exec(read_only(builtin_exec("check-yaml", &[]))),
    );
    map.insert(CommandId::from("sec"), CommandSpec::Exec(builtin_exec("sec", &[])));
    map.insert(
        CommandId::from("lint-actions"),
        CommandSpec::Exec(read_only(builtin_exec("lint-actions", &[]))),
    );
    map.insert(CommandId::from("msrv"), CommandSpec::Exec(builtin_exec("msrv", &[])));
    let mut msrv_install = builtin_exec("msrv", &[]);
    msrv_install.args.push("--install".to_string());
    msrv_install.help = Some(
        "Install the rust-version toolchain if missing, then build the workspace on it".to_string(),
    );
    map.insert(CommandId::from("msrv-install"), CommandSpec::Exec(msrv_install));
    for reader in
        ["foundation", "release-check", "doc-ids", "check-workspaces", "lint-commits", "secrets"]
    {
        map.insert(
            CommandId::from(reader),
            CommandSpec::Exec(read_only(builtin_exec(reader, &[]))),
        );
    }
    for compiling in ["semver", "feature-matrix"] {
        map.insert(CommandId::from(compiling), CommandSpec::Exec(builtin_exec(compiling, &[])));
    }
    map
}

fn builtin_exec(subcommand: &'static str, aliases: &[&'static str]) -> ExecCommandSpec {
    let mut spec = ExecCommandSpec::ops_subcommand(subcommand);
    spec.aliases = aliases.iter().map(|a| (*a).to_string()).collect();
    spec.category = Some("Code Quality".to_string());
    spec
}

/// Let a builtin that never writes to the worktree overlap other steps.
///
/// Not for `sec`: its Trivy scan reads the whole tree and aborts when a
/// concurrent build or test step deletes a file mid-walk.
const fn read_only(mut spec: ExecCommandSpec) -> ExecCommandSpec {
    spec.exclusive = false;
    spec
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_text_fixers_with_aliases() {
        let map = builtin_commands();
        let eof = map.get("end-of-file-fixer").expect("end-of-file-fixer registered");
        assert!(eof.aliases().iter().any(|a| a == "eof"));
        let tw = map.get("trailing-whitespace").expect("trailing-whitespace registered");
        assert!(tw.aliases().iter().any(|a| a == "tw"));
    }

    /// Every stack's `verify` names these twins, so they must resolve even
    /// where the text-fixers extension is not registered.
    #[test]
    fn registers_text_fixer_check_twins_as_read_only() {
        let map = builtin_commands();
        for fixer in ["end-of-file-fixer", "trailing-whitespace"] {
            let Some(CommandSpec::Exec(check)) = map.get(format!("{fixer}-check").as_str()) else {
                panic!("{fixer}-check must be registered as an exec builtin");
            };
            assert_eq!(check.args, [fixer, "--check"]);
            assert!(!check.exclusive, "{fixer}-check never writes");
        }
    }

    /// The Rust `qa` names it, so it must install the toolchain without a config entry.
    #[test]
    fn msrv_install_runs_msrv_with_install() {
        let map = builtin_commands();
        let Some(CommandSpec::Exec(exec)) = map.get("msrv-install") else {
            panic!("msrv-install must be an exec builtin");
        };
        assert_eq!(exec.args, ["msrv", "--install"]);
    }

    #[test]
    fn registers_config_checkers() {
        let map = builtin_commands();
        assert!(map.get("check-json").is_some(), "check-json must be registered as a builtin");
        assert!(map.get("check-yaml").is_some(), "check-yaml must be registered as a builtin");
    }

    #[test]
    fn registers_sec_scanner() {
        let map = builtin_commands();
        assert!(
            map.get("sec").is_some(),
            "sec must be registered as a builtin so composites can reference it"
        );
    }

    #[test]
    fn builtin_exec_invokes_current_binary_with_subcommand() {
        let map = builtin_commands();
        let CommandSpec::Exec(exec) = map.get("end-of-file-fixer").unwrap() else {
            panic!("expected exec spec");
        };
        assert_eq!(exec.args, vec!["end-of-file-fixer".to_string()]);
        assert!(!exec.program.is_empty(), "expected non-empty: {:?}", exec.program);
    }

    /// Builtins spawn via `current_exe()` but must display as `ops sec`.
    #[test]
    fn builtin_exec_displays_as_ops_not_absolute_path() {
        let map = builtin_commands();
        let CommandSpec::Exec(exec) = map.get("sec").unwrap() else {
            panic!("expected exec spec");
        };
        assert_eq!(exec.display_cmd(), "ops sec");
    }

    #[test]
    fn only_file_rewriting_builtins_are_exclusive() {
        let map = builtin_commands();
        for (name, expected) in [
            ("end-of-file-fixer", true),
            ("trailing-whitespace", true),
            ("check-json", false),
            ("check-yaml", false),
            ("sec", true),
            ("lint-actions", false),
            ("lint-commits", false),
            ("secrets", false),
            ("msrv", true),
            ("msrv-install", true),
            ("foundation", false),
            ("release-check", false),
            ("doc-ids", false),
            ("check-workspaces", false),
            ("semver", true),
            ("feature-matrix", true),
        ] {
            let Some(CommandSpec::Exec(exec)) = map.get(name) else {
                panic!("{name} must be an exec builtin");
            };
            assert_eq!(exec.exclusive, expected, "{name}.exclusive");
        }
    }

    /// Guards against `sec` regaining `read_only` and racing a concurrent build.
    #[test]
    fn sec_is_registered_exclusive() {
        let map = builtin_commands();
        let Some(CommandSpec::Exec(exec)) = map.get("sec") else {
            panic!("sec must be an exec builtin");
        };
        assert!(
            exec.exclusive,
            "sec must be exclusive: Trivy walks the whole tree, build outputs included, \
             and aborts when a concurrent step deletes a file mid-walk"
        );
    }
}
