//! Configuration loading from files, directories, and environment variables.
//!
//! Tests that mutate env vars or the cwd must be `#[serial_test::serial]`:
//! a parallel test reading relative paths or env vars would flake.

mod conf_d;
pub(super) use conf_d::read_conf_d_files;
mod env;
mod global;

use std::path::Path;
use std::sync::OnceLock;

use anyhow::Context;
use tracing::{debug, instrument};

use super::merge::merge_config;
use super::{default_ops_toml, Config, ConfigOverlay};
use crate::text::{
    cached_byte_cap_env, read_capped_utf8_with_policy, CappedReadError, SymlinkPolicy,
};

#[cfg(test)]
pub use global::resolve_global_config_path;

#[cfg(any(test, feature = "test-support"))]
pub use global::{reset_global_config_path_cache, GlobalConfigPathResetToken};

/// Default cap on `.ops.toml`, `.ops.d/*.toml` and global config reads, so a
/// symlink to `/dev/zero` or a huge config cannot exhaust memory.
pub const DEFAULT_OPS_TOML_MAX_BYTES: u64 = 256 * 1024;
// Compile-time guard for the documented >=256 KiB floor.
const _: () = assert!(DEFAULT_OPS_TOML_MAX_BYTES >= 256 * 1024);

/// Environment variable that overrides [`DEFAULT_OPS_TOML_MAX_BYTES`].
/// A value of `0` or an unparseable value falls back to the default.
pub const OPS_TOML_MAX_BYTES_ENV: &str = "OPS_TOML_MAX_BYTES";

static OPS_TOML_MAX_BYTES: OnceLock<u64> = OnceLock::new();

/// Resolve the `.ops.toml` byte cap, honouring `OPS_TOML_MAX_BYTES`.
///
/// Cached on first call, so a test overriding the env var must set it first.
#[must_use]
pub fn ops_toml_max_bytes() -> u64 {
    cached_byte_cap_env(&OPS_TOML_MAX_BYTES, OPS_TOML_MAX_BYTES_ENV, DEFAULT_OPS_TOML_MAX_BYTES)
}

/// Read a `.ops.toml`-style file with a hard byte cap; `Ok(None)` if missing.
///
/// Symlinks at `path` are refused.
///
/// # Errors
///
/// If the file is a symlink, is not a regular file, exceeds the cap, or cannot be read.
pub fn read_capped_toml_file(path: &Path) -> anyhow::Result<Option<String>> {
    read_capped_toml_file_with(path, ops_toml_max_bytes())
}

/// [`read_capped_toml_file`] with an explicit cap, bypassing the cached global cap.
///
/// Symlinks at `path` are refused; see [`SymlinkPolicy`].
pub fn read_capped_toml_file_with(path: &Path, cap: u64) -> anyhow::Result<Option<String>> {
    read_capped_toml_file_with_policy(path, cap, SymlinkPolicy::Refuse)
}

fn read_capped_toml_file_with_policy(
    path: &Path,
    cap: u64,
    symlinks: SymlinkPolicy,
) -> anyhow::Result<Option<String>> {
    // Workspace paths refuse symlinks so a planted `.ops.toml -> /etc/shadow`
    // cannot be echoed back through diagnostics; see [`SymlinkPolicy`].
    // Paths are Debug-formatted so newlines/ANSI escapes cannot forge log lines.
    match read_capped_utf8_with_policy(path, cap, symlinks) {
        Ok(content) => Ok(Some(content)),
        Err(CappedReadError::NotFound(_)) => Ok(None),
        Err(CappedReadError::Open(e)) => {
            Err(e).with_context(|| format!("failed to open config file: {:?}", path.display()))
        }
        Err(CappedReadError::Read(e)) => {
            Err(e).with_context(|| format!("failed to read config file: {:?}", path.display()))
        }
        Err(CappedReadError::TooLarge { cap }) => anyhow::bail!(
            "config file at {:?} exceeds {cap} bytes (override via {OPS_TOML_MAX_BYTES_ENV})",
            path.display()
        ),
        // Under the cap: a genuinely corrupt config.
        Err(CappedReadError::InvalidUtf8(e)) => {
            Err(e).with_context(|| format!("failed to read config file: {:?}", path.display()))
        }
    }
}

