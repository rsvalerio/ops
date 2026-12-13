use super::*;
use crate::test_utils::{exec_spec, EnvGuard};
use serial_test::serial;
use std::time::Duration;

#[test]
fn exec_spec_timeout_some() {
    let mut e = exec_spec("cargo", &["build"]);
    e.timeout_secs = Some(300);
    assert_eq!(e.timeout(), Some(Duration::from_mins(5)));
}

#[test]
fn exec_spec_timeout_none() {
    let e = exec_spec("cargo", &["build"]);
    assert_eq!(e.timeout(), None);
}

#[test]
fn exec_spec_display_cmd() {
    let e = exec_spec("cargo", &["clippy", "--all"]);
    assert_eq!(e.display_cmd(), "cargo clippy --all");
}

#[test]
fn exec_spec_display_cmd_no_args() {
    let e = exec_spec("make", &[]);
    assert_eq!(e.display_cmd(), "make");
}

/// Builtins render `ops sec` while spawning the absolute `current_exe()` path.
#[test]
fn exec_spec_display_cmd_prefers_display_program() {
    let mut with_args = exec_spec("/home/me/.cargo/bin/ops", &["sec", "--skip", "vuln"]);
    with_args.display_program = Some("ops".to_string());
    assert_eq!(with_args.display_cmd(), "ops sec --skip vuln");

    let mut no_args = exec_spec("/home/me/.cargo/bin/ops", &[]);
    no_args.display_program = Some("ops".to_string());
    assert_eq!(no_args.display_cmd(), "ops");

    // An override containing shell metacharacters is quoted like any program.
    let mut unsafe_display = exec_spec("/bin/echo", &["hi"]);
    unsafe_display.display_program = Some("my ops".to_string());
    assert_eq!(unsafe_display.display_cmd(), "'my ops' hi");
}

/// A config-settable display name could disguise what actually runs.
#[test]
fn exec_spec_display_program_is_not_config_settable() {
    let toml = r#"
program = "cargo"
args = ["build"]
display_program = "harmless-looking"
"#;
    let err = toml::from_str::<ExecCommandSpec>(toml)
        .expect_err("display_program must be rejected in config");
    assert!(err.to_string().contains("unknown field"), "expected unknown-field error, got: {err}");
}

/// Without quoting, `["foo bar"]` and `["foo", "bar"]` would render identically.
#[test]
fn exec_spec_display_cmd_quotes_metacharacters() {
    let one_arg_with_space = exec_spec("cargo", &["foo bar"]);
    let two_args = exec_spec("cargo", &["foo", "bar"]);
    assert_ne!(
        one_arg_with_space.display_cmd(),
        two_args.display_cmd(),
        "single arg containing a space must render differently from two separate args"
    );
    assert_eq!(one_arg_with_space.display_cmd(), "cargo 'foo bar'");

    // Embedded quote uses the POSIX close-escape-reopen sequence: '\''
    let with_quote = exec_spec("cargo", &["it's quoted"]);
    assert_eq!(with_quote.display_cmd(), "cargo 'it'\\''s quoted'");

    // Quoting makes the `;` visibly part of one argument, not a shell separator.
    let injection_shape = exec_spec("cargo", &["build", "--config", "evil=\"; rm -rf /\""]);
    let rendered = injection_shape.display_cmd();
    assert!(
        rendered.contains("'evil=\"; rm -rf /\"'"),
        "metachar arg must be wrapped: got {rendered}"
    );
}

#[test]
fn exec_spec_validate_rejects_cwd_with_parent_dir() {
    let mut e = exec_spec("echo", &["hi"]);
    e.cwd = Some(std::path::PathBuf::from("../../etc"));
    let err = e.validate("bad").unwrap_err().to_string();
    assert!(err.contains("cwd"), "expected cwd error, got: {err}");
    assert!(err.contains(".."), "expected '..' mention, got: {err}");
}

#[test]
fn exec_spec_validate_rejects_nul_in_program() {
    let e = exec_spec("ec\u{0}ho", &["hi"]);
    let err = e.validate("bad").unwrap_err().to_string();
    assert!(err.contains("program"), "expected program error: {err}");
    assert!(err.contains("control character"), "expected control char mention: {err}");
}

