//! Shared logic for git hook extensions (run-before-commit, run-before-push),
//! parameterised by a [`HookConfig`] descriptor.

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )
)]

pub(crate) mod config;
pub(crate) mod git;
pub mod git_state;
pub(crate) mod install;
pub(crate) mod paths;

#[cfg(any(test, feature = "test-helpers"))]
pub mod test_helpers;

#[cfg(test)]
mod fixtures;

#[doc(inline)]
pub use config::ensure_config_command;
#[doc(inline)]
pub use git::find_git_dir;
#[doc(inline)]
pub use install::{check_hook, install_hook};

/// Describes one git-hook extension: which file to create, which env var to check, etc.
/// `#[non_exhaustive]` so adding fields stays non-breaking; build via [`HookConfig::new`].
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookConfig {
    /// Command name, e.g. `"run-before-commit"`.
    pub name: &'static str,
    /// Git hook filename inside `.git/hooks/`, e.g. `"pre-commit"`.
    pub hook_filename: &'static str,
    /// The full hook script to install.
    pub hook_script: &'static str,
    /// Environment variable that skips execution when truthy (see [`should_skip`]).
    pub skip_env_var: &'static str,
    /// Substrings marking an existing hook as a legacy ops hook (overwritten).
    pub legacy_markers: &'static [&'static str],
    /// Help text written into the TOML command entry.
    pub command_help: &'static str,
}

impl HookConfig {
    /// Build a `HookConfig` from its parts.
    /// One arg per field so the driving macro stays a flat declarative description.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        name: &'static str,
        hook_filename: &'static str,
        hook_script: &'static str,
        skip_env_var: &'static str,
        legacy_markers: &'static [&'static str],
        command_help: &'static str,
    ) -> Self {
        Self { name, hook_filename, hook_script, skip_env_var, legacy_markers, command_help }
    }
}

/// Generate a complete POSIX sh hook script from a crate-specific tail.
///
/// The skip-var guard runs before the `command -v ops` probe: the probe's diagnostic
/// advertises the skip var, so the bypass must work when `ops` is missing.
///
/// Arguments must be string literals so the result is `const`-usable. Keep
/// `skip_env_var` equal to the caller's `SKIP_ENV_VAR` const and pin them with a test.
#[macro_export]
macro_rules! hook_script {
    (
        name: $name:literal,
        hook_filename: $hook_filename:literal,
        skip_env_var: $skip_env_var:literal,
        tail: $( $tail:literal ),* $(,)?
    ) => {
        concat!(
            "#!/bin/sh\n",
            "# Installed by `ops ", $name, " install`.\n",
            "# The bypass is honoured before the probe below: that probe's own\n",
            "# diagnostic advertises this variable, so it has to work in exactly\n",
            "# the situation the diagnostic describes -- ops missing from PATH.\n",
            "# Matched with shell builtins only, for the same reason. Value list\n",
            "# mirrors `ops_hook_common::should_skip`.\n",
            "case \"${", $skip_env_var, ":-}\" in\n",
            "    1 | [Tt][Rr][Uu][Ee] | [Yy][Ee][Ss] | [Oo][Nn]) exit 0 ;;\n",
            "esac\n",
            "if ! command -v ops >/dev/null 2>&1; then\n",
            "    echo \"", $hook_filename, ": cannot find the 'ops' binary on PATH ",
            "(hook: .git/hooks/", $hook_filename, ").\" >&2\n",
            "    echo \"", $hook_filename, ": add ops to PATH (e.g. ~/.cargo/bin) and rerun \\`ops ",
            $name, " install\\`, or bypass with ", $skip_env_var, "=1.\" >&2\n",
            "    exit 1\n",
            "fi\n",
            $( $tail, )*
        )
    };
}

/// Returns `true` if the skip env var is `1`, `true`, `yes` or `on` (case-insensitive).
#[must_use]
pub fn should_skip(config: &HookConfig) -> bool {
    std::env::var(config.skip_env_var)
        .is_ok_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
}