/// Counts `load_config` invocations, for tests asserting one load per command.
///
/// Process-global: every test using it must be `#[serial_test::serial]`.
#[cfg(any(test, feature = "test-support"))]
static LOAD_CONFIG_CALL_COUNT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// Snapshot the current `load_config` invocation count.
/// Process-global: callers must be `#[serial_test::serial]`.
#[cfg(any(test, feature = "test-support"))]
pub fn load_config_call_count() -> usize {
    LOAD_CONFIG_CALL_COUNT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Reset the `load_config` invocation count to zero.
/// Process-global: callers must be `#[serial_test::serial]`.
#[cfg(any(test, feature = "test-support"))]
pub fn reset_load_config_call_count() {
    LOAD_CONFIG_CALL_COUNT.store(0, std::sync::atomic::Ordering::Relaxed);
}

/// Load the layered ops config rooted at the process cwd; prefer [`load_config_at`].
///
/// # Errors
///
/// As [`load_config_at`], or if the current directory cannot be resolved.
#[instrument(skip_all)]
pub fn load_config() -> anyhow::Result<Config> {
    let cwd = std::env::current_dir().context("resolving workspace root from current_dir")?;
    load_config_at(&cwd)
}

/// Load the layered ops config rooted at `workspace_root`.
///
/// # Errors
///
/// If any layer fails to read or parse, an `[extend.<target>]` names an undefined
/// or non-composite command, or a `clone = "<source>"` names an unknown source,
/// cycles, or targets a stack-default name.
#[instrument(skip_all)]
pub fn load_config_at(workspace_root: &Path) -> anyhow::Result<Config> {
    #[cfg(any(test, feature = "test-support"))]
    LOAD_CONFIG_CALL_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut config: Config =
        toml::from_str(default_ops_toml()).context("failed to parse internal default config")?;
    debug!("loaded internal default config");

    global::load_global_config(&mut config).context("loading global config")?;

    let local_path = workspace_root.join(".ops.toml");
    if let Some(overlay) =
        read_config_file(&local_path).context("loading local .ops.toml config")?
    {
        debug!(path = ?local_path.display(), "merging local config");
        merge_config(&mut config, overlay);
    }

    conf_d::merge_conf_d(&mut config, workspace_root).context("loading .ops.d overlay configs")?;

    env::merge_env_vars(&mut config).context("loading OPS__ environment overlay")?;

    // Before clones, `[extend]` and `[skip]`, so all three reach the commands and steps it generates.
    super::feature_sets::apply(&mut config, workspace_root)
        .context("applying [cargo.feature_sets]")?;

    // Clones materialize before extends: a clone copies the source pre-extend
    // and `[extend.<clone>]` then applies to the copy.
    super::clone::apply(&mut config, workspace_root)
        .context("applying [commands.<name>] clone sections")?;

    super::extend::apply(&mut config, workspace_root)
        .context("applying [extend] command sections")?;

    // After `[extend]`, so an appended step can be skipped too; before `doctests`, or a
    // skipped `test-doc` would be reported missing where that pass had dropped it.
    super::skip::apply(&mut config, workspace_root).context("applying [skip] sections")?;

    // After `[extend]`, so an extended stack default fans out in its
    // materialized copy; before `locked`, so every cell is locked too.
    super::workspaces::apply(&mut config, workspace_root).context("applying [cargo] workspaces")?;

    // After `[extend]`, so an extended stack-default composite loses
    // `test-doc` in its materialized copy rather than being re-copied.
    super::doctests::apply(&mut config, workspace_root);
    super::skip::ensure_steps_left(&config).context("applying [skip] sections")?;

    // After `[extend]`, so an extended stack default is locked
    // in its materialized copy rather than re-copied from the default.
    super::locked::apply(&mut config, workspace_root);

    config.yield_default_aliases();
    config.validate()?;

    debug!(command_count = config.commands.len(), "config loaded");
    Ok(config)
}

/// Load config, degrading to [`Config::empty`] with a logged and user-visible
/// warning naming `context`. Cwd-sensitive; prefer [`load_config_or_default_at`].
#[must_use]
pub fn load_config_or_default(context: &str) -> Config {
    config_or_default(load_config(), context)
}

/// Workspace-root-aware variant of [`load_config_or_default`].
#[must_use]
pub fn load_config_or_default_at(workspace_root: &Path, context: &str) -> Config {
    config_or_default(load_config_at(workspace_root), context)
}

/// [`load_config_or_default`] for a load already made, so its caller can tell the two apart.
#[must_use]
pub fn config_or_default(result: anyhow::Result<Config>, context: &str) -> Config {
    match result {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(error = %format!("{e:#}"), %context, "failed to load config");
            crate::ui::warn(format!(
                "failed to load config ({context}): {e:#}\n  continuing with an empty config (no commands, themes, or stack)"
            ));
            Config::empty()
        }
    }
}