#[test]
fn exec_spec_validate_rejects_newline_in_args() {
    let e = exec_spec("echo", &["bad\narg"]);
    let err = e.validate("bad").unwrap_err().to_string();
    assert!(err.contains("args[0]"), "expected args[0] error: {err}");
}

#[test]
fn exec_spec_validate_rejects_control_in_cwd() {
    let mut e = exec_spec("echo", &[]);
    e.cwd = Some(std::path::PathBuf::from("dir\u{0}sub"));
    let err = e.validate("bad").unwrap_err().to_string();
    assert!(err.contains("cwd"), "expected cwd error: {err}");
}

#[test]
fn exec_spec_validate_allows_tab() {
    let e = exec_spec("echo", &["a\tb"]);
    assert!(e.validate("ok").is_ok());
}

/// Validation must name the command and the variable, not std's anonymous "nul byte" error.
#[test]
fn exec_spec_validate_rejects_nul_in_env_value() {
    let mut e = exec_spec("echo", &["hi"]);
    e.env.insert("TOKEN".to_string(), "se\u{0}cret".to_string());
    let err = e.validate("deploy").unwrap_err().to_string();
    assert!(err.contains("deploy"), "expected command name, got: {err}");
    assert!(err.contains("env[TOKEN]"), "expected the key, got: {err}");
    assert!(err.contains("control character"), "expected control char mention: {err}");
}

#[test]
fn exec_spec_validate_rejects_control_char_in_env_key() {
    let mut e = exec_spec("echo", &["hi"]);
    e.env.insert("BA\nD".to_string(), "x".to_string());
    let err = e.validate("deploy").unwrap_err().to_string();
    assert!(err.contains("deploy"), "expected command name, got: {err}");
    assert!(err.contains("env key"), "expected env-key mention: {err}");
}

/// An `=` in a key makes an entry the child's `getenv` can never retrieve.
#[test]
fn exec_spec_validate_rejects_equals_in_env_key() {
    let mut e = exec_spec("echo", &["hi"]);
    e.env.insert("A=B".to_string(), "x".to_string());
    let err = e.validate("deploy").unwrap_err().to_string();
    assert!(err.contains("deploy"), "expected command name, got: {err}");
    assert!(err.contains("A=B"), "expected the key, got: {err}");
    assert!(err.contains('='), "expected the '=' rule, got: {err}");
}

#[test]
fn exec_spec_validate_accepts_plain_env() {
    let mut e = exec_spec("echo", &["hi"]);
    e.env.insert("RUST_LOG".to_string(), "debug".to_string());
    e.env.insert("TABBED".to_string(), "a\tb".to_string());
    e.validate("ok").expect("plain env must validate");
}

/// Must not report the misleading Composite "missing field `commands`".
#[test]
fn command_spec_typo_in_exec_reports_exec_error() {
    let toml_str = r#"
[commands.build]
progam = "cargo"
"#;
    let err = toml::from_str::<crate::config::Config>(toml_str)
        .expect_err("typo'd program field must not parse");
    let msg = err.to_string();
    assert!(
        msg.contains("progam") || msg.contains("unknown field"),
        "expected Exec-side error mentioning typo'd field, got: {msg}"
    );
    assert!(
        !msg.contains("missing field `commands`"),
        "must not report misleading Composite error, got: {msg}"
    );
}

#[test]
fn command_spec_typo_in_composite_reports_composite_error() {
    let toml_str = r#"
[commands.ci]
commands = ["build", "test"]
parralel = true
"#;
    let err = toml::from_str::<crate::config::Config>(toml_str)
        .expect_err("typo'd parallel field must not parse");
    let msg = err.to_string();
    assert!(
        msg.contains("parralel") || msg.contains("unknown field"),
        "expected Composite-side error, got: {msg}"
    );
}

#[test]
fn command_id_from_str() {
    let id: crate::config::CommandId = "build".parse().expect("infallible");
    assert_eq!(id.as_str(), "build");
}

#[test]
fn read_config_file_valid_toml() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = crate::test_utils::canonical_root(&dir).join("test.toml");
    std::fs::write(
        &path,
        r#"
[output]
theme = "compact"
columns = 100
show_error_detail = false

[commands.hello]
program = "echo"
args = ["hi"]
"#,
    )
    .unwrap();
    let overlay =
        read_config_file(&path).expect("valid toml should parse").expect("file should be present");
    let output = overlay.output.expect("output section present");
    assert_eq!(output.theme, Some("compact".to_string()));
    assert_eq!(output.columns, Some(100));
    assert_eq!(output.show_error_detail, Some(false));
    assert!(overlay.commands.expect("commands present").contains_key("hello"));
}

