//! Run-before-commit hook extension: install and manage git pre-commit hooks.

use std::time::Duration;

use ops_extension::ExtensionType;

/// Extension identifier, also the command the installed hook execs and the
/// `.ops.toml` `[commands.<name>]` key, so all three agree.
pub const NAME: &str = "run-before-commit";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str = "Setup git pre-commit hook to run an ops command of your choice";
/// CLI-facing short name — the subcommand the user types.
pub const SHORTNAME: &str = "run-before-commit";

/// Command extension wiring the pre-commit install and dispatch surface.
pub struct RunBeforeCommitExtension;

ops_extension::impl_extension! {
    RunBeforeCommitExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::COMMAND,
    data_provider_name: None,
    register_data_providers: |_self, _registry| {},
    factory: RUN_BEFORE_COMMIT_FACTORY = |_, _| {
        Some((NAME, Box::new(RunBeforeCommitExtension)))
    },
}

/// The shell script installed as `.git/hooks/pre-commit`.
///
/// `#!/bin/sh` (no bash on minimal images); `ops` is probed before exec
/// because GUI git clients run hooks with a truncated PATH, and the bypass
/// is honoured before that probe since its diagnostic advertises it.
/// `--changed-only` arms the [`has_staged_files`] preflight so an empty
/// index skips the checks. The secret scan comes first and needs no `.ops.toml`.
const HOOK_SCRIPT: &str = ops_hook_common::hook_script! {
    name: "run-before-commit",
    hook_filename: "pre-commit",
    skip_env_var: "SKIP_OPS_RUN_BEFORE_COMMIT",
    tail:
        "ops secrets --staged || exit 1\n",
        "exec ops run-before-commit --changed-only\n",
};

/// The shell script installed as `.git/hooks/commit-msg`, under the same bypass.
const MESSAGE_HOOK_SCRIPT: &str = ops_hook_common::hook_script! {
    name: "run-before-commit",
    hook_filename: "commit-msg",
    skip_env_var: "SKIP_OPS_RUN_BEFORE_COMMIT",
    tail: "exec ops lint-commits --file \"$1\"\n",
};

/// The `commit-msg` half of the install.
const MESSAGE_HOOK_CONFIG: ops_hook_common::HookConfig = ops_hook_common::HookConfig::new(
    NAME,
    "commit-msg",
    MESSAGE_HOOK_SCRIPT,
    SKIP_ENV_VAR,
    &["ops lint-commits"],
    "",
);

/// Install the `pre-commit` and `commit-msg` hooks, returning the `pre-commit` path.
///
/// # Errors
///
/// As [`install_hook`], for either hook.
pub fn install_hooks(
    git_dir: &std::path::Path,
    w: &mut dyn std::io::Write,
) -> anyhow::Result<std::path::PathBuf> {
    ops_hook_common::check_hook(&MESSAGE_HOOK_CONFIG, git_dir)?;
    let installed = install_hook(git_dir, w)?;
    ops_hook_common::install_hook(&MESSAGE_HOOK_CONFIG, git_dir, w)?;
    Ok(installed)
}

/// Environment variable that skips the run-before-commit check.
///
/// Truthy values are defined by [`ops_hook_common::should_skip`].
pub const SKIP_ENV_VAR: &str = "SKIP_OPS_RUN_BEFORE_COMMIT";

ops_hook_common::impl_hook_wrappers! {
    name: NAME,
    hook_filename: "pre-commit",
    hook_script: HOOK_SCRIPT,
    skip_env_var: SKIP_ENV_VAR,
    legacy_markers: &[
        "ops run-before-commit",
        "ops before-commit",
        "ops pre-commit",
    ],
    command_help: "Run run-before-commit checks before committing",
}

/// Pre-commit runs on the developer's critical path, so the git probe is bounded.
const DEFAULT_GIT_TIMEOUT: Duration = Duration::from_secs(5);
const TIMEOUT_ENV_VAR: &str = "OPS_RUN_BEFORE_COMMIT_GIT_TIMEOUT_SECS";

/// Ceiling for `TIMEOUT_ENV_VAR`: generous for slow FUSE worktrees, still bounded.
const MAX_GIT_TIMEOUT_SECS: u64 = 300;

