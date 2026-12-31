//! CLI handlers for `ops run-before-{commit,push}` install subcommands.

use crate::hook_shared::{self, HookOps};

pub const COMMIT_OPS: HookOps = HookOps {
    hook_name: "run-before-commit",
    find_git_dir: ops_run_before_commit::find_git_dir,
    install_hook: ops_run_before_commit::install_hooks,
    ensure_config_command: ops_run_before_commit::ensure_config_command,
    install_fn: run_before_commit_install,
    skip_env_var: ops_run_before_commit::SKIP_ENV_VAR,
    should_skip: ops_run_before_commit::should_skip,
    preflight: Some((ops_run_before_commit::has_staged_files, "no staged files")),
    gate: None,
};

pub const PUSH_OPS: HookOps = HookOps {
    hook_name: "run-before-push",
    find_git_dir: ops_run_before_push::find_git_dir,
    install_hook: ops_run_before_push::install_hook,
    ensure_config_command: ops_run_before_push::ensure_config_command,
    install_fn: run_before_push_install,
    skip_env_var: ops_run_before_push::SKIP_ENV_VAR,
    should_skip: ops_run_before_push::should_skip,
    preflight: None,
    // git describes the push on the hook's stdin; the installed hook forwards
    // it, and this gate skips a delete-only or empty push.
    gate: Some(ops_run_before_push::skip_reason),
};

/// Run `ops run-before-commit install`: write the hook and record the command in `.ops.toml`.
pub fn run_before_commit_install(config: &ops_core::config::Config) -> anyhow::Result<()> {
    hook_shared::run_hook_install(
        config,
        &COMMIT_OPS,
        hook_shared::CommandSelector::Interactive,
        &mut std::io::stdout(),
    )
}

/// Run `ops run-before-push install`: write the hook and record the command in `.ops.toml`.
pub fn run_before_push_install(config: &ops_core::config::Config) -> anyhow::Result<()> {
    hook_shared::run_hook_install(
        config,
        &PUSH_OPS,
        hook_shared::CommandSelector::Interactive,
        &mut std::io::stdout(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CwdGuard;
    use ops_core::test_utils::EnvGuard;

    /// Enter `dir` without the developer's git config, whose `core.hooksPath` stops an install.
    fn enter(dir: &std::path::Path) -> ([EnvGuard; 2], CwdGuard) {
        let cwd = CwdGuard::new(dir).expect("CwdGuard");
        let env = ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"].map(|k| EnvGuard::set(k, "/dev/null"));
        (env, cwd)
    }

    fn setup_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        dir
    }

    fn install_creates_hook_and_config(ops: &HookOps, hook_filename: &str) {
        let dir = setup_repo();
        let _guard = enter(dir.path());

        let selected = vec!["verify".to_string()];
        let mut buf = Vec::new();
        let config = ops_core::config::Config::default();
        hook_shared::run_hook_install(
            &config,
            ops,
            hook_shared::CommandSelector::Fixed(&selected),
            &mut buf,
        )
        .expect("install");

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Installed hook"));
        assert!(output.contains("Added"));

        assert!(dir.path().join(".git/hooks").join(hook_filename).exists());

        let written = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(written.contains(&format!("[commands.{}]", ops.hook_name)));
        assert!(written.contains("verify"));
    }

    fn install_with_empty_selection_skips_config(ops: &HookOps, hook_filename: &str) {
        let dir = setup_repo();
        let _guard = enter(dir.path());

        let mut buf = Vec::new();
        let config = ops_core::config::Config::default();
        hook_shared::run_hook_install(
            &config,
            ops,
            hook_shared::CommandSelector::Fixed(&[]),
            &mut buf,
        )
        .expect("install");

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Installed hook"));
        assert!(output.contains("No commands selected"));

        assert!(dir.path().join(".git/hooks").join(hook_filename).exists());
        assert!(!dir.path().join(".ops.toml").exists());
    }

    fn install_no_git_dir_errors(ops: &HookOps) {
        let dir = tempfile::tempdir().expect("tempdir");
        let _guard = enter(dir.path());

        let mut buf = Vec::new();
        let config = ops_core::config::Config::default();
        let result = hook_shared::run_hook_install(
            &config,
            ops,
            hook_shared::CommandSelector::Fixed(&[]),
            &mut buf,
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not inside a git"));
    }

    #[test]
    #[serial_test::serial]
    fn commit_install_creates_hook_and_config() {
        install_creates_hook_and_config(&COMMIT_OPS, "pre-commit");
        install_creates_hook_and_config(&COMMIT_OPS, "commit-msg");
    }

    #[test]
    #[serial_test::serial]
    fn install_asks_nothing_where_the_command_is_configured() {
        let dir = setup_repo();
        let _guard = enter(dir.path());
        let mut config = ops_core::config::Config::default();
        let spec = ops_core::test_utils::exec_spec("true", &[]);
        config
            .commands
            .insert(COMMIT_OPS.hook_name.to_owned(), ops_core::config::CommandSpec::Exec(spec));
        hook_shared::run_hook_install(
            &config,
            &COMMIT_OPS,
            hook_shared::CommandSelector::Interactive,
            &mut Vec::new(),
        )
        .expect("install without a terminal");
        assert!(dir.path().join(".git/hooks/commit-msg").exists());
        assert!(!dir.path().join(".ops.toml").exists());
    }

    #[test]
    #[serial_test::serial]
    fn install_is_refused_where_git_would_ignore_the_hook() {
        let dir = tempfile::tempdir().expect("tempdir");
        ops_backlog::cmd::git::run(dir.path(), ["init", "-q"]).expect("git init");
        let _guard = enter(dir.path());
        for (ops, path) in [(&COMMIT_OPS, ".githooks"), (&PUSH_OPS, "")] {
            ops_backlog::cmd::git::run(dir.path(), ["config", "core.hooksPath", path])
                .expect("git config");
            let err = hook_shared::run_hook_install(
                &ops_core::config::Config::default(),
                ops,
                hook_shared::CommandSelector::Fixed(&[]),
                &mut Vec::new(),
            )
            .expect_err("core.hooksPath is set");
            assert!(err.to_string().contains("core.hooksPath"), "{err}");
        }
        assert!(!dir.path().join(".git/hooks/pre-push").exists());
    }

    #[test]
    #[serial_test::serial]
    fn push_install_creates_hook_and_config() {
        install_creates_hook_and_config(&PUSH_OPS, "pre-push");
    }

    #[test]
    #[serial_test::serial]
    fn commit_install_with_empty_selection_skips_config() {
        install_with_empty_selection_skips_config(&COMMIT_OPS, "pre-commit");
    }

    #[test]
    #[serial_test::serial]
    fn push_install_with_empty_selection_skips_config() {
        install_with_empty_selection_skips_config(&PUSH_OPS, "pre-push");
    }

    #[test]
    #[serial_test::serial]
    fn commit_install_no_git_dir_errors() {
        install_no_git_dir_errors(&COMMIT_OPS);
    }

    #[test]
    #[serial_test::serial]
    fn push_install_no_git_dir_errors() {
        install_no_git_dir_errors(&PUSH_OPS);
    }
}