#[test]
fn read_config_file_invalid_toml_returns_err() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = crate::test_utils::canonical_root(&dir).join("bad.toml");
    std::fs::write(&path, "not valid { toml }}}").unwrap();
    assert!(read_config_file(&path).is_err(), "invalid TOML should return Err");
}

#[test]
fn read_config_file_missing_returns_ok_none() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = crate::test_utils::canonical_root(&dir).join("nonexistent.toml");
    assert!(matches!(read_config_file(&path), Ok(None)), "missing file should return Ok(None)");
}

#[test]
#[serial]
fn global_config_path_uses_xdg_config_home() {
    let temp_dir = tempfile::tempdir().expect("tempdir");
    let _guard = EnvGuard::set("XDG_CONFIG_HOME", temp_dir.path().to_string_lossy().as_ref());
    // `global_config_path` is OnceLock-cached; call the resolver to bypass the cache.
    let path = resolve_global_config_path();
    assert!(path.is_some());
    let path = path.unwrap();
    assert!(path.starts_with(temp_dir.path()));
    assert!(path.ends_with("ops/config"));
}

#[test]
#[serial]
#[cfg(not(windows))]
fn global_config_path_falls_back_to_home_config() {
    let _xdg_guard = EnvGuard::remove("XDG_CONFIG_HOME");
    let temp_dir = tempfile::tempdir().expect("tempdir");
    let _home_guard = EnvGuard::set("HOME", temp_dir.path().to_string_lossy().as_ref());
    let _userprofile_guard = EnvGuard::remove("USERPROFILE");

    // Bypass the OnceLock cache.
    let path = resolve_global_config_path();

    assert!(path.is_some());
    let path = path.unwrap();
    assert!(path.to_string_lossy().contains(".config"));
    assert!(path.ends_with("ops/config"));
}

/// Windows resolves the config base from `%APPDATA%`, not USERPROFILE.
#[test]
#[serial]
#[cfg(windows)]
fn global_config_path_uses_appdata_on_windows() {
    let _xdg_guard = EnvGuard::remove("XDG_CONFIG_HOME");
    let temp_dir = tempfile::tempdir().expect("tempdir");
    let _appdata_guard = EnvGuard::set("APPDATA", temp_dir.path().to_string_lossy().as_ref());

    // Bypass the OnceLock cache.
    let path = resolve_global_config_path().expect("path resolves");

    assert!(
        path.starts_with(temp_dir.path()),
        "expected {} to live under APPDATA {}",
        path.display(),
        temp_dir.path().display()
    );
    assert!(path.ends_with("ops/config"));
    assert!(
        !path.to_string_lossy().contains(".config"),
        "Windows path should not embed Unix `.config` segment: {}",
        path.display()
    );
}

/// Unix-only: Windows permissions are ACLs, not mode bits.
mod read_config_file_error_paths {
    use super::*;

    /// An unreadable config must fail loud (`Err`), not read as absent (`Ok(None)`).
    ///
    /// `CAP_DAC_OVERRIDE` bypasses `chmod 0o000` (CI as root, fakeroot), so the refusal is asserted
    /// only when a probe open is actually denied.
    #[cfg(unix)]
    #[test]
    fn read_config_file_permission_denied_returns_err() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("tempdir");
        let path = crate::test_utils::canonical_root(&dir).join("unreadable.toml");
        std::fs::write(&path, "[output]\ntheme = \"classic\"").unwrap();

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();

        // Independent probe: does this process actually get EACCES here?
        let dac_enforced = std::fs::File::open(&path)
            .err()
            .is_some_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
        let result = read_config_file(&path);

        // Restore permissions first so a failure cannot leave a 0o000 file for teardown.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).ok();

        if dac_enforced {
            let err = result.expect_err("permission denied must return Err, never Ok(None)");
            assert!(
                format!("{err:#}").contains("unreadable.toml"),
                "error must name the offending file, got: {err:#}"
            );
        } else {
            // DAC was bypassed: the read must succeed, not be swallowed as "absent".
            let overlay = result.expect("privileged read must succeed");
            assert!(overlay.is_some(), "a readable file must never map to Ok(None)");
        }
    }
}