/// Returns `true` if the git index holds any staged change, deletions and
/// unmerged paths included, so a delete-only index never skips the gate.
///
/// # Errors
///
/// If the current directory cannot be read, or the `git` probe fails or times out.
pub fn has_staged_files() -> anyhow::Result<bool> {
    use anyhow::Context;
    let cwd = std::env::current_dir().context("failed to read current directory")?;
    let timeout = git_timeout_from_env().unwrap_or(DEFAULT_GIT_TIMEOUT);
    ops_hook_common::git_state::has_staged_files_with_timeout("git", &cwd, timeout)
        .map_err(anyhow::Error::from)
}

fn git_timeout_from_env() -> Option<Duration> {
    ops_hook_common::git_state::git_timeout_from_env(TIMEOUT_ENV_VAR, MAX_GIT_TIMEOUT_SECS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_core::test_utils::git_fixture;
    use ops_hook_common::git_state::HasStagedFilesError;
    use ops_hook_common::test_helpers::{CwdGuard, EnvGuard, hermetic_git_env};
    use std::path::Path;

    // Every test here that spawns a child (directly, or via `has_staged_files`
    // or `git_fixture`) must be `#[serial_test::serial]`: `Command` snapshots
    // environ and cwd, which the serial `EnvGuard`/`CwdGuard` tests mutate.

    #[test]
    fn hook_script_contains_ops_run_before_commit() {
        assert!(HOOK_SCRIPT.contains("ops run-before-commit"));
    }

    #[test]
    fn install_writes_both_hooks_and_upgrades_an_older_pre_commit() {
        let dir = tempfile::tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let older = "#!/bin/sh\nexec ops run-before-commit --changed-only\n";
        std::fs::write(git_dir.join("hooks/pre-commit"), older).unwrap();

        install_hooks(&git_dir, &mut Vec::new()).expect("install");
        let hook = |name: &str| std::fs::read_to_string(git_dir.join("hooks").join(name)).unwrap();
        assert_eq!(hook("pre-commit"), HOOK_SCRIPT);
        assert_eq!(hook("commit-msg"), MESSAGE_HOOK_SCRIPT);
    }

    #[test]
    fn a_foreign_commit_msg_hook_stops_the_install_before_anything_is_written() {
        let dir = tempfile::tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(git_dir.join("hooks/commit-msg"), "#!/bin/sh\nmy-check\n").unwrap();
        let err = install_hooks(&git_dir, &mut Vec::new()).expect_err("foreign").to_string();
        assert!(err.contains("commit-msg hook already exists"), "{err}");
        assert!(!git_dir.join("hooks/pre-commit").exists());
    }

    /// Runs both scripts with a stand-in `ops` that logs its arguments and fails on `fail_on`.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn a_failing_check_stops_the_commit() {
        let dir = tempfile::tempdir().expect("tempdir");
        let ops = dir.path().join("ops");
        let log = dir.path().join("log");
        let stub = "#!/bin/sh\necho \"$*\" >>\"$OPS_LOG\"\n[ \"$1\" != \"$FAIL_ON\" ]\n";
        std::fs::write(&ops, stub).unwrap();
        std::fs::set_permissions(&ops, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let run = |script: &str, fail_on: &str| {
            let _ = std::fs::remove_file(&log);
            let path = dir.path().join("hook");
            std::fs::write(&path, script).unwrap();
            let status = ops_core::subprocess::status_locked(
                std::process::Command::new("/bin/sh")
                    .arg(&path)
                    .arg("MSG")
                    .env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()))
                    .env("OPS_LOG", &log)
                    .env("FAIL_ON", fail_on)
                    .env_remove(SKIP_ENV_VAR),
            )
            .unwrap();
            (status.success(), std::fs::read_to_string(&log).unwrap())
        };
        let checks = "secrets --staged\nrun-before-commit --changed-only\n";
        assert_eq!(run(HOOK_SCRIPT, "none"), (true, checks.to_owned()));
        assert_eq!(run(HOOK_SCRIPT, "secrets"), (false, "secrets --staged\n".to_owned()));
        let message = "lint-commits --file MSG\n".to_owned();
        assert_eq!(run(MESSAGE_HOOK_SCRIPT, "none"), (true, message.clone()));
        assert_eq!(run(MESSAGE_HOOK_SCRIPT, "lint-commits"), (false, message));
    }

    /// The script must not depend on bash being installed.
    #[test]
    fn hook_script_uses_posix_sh_shebang() {
        assert!(
            HOOK_SCRIPT.starts_with("#!/bin/sh\n"),
            "HOOK_SCRIPT must not depend on bash, got: {HOOK_SCRIPT}"
        );
        assert!(!HOOK_SCRIPT.contains("bash"));
    }

    #[test]
    fn hook_script_guards_missing_ops_binary() {
        assert!(HOOK_SCRIPT.contains("command -v ops"));
        assert!(HOOK_SCRIPT.contains(SKIP_ENV_VAR));
        assert!(HOOK_SCRIPT.contains("exit 1"));
    }

    /// A macro cannot reference the const, so the literal in the script is pinned to it here.
    #[test]
    fn skip_env_var_const_matches_the_literal_spelled_into_the_script() {
        let bypass_check = format!("case \"${{{SKIP_ENV_VAR}:-}}\"");
        assert!(
            HOOK_SCRIPT.contains(&bypass_check),
            "the script must test {SKIP_ENV_VAR}, got: {HOOK_SCRIPT}"
        );
    }

    #[test]
    fn hook_script_passes_changed_only() {
        assert!(
            HOOK_SCRIPT.contains("exec ops run-before-commit --changed-only"),
            "the installed hook must arm the has_staged_files preflight, got: {HOOK_SCRIPT}"
        );
    }

    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_is_valid_posix_sh() {
        let dir = tempfile::tempdir().expect("tempdir");
        let script = dir.path().join("pre-commit");
        std::fs::write(&script, HOOK_SCRIPT).unwrap();
        let status = ops_core::subprocess::status_locked(
            std::process::Command::new("/bin/sh").arg("-n").arg(&script),
        )
        .unwrap();
        assert!(status.success(), "HOOK_SCRIPT must parse under `sh -n`");
    }

    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_reports_a_missing_ops_binary_by_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        let script = dir.path().join("pre-commit");
        std::fs::write(&script, HOOK_SCRIPT).unwrap();

        // Only an empty tempdir on PATH, so `ops` is unfindable on any machine.
        let out = ops_core::subprocess::output_locked(
            std::process::Command::new("/bin/sh")
                .arg(&script)
                .env("PATH", dir.path())
                // Drop an inherited bypass, which would exit before the probe.
                .env_remove(SKIP_ENV_VAR),
        )
        .unwrap();

        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "stderr was: {stderr}");
        assert!(stderr.contains("ops"), "must name ops, got: {stderr}");
        assert!(stderr.contains(".git/hooks/pre-commit"), "must name the hook path, got: {stderr}");
        assert!(
            stderr.contains("ops run-before-commit install"),
            "must name the reinstall command, got: {stderr}"
        );
        assert!(stderr.contains(SKIP_ENV_VAR), "must name the bypass, got: {stderr}");
    }

    /// The missing-ops diagnostic advertises the bypass, so it must work with `ops` off PATH.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_honours_the_bypass_when_ops_is_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let script = dir.path().join("pre-commit");
        std::fs::write(&script, HOOK_SCRIPT).unwrap();

        for value in ["1", "true", "TRUE", "Yes", "on"] {
            let out = ops_core::subprocess::output_locked(
                std::process::Command::new("/bin/sh")
                    .arg(&script)
                    .env("PATH", dir.path())
                    .env(SKIP_ENV_VAR, value),
            )
            .unwrap();
            assert_eq!(
                out.status.code(),
                Some(0),
                "{value:?} must skip cleanly, stderr was: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }

        // A value `should_skip` rejects must still reach the probe and fail.
        let out = ops_core::subprocess::output_locked(
            std::process::Command::new("/bin/sh")
                .arg(&script)
                .env("PATH", dir.path())
                .env(SKIP_ENV_VAR, "maybe"),
        )
        .unwrap();
        assert_eq!(out.status.code(), Some(1));
    }

    #[test]
    #[serial_test::serial]
    fn should_skip_returns_false_by_default() {
        let _guard = EnvGuard::remove(SKIP_ENV_VAR);
        assert!(!should_skip());
    }

    /// Iterating `HOOK_CONFIG.legacy_markers` keeps newly added markers covered.
    #[test]
    fn install_hook_updates_every_legacy_marker() {
        for marker in HOOK_CONFIG.legacy_markers {
            let dir = tempfile::tempdir().expect("tempdir");
            let git_dir = dir.path().join(".git");
            std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
            std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            std::fs::write(git_dir.join("hooks/pre-commit"), format!("#!/bin/sh\nexec {marker}\n"))
                .unwrap();

            let mut buf = Vec::new();
            let path = install_hook(&git_dir, &mut buf).expect("install_hook");

            // A wrong `hook_filename` would write elsewhere and leave the legacy hook in place.
            assert_eq!(
                path.file_name(),
                Some(std::ffi::OsStr::new("pre-commit")),
                "install must target .git/hooks/pre-commit for {marker:?}, got: {}",
                path.display()
            );
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                HOOK_SCRIPT,
                "the hook carrying {marker:?} must be replaced with HOOK_SCRIPT"
            );
            assert!(String::from_utf8(buf).unwrap().contains("Updating outdated"));
        }
    }

    /// `HOOK_CONFIG` is what a copy-paste into a new hook crate gets wrong, so pin each field.
    #[test]
    fn hook_config_pins_every_macro_argument() {
        assert_eq!(HOOK_CONFIG.hook_filename, "pre-commit");
        assert_eq!(HOOK_CONFIG.skip_env_var, SKIP_ENV_VAR);
        assert_eq!(HOOK_CONFIG.name, NAME);
        assert_eq!(HOOK_CONFIG.hook_script, HOOK_SCRIPT);

        assert!(
            !HOOK_CONFIG.command_help.is_empty(),
            "expected non-empty: {:?}",
            HOOK_CONFIG.command_help
        );
        let help = HOOK_CONFIG.command_help.to_ascii_lowercase();
        assert!(
            help.contains("commit") && !help.contains("push"),
            "command_help must describe the commit hook, got: {}",
            HOOK_CONFIG.command_help
        );
    }

    /// Push-hook markers here would block upgrading a real legacy pre-commit hook.
    #[test]
    fn hook_config_legacy_markers_only_match_commit_hooks() {
        assert!(
            !HOOK_CONFIG.legacy_markers.is_empty(),
            "expected non-empty: {:?}",
            HOOK_CONFIG.legacy_markers
        );
        for marker in HOOK_CONFIG.legacy_markers {
            assert!(
                marker.contains("commit") && !marker.contains("push"),
                "legacy marker must refer to a commit hook, got: {marker}"
            );
        }
        let own_marker = format!("ops {NAME}");
        assert!(
            HOOK_CONFIG.legacy_markers.contains(&own_marker.as_str()),
            "the marker this crate's hook execs must stay upgradable, got: {:?}",
            HOOK_CONFIG.legacy_markers
        );
    }

    // The shared probe is tested in `ops-hook-common`; these pin only this crate's
    // wiring: cwd lookup, env timeout, the `"git"` program, the anyhow conversion.

    fn git(dir: &Path, args: &[&str]) {
        git_fixture(dir, args).unwrap_or_else(|e| panic!("{e}"));
    }

    fn init_repo(dir: &Path) {
        git(dir, &["init", "-q", "-b", "main"]);
        git(dir, &["config", "user.email", "test@example.com"]);
        git(dir, &["config", "user.name", "Test"]);
    }

    #[cfg(unix)]
    fn write_fake_git(dir: &Path, name: &str, script: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// Retries `probe` while exec of a freshly written fake `git` hits `ETXTBSY`
    /// (a concurrent fork inherited its write fd).
    #[cfg(unix)]
    fn retry_anyhow_while_text_file_busy(
        mut probe: impl FnMut() -> anyhow::Result<bool>,
    ) -> anyhow::Result<bool> {
        for _ in 0..50 {
            match probe() {
                Err(e) => match e.downcast_ref::<HasStagedFilesError>() {
                    Some(HasStagedFilesError::Spawn { source, .. })
                        if source.kind() == std::io::ErrorKind::ExecutableFileBusy =>
                    {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    _ => return Err(e),
                },
                ok => return ok,
            }
        }
        probe()
    }

    #[test]
    #[serial_test::serial]
    fn has_staged_files_reads_the_process_working_directory() {
        let _env = hermetic_git_env();
        let _timeout = EnvGuard::remove(TIMEOUT_ENV_VAR);
        let dir = tempfile::tempdir().expect("tempdir");
        init_repo(dir.path());
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        assert!(
            !has_staged_files().expect("empty index probe"),
            "an empty index must report no staged work"
        );

        std::fs::write("a.txt", "hi").unwrap();
        git(dir.path(), &["add", "a.txt"]);

        assert!(
            has_staged_files().expect("staged index probe"),
            "a staged file in the cwd repo must report staged work"
        );
    }

    /// Reads the timeout back out of the error, so it does not depend on machine speed.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn has_staged_files_applies_the_env_timeout() {
        let dir = tempfile::tempdir().expect("tempdir");
        // Named `git`, because `has_staged_files` hardcodes that program name.
        write_fake_git(dir.path(), "git", "#!/bin/sh\nsleep 30\n");

        // The fake `git` shadows the real one; the fake itself needs `sleep`.
        let _path = EnvGuard::set("PATH", format!("{}:/usr/bin:/bin", dir.path().display()));
        let _timeout = EnvGuard::set(TIMEOUT_ENV_VAR, "1");
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        let err = retry_anyhow_while_text_file_busy(has_staged_files)
            .expect_err("a hanging git must time out");
        let msg = format!("{err:#}");

        assert!(
            msg.contains("timed out after 1s"),
            "the env timeout must be the one applied, got: {msg}"
        );
        assert!(
            !msg.contains(&format!("{DEFAULT_GIT_TIMEOUT:?}")),
            "the default timeout must not win over the env override, got: {msg}"
        );
    }

    #[test]
    #[serial_test::serial]
    fn has_staged_files_error_reaches_the_caller_as_an_anyhow_chain() {
        let _env = hermetic_git_env();
        let _timeout = EnvGuard::remove(TIMEOUT_ENV_VAR);
        let dir = tempfile::tempdir().expect("tempdir");
        // Stop discovery at the tempdir so an enclosing repository cannot interfere.
        let _ceiling = EnvGuard::set("GIT_CEILING_DIRECTORIES", dir.path());
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        let err = has_staged_files().expect_err("a non-repo cwd must fail");
        assert!(
            err.downcast_ref::<HasStagedFilesError>().is_some(),
            "the typed probe error must survive into the anyhow chain: {err:#}"
        );
        let msg = format!("{err:#}");
        assert!(msg.contains("diff --cached"), "the chain must name the probe, got: {msg}");
    }

    #[test]
    fn extension_constants() {
        assert!(
            HOOK_SCRIPT.contains(&format!("ops {NAME}")),
            "HOOK_SCRIPT must dispatch to `ops {NAME}`, got: {HOOK_SCRIPT}"
        );
        assert_eq!(SHORTNAME, NAME, "shortname must track NAME");
        assert!(
            NAME.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                && NAME.starts_with(|c: char| c.is_ascii_lowercase()),
            "NAME must be kebab-case, got: {NAME}"
        );
        assert!(!DESCRIPTION.is_empty(), "expected non-empty: {DESCRIPTION:?}");
    }

    // Parser cases are tested in `ops_hook_common::git_state`; here only this crate's wiring.

    #[test]
    #[serial_test::serial]
    fn git_timeout_from_env_clamps_to_ceiling() {
        let _guard = EnvGuard::set(TIMEOUT_ENV_VAR, "999999999");
        assert_eq!(git_timeout_from_env(), Some(Duration::from_secs(MAX_GIT_TIMEOUT_SECS)));
    }

    /// Guards against a refactor that keeps the clamp but drops the warning.
    mod clamp_log_emission {
        use super::*;
        use ops_core::test_utils::capture_warn as capture;

        #[test]
        #[serial_test::serial]
        fn clamps_to_ceiling_emits_warn() {
            let _guard = EnvGuard::set(TIMEOUT_ENV_VAR, "999999999");
            let logs = capture(|| {
                let _ = git_timeout_from_env();
            });
            assert!(logs.contains("WARN"), "expected WARN level, got: {logs}");
            assert!(logs.contains(TIMEOUT_ENV_VAR), "missing env field: {logs}");
            assert!(logs.contains("requested_secs"), "missing requested_secs field: {logs}");
            assert!(logs.contains("ceiling_secs"), "missing ceiling_secs field: {logs}");
            assert_eq!(
                logs.matches("clamping to upper bound").count(),
                1,
                "expected exactly one clamp warn, got: {logs}"
            );
        }

        #[test]
        #[serial_test::serial]
        fn at_ceiling_emits_no_warn() {
            let value = MAX_GIT_TIMEOUT_SECS.to_string();
            let _guard = EnvGuard::set(TIMEOUT_ENV_VAR, &value);
            let logs = capture(|| {
                let _ = git_timeout_from_env();
            });
            assert!(
                !logs.contains("clamping to upper bound"),
                "no clamp warn expected at the boundary, got: {logs}"
            );
        }
    }
}