/// # Errors
///
/// If `path` cannot be read (including exceeding the byte cap) or its
/// contents do not parse as a config overlay. A missing file is `Ok(None)`.
pub fn read_config_file(path: &Path) -> anyhow::Result<Option<ConfigOverlay>> {
    read_config_file_with_policy(path, SymlinkPolicy::Refuse)
}

/// [`read_config_file`] for the user's global config, which follows symlinks
/// (see [`SymlinkPolicy`]).
///
/// # Errors
///
/// As [`read_config_file`].
pub(super) fn read_config_file_following_symlinks(
    path: &Path,
) -> anyhow::Result<Option<ConfigOverlay>> {
    read_config_file_with_policy(path, SymlinkPolicy::Follow)
}

fn read_config_file_with_policy(
    path: &Path,
    symlinks: SymlinkPolicy,
) -> anyhow::Result<Option<ConfigOverlay>> {
    // The byte cap applies under both symlink policies, so following a link
    // in `$HOME` still cannot become an unbounded read.
    let Some(s) = read_capped_toml_file_with_policy(path, ops_toml_max_bytes(), symlinks)? else {
        return Ok(None);
    };
    let overlay = toml::from_str(&s)
        .with_context(|| format!("failed to parse config file: {:?}", path.display()))?;
    Ok(Some(overlay))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    #[serial_test::serial]
    fn read_config_file_rejects_oversized_payload() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        fs::write(&path, "x".repeat(4096)).unwrap();

        // The cap is `OnceLock`-cached process-wide, so drive it explicitly.
        let result = read_capped_toml_file_with(&path, 64);

        let err = result.expect_err("oversized .ops.toml must error");
        let msg = format!("{err:#}");
        assert!(msg.contains("exceeds 64 bytes"), "error must name the cap, got: {msg}");
        assert!(
            msg.contains(OPS_TOML_MAX_BYTES_ENV),
            "error must name the override env var, got: {msg}"
        );
    }

    /// A cap boundary splitting a multi-byte char must report the cap, not
    /// "invalid UTF-8".
    #[test]
    fn read_capped_toml_file_oversize_multibyte_boundary_reports_cap() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        // cap = 4, content = "aaa€": the 3-byte '€' starts at byte 3, so the
        // `cap + 1` window ends mid-sequence.
        fs::write(&path, "aaa\u{20ac}".as_bytes()).unwrap();

        let err = read_capped_toml_file_with(&path, 4).expect_err("oversized .ops.toml must error");

        let msg = format!("{err:#}");
        assert!(msg.contains("exceeds 4 bytes"), "must name the cap: {msg}");
        assert!(msg.contains(OPS_TOML_MAX_BYTES_ENV), "must name the override env var, got: {msg}");
        assert!(
            !msg.contains("valid UTF-8"),
            "the cap message must not be replaced by the decode error: {msg}"
        );
    }

    #[test]
    fn read_capped_toml_file_under_cap_invalid_utf8_still_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        fs::write(&path, [0xffu8, 0xfe, 0xfd]).unwrap();

        let err = read_capped_toml_file_with(&path, 1024).expect_err("invalid UTF-8 must error");

        let msg = format!("{err:#}");
        assert!(
            !msg.contains("exceeds"),
            "an under-cap file must not report the size cap, got: {msg}"
        );
        assert!(msg.contains(".ops.toml"), "error must name the file, got: {msg}");
    }

    /// `O_NOFOLLOW` refuses the link atomically, with no `symlink_metadata` TOCTOU.
    #[cfg(unix)]
    #[test]
    fn read_capped_toml_file_refuses_to_follow_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let target = crate::test_utils::canonical_root(&dir).join("secret.toml");
        fs::write(&target, b"[secret]\nkey = \"sentinel-must-not-leak\"\n").unwrap();
        let link = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let err = read_capped_toml_file_with(&link, 1024)
            .expect_err("symlinked .ops.toml must be rejected");
        let msg = format!("{err:#}");
        assert!(msg.contains("symlink"), "error should mention symlink, got: {msg}");
        assert!(
            !msg.contains("sentinel-must-not-leak"),
            "target contents must not leak through the error, got: {msg}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn read_capped_toml_file_error_debug_escapes_control_characters() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join("evil\n\u{1b}[31m.ops.toml");
        fs::write(&path, "x".repeat(256)).unwrap();

        let err = read_capped_toml_file_with(&path, 16)
            .expect_err("oversize payload must error so we see the bail!");
        let msg = format!("{err:#}");
        assert!(!msg.contains('\n'), "raw newline must be Debug-escaped, got: {msg}");
        assert!(!msg.contains('\u{1b}'), "ANSI escape must be Debug-escaped, got: {msg}");
        assert!(msg.contains("\\n"), "newline must render as escape sequence, got: {msg}");
    }

    #[test]
    #[serial_test::serial]
    fn load_config_local_parse_error_names_layer() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(crate::test_utils::canonical_root(&dir).join(".ops.toml"), "not = = valid {{{")
            .unwrap();

        // Clear the cached global path so the env mutation below is observed.
        super::reset_global_config_path_cache(super::GlobalConfigPathResetToken::new());

        // Neutralise XDG/global config lookups so the failure pins to the
        // local layer instead of either preceding step.
        let prev_xdg = std::env::var_os("XDG_CONFIG_HOME");
        std::env::set_var(
            "XDG_CONFIG_HOME",
            crate::test_utils::canonical_root(&dir).join("xdg-empty"),
        );
        let result = load_config_at(&crate::test_utils::canonical_root(&dir));
        match prev_xdg {
            Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }

        let err = result.expect_err("broken .ops.toml must error");
        let msg = format!("{err:#}");
        assert!(
            msg.starts_with("loading local .ops.toml config"),
            "error chain must start with the layer breadcrumb, got: {msg}"
        );
    }

    /// The overlay relies on `config-rs` defaulting `prefix_separator` to
    /// `separator`; if that changes, `OPS__*` overrides silently stop applying.
    #[test]
    #[serial_test::serial]
    fn env_layer_overrides_the_local_ops_toml() {
        let dir = tempfile::tempdir().unwrap();
        let _xdg =
            crate::test_utils::isolate_global_config(&crate::test_utils::canonical_root(&dir));
        fs::write(
            crate::test_utils::canonical_root(&dir).join(".ops.toml"),
            "[output]\ntheme = \"from-ops-toml\"\n",
        )
        .unwrap();
        let _env = crate::test_utils::EnvGuard::set("OPS__OUTPUT__THEME", "from-env");

        let config = load_config_at(&crate::test_utils::canonical_root(&dir))
            .expect("layered load must succeed");

        assert_eq!(config.output.theme, "from-env", "the OPS__ env layer must override .ops.toml");
    }

    #[test]
    #[serial_test::serial]
    fn cargo_locked_env_switch_locks_stack_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        let _theme = crate::test_utils::EnvGuard::remove("OPS__OUTPUT__THEME");
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();

        let unlocked = {
            let _env = crate::test_utils::EnvGuard::remove("OPS__CARGO__LOCKED");
            load_config_at(&root).expect("load must succeed")
        };
        assert!(
            !unlocked.commands.contains_key("build"),
            "without the switch the stack default stays unmaterialized"
        );

        let _env = crate::test_utils::EnvGuard::set("OPS__CARGO__LOCKED", "true");
        let config = load_config_at(&root).expect("load must succeed");
        assert_eq!(config.cargo.locked, Some(true));
        let Some(super::super::CommandSpec::Exec(build)) = config.commands.get("build") else {
            panic!("the locked build must be materialized");
        };
        assert!(build.args.iter().any(|a| a == "--locked"), "{:?}", build.args);
    }

    #[test]
    #[serial_test::serial]
    fn cargo_workspaces_compose_with_extend_and_locked() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        let _env = crate::test_utils::EnvGuard::remove("OPS__CARGO__LOCKED");
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        fs::write(
            root.join(".ops.toml"),
            "[cargo]\nlocked = true\nworkspaces = [\".\", \"fuzz\"]\n\n\
             [extend.clippy]\nargs = [\"--no-deps\"]\n",
        )
        .unwrap();

        let config = load_config_at(&root).expect("load must succeed");
        let Some(super::super::CommandSpec::Exec(clippy)) = config.commands.get("clippy") else {
            panic!("clippy must be materialized");
        };
        let cells = clippy.matrix_cells("clippy").expect("cells");
        assert_eq!(cells.len(), 2);
        let sep = clippy.args.iter().position(|a| a == "--").unwrap();
        for flag in ["--no-deps", "--manifest-path", "--locked"] {
            let at = clippy.args.iter().position(|a| a == flag);
            assert!(at.is_some_and(|i| i < sep), "{flag}: {:?}", clippy.args);
        }
        assert_eq!(
            config.provenance.extended_stack_defaults.iter().filter(|n| *n == "clippy").count(),
            1
        );
    }

    #[test]
    #[serial_test::serial]
    fn conf_d_layer_overrides_the_local_ops_toml() {
        let dir = tempfile::tempdir().unwrap();
        let _xdg =
            crate::test_utils::isolate_global_config(&crate::test_utils::canonical_root(&dir));
        let _env = crate::test_utils::EnvGuard::remove("OPS__OUTPUT__THEME");
        fs::write(
            crate::test_utils::canonical_root(&dir).join(".ops.toml"),
            "[output]\ntheme = \"from-ops-toml\"\n",
        )
        .unwrap();
        let ops_d = crate::test_utils::canonical_root(&dir).join(".ops.d");
        fs::create_dir(&ops_d).unwrap();
        fs::write(ops_d.join("override.toml"), "[output]\ntheme = \"from-conf-d\"\n").unwrap();

        let config = load_config_at(&crate::test_utils::canonical_root(&dir))
            .expect("layered load must succeed");

        assert_eq!(config.output.theme, "from-conf-d", ".ops.d must override .ops.toml");
    }

    #[test]
    #[serial_test::serial]
    fn env_layer_overrides_conf_d() {
        let dir = tempfile::tempdir().unwrap();
        let _xdg =
            crate::test_utils::isolate_global_config(&crate::test_utils::canonical_root(&dir));
        let ops_d = crate::test_utils::canonical_root(&dir).join(".ops.d");
        fs::create_dir(&ops_d).unwrap();
        fs::write(ops_d.join("override.toml"), "[output]\ntheme = \"from-conf-d\"\n").unwrap();
        let _env = crate::test_utils::EnvGuard::set("OPS__OUTPUT__THEME", "from-env");

        let config = load_config_at(&crate::test_utils::canonical_root(&dir))
            .expect("layered load must succeed");

        assert_eq!(config.output.theme, "from-env", "the OPS__ env layer must override .ops.d");
    }

    /// A symlinked global config (Stow / chezmoi / home-manager) must load.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn symlinked_global_config_still_loads_the_local_layers() {
        let dir = tempfile::tempdir().unwrap();
        let _env = crate::test_utils::EnvGuard::remove("OPS__OUTPUT__THEME");

        let xdg = crate::test_utils::canonical_root(&dir).join("xdg");
        let ops_dir = xdg.join("ops");
        fs::create_dir_all(&ops_dir).unwrap();
        let real_global =
            crate::test_utils::canonical_root(&dir).join("dotfiles").join("ops-config.toml");
        fs::create_dir_all(real_global.parent().unwrap()).unwrap();
        fs::write(&real_global, "[commands.from_global]\nprogram = \"echo\"\n").unwrap();
        std::os::unix::fs::symlink(&real_global, ops_dir.join("config.toml")).unwrap();

        fs::write(
            crate::test_utils::canonical_root(&dir).join(".ops.toml"),
            "[commands.from_repo]\nprogram = \"echo\"\n",
        )
        .unwrap();

        super::reset_global_config_path_cache(super::GlobalConfigPathResetToken::new());
        let _xdg_guard =
            crate::test_utils::EnvGuard::set("XDG_CONFIG_HOME", xdg.display().to_string());
        super::reset_global_config_path_cache(super::GlobalConfigPathResetToken::new());

        let loaded = load_config_at(&crate::test_utils::canonical_root(&dir));

        super::reset_global_config_path_cache(super::GlobalConfigPathResetToken::new());

        let config = loaded.expect("a symlinked global config must not abort the load");
        assert!(
            config.commands.contains_key("from_repo"),
            "the repo's own .ops.toml must still be merged"
        );
        assert!(
            config.commands.contains_key("from_global"),
            "the symlinked global config is the user's own and must be followed"
        );
    }

    #[test]
    fn validate_rejects_empty_program() {
        let mut config = Config::default();
        config.commands.insert(
            "bad".to_string(),
            super::super::CommandSpec::Exec(super::super::ExecCommandSpec {
                program: String::new(),
                ..Default::default()
            }),
        );
        let result = config.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("program must not be empty"));
    }

    #[test]
    fn validate_rejects_zero_timeout() {
        let mut config = Config::default();
        config.commands.insert(
            "bad".to_string(),
            super::super::CommandSpec::Exec(super::super::ExecCommandSpec {
                program: "echo".to_string(),
                timeout_secs: Some(0),
                ..Default::default()
            }),
        );
        let result = config.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("timeout_secs must be greater than 0"));
    }

    #[test]
    fn validate_accepts_valid_config() {
        let mut config = Config::default();
        config.commands.insert(
            "good".to_string(),
            super::super::CommandSpec::Exec(super::super::ExecCommandSpec {
                program: "echo".to_string(),
                timeout_secs: Some(30),
                ..Default::default()
            }),
        );
        assert!(config.validate().is_ok());
    }

    #[test]
    #[serial_test::serial]
    fn extend_section_appends_to_stack_default_composite() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(
            root.join(".ops.toml"),
            "[commands.extra]\nprogram = \"echo\"\nargs = [\"hi\"]\n\n[extend.verify]\ncommands = [\"extra\"]\n",
        )
        .unwrap();

        let config = load_config_at(&root).expect("extend config must load");
        let Some(super::super::CommandSpec::Composite(verify)) = config.commands.get("verify")
        else {
            panic!("extended verify must be materialized into config.commands");
        };
        assert_eq!(
            verify.commands.last().map(String::as_str),
            Some("extra"),
            "appended command must land at the end of verify's list"
        );
    }

    /// Dry-run reads the materialized `config.commands`, so this also pins
    /// that `ops --dry-run` shows the merged args.
    #[test]
    #[serial_test::serial]
    fn extend_section_appends_args_to_stack_default_exec() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(root.join(".ops.toml"), "[extend.clippy]\nargs = [\"--locked\"]\n").unwrap();

        let config = load_config_at(&root).expect("extend config must load");
        let Some(super::super::CommandSpec::Exec(clippy)) = config.commands.get("clippy") else {
            panic!("extended clippy must be materialized into config.commands");
        };
        let sep = clippy
            .args
            .iter()
            .position(|a| a == "--")
            .expect("rust clippy default keeps its -- separator");
        assert!(
            clippy.args[..sep].contains(&"--locked".to_string()),
            "--locked must land before the -- separator, got {:?}",
            clippy.args
        );
    }

    #[test]
    #[serial_test::serial]
    fn extend_section_with_unknown_target_fails_the_load() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        std::fs::write(root.join(".ops.toml"), "[extend.verify]\ncommands = [\"extra\"]\n")
            .unwrap();

        let err = load_config_at(&root).expect_err("unknown extend target must fail the load");
        let msg = format!("{err:#}");
        assert!(
            msg.starts_with("applying [extend] command sections"),
            "error chain must start with the layer breadcrumb, got: {msg}"
        );
        assert!(msg.contains("verify"), "error must name the target: {msg}");
    }

    #[test]
    #[serial_test::serial]
    fn clone_section_materializes_and_composes_with_extend() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(
            root.join(".ops.toml"),
            "[commands.fuzz-clippy]\nclone = \"clippy\"\n\n[extend.fuzz-clippy]\nargs = [\"--manifest-path\", \"fuzz/Cargo.toml\"]\n",
        )
        .unwrap();

        let config = load_config_at(&root).expect("clone config must load");
        let Some(super::super::CommandSpec::Exec(fuzz_clippy)) = config.commands.get("fuzz-clippy")
        else {
            panic!("clone must materialize into config.commands");
        };
        assert_eq!(fuzz_clippy.program, "cargo", "clone copies the program");
        let sep = fuzz_clippy
            .args
            .iter()
            .position(|a| a == "--")
            .expect("rust clippy default keeps its -- separator");
        assert!(
            fuzz_clippy.args[..sep].contains(&"--manifest-path".to_string()),
            "extend args must land before the -- separator on the clone, got {:?}",
            fuzz_clippy.args
        );
    }

    /// Inline args apply at materialization, before the extend's.
    #[test]
    #[serial_test::serial]
    fn clone_inline_args_compose_with_extend_args() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(
            root.join(".ops.toml"),
            "[commands.fuzz-fmt]\nclone = \"fmt\"\nargs = [\"--manifest-path\", \"fuzz/Cargo.toml\"]\n\n[extend.fuzz-fmt]\nargs = [\"--verbose\"]\n",
        )
        .unwrap();

        let config = load_config_at(&root).expect("clone config must load");
        let Some(super::super::CommandSpec::Exec(fuzz_fmt)) = config.commands.get("fuzz-fmt")
        else {
            panic!("clone must materialize into config.commands");
        };
        let tail: Vec<&str> = fuzz_fmt.args.iter().map(String::as_str).collect();
        assert!(
            tail.ends_with(&["--manifest-path", "fuzz/Cargo.toml", "--verbose"]),
            "inline clone args then extend args, got {tail:?}"
        );
    }

    #[test]
    #[serial_test::serial]
    fn clone_section_composites_compose_with_extend() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(
            root.join(".ops.toml"),
            "[commands.extra]\nprogram = \"echo\"\n\n[commands.my-verify]\nclone = \"verify\"\n\n[extend.my-verify]\ncommands = [\"extra\"]\n",
        )
        .unwrap();

        let config = load_config_at(&root).expect("clone config must load");
        let Some(super::super::CommandSpec::Composite(my_verify)) =
            config.commands.get("my-verify")
        else {
            panic!("composite clone must materialize");
        };
        assert_eq!(
            my_verify.commands.last().map(String::as_str),
            Some("extra"),
            "extend commands must append to the materialized copy"
        );
    }

    #[test]
    #[serial_test::serial]
    fn clone_section_with_unknown_source_fails_the_load() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::test_utils::canonical_root(&dir);
        let _xdg = crate::test_utils::isolate_global_config(&root);
        std::fs::write(root.join(".ops.toml"), "[commands.fuzz-clippy]\nclone = \"nope\"\n")
            .unwrap();

        let err = load_config_at(&root).expect_err("unknown clone source must fail the load");
        let msg = format!("{err:#}");
        assert!(
            msg.starts_with("applying [commands.<name>] clone sections"),
            "error chain must start with the layer breadcrumb, got: {msg}"
        );
        assert!(msg.contains("fuzz-clippy"), "error must name the clone: {msg}");
        assert!(msg.contains("nope"), "error must name the source: {msg}");
    }
}