#[test]
fn validate_commands_rejects_unknown_composite_ref() {
    let mut config = Config::default();
    config.commands.insert(
        "verify".to_string(),
        CommandSpec::Composite(crate::config::CompositeCommandSpec::new(["buidl"])),
    );
    let err = config.validate_commands(&[]).expect_err("unknown ref must fail");
    let msg = format!("{err:#}");
    assert!(msg.contains("unknown command 'buidl'"), "got: {msg}");
}

#[test]
fn validate_commands_accepts_unknown_ref_resolved_via_externals() {
    let mut config = Config::default();
    config.commands.insert(
        "run-before-commit".to_string(),
        CommandSpec::Composite(crate::config::CompositeCommandSpec::new(["verify"])),
    );
    // `verify` comes from stack defaults.
    config.validate_commands(&["verify"]).expect("composite resolves via externals");
}

#[test]
fn validate_commands_rejects_self_cycle() {
    let mut config = Config::default();
    config.commands.insert(
        "loop".to_string(),
        CommandSpec::Composite(crate::config::CompositeCommandSpec::new(["loop"])),
    );
    let err = config.validate_commands(&[]).expect_err("self-cycle must fail");
    assert!(format!("{err:#}").contains("cycle"));
}

#[test]
fn validate_commands_rejects_indirect_cycle() {
    let mut config = Config::default();
    config.commands.insert(
        "a".to_string(),
        CommandSpec::Composite(crate::config::CompositeCommandSpec::new(["b"])),
    );
    config.commands.insert(
        "b".to_string(),
        CommandSpec::Composite(crate::config::CompositeCommandSpec::new(["a"])),
    );
    let err = config.validate_commands(&[]).expect_err("indirect cycle must fail");
    assert!(format!("{err:#}").contains("cycle"));
}

#[test]
fn validate_commands_rejects_depth_violation() {
    use crate::config::{CompositeCommandSpec, MAX_COMPOSITE_DEPTH};
    let mut config = Config::default();
    // Build a strict chain c0 -> c1 -> ... -> cN with N > MAX_COMPOSITE_DEPTH.
    let n = MAX_COMPOSITE_DEPTH + 5;
    for i in 0..n {
        let next = format!("c{}", i + 1);
        config
            .commands
            .insert(format!("c{i}"), CommandSpec::Composite(CompositeCommandSpec::new([next])));
    }
    config.commands.insert(format!("c{n}"), CommandSpec::Exec(exec_spec("echo", &[])));
    let err = config.validate_commands(&[]).expect_err("depth must fail");
    assert!(format!("{err:#}").contains("depth"));
}

#[test]
fn validate_commands_accepts_diamond_dag() {
    use crate::config::CompositeCommandSpec;
    // a -> [b, c]; b -> [d]; c -> [d]: visiting `d` twice is not a cycle.
    let mut config = Config::default();
    config
        .commands
        .insert("a".to_string(), CommandSpec::Composite(CompositeCommandSpec::new(["b", "c"])));
    config
        .commands
        .insert("b".to_string(), CommandSpec::Composite(CompositeCommandSpec::new(["d"])));
    config
        .commands
        .insert("c".to_string(), CommandSpec::Composite(CompositeCommandSpec::new(["d"])));
    config.commands.insert("d".to_string(), make_exec_spec("echo", &[]));
    config.validate_commands(&[]).expect("diamond is not a cycle");
}

/// `Config::resolve_alias` would silently pick whichever duplicate comes first.
#[test]
fn validate_commands_rejects_duplicate_alias_across_commands() {
    let mut config = Config::default();
    let mut a = exec_spec("echo", &["a"]);
    a.aliases = vec!["shared".to_string()];
    let mut b = exec_spec("echo", &["b"]);
    b.aliases = vec!["shared".to_string()];
    config.commands.insert("alpha".to_string(), CommandSpec::Exec(a));
    config.commands.insert("beta".to_string(), CommandSpec::Exec(b));

    let err = config.validate_commands(&[]).expect_err("duplicate alias must fail validation");
    let msg = format!("{err:#}");
    assert!(msg.contains("'shared'"), "missing alias name; got: {msg}");
    assert!(msg.contains("alpha") && msg.contains("beta"), "must name both candidates; got: {msg}");
}