/// Generate the per-extension hook wrappers bound to one `HOOK_CONFIG`.
#[macro_export]
macro_rules! impl_hook_wrappers {
    (
        name: $name:expr,
        hook_filename: $hook_filename:expr,
        hook_script: $hook_script:expr,
        skip_env_var: $skip_env_var:expr,
        legacy_markers: $legacy_markers:expr,
        command_help: $command_help:expr $(,)?
    ) => {
        /// The [`ops_hook_common::HookConfig`] descriptor every wrapper below is bound to.
        pub const HOOK_CONFIG: $crate::HookConfig = $crate::HookConfig::new(
            $name,
            $hook_filename,
            $hook_script,
            $skip_env_var,
            $legacy_markers,
            $command_help,
        );

        /// Config-bound form of [`ops_hook_common::should_skip`].
        #[must_use]
        pub fn should_skip() -> bool {
            $crate::should_skip(&HOOK_CONFIG)
        }

        /// Delegates to [`ops_hook_common::find_git_dir`].
        #[must_use]
        pub fn find_git_dir(from: &::std::path::Path) -> Option<::std::path::PathBuf> {
            $crate::find_git_dir(from)
        }

        /// Config-bound form of [`ops_hook_common::install_hook`].
        ///
        /// # Errors
        ///
        /// See the wrapped function.
        pub fn install_hook(
            git_dir: &::std::path::Path,
            w: &mut dyn ::std::io::Write,
        ) -> ::anyhow::Result<::std::path::PathBuf> {
            $crate::install_hook(&HOOK_CONFIG, git_dir, w)
        }

        /// Config-bound form of [`ops_hook_common::ensure_config_command`].
        ///
        /// # Errors
        ///
        /// See the wrapped function.
        pub fn ensure_config_command(
            config_dir: &::std::path::Path,
            selected_commands: &[String],
            w: &mut dyn ::std::io::Write,
        ) -> ::anyhow::Result<()> {
            $crate::ensure_config_command(&HOOK_CONFIG, config_dir, selected_commands, w)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::commit_config;
    use crate::test_helpers::EnvGuard;

    #[test]
    #[serial_test::serial]
    fn should_skip_returns_false_by_default() {
        let cfg = commit_config();
        let _guard = EnvGuard::remove(cfg.skip_env_var);
        assert!(!should_skip(&cfg));
    }

    /// Pin every documented spelling of the opt-out.
    #[test]
    #[serial_test::serial]
    fn should_skip_accepts_documented_truthy_tokens() {
        let cfg = commit_config();
        for value in ["1", "true", "yes", "on"] {
            let _guard = EnvGuard::set(cfg.skip_env_var, value);
            assert!(should_skip(&cfg), "{value:?} must skip");
        }
    }

    #[test]
    #[serial_test::serial]
    fn should_skip_is_case_insensitive() {
        let cfg = commit_config();
        for value in ["TRUE", "Yes", "ON", "On", "TrUe"] {
            let _guard = EnvGuard::set(cfg.skip_env_var, value);
            assert!(should_skip(&cfg), "{value:?} must skip");
        }
    }

    /// `SKIP_...=false` is how an operator re-enables the hook; it must not skip.
    #[test]
    #[serial_test::serial]
    fn should_skip_rejects_set_but_falsy_values() {
        let cfg = commit_config();
        for value in ["0", "false", "FALSE", "no", "off", "", "maybe", " 1"] {
            let _guard = EnvGuard::set(cfg.skip_env_var, value);
            assert!(!should_skip(&cfg), "{value:?} must not skip");
        }
    }

    /// Stand-in script so these tests pin the prologue, not a real crate's tail.
    macro_rules! probe_script {
        () => {
            crate::hook_script! {
                name: "run-before-probe",
                hook_filename: "pre-probe",
                skip_env_var: "SKIP_OPS_RUN_BEFORE_PROBE",
                tail: "exec ops run-before-probe\n",
            }
        };
    }

    /// The bypass is evaluated before the missing-ops probe.
    #[test]
    fn hook_script_prologue_honours_the_bypass_before_the_probe() {
        let script = probe_script!();
        let bypass_at = script
            .find("case \"${SKIP_OPS_RUN_BEFORE_PROBE:-}\" in")
            .expect("prologue must open the bypass case");
        let probe_at = script.find("if ! command -v ops").expect("prologue must probe for ops");
        assert!(
            bypass_at < probe_at,
            "the bypass must be honoured before the probe, got: {script}"
        );
        assert!(script.contains(".git/hooks/pre-probe"));
        // Backticks are shell-escaped, so the script text carries them as \`.
        assert!(script.contains("rerun \\`ops run-before-probe install\\`"));
    }

    /// Parses under `sh -n`, fails closed without `ops`, and every truthy token bypasses.
    #[cfg(unix)]
    #[test]
    fn hook_script_prologue_passes_sh_n_bypass_and_fails_closed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let script_path = dir.path().join("pre-probe");
        std::fs::write(&script_path, probe_script!()).unwrap();

        let parse = ops_core::subprocess::status_locked(
            std::process::Command::new("/bin/sh").arg("-n").arg(&script_path),
        )
        .unwrap();
        assert!(parse.success(), "prologue must parse under `sh -n`");

        // Exclude the ambient PATH so a developer's installed `ops` cannot satisfy the probe.
        let run = |envs: &[(&str, &str)]| {
            let mut cmd = std::process::Command::new("/bin/sh");
            cmd.arg(&script_path).env("PATH", "/usr/bin:/bin");
            // Clear an inherited bypass so the fail-closed calls really reach the probe;
            // `envs` re-sets it where a call wants it.
            cmd.env_remove("SKIP_OPS_RUN_BEFORE_PROBE");
            for (k, v) in envs {
                cmd.env(k, v);
            }
            ops_core::subprocess::output_locked(&mut cmd).unwrap()
        };

        for value in ["1", "true", "TRUE", "Yes", "on"] {
            let out = run(&[("SKIP_OPS_RUN_BEFORE_PROBE", value)]);
            assert_eq!(
                out.status.code(),
                Some(0),
                "{value:?} must skip cleanly, stderr was: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }

        let out = run(&[]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "stderr was: {stderr}");
        assert!(stderr.contains("ops"), "must name ops, got: {stderr}");
        assert!(stderr.contains(".git/hooks/pre-probe"), "got: {stderr}");
        assert!(stderr.contains("SKIP_OPS_RUN_BEFORE_PROBE"), "got: {stderr}");

        // A value `should_skip` rejects must still reach the probe and fail.
        let out = run(&[("SKIP_OPS_RUN_BEFORE_PROBE", "maybe")]);
        assert_eq!(out.status.code(), Some(1));
    }
}