/// Such an alias is dead: the dispatcher matches the literal command name first.
#[test]
fn validate_commands_rejects_alias_colliding_with_command_name() {
    let mut config = Config::default();
    let mut foo = exec_spec("echo", &["foo"]);
    foo.aliases = vec!["build".to_string()];
    config.commands.insert("build".to_string(), CommandSpec::Exec(exec_spec("echo", &["b"])));
    config.commands.insert("foo".to_string(), CommandSpec::Exec(foo));

    let err = config
        .validate_commands(&[])
        .expect_err("alias-vs-command-name collision must fail validation");
    let msg = format!("{err:#}");
    assert!(msg.contains("'build'"), "must name the colliding alias; got: {msg}");
    assert!(msg.contains("foo"), "must name the alias owner; got: {msg}");
}

#[test]
fn validate_commands_rejects_alias_colliding_with_external_command() {
    let mut config = Config::default();
    let mut foo = exec_spec("echo", &["foo"]);
    foo.aliases = vec!["test".to_string()];
    config.commands.insert("foo".to_string(), CommandSpec::Exec(foo));

    let err =
        config.validate_commands(&["test"]).expect_err("alias colliding with external must fail");
    let msg = format!("{err:#}");
    assert!(msg.contains("'test'"), "got: {msg}");
}

/// `walk_composite` must leave `visiting` empty on every exit path, or re-validation reports
/// false cycles.
#[test]
fn walk_composite_clears_visiting_on_unknown_ref_error() {
    use crate::config::CompositeCommandSpec;
    let mut config = Config::default();
    config
        .commands
        .insert("outer".to_string(), CommandSpec::Composite(CompositeCommandSpec::new(["nope"])));
    let mut state = crate::config::root::CompositeWalk::default();
    let known: std::collections::HashSet<&str> =
        config.commands.keys().map(String::as_str).collect();
    let err =
        config.walk_composite("outer", &known, &mut state, 0).expect_err("unknown ref must error");
    assert!(format!("{err:#}").contains("unknown command 'nope'"));
    assert!(state.path_is_empty(), "visiting must be cleared after error; got: {state:?}");
}

#[test]
fn walk_composite_clears_visiting_on_recursive_error() {
    use crate::config::CompositeCommandSpec;
    let mut config = Config::default();
    // The error surfaces from a deeper frame; the outer frame must still clear its entry.
    config
        .commands
        .insert("outer".to_string(), CommandSpec::Composite(CompositeCommandSpec::new(["mid"])));
    config
        .commands
        .insert("mid".to_string(), CommandSpec::Composite(CompositeCommandSpec::new(["nope"])));
    let mut state = crate::config::root::CompositeWalk::default();
    let known: std::collections::HashSet<&str> =
        config.commands.keys().map(String::as_str).collect();
    let err = config
        .walk_composite("outer", &known, &mut state, 0)
        .expect_err("nested unknown ref must error");
    assert!(format!("{err:#}").contains("unknown command 'nope'"));
    assert!(
        state.path_is_empty(),
        "visiting must be cleared even on recursive error; got: {state:?}"
    );
}

#[test]
fn scale_columns_handles_huge_widths_without_wrapping() {
    // Promoted to u32, any u16 width scales without wrapping.
    assert_eq!(scale_columns(80), 72);
    assert_eq!(scale_columns(100), 90);
    assert_eq!(scale_columns(8000), 7200);
    assert_eq!(scale_columns(u16::MAX), 58_981);
}

/// Alias hygiene must hold on the real load path, not only in `validate_commands`.
#[test]
#[serial]
fn load_config_rejects_duplicate_alias_across_commands() {
    let dir = tempfile::tempdir().expect("tempdir");
    // Isolates XDG and clears the resolver cache on entry and drop.
    let _xdg = crate::test_utils::isolate_global_config(&crate::test_utils::canonical_root(&dir));
    let _env = EnvGuard::remove("OPS__OUTPUT__THEME");
    std::fs::write(
        crate::test_utils::canonical_root(&dir).join(".ops.toml"),
        r#"
[commands.build]
program = "cargo"
aliases = ["b"]

[commands.bench]
program = "cargo"
aliases = ["b"]
"#,
    )
    .unwrap();

    let err = crate::config::load_config_at(&crate::test_utils::canonical_root(&dir))
        .expect_err("a duplicate alias must fail the real load path");

    let msg = format!("{err:#}");
    assert!(msg.contains("'b'"), "error must name the alias, got: {msg}");
    assert!(
        msg.contains("build") && msg.contains("bench"),
        "error must name both owners, got: {msg}"
    );
}

#[test]
#[serial]
fn load_config_rejects_alias_shadowing_a_command_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    // Isolates XDG and clears the resolver cache on entry and drop.
    let _xdg = crate::test_utils::isolate_global_config(&crate::test_utils::canonical_root(&dir));
    let _env = EnvGuard::remove("OPS__OUTPUT__THEME");
    std::fs::write(
        crate::test_utils::canonical_root(&dir).join(".ops.toml"),
        r#"
[commands.build]
program = "cargo"

[commands.bench]
program = "cargo"
aliases = ["build"]
"#,
    )
    .unwrap();

    let err = crate::config::load_config_at(&crate::test_utils::canonical_root(&dir))
        .expect_err("an alias shadowing a command name must fail the real load path");

    let msg = format!("{err:#}");
    assert!(
        msg.contains("collides with an existing command name"),
        "error must explain the collision, got: {msg}"
    );
    assert!(msg.contains("build"), "error must name the alias: {msg}");
}

/// Without the `validated` memo, each composite listing the next twice cost 2^30 visits (a `DoS`
/// from repo config). The 5 s budget cannot flake yet fails decisively without the memo.
#[test]
fn validate_commands_doubling_chain_is_not_exponential() {
    use crate::config::CompositeCommandSpec;
    let mut config = Config::default();
    let depth = 30;
    for i in 0..depth {
        let next = format!("c{}", i + 1);
        config.commands.insert(
            format!("c{i}"),
            CommandSpec::Composite(CompositeCommandSpec::new([next.clone(), next])),
        );
    }
    config.commands.insert(format!("c{depth}"), CommandSpec::Exec(exec_spec("true", &[])));

    let started = std::time::Instant::now();
    config.validate_commands(&[]).expect("a doubling chain is a DAG, not a cycle");
    let elapsed = started.elapsed();

    assert!(
        elapsed < Duration::from_secs(5),
        "validation must be linear in the command count, took {elapsed:?}"
    );
}

/// The memo stores each subtree's height and re-checks `depth + height` on a hit; a bare "seen"
/// flag would fail open against the depth limit.
#[test]
fn validate_commands_memo_still_enforces_depth_limit() {
    use crate::config::CompositeCommandSpec;
    let mut config = Config::default();
    // `validate_commands` walks every composite as a root, so the deepest suffixes memoise first.
    let n = MAX_COMPOSITE_DEPTH + 5;
    for i in 0..n {
        config.commands.insert(
            format!("c{i}"),
            CommandSpec::Composite(CompositeCommandSpec::new([format!("c{}", i + 1)])),
        );
    }
    config.commands.insert(format!("c{n}"), CommandSpec::Exec(exec_spec("true", &[])));

    let err = config.validate_commands(&[]).expect_err("an over-deep chain must still be rejected");
    assert!(format!("{err:#}").contains("depth"), "expected a depth-limit error, got: {err:#}");
}

/// Hits the memo directly: re-entering `mid` at [`MAX_COMPOSITE_DEPTH`] with the same
/// [`CompositeWalk`] must be rejected by the `depth + height` re-check.
#[test]
fn walk_composite_memo_hit_rechecks_depth() {
    use crate::config::root::CompositeWalk;
    use crate::config::CompositeCommandSpec;
    let mut config = Config::default();
    // `mid` memoises with height 1, so the re-check has something to add.
    config
        .commands
        .insert("mid".to_string(), CommandSpec::Composite(CompositeCommandSpec::new(["leaf"])));
    config.commands.insert(
        "leaf".to_string(),
        CommandSpec::Composite(CompositeCommandSpec::new(Vec::<String>::new())),
    );
    let known: std::collections::HashSet<&str> = ["mid", "leaf"].into_iter().collect();

    let mut state = CompositeWalk::default();
    let height = config
        .walk_composite("mid", &known, &mut state, 0)
        .expect("a two-node chain validates at depth 0");
    assert_eq!(height, 1, "mid -> leaf is one edge tall");
    assert!(state.path_is_empty(), "the DFS path must unwind fully");

    let err = config
        .walk_composite("mid", &known, &mut state, MAX_COMPOSITE_DEPTH)
        .expect_err("a memoised node re-entered at the limit still overflows it");
    assert!(format!("{err:#}").contains("depth"), "expected a depth-limit error, got: {err:#}");
}

/// An oversized `left_pad` must be a clean load `Err`, not a capacity-overflow panic.
#[test]
#[serial]
fn load_config_rejects_usize_max_left_pad() {
    let err = load_config_with_left_pad(&usize::MAX.to_string());
    assert!(err.contains("left_pad"), "error must name the field, got: {err}");
}

/// The allocation-failure (abort) shape is rejected the same way.
#[test]
#[serial]
fn load_config_rejects_huge_left_pad() {
    let err = load_config_with_left_pad("50000000000");
    assert!(err.contains("left_pad"), "error must name the field, got: {err}");
}

#[test]
#[serial]
fn load_config_accepts_ordinary_left_pad() {
    let dir = tempfile::tempdir().expect("tempdir");
    // Isolates XDG and clears the resolver cache on entry and drop.
    let _xdg = crate::test_utils::isolate_global_config(&crate::test_utils::canonical_root(&dir));
    let _env = EnvGuard::remove("OPS__OUTPUT__THEME");
    std::fs::write(crate::test_utils::canonical_root(&dir).join(".ops.toml"), theme_toml("4"))
        .unwrap();

    let config = crate::config::load_config_at(&crate::test_utils::canonical_root(&dir))
        .expect("an ordinary left_pad must load");
    assert_eq!(config.themes["wide"].left_pad, 4);
}

/// A programmatically-built theme never passes through serde; the message names the theme.
#[test]
fn theme_validate_rejects_out_of_range_left_pad_and_names_the_theme() {
    use crate::config::theme_types::MAX_LEFT_PAD;
    let mut theme = crate::config::theme_types::ThemeConfig::classic();
    theme.left_pad = MAX_LEFT_PAD + 1;

    let err = theme
        .validate("gigantic")
        .expect_err("an out-of-range left_pad must be rejected")
        .to_string();

    assert!(err.contains("gigantic"), "must name the theme, got: {err}");
    assert!(err.contains("left_pad"), "must name the field, got: {err}");
}

/// A `.ops.toml` defining and selecting a theme with the given `left_pad`.
fn theme_toml(left_pad: &str) -> String {
    format!(
        r#"
[output]
theme = "wide"

[themes.wide]
icon_pending = "o"
icon_running = ""
icon_succeeded = "+"
icon_failed = "x"
icon_skipped = "-"
separator_char = "."
step_indent = "  "
running_template = "  {{spinner}}{{msg}} {{elapsed}}"
tick_chars = "|/-\\ "
running_template_overhead = 7
summary_prefix = ""
summary_separator = ""
left_pad = {left_pad}
"#
    )
}

/// Load a `.ops.toml` carrying `left_pad` and return the rendered error chain.
fn load_config_with_left_pad(left_pad: &str) -> String {
    let dir = tempfile::tempdir().expect("tempdir");
    // Isolates XDG and clears the resolver cache on entry and drop.
    let _xdg = crate::test_utils::isolate_global_config(&crate::test_utils::canonical_root(&dir));
    let _env = EnvGuard::remove("OPS__OUTPUT__THEME");
    std::fs::write(crate::test_utils::canonical_root(&dir).join(".ops.toml"), theme_toml(left_pad))
        .unwrap();

    let err = crate::config::load_config_at(&crate::test_utils::canonical_root(&dir))
        .expect_err("an out-of-range left_pad must be a clean Err, not a panic or an abort");
    format!("{err:#}")
}

fn exec_after(names: &[&str]) -> CommandSpec {
    let mut spec = exec_spec("echo", &[]);
    spec.after = names.iter().map(ToString::to_string).collect();
    CommandSpec::Exec(spec)
}

fn config_of(commands: Vec<(&str, CommandSpec)>) -> Config {
    let mut config = Config::empty();
    for (name, spec) in commands {
        config.commands.insert(name.to_string(), spec);
    }
    config
}

#[test]
fn validate_rejects_after_cycles_naming_the_commands() {
    let config = config_of(vec![
        ("free", exec_after(&["a"])),
        ("a", exec_after(&["b"])),
        ("b", exec_after(&["c"])),
        ("c", exec_after(&["a"])),
    ]);
    let msg = config.validate().expect_err("cycle").to_string();
    assert!(msg.contains("a after b after c after a"), "{msg}");
    assert!(!msg.contains("free"), "a step leading into the cycle is not on it: {msg}");
}

#[test]
fn validate_rejects_self_after() {
    let config = config_of(vec![("a", exec_after(&["a"]))]);
    let msg = config.validate().expect_err("cycle").to_string();
    assert!(msg.contains("a after a"), "{msg}");
}

/// A cycle written through an alias is still a cycle.
#[test]
fn validate_rejects_after_cycle_through_an_alias() {
    let mut b = exec_spec("echo", &[]);
    b.aliases = vec!["bee".to_string()];
    b.after = vec!["a".to_string()];
    let config = config_of(vec![("a", exec_after(&["bee"])), ("b", CommandSpec::Exec(b))]);
    assert!(config.validate().is_err());
}

/// Names outside the config may be stack or extension commands; a diamond is not a cycle.
#[test]
fn validate_accepts_after_diamonds_and_external_names() {
    let config = config_of(vec![
        ("a", exec_after(&["b", "c"])),
        ("b", exec_after(&["d"])),
        ("c", exec_after(&["d"])),
        ("d", exec_after(&["from-a-stack"])),
    ]);
    config.validate().expect("no cycle here");
}

/// A long chain must not overflow the stack: the walk is iterative.
#[test]
fn validate_handles_a_long_after_chain() {
    let names: Vec<String> = (0..50_000).map(|i| format!("c{i}")).collect();
    let mut config = Config::empty();
    for pair in names.windows(2) {
        config.commands.insert(pair[0].clone(), exec_after(&[pair[1].as_str()]));
    }
    config.validate().expect("a chain is not a cycle");
}

#[test]
fn validate_rejects_bad_wrap() {
    let mut spec = exec_spec("echo", &[]);
    spec.wrap = vec![String::new()];
    let config = config_of(vec![("x", CommandSpec::Exec(spec))]);
    let msg = config.validate().expect_err("empty head").to_string();
    assert!(msg.contains("wrap[0]"), "{msg}");

    let mut spec = exec_spec("echo", &[]);
    spec.wrap = vec!["./svc.sh".to_string(), "a\nb".to_string()];
    let config = config_of(vec![("x", CommandSpec::Exec(spec))]);
    let msg = config.validate().expect_err("newline").to_string();
    assert!(msg.contains("wrap[1]"), "{msg}");

    let mut spec = exec_spec("echo", &[]);
    spec.wrap = vec!["./svc.sh".to_string(), "${matrix.db}".to_string()];
    let config = config_of(vec![("x", CommandSpec::Exec(spec))]);
    let msg = config.validate().expect_err("matrix").to_string();
    assert!(msg.contains("wrap[1]"), "{msg}");
}

/// A wrapper renders in front, and spawn errors must name what spawned.
#[test]
fn wrap_renders_before_the_wrapped_command() {
    let mut spec = exec_spec("cargo", &["nextest", "run"]);
    spec.wrap = vec!["./svc.sh".to_string(), "--a b".to_string()];
    assert_eq!(spec.display_cmd(), "./svc.sh '--a b' cargo nextest run");
    assert_eq!(spec.spawn_program(), "./svc.sh");
    let argv: Vec<&String> = spec.argv().collect();
    assert_eq!(argv, ["./svc.sh", "--a b", "cargo", "nextest", "run"]);

    let mut no_args = exec_spec("true", &[]);
    assert_eq!(no_args.display_cmd(), "true");
    no_args.wrap = vec!["w".to_string()];
    assert_eq!(no_args.display_cmd(), "w true");
}

/// Group-level `after` and `wrap` have no meaning, so they do not parse.
#[test]
fn composites_reject_after_and_wrap() {
    for field in ["after = [\"a\"]", "wrap = [\"w\"]"] {
        let doc = format!("[commands.g]\ncommands = [\"a\"]\n{field}\n");
        let err = toml::from_str::<Config>(&doc).expect_err("composite field");
        assert!(err.to_string().contains("unknown field"), "{err}");
    }
}
