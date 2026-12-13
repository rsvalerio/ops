use super::*;
use crate::run_cmd::dry_run::run_command_dry_run_to;
use crate::run_cmd::plan::{build_display_map, display_cmd_for, log_step_results};
use crate::test_utils::{exec_spec, TestConfigBuilder};
use std::path::PathBuf;

#[test]
fn display_cmd_for_exec_command() {
    let config = TestConfigBuilder::new().exec("build", "cargo", &["build", "--all"]).build();
    let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
    assert_eq!(display_cmd_for(&runner, "build"), "cargo build --all");
}

#[test]
fn display_cmd_for_unknown_returns_id() {
    let config = ops_core::config::Config::empty();
    let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
    assert_eq!(display_cmd_for(&runner, "missing"), "missing");
}

#[test]
fn display_cmd_for_composite_returns_child_list() {
    let config = TestConfigBuilder::new().composite("verify", &["build", "test"]).build();
    let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
    assert_eq!(display_cmd_for(&runner, "verify"), "build, test");
}

/// The only assertion that the CLI run path emits `PlanStarted` /
/// `StepFinished` / `RunFinished`. `with_temp_config` serialises on `CWD_MUTEX`.
#[tokio::test(flavor = "multi_thread")]
async fn run_command_cli_full_lifecycle() {
    let (_dir, _guard) = crate::test_utils::with_temp_config(
        r#"
[output]
theme = "compact"
columns = 80

[commands.echo_test]
program = "echo"
args = ["integration_test"]
"#,
    );

    let cwd = std::env::current_dir().expect("cwd");
    let config = ops_core::config::load_config().expect("load_config");
    let mut runner = ops_runner::command::CommandRunner::new(config, cwd);
    setup_extensions(&mut runner).expect("setup_extensions");

    let mut events = Vec::new();
    let results =
        runner.run("echo_test", &mut |e| events.push(e)).await.expect("run should succeed");

    assert!(results.iter().all(|r| r.success), "all steps should succeed");
    assert!(
        events.iter().any(|e| matches!(e, ops_runner::command::RunnerEvent::PlanStarted { .. })),
        "should emit PlanStarted"
    );
    assert!(
        events.iter().any(|e| matches!(e, ops_runner::command::RunnerEvent::StepFinished { .. })),
        "should emit StepFinished"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            ops_runner::command::RunnerEvent::RunFinished { success: true, .. }
        )),
        "should emit RunFinished with success"
    );
}

mod run_command_tests {
    use super::*;

    #[test]
    fn run_command_returns_error_for_unknown_command() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.echo_test]
program = "echo"
args = ["test"]
"#,
        );

        let err = run_command(
            std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
            "nonexistent",
            RunOptions::default(),
        )
        .expect_err("run_command should return error for unknown command");
        let msg = format!("{err:#}");
        assert!(msg.contains("nonexistent"), "error chain must name the missing command: {msg}");
    }

    #[test]
    fn run_command_returns_success_for_valid_command() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.echo_test]
program = "echo"
args = ["test"]
"#,
        );

        let result = run_command(
            std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
            "echo_test",
            RunOptions::default(),
        );
        assert!(result.is_ok(), "run_command should not error");
        let exit_code = result.unwrap();
        assert_eq!(exit_code, ExitCode::SUCCESS, "valid command should return SUCCESS");
    }

    #[test]
    fn run_command_returns_failure_for_failing_command() {
        let fail_cmd = if cfg!(windows) {
            r#"program = "cmd"
args = ["/C", "exit", "1"]"#
        } else {
            r#"program = "false"
args = []"#
        };
        let (_dir, _guard) =
            crate::test_utils::with_temp_config(&format!("[commands.fail_cmd]\n{fail_cmd}\n"));

        let result = run_command(
            std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
            "fail_cmd",
            RunOptions::default(),
        );
        assert!(result.is_ok(), "run_command should not error");
        let exit_code = result.unwrap();
        assert_eq!(exit_code, ExitCode::FAILURE, "failing command should return FAILURE");
    }

    #[test]
    fn run_command_returns_error_for_cycle() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.a]
commands = ["b"]

[commands.b]
commands = ["a"]
"#,
        );

        let err = run_command(
            std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
            "a",
            RunOptions::default(),
        )
        .expect_err("run_command should return error for cycle");
        let msg = format!("{err:#}");
        assert!(
            msg.to_ascii_lowercase().contains("cycle"),
            "error chain must identify the dependency cycle: {msg}"
        );
    }
}

mod build_display_map_tests {
    use super::*;

    #[test]
    fn build_display_map_with_config_commands() {
        let config = crate::test_utils::TestConfigBuilder::new()
            .exec("build", "cargo", &["build"])
            .exec("test", "cargo", &["test"])
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let display_map = build_display_map(&runner, &["build".into(), "test".into()]);

        assert_eq!(display_map.get("build"), Some(&"cargo build".to_string()));
        assert_eq!(display_map.get("test"), Some(&"cargo test".to_string()));
    }

    #[test]
    fn build_display_map_with_unknown_command() {
        let config = ops_core::config::Config::empty();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let display_map = build_display_map(&runner, &["unknown".into()]);

        assert_eq!(display_map.get("unknown"), Some(&"unknown".to_string()));
    }

    #[test]
    fn build_display_map_with_composite_command() {
        let config = crate::test_utils::TestConfigBuilder::new()
            .composite("verify", &["build", "test"])
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let display_map = build_display_map(&runner, &["verify".into()]);

        assert_eq!(display_map.get("verify"), Some(&"build, test".to_string()));
    }

    #[test]
    fn display_cmd_for_with_extension_command() {
        let mut runner = ops_runner::command::CommandRunner::new(
            ops_core::config::Config::empty(),
            PathBuf::from("."),
        );
        runner.register_commands(vec![(
            "ext_cmd".into(),
            ops_core::config::CommandSpec::Exec(ops_core::config::ExecCommandSpec::new(
                "echo",
                ["ext"],
            )),
        )]);

        assert_eq!(display_cmd_for(&runner, "ext_cmd"), "echo ext");
    }
}

mod run_external_command_tests {
    use super::*;

    #[test]
    fn run_external_command_empty_args_errors() {
        let args: Vec<OsString> = vec![];
        let result = run_external_command(
            std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
            &args,
            RunOptions::default(),
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("missing command"));
    }

    #[test]
    fn run_external_command_single_command_dry_run() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.echo_test]
program = "echo"
args = ["hello"]
"#,
        );
        let args: Vec<OsString> = vec![OsString::from("echo_test")];
        let result = run_external_command(
            std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
            &args,
            RunOptions { dry_run: true, ..RunOptions::default() },
        );
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn run_external_command_multi_command_dry_run() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.build]
program = "echo"
args = ["build"]

[commands.test]
program = "echo"
args = ["test"]
"#,
        );
        let args: Vec<OsString> = vec![OsString::from("build"), OsString::from("test")];
        let result = run_external_command(
            std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
            &args,
            RunOptions { dry_run: true, ..RunOptions::default() },
        );
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn run_external_command_single_unknown_errors() {
        let (_dir, _guard) = crate::test_utils::with_temp_config("");
        let args: Vec<OsString> = vec![OsString::from("nonexistent")];
        let err = run_external_command(
            std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
            &args,
            RunOptions::default(),
        )
        .expect_err("run_external_command should fail for unknown command");
        let msg = format!("{err:#}");
        assert!(msg.contains("nonexistent"), "error chain must name the missing command: {msg}");
    }
}

mod log_step_results_tests {
    use super::*;
    use crate::test_utils::capture_debug;

    /// Captures tracing events so a dropped or swapped per-step field is caught.
    #[test]
    fn log_step_results_emits_one_debug_event_per_step_with_fields() {
        let results = vec![
            StepResult::success_with_stdout(
                "build",
                std::time::Duration::from_millis(123),
                "hello".to_string(),
            ),
            StepResult::success_with_stdout(
                "test",
                std::time::Duration::from_millis(7),
                "ok".to_string(),
            ),
        ];
        let logs = capture_debug(|| log_step_results(&results));

        assert!(logs.contains("step result"), "got: {logs}");
        assert_eq!(
            logs.matches("step result").count(),
            2,
            "expected one debug event per step result: {logs}"
        );
        assert!(logs.contains("id=build"), "got: {logs}");
        assert!(logs.contains("id=test"), "got: {logs}");
        assert!(logs.contains("duration_ms=123"), "got: {logs}");
        assert!(logs.contains("duration_ms=7"), "got: {logs}");
        assert!(logs.contains("success=true"), "got: {logs}");
        assert!(logs.contains("stdout_len=5"), "got: {logs}");
        assert!(logs.contains("stdout_len=2"), "got: {logs}");
    }

    #[test]
    fn log_step_results_empty_emits_no_events() {
        let logs = capture_debug(|| log_step_results(&[]));
        assert!(
            !logs.contains("step result"),
            "no `step result` event expected for empty slice: {logs}"
        );
    }
}

mod run_command_dry_run_tests {
    use super::*;

    fn build_test_runner() -> ops_runner::command::CommandRunner {
        let config = TestConfigBuilder::new()
            .exec("build", "cargo", &["build", "--all"])
            .exec("test", "cargo", &["test"])
            .command(
                "verify",
                ops_core::config::CommandSpec::Composite(
                    ops_core::config::CompositeCommandSpec::new(["build", "test"]),
                ),
            )
            .build();
        ops_runner::command::CommandRunner::new(config, PathBuf::from("."))
    }

    #[test]
    fn dry_run_returns_success_for_known_command() {
        let runner = build_test_runner();
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "build", &mut buf);
        assert!(result.is_ok(), "dry_run should succeed for known command");
        assert_eq!(result.unwrap(), ExitCode::SUCCESS);
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("program: cargo"),
            "expected resolved program in dry-run output: {output}"
        );
        assert!(
            output.contains("build --all"),
            "expected resolved args in dry-run output: {output}"
        );
    }

    #[test]
    fn dry_run_returns_error_for_unknown_command() {
        let runner = build_test_runner();
        let result = run_command_dry_run(&runner, "nonexistent");
        let err = result.expect_err("dry_run should fail for unknown command");
        let msg = format!("{err:#}");
        assert!(msg.contains("nonexistent"), "error must name the missing command: {msg}");
    }

    #[test]
    fn dry_run_expands_composite_commands() {
        let runner = build_test_runner();
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "verify", &mut buf);
        assert!(result.is_ok());
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Command: verify"), "got: {output}");
        assert!(
            output.contains("Resolved to 2 step(s)"),
            "expected composite to expand into 2 leaves: {output}"
        );
        assert!(output.contains("[1] build"), "expected first leaf labelled `build`: {output}");
        assert!(output.contains("[2] test"), "expected second leaf labelled `test`: {output}");
        assert!(output.contains("program: cargo"), "got: {output}");
    }

    #[test]
    fn dry_run_shows_wrapper_and_after_separately() {
        let mut spec = ops_core::config::ExecCommandSpec::new("cargo", ["nextest", "run"]);
        spec.wrap = vec!["./svc.sh".into(), "--pg".into(), "--".into()];
        spec.after = vec!["build".into()];
        let config = TestConfigBuilder::new()
            .command("next", ops_core::config::CommandSpec::Exec(spec))
            .command(
                "build",
                ops_core::config::CommandSpec::Exec(ops_core::config::ExecCommandSpec::new(
                    "cargo",
                    ["build"],
                )),
            )
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let _ = run_command_dry_run_to(&runner, "next", &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("wrap:    ./svc.sh --pg --\n"), "got: {output}");
        assert!(output.contains("program: cargo\n"), "got: {output}");
        assert!(output.contains("args:    nextest run\n"), "got: {output}");
        assert!(output.contains("after:   build\n"), "got: {output}");
    }

    #[test]
    fn dry_run_lists_every_matrix_cell() {
        let mut spec = ops_core::config::ExecCommandSpec::new(
            "cargo",
            ["doc", "--no-deps", "-p", "${matrix.crate}"],
        );
        let mut matrix = ops_core::config::Matrix::default();
        matrix.axes.insert("crate".into(), vec!["core".into(), "vault".into()]);
        let mut strategy = ops_core::config::Strategy::new(matrix);
        strategy.max_parallel = Some(1);
        spec.strategy = Some(strategy);
        let config = TestConfigBuilder::new()
            .command("doc-default", ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let _ = run_command_dry_run_to(&runner, "doc-default", &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("matrix:  2 cell(s), max_parallel = 1, fail_fast = true"),
            "got: {output}"
        );
        let core = output.find("- doc-default [crate=core]").expect(&output);
        let vault = output.find("- doc-default [crate=vault]").expect(&output);
        assert!(core < vault, "cells in cell order: {output}");
        assert!(output.contains("args:    doc --no-deps -p core"), "{output}");
        assert!(output.contains("args:    doc --no-deps -p vault"), "{output}");
        assert!(!output.contains("${matrix."), "no unexpanded refs: {output}");
    }

    #[test]
    fn dry_run_shows_program_and_args() {
        let config =
            TestConfigBuilder::new().exec("echo_test", "echo", &["hello", "world"]).build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "echo_test", &mut buf);
        assert!(result.is_ok());
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("program: echo"), "got: {output}");
        assert!(output.contains("args:    hello world"), "got: {output}");
    }

    #[test]
    fn dry_run_shows_env_vars() {
        let mut env = std::collections::HashMap::new();
        env.insert("MY_VAR".to_string(), "my_value".to_string());
        let mut spec = ops_core::config::ExecCommandSpec::new("echo", Vec::<String>::new());
        spec.env = env;
        let config = TestConfigBuilder::new()
            .command("with_env", ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "with_env", &mut buf);
        assert!(result.is_ok());
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("env:"), "got: {output}");
        assert!(output.contains("MY_VAR=my_value"), "got: {output}");
    }

    #[test]
    fn dry_run_redacts_sensitive_env_vars() {
        let mut env = std::collections::HashMap::new();
        env.insert("API_KEY".to_string(), "secret123".to_string());
        env.insert("PASSWORD".to_string(), "hunter2".to_string());
        let mut spec = ops_core::config::ExecCommandSpec::new("echo", Vec::<String>::new());
        spec.env = env;
        let config = TestConfigBuilder::new()
            .command("with_secrets", ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "with_secrets", &mut buf);
        assert!(result.is_ok());
        let output = String::from_utf8(buf).unwrap();
        assert!(!output.contains("secret123"), "should not leak secret: {output}");
        assert!(!output.contains("hunter2"), "should not leak password: {output}");
        assert!(output.contains("***REDACTED***"), "should show redaction: {output}");
    }

    /// Values pass the value heuristic, so the redaction comes from the key alone.
    #[test]
    fn dry_run_redacts_on_key_match_when_value_is_innocuous() {
        let mut env = std::collections::HashMap::new();
        env.insert("MY_AUTH_HEADER".to_string(), "ok".to_string());
        env.insert("USER_TOKEN".to_string(), "x".to_string());
        env.insert("DEPLOY_PASSWORD".to_string(), "a".to_string());
        env.insert("APP_API_KEY".to_string(), "z".to_string());
        let mut spec = ops_core::config::ExecCommandSpec::new("echo", Vec::<String>::new());
        spec.env = env;
        let config = TestConfigBuilder::new()
            .command("with_named_secrets", ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "with_named_secrets", &mut buf);
        assert!(result.is_ok());
        let output = String::from_utf8(buf).unwrap();
        for k in ["MY_AUTH_HEADER", "USER_TOKEN", "DEPLOY_PASSWORD", "APP_API_KEY"] {
            assert!(
                output.contains(&format!("{k}=***REDACTED***")),
                "key {k} should be redacted via name match alone, got: {output}"
            );
        }
    }

    #[test]
    fn dry_run_shows_cwd_if_set() {
        let mut spec = exec_spec("echo", &[]);
        spec.cwd = Some(PathBuf::from("/custom/path"));
        let config = TestConfigBuilder::new()
            .command("with_cwd", ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "with_cwd", &mut buf);
        assert!(result.is_ok());
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("cwd:     /custom/path"), "got: {output}");
    }

    #[test]
    fn dry_run_shows_timeout_if_set() {
        let mut spec = exec_spec("echo", &[]);
        spec.timeout_secs = Some(30);
        let config = TestConfigBuilder::new()
            .command("with_timeout", ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "with_timeout", &mut buf);
        assert!(result.is_ok());
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("timeout: 30s"), "got: {output}");
    }

    #[test]
    fn dry_run_no_args_omits_args_line() {
        let config = TestConfigBuilder::new().exec("simple", "echo", &[]).build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let _ = run_command_dry_run_to(&runner, "simple", &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("program: echo"), "got: {output}");
        assert!(!output.contains("args:"), "should omit args line: {output}");
    }

    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn dry_run_surfaces_non_utf8_env_var_in_args() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let key = "OPS_TEST_DRY_RUN_NON_UTF8";
        let bad: OsString = OsString::from_vec(vec![0xff, 0xfe]);
        // RAII, so the var is restored even if an assertion panics.
        let _guard = crate::test_utils::EnvVarGuard::set(key, &bad);

        let config = TestConfigBuilder::new()
            .exec("leaks_env", "echo", &[format!("${key}").as_str()])
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "leaks_env", &mut buf);
        let err = result.expect_err("dry-run must propagate non-UTF-8 env failure");
        let msg = format!("{err:#}");
        assert!(msg.contains(key), "error must name the offending var: {msg}");
    }

    #[cfg(unix)]
    #[test]
    fn dry_run_annotates_non_utf8_cwd() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let bad: OsString = OsString::from_vec(b"/tmp/\xff\xfe".to_vec());
        let mut spec = exec_spec("echo", &[]);
        spec.cwd = Some(PathBuf::from(bad));
        let config = TestConfigBuilder::new()
            .command("non_utf8_cwd", ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let _ = run_command_dry_run_to(&runner, "non_utf8_cwd", &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("(non-UTF-8 path; lossy preview)"), "annotation missing: {output}");
    }

    #[test]
    fn dry_run_escapes_ansi_in_program_args_env_and_cwd() {
        let mut spec = ops_core::config::ExecCommandSpec::new(
            "x\u{1b}[2J\u{1b}[H",
            vec!["arg\u{1b}[31m".to_string()],
        );
        let mut env = std::collections::HashMap::new();
        env.insert("INNOCUOUS".to_string(), "v\u{1b}[2K".to_string());
        spec.env = env;
        spec.cwd = Some(PathBuf::from("/tmp/cwd\u{1b}[2J"));
        let config = TestConfigBuilder::new()
            .command("evil", ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let result = run_command_dry_run_to(&runner, "evil", &mut buf);
        assert!(result.is_ok());
        let output = String::from_utf8(buf).unwrap();
        assert!(
            !output.contains('\u{1b}'),
            "raw ESC byte must not survive in dry-run audit output: {output:?}"
        );
        assert!(output.contains("\\x1b"), "expected escaped \\x1b form in: {output:?}");
    }

    #[test]
    fn dry_run_escapes_ansi_in_command_name_and_id() {
        let name = "evil\u{1b}[2J";
        let spec = ops_core::config::ExecCommandSpec::new("true", Vec::<String>::new());
        let config = TestConfigBuilder::new()
            .command(name, ops_core::config::CommandSpec::Exec(spec))
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, PathBuf::from("."));
        let mut buf = Vec::new();
        let _ = run_command_dry_run_to(&runner, name, &mut buf).expect("dry-run");
        let output = String::from_utf8(buf).unwrap();
        assert!(
            !output.contains('\u{1b}'),
            "raw ESC byte must not survive in dry-run name/id: {output:?}"
        );
        assert!(output.contains("\\x1b"), "expected escaped \\x1b form for name/id in: {output:?}");
    }
}

mod raw_warnings_tests {
    use crate::run_cmd::{emit_raw_warnings, RawFlagConflicts};
    use crate::test_utils::capture_warnings as capture;

    #[test]
    fn raw_with_tap_emits_warning() {
        let logs = capture(|| {
            emit_raw_warnings(RawFlagConflicts { has_tap: true, ..RawFlagConflicts::default() });
        });
        assert!(logs.contains("--tap is ignored under --raw"), "got: {logs}");
    }

    #[test]
    fn raw_with_parallel_emits_warning() {
        let logs = capture(|| {
            emit_raw_warnings(RawFlagConflicts {
                any_parallel: true,
                ..RawFlagConflicts::default()
            });
        });
        assert!(logs.contains("--raw forces sequential execution"), "got: {logs}");
    }

    #[test]
    fn raw_with_both_emits_two_warnings() {
        let logs = capture(|| {
            emit_raw_warnings(RawFlagConflicts {
                any_parallel: true,
                has_tap: true,
                ..RawFlagConflicts::default()
            });
        });
        assert!(logs.contains("--tap is ignored"), "got: {logs}");
        assert!(logs.contains("--raw forces sequential"), "got: {logs}");
    }

    #[test]
    fn raw_clean_emits_nothing() {
        let logs = capture(|| emit_raw_warnings(RawFlagConflicts::default()));
        assert!(logs.is_empty(), "unexpected output: {logs}");
    }

    #[test]
    fn raw_with_junit_emits_warning() {
        let logs = capture(|| {
            emit_raw_warnings(RawFlagConflicts { has_junit: true, ..RawFlagConflicts::default() });
        });
        assert!(logs.contains("--junit is ignored under --raw"), "got: {logs}");
    }

    #[test]
    fn raw_with_verbose_emits_warning() {
        let logs = capture(|| {
            emit_raw_warnings(RawFlagConflicts { verbose: true, ..RawFlagConflicts::default() });
        });
        assert!(logs.contains("--verbose is ignored under --raw"), "got: {logs}");
    }

    #[test]
    fn dry_run_with_verbose_emits_warning() {
        let logs = capture(|| {
            for m in super::dry_run_overrides_messages(false, false, true) {
                tracing::warn!("{m}");
            }
        });
        assert!(logs.contains("--verbose is ignored under --dry-run"), "got: {logs}");
    }

    #[test]
    fn single_command_raw_path_emits_tap_warning_exactly_once() {
        use crate::run_cmd::run_command_raw;
        use crate::test_utils::TestConfigBuilder;

        let config = TestConfigBuilder::new().exec("echo_one", "echo", &["hi"]).build();
        let runner = ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."));
        let logs = capture(|| {
            let _ = run_command_raw(&runner, "echo_one", true, false);
        });
        let tap_warnings = logs.matches("--tap is ignored").count();
        assert_eq!(
            tap_warnings, 1,
            "single-command raw path with --tap must emit the warning exactly once; got: {logs}"
        );
    }
}

mod config_raw_tests {
    use super::*;
    use crate::test_utils::{capture_warnings, TestConfigBuilder};
    use ops_core::config::{CommandSpec, CompositeCommandSpec};

    fn runner_with(config: ops_core::config::Config) -> ops_runner::command::CommandRunner {
        ops_runner::command::CommandRunner::new(config, PathBuf::from("."))
    }

    #[test]
    fn command_tree_is_raw_direct_exec() {
        let mut raw_spec = exec_spec("echo", &["hi"]);
        raw_spec.raw = true;
        let config = TestConfigBuilder::new()
            .command("raw-cmd", CommandSpec::Exec(raw_spec))
            .exec("plain", "echo", &["hi"])
            .build();
        let runner = runner_with(config);
        assert!(command_tree_is_raw(&runner, "raw-cmd"));
        assert!(!command_tree_is_raw(&runner, "plain"));
    }

    #[test]
    fn command_tree_is_raw_nested_child() {
        let mut raw_spec = exec_spec("echo", &["hi"]);
        raw_spec.raw = true;
        let mut config = TestConfigBuilder::new()
            .command("raw-cmd", CommandSpec::Exec(raw_spec))
            .exec("plain", "echo", &["hi"])
            .build();
        config.commands.insert(
            "group".to_string(),
            CommandSpec::Composite(CompositeCommandSpec::new(["plain", "raw-cmd"])),
        );
        let runner = runner_with(config);
        assert!(command_tree_is_raw(&runner, "group"));
    }

    #[test]
    fn command_tree_is_raw_composite_itself() {
        let mut config = TestConfigBuilder::new().exec("plain", "echo", &["hi"]).build();
        let mut group = CompositeCommandSpec::new(["plain"]);
        group.raw = true;
        config.commands.insert("group".to_string(), CommandSpec::Composite(group));
        assert!(command_tree_is_raw(&runner_with(config), "group"));
    }

    #[test]
    fn command_tree_is_raw_handles_cycles_without_panicking() {
        let a = CompositeCommandSpec::new(["b"]);
        let b = CompositeCommandSpec::new(["a"]);
        let mut config = ops_core::config::Config::empty();
        config.commands.insert("a".to_string(), CommandSpec::Composite(a));
        config.commands.insert("b".to_string(), CommandSpec::Composite(b));
        assert!(!command_tree_is_raw(&runner_with(config), "a"));
    }

    #[test]
    fn dry_run_raw_warning_reflects_only_the_cli_flag() {
        let logs = {
            let (_dir, _guard) = crate::test_utils::with_temp_config(
                r#"
[commands.echo_test]
program = "echo"
args = ["test"]
raw = true
"#,
            );
            capture_warnings(|| {
                let _ = run_commands(
                    std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
                    &["echo_test"],
                    RunOptions { dry_run: true, ..RunOptions::default() },
                )
                .expect("dry run should succeed");
            })
        };
        assert!(
            !logs.contains("--raw is ignored under --dry-run"),
            "config raw must not trigger the --raw-flag warning: {logs}"
        );
    }

    #[test]
    fn dry_run_raw_flag_still_warns_on_a_config_raw_command() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.echo_test]
program = "echo"
args = ["test"]
raw = true
"#,
        );
        let logs = capture_warnings(|| {
            let _ = run_commands(
                std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
                &["echo_test"],
                RunOptions { dry_run: true, raw: true, ..RunOptions::default() },
            )
            .expect("dry run should succeed");
        });
        assert!(
            logs.contains("--raw is ignored under --dry-run"),
            "the supplied --raw flag must still warn: {logs}"
        );
    }

    /// Asserted through the `--tap` warning only the raw path emits.
    #[test]
    fn run_commands_config_raw_bypasses_the_display_path() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r#"
[commands.echo_test]
program = "echo"
args = ["test"]
raw = true
"#,
        );
        let logs = capture_warnings(|| {
            let exit = run_commands(
                std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
                &["echo_test"],
                RunOptions { tap: Some(PathBuf::from("tap.log")), ..RunOptions::default() },
            )
            .expect("raw run should succeed");
            assert_eq!(exit, ExitCode::SUCCESS);
        });
        assert!(
            logs.contains("--tap is ignored under --raw"),
            "the config raw flag must route through the raw path: {logs}"
        );
    }
}

mod nested_parallel_detection_tests {
    use crate::run_cmd::composite_tree_has_parallel;
    use crate::test_utils::TestConfigBuilder;
    use ops_core::config::{CommandSpec, CompositeCommandSpec};
    use std::path::PathBuf;

    fn runner_with(config: ops_core::config::Config) -> ops_runner::command::CommandRunner {
        ops_runner::command::CommandRunner::new(config, PathBuf::from("."))
    }

    #[test]
    fn detects_top_level_parallel() {
        let mut comp = CompositeCommandSpec::new(["a", "b"]);
        comp.parallel = true;
        let mut config =
            TestConfigBuilder::new().exec("a", "echo", &["a"]).exec("b", "echo", &["b"]).build();
        config.commands.insert("top".to_string(), CommandSpec::Composite(comp));
        assert!(composite_tree_has_parallel(&runner_with(config), "top"));
    }

    #[test]
    fn detects_nested_parallel() {
        let mut inner = CompositeCommandSpec::new(["a", "b"]);
        inner.parallel = true;
        let outer = CompositeCommandSpec::new(["inner", "tail"]); // sequential
        let mut config = TestConfigBuilder::new()
            .exec("a", "echo", &["a"])
            .exec("b", "echo", &["b"])
            .exec("tail", "echo", &["t"])
            .build();
        config.commands.insert("inner".to_string(), CommandSpec::Composite(inner));
        config.commands.insert("outer".to_string(), CommandSpec::Composite(outer));
        assert!(
            composite_tree_has_parallel(&runner_with(config), "outer"),
            "nested parallel composite should be detected"
        );
    }

    #[test]
    fn no_parallel_returns_false() {
        let outer = CompositeCommandSpec::new(["a", "b"]);
        let mut config =
            TestConfigBuilder::new().exec("a", "echo", &["a"]).exec("b", "echo", &["b"]).build();
        config.commands.insert("outer".to_string(), CommandSpec::Composite(outer));
        assert!(!composite_tree_has_parallel(&runner_with(config), "outer"));
    }

    #[test]
    fn leaf_command_returns_false() {
        let config = TestConfigBuilder::new().exec("a", "echo", &["a"]).build();
        assert!(!composite_tree_has_parallel(&runner_with(config), "a"));
    }

    #[test]
    fn handles_cycles_without_panicking() {
        // Two composites referencing each other — should terminate.
        let a = CompositeCommandSpec::new(["b"]);
        let b = CompositeCommandSpec::new(["a"]);
        let mut config = ops_core::config::Config::empty();
        config.commands.insert("a".to_string(), CommandSpec::Composite(a));
        config.commands.insert("b".to_string(), CommandSpec::Composite(b));
        assert!(!composite_tree_has_parallel(&runner_with(config), "a"));
    }
}

mod name_plan_expansion_tests {
    use crate::run_cmd::plan::plans_for_names;
    use crate::test_utils::TestConfigBuilder;
    use ops_core::config::{CommandSpec, CompositeCommandSpec, Config};
    use ops_runner::command::CommandPlan;
    use std::path::PathBuf;

    fn runner_with(config: Config) -> ops_runner::command::CommandRunner {
        ops_runner::command::CommandRunner::new(config, PathBuf::from("."))
    }

    fn stage(leaf_ids: &[&str], parallel: bool, fail_fast: bool) -> CommandPlan {
        CommandPlan::Stage {
            leaf_ids: leaf_ids.iter().map(|s| ops_core::config::CommandId::from(*s)).collect(),
            parallel,
            fail_fast,
        }
    }

    fn sequence(children: Vec<CommandPlan>, fail_fast: bool) -> CommandPlan {
        CommandPlan::Sequence { children, fail_fast }
    }

    #[test]
    fn nested_parallel_under_sequential_outer_gets_its_own_parallel_stage() {
        let mut inner = CompositeCommandSpec::new(["a", "b"]);
        inner.parallel = true;
        let outer = CompositeCommandSpec::new(["inner"]); // outer.parallel = false
        let mut config =
            TestConfigBuilder::new().exec("a", "echo", &["a"]).exec("b", "echo", &["b"]).build();
        config.commands.insert("inner".to_string(), CommandSpec::Composite(inner));
        config.commands.insert("outer".to_string(), CommandSpec::Composite(outer));

        let plans = plans_for_names(&runner_with(config), &["outer"])
            .expect("a sequential root may contain a parallel group");
        assert_eq!(plans.len(), 1);
        assert_eq!(
            plans[0].plan,
            CommandPlan::Sequence {
                children: vec![stage(&["a", "b"], true, true)],
                fail_fast: true,
            },
            "the parallel child must be its own parallel stage"
        );
        assert!(plans[0].plan.any_parallel(), "the parallel child schedules its own steps");
    }

    #[test]
    fn sequential_group_runs_each_child_as_its_own_stage() {
        let mut par_child = CompositeCommandSpec::new(["p1", "p2"]);
        par_child.parallel = true;
        let seq_child = CompositeCommandSpec::new(["s1", "s2"]); // parallel = false
        let root = CompositeCommandSpec::new(["par_child", "seq_child", "tail"]);
        let mut config = TestConfigBuilder::new()
            .exec("p1", "echo", &["p1"])
            .exec("p2", "echo", &["p2"])
            .exec("s1", "echo", &["s1"])
            .exec("s2", "echo", &["s2"])
            .exec("tail", "echo", &["tail"])
            .build();
        for (name, spec) in [("par_child", par_child), ("seq_child", seq_child), ("root", root)] {
            config.commands.insert(name.to_string(), CommandSpec::Composite(spec));
        }

        let plans = plans_for_names(&runner_with(config), &["root"]).expect("root must expand");
        assert_eq!(
            plans[0].plan,
            sequence(
                vec![
                    stage(&["p1", "p2"], true, true),
                    sequence(vec![stage(&["s1"], false, true), stage(&["s2"], false, true)], true,),
                    stage(&["tail"], false, true),
                ],
                true,
            ),
            "each entry keeps its own schedule, in declaration order"
        );
    }

    #[test]
    fn sequential_group_matches_naming_its_children() {
        let mut par_child = CompositeCommandSpec::new(["p1", "p2"]);
        par_child.parallel = true;
        let seq_child = CompositeCommandSpec::new(["s1"]);
        let root = CompositeCommandSpec::new(["par_child", "seq_child"]);
        let mut config = TestConfigBuilder::new()
            .exec("p1", "echo", &["p1"])
            .exec("p2", "echo", &["p2"])
            .exec("s1", "echo", &["s1"])
            .build();
        for (name, spec) in [("par_child", par_child), ("seq_child", seq_child), ("root", root)] {
            config.commands.insert(name.to_string(), CommandSpec::Composite(spec));
        }
        let runner = runner_with(config);

        let grouped = plans_for_names(&runner, &["root"]).expect("root must expand");
        let named =
            plans_for_names(&runner, &["par_child", "seq_child"]).expect("children must expand");

        let child_trees: Vec<CommandPlan> = named.iter().map(|p| p.plan.clone()).collect();
        assert_eq!(
            grouped[0].plan,
            CommandPlan::Sequence { children: child_trees, fail_fast: true },
            "`ops root` must schedule exactly what `ops par_child seq_child` does"
        );
        // The flattened leaf order — what runs — is identical either way.
        assert_eq!(
            grouped[0].plan.leaf_ids(),
            named.iter().flat_map(|p| p.plan.leaf_ids()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn nested_fail_fast_false_under_sequential_outer_is_allowed() {
        let mut inner = CompositeCommandSpec::new(["a"]);
        inner.fail_fast = false;
        let outer = CompositeCommandSpec::new(["inner"]); // fail_fast defaults true
        let mut config = TestConfigBuilder::new().exec("a", "echo", &["a"]).build();
        config.commands.insert("inner".to_string(), CommandSpec::Composite(inner));
        config.commands.insert("outer".to_string(), CommandSpec::Composite(outer));

        let plans = plans_for_names(&runner_with(config), &["outer"])
            .expect("a sequential root may contain a fail_fast = false group");
        assert!(
            !plans[0].plan.effective_fail_fast(),
            "a single fail_fast = false makes the tree's effective value false"
        );
    }

    #[test]
    fn fail_fast_disagreement_inside_parallel_stage_is_rejected() {
        let mut inner = CompositeCommandSpec::new(["a"]);
        inner.parallel = true;
        inner.fail_fast = false;
        let mut outer = CompositeCommandSpec::new(["inner"]);
        outer.parallel = true; // outer.fail_fast defaults true
        let mut config = TestConfigBuilder::new().exec("a", "echo", &["a"]).build();
        config.commands.insert("inner".to_string(), CommandSpec::Composite(inner));
        config.commands.insert("outer".to_string(), CommandSpec::Composite(outer));

        let err = plans_for_names(&runner_with(config), &["outer"])
            .expect_err("conflicting `fail_fast` inside one stage must be rejected");
        let msg = err.to_string();
        assert!(
            msg.contains("conflicting `fail_fast`"),
            "error must name the conflicting flag, got: {msg}"
        );
    }

    #[test]
    fn nested_composites_that_agree_expand() {
        let mut inner = CompositeCommandSpec::new(["a", "b"]);
        inner.parallel = true;
        let mut outer = CompositeCommandSpec::new(["inner"]);
        outer.parallel = true;
        let mut config =
            TestConfigBuilder::new().exec("a", "echo", &["a"]).exec("b", "echo", &["b"]).build();
        config.commands.insert("inner".to_string(), CommandSpec::Composite(inner));
        config.commands.insert("outer".to_string(), CommandSpec::Composite(outer));

        let plans = plans_for_names(&runner_with(config), &["outer"])
            .expect("agreeing composites must expand");
        assert_eq!(
            plans[0].plan,
            stage(&["a", "b"], true, true),
            "a parallel root flattens its whole subtree into one parallel stage"
        );
    }

    #[test]
    fn independent_roots_keep_their_own_flags() {
        let mut par = CompositeCommandSpec::new(["b"]);
        par.parallel = true;
        let seq = CompositeCommandSpec::new(["a"]); // parallel = false
        let mut config =
            TestConfigBuilder::new().exec("a", "echo", &["a"]).exec("b", "echo", &["b"]).build();
        config.commands.insert("seq".to_string(), CommandSpec::Composite(seq));
        config.commands.insert("par".to_string(), CommandSpec::Composite(par));

        let plans = plans_for_names(&runner_with(config), &["seq", "par"])
            .expect("independent roots must not trip the intra-stage agreement check");
        assert_eq!(plans.len(), 2, "one plan per named command");
        assert_eq!(
            plans[0].plan,
            sequence(vec![stage(&["a"], false, true)], true),
            "name order is preserved; the sequential name keeps its own scheduling"
        );
        assert_eq!(
            plans[1].plan,
            stage(&["b"], true, true),
            "the parallel name keeps its own scheduling"
        );
    }

    #[test]
    fn empty_names_are_rejected() {
        let config = TestConfigBuilder::new().exec("a", "echo", &["a"]).build();
        let err = plans_for_names(&runner_with(config), &[]).unwrap_err();
        let msg = format!("{err}");
        assert!(
            msg.contains("empty names slice"),
            "error must name the empty-slice contract, got: {msg}"
        );
    }
}

/// Asserts on the `RunnerEvent` start/finish ordering; sleeps widen the
/// margins so scheduling, not timing, decides the order.
mod run_name_plans_tests {
    use super::*;
    use crate::run_cmd::plan::plans_for_names;
    use ops_core::config::{CommandSpec, CompositeCommandSpec};

    fn is_started(e: &ops_runner::command::RunnerEvent, id: &str) -> bool {
        matches!(e, ops_runner::command::RunnerEvent::StepStarted { id: i, .. } if i.as_str() == id)
    }

    fn is_terminal(e: &ops_runner::command::RunnerEvent, id: &str) -> bool {
        matches!(
            e,
            ops_runner::command::RunnerEvent::StepFinished { id: i, .. }
                | ops_runner::command::RunnerEvent::StepFailed { id: i, .. }
                | ops_runner::command::RunnerEvent::StepSkipped { id: i, .. }
            if i.as_str() == id
        )
    }

    fn first_matching<F>(events: &[ops_runner::command::RunnerEvent], f: F) -> usize
    where
        F: Fn(&ops_runner::command::RunnerEvent) -> bool,
    {
        events
            .iter()
            .position(f)
            .unwrap_or_else(|| panic!("expected event not found in {events:?}"))
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn parallel_name_then_sequential_name_runs_one_after_another() {
        let mut config = TestConfigBuilder::new()
            .exec("p_slow", "sh", &["-c", "sleep 0.3"])
            .exec("p_quick", "echo", &["par"])
            .exec("s_slow", "sh", &["-c", "sleep 0.3"])
            .exec("s_quick", "echo", &["seq"])
            .build();
        let mut par = CompositeCommandSpec::new(["p_slow", "p_quick"]);
        par.parallel = true;
        let seq = CompositeCommandSpec::new(["s_slow", "s_quick"]); // parallel = false
        config.commands.insert("par".to_string(), CommandSpec::Composite(par));
        config.commands.insert("seq".to_string(), CommandSpec::Composite(seq));
        let runner = ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."));

        let plans = plans_for_names(&runner, &["par", "seq"]).expect("both names must expand");
        let mut events = Vec::new();
        let results = run_name_plans(&runner, &plans, false, &mut |e| events.push(e)).await;

        assert_eq!(results.len(), 4, "the single result set covers every step of both names");

        assert!(
            first_matching(&events, |e| is_started(e, "p_quick"))
                < first_matching(&events, |e| is_terminal(e, "p_slow")),
            "the parallel name's steps overlap: {events:?}"
        );
        for id in ["p_slow", "p_quick"] {
            assert!(
                first_matching(&events, |e| is_terminal(e, id))
                    < first_matching(&events, |e| is_started(e, "s_slow")),
                "named commands must run one after another: {events:?}"
            );
        }
        assert!(
            first_matching(&events, |e| is_terminal(e, "s_slow"))
                < first_matching(&events, |e| is_started(e, "s_quick")),
            "the sequential name's steps must not overlap: {events:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn named_sequence_emits_one_outer_lifecycle_for_all_plans() {
        let config = TestConfigBuilder::new()
            .exec("first", "echo", &["first"])
            .exec("second", "echo", &["second"])
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."));

        let plans = plans_for_names(&runner, &["first", "second"]).expect("both names must expand");
        let mut events = Vec::new();
        run_named_sequence_lifecycle(&runner, &plans, &mut |e| events.push(e)).await;

        let started = events
            .iter()
            .filter(|e| matches!(e, ops_runner::command::RunnerEvent::PlanStarted { .. }))
            .count();
        let finished = events
            .iter()
            .filter(|e| matches!(e, ops_runner::command::RunnerEvent::RunFinished { .. }))
            .count();
        assert_eq!(started, 1, "one outer PlanStarted for the whole sequence: {events:?}");
        assert_eq!(finished, 1, "one outer RunFinished for the whole sequence: {events:?}");

        match &events[0] {
            ops_runner::command::RunnerEvent::PlanStarted { command_ids } => {
                assert_eq!(
                    command_ids.len(),
                    plans.iter().map(|p| p.plan.leaf_ids().len()).sum::<usize>(),
                    "the outer PlanStarted names every leaf of every plan: {events:?}"
                );
            }
            other => panic!("the sequence must open with the outer PlanStarted: {other:?}"),
        }
        assert!(
            matches!(
                events.last(),
                Some(ops_runner::command::RunnerEvent::RunFinished { success: true, .. })
            ),
            "the sequence must close with one aggregate-success RunFinished: {events:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn failing_command_under_fail_fast_stops_the_names_after_it() {
        let config = TestConfigBuilder::new()
            .exec("boom", "false", &[])
            .exec("after", "echo", &["after"])
            .build();
        let runner = ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."));

        let plans = plans_for_names(&runner, &["boom", "after"]).expect("both names must expand");
        assert!(plans[0].plan.effective_fail_fast(), "fail_fast defaults to true");
        let mut events = Vec::new();
        let results = run_name_plans(&runner, &plans, false, &mut |e| events.push(e)).await;

        assert!(
            events.iter().any(|e| is_started(e, "boom")),
            "the failing command ran: {events:?}"
        );
        assert!(
            !events.iter().any(|e| is_started(e, "after")),
            "fail_fast must stop the commands named after a failing one: {events:?}"
        );
        assert_eq!(results.len(), 1);
        assert!(!results[0].success, "the failing step is reported failed");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn failing_fail_fast_false_name_lets_the_next_name_run() {
        let mut config = TestConfigBuilder::new()
            .exec("boom", "false", &[])
            .exec("after", "echo", &["after"])
            .build();
        let mut lenient = CompositeCommandSpec::new(["boom"]);
        lenient.fail_fast = false;
        config.commands.insert("lenient".to_string(), CommandSpec::Composite(lenient));
        let runner = ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."));

        let plans =
            plans_for_names(&runner, &["lenient", "after"]).expect("both names must expand");
        assert!(!plans[0].plan.effective_fail_fast());
        let mut events = Vec::new();
        let results = run_name_plans(&runner, &plans, false, &mut |e| events.push(e)).await;

        assert!(
            events.iter().any(|e| is_started(e, "after")),
            "a fail_fast = false name must not stop the sequence: {events:?}"
        );
        assert_eq!(results.len(), 2);
        assert!(!results[0].success);
        assert!(results[1].success);
    }

    #[test]
    fn run_commands_two_names_summarise_across_every_step() {
        // `CwdGuard` is not reentrant: scope each scenario so the first guard drops
        // before the next `with_temp_config`.
        {
            let (_dir, _guard) = crate::test_utils::with_temp_config(
                r#"
[commands.first]
program = "echo"
args = ["first"]

[commands.second]
program = "echo"
args = ["second"]
"#,
            );

            let exit = run_commands(
                std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
                &["first", "second"],
                RunOptions::default(),
            )
            .expect("both names run");
            assert_eq!(exit, ExitCode::SUCCESS, "two passing names succeed");
        }
        {
            let (_dir, _guard) = crate::test_utils::with_temp_config(
                r#"
[commands.ok]
program = "echo"
args = ["ok"]

[commands.bad]
program = "false"
args = []
"#,
            );
            let exit = run_commands(
                std::sync::Arc::new(ops_core::config::load_config_or_default("test")),
                &["ok", "bad"],
                RunOptions::default(),
            )
            .expect("both names run");
            assert_eq!(exit, ExitCode::FAILURE, "a failing name fails the whole invocation");
        }
    }
}

mod staged_scheduling_tests {
    use super::*;
    use crate::run_cmd::plan::plans_for_names;
    use ops_core::config::{CommandSpec, CompositeCommandSpec};

    fn is_started(e: &ops_runner::command::RunnerEvent, id: &str) -> bool {
        matches!(e, ops_runner::command::RunnerEvent::StepStarted { id: i, .. } if i.as_str() == id)
    }

    fn is_terminal(e: &ops_runner::command::RunnerEvent, id: &str) -> bool {
        matches!(
            e,
            ops_runner::command::RunnerEvent::StepFinished { id: i, .. }
                | ops_runner::command::RunnerEvent::StepFailed { id: i, .. }
                | ops_runner::command::RunnerEvent::StepSkipped { id: i, .. }
            if i.as_str() == id
        )
    }

    fn first_matching<F>(events: &[ops_runner::command::RunnerEvent], f: F) -> usize
    where
        F: Fn(&ops_runner::command::RunnerEvent) -> bool,
    {
        events
            .iter()
            .position(f)
            .unwrap_or_else(|| panic!("expected event not found in {events:?}"))
    }

    /// `root = ["grp", "tail"]` with a parallel `grp`.
    fn seq_root_with_parallel_child() -> ops_runner::command::CommandRunner {
        let mut config = TestConfigBuilder::new()
            .exec("g_slow", "sh", &["-c", "sleep 0.3"])
            .exec("g_quick", "echo", &["grp"])
            .exec("tail", "echo", &["tail"])
            .build();
        let mut grp = CompositeCommandSpec::new(["g_slow", "g_quick"]);
        grp.parallel = true;
        let root = CompositeCommandSpec::new(["grp", "tail"]); // parallel = false
        config.commands.insert("grp".to_string(), CommandSpec::Composite(grp));
        config.commands.insert("root".to_string(), CommandSpec::Composite(root));
        ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."))
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn parallel_child_under_sequential_root_keeps_its_staged_schedule() {
        let runner = seq_root_with_parallel_child();
        let plans = plans_for_names(&runner, &["root"]).expect("root must expand");
        let mut events = Vec::new();
        let results = run_name_plans(&runner, &plans, false, &mut |e| events.push(e)).await;

        assert_eq!(results.len(), 3, "every step of every entry runs");
        assert!(
            first_matching(&events, |e| is_started(e, "g_quick"))
                < first_matching(&events, |e| is_terminal(e, "g_slow")),
            "the parallel child's steps must overlap: {events:?}"
        );
        for id in ["g_slow", "g_quick"] {
            assert!(
                first_matching(&events, |e| is_terminal(e, id))
                    < first_matching(&events, |e| is_started(e, "tail")),
                "sequential entries must not overlap: {events:?}"
            );
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn failing_child_group_stops_later_entries_under_fail_fast() {
        let mut config = TestConfigBuilder::new()
            .exec("boom", "false", &[])
            .exec("after", "echo", &["after"])
            .build();
        let boom_grp = CompositeCommandSpec::new(["boom"]); // fail_fast defaults true
        let root = CompositeCommandSpec::new(["boom_grp", "after"]);
        config.commands.insert("boom_grp".to_string(), CommandSpec::Composite(boom_grp));
        config.commands.insert("root".to_string(), CommandSpec::Composite(root));
        let runner = ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."));

        let plans = plans_for_names(&runner, &["root"]).expect("root must expand");
        let mut events = Vec::new();
        let results = run_name_plans(&runner, &plans, false, &mut |e| events.push(e)).await;

        assert!(events.iter().any(|e| is_started(e, "boom")), "the failing entry ran: {events:?}");
        assert!(
            !events.iter().any(|e| is_started(e, "after")),
            "fail_fast must stop the entries after a failing one: {events:?}"
        );
        assert_eq!(results.len(), 1);
        assert!(!results[0].success);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fail_fast_false_root_runs_every_entry() {
        let mut config = TestConfigBuilder::new()
            .exec("boom", "false", &[])
            .exec("after", "echo", &["after"])
            .build();
        let mut root = CompositeCommandSpec::new(["boom", "after"]);
        root.fail_fast = false;
        config.commands.insert("root".to_string(), CommandSpec::Composite(root));
        let runner = ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."));

        let plans = plans_for_names(&runner, &["root"]).expect("root must expand");
        let mut events = Vec::new();
        let results = run_name_plans(&runner, &plans, false, &mut |e| events.push(e)).await;

        assert!(
            events.iter().any(|e| is_started(e, "after")),
            "a fail_fast = false group must run every entry: {events:?}"
        );
        assert_eq!(results.len(), 2);
        assert!(!results[0].success);
        assert!(results[1].success);
    }

    /// The failing entry is a plain exec: a failure inside the parallel group
    /// would make the result set timing-dependent.
    #[tokio::test(flavor = "multi_thread")]
    async fn sequential_group_runs_what_naming_its_entries_runs() {
        let make_runner = || {
            let mut config = TestConfigBuilder::new()
                .exec("a", "echo", &["a"])
                .exec("b", "echo", &["b"])
                .exec("boom", "false", &[])
                .exec("c", "echo", &["c"])
                .build();
            let mut grp = CompositeCommandSpec::new(["a", "b"]);
            grp.parallel = true;
            let root = CompositeCommandSpec::new(["grp", "boom", "c"]);
            config.commands.insert("grp".to_string(), CommandSpec::Composite(grp));
            config.commands.insert("root".to_string(), CommandSpec::Composite(root));
            ops_runner::command::CommandRunner::new(config, std::path::PathBuf::from("."))
        };

        let grouped_runner = make_runner();
        let grouped_plans = plans_for_names(&grouped_runner, &["root"]).expect("root must expand");
        let grouped = run_name_plans(&grouped_runner, &grouped_plans, false, &mut |_| {}).await;

        let named_runner = make_runner();
        let named_plans = plans_for_names(&named_runner, &["grp", "boom", "c"])
            .expect("the entries must expand on their own");
        let named = run_name_plans(&named_runner, &named_plans, false, &mut |_| {}).await;

        // Parallel steps finish in any order, so compare the step set and outcomes.
        let outline = |rs: &Vec<StepResult>| {
            let mut pairs: Vec<(String, bool)> =
                rs.iter().map(|r| (r.id.to_string(), r.success)).collect();
            pairs.sort_unstable();
            pairs
        };
        assert_eq!(outline(&grouped), outline(&named), "same steps with the same outcomes");
        assert!(
            !grouped.iter().any(|r| r.id.as_str() == "c"),
            "fail-fast stops the entries after the failing one: {:?}",
            outline(&grouped)
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sequential_group_gets_one_lifecycle() {
        let runner = seq_root_with_parallel_child();
        let plans = plans_for_names(&runner, &["root"]).expect("root must expand");
        let mut events = Vec::new();
        run_named_sequence_lifecycle(&runner, &plans, &mut |e| events.push(e)).await;

        let started = events
            .iter()
            .filter(|e| matches!(e, ops_runner::command::RunnerEvent::PlanStarted { .. }))
            .count();
        let finished = events
            .iter()
            .filter(|e| matches!(e, ops_runner::command::RunnerEvent::RunFinished { .. }))
            .count();
        assert_eq!(started, 1, "one outer PlanStarted: {events:?}");
        assert_eq!(finished, 1, "one outer RunFinished: {events:?}");
        match &events[0] {
            ops_runner::command::RunnerEvent::PlanStarted { command_ids } => {
                assert_eq!(
                    command_ids.len(),
                    3,
                    "the outer PlanStarted names every leaf of every stage: {events:?}"
                );
            }
            other => panic!("the sequence must open with the outer PlanStarted: {other:?}"),
        }
    }
}

mod dry_run_override_warnings_tests {
    #[test]
    fn dry_run_overrides_messages_emits_for_raw() {
        let msgs = super::super::dry_run_overrides_messages(true, false, false);
        assert_eq!(msgs.len(), 1, "raw alone must produce exactly one message");
        assert!(
            msgs[0].contains("--raw is ignored under --dry-run"),
            "raw override message missing: got {msgs:?}"
        );
    }

    #[test]
    fn dry_run_overrides_messages_emits_for_tap() {
        let msgs = super::super::dry_run_overrides_messages(false, true, false);
        assert_eq!(msgs.len(), 1, "tap alone must produce exactly one message");
        assert!(
            msgs[0].contains("--tap is ignored under --dry-run"),
            "tap override message missing: got {msgs:?}"
        );
    }

    #[test]
    fn dry_run_overrides_messages_emits_for_both() {
        let msgs = super::super::dry_run_overrides_messages(true, true, false);
        assert_eq!(msgs.len(), 2, "both flags must produce both messages");
        assert!(msgs.iter().any(|m| m.contains("--raw is ignored")));
        assert!(msgs.iter().any(|m| m.contains("--tap is ignored")));
    }

    #[test]
    fn dry_run_overrides_messages_silent_when_no_conflict() {
        let msgs = super::super::dry_run_overrides_messages(false, false, false);
        assert!(msgs.is_empty(), "no override flags must not emit any message: got {msgs:?}");
    }

    #[test]
    fn dry_run_overrides_messages_emits_for_verbose() {
        let msgs = super::super::dry_run_overrides_messages(false, false, true);
        assert_eq!(msgs.len(), 1, "verbose alone must produce exactly one message");
        assert!(
            msgs[0].contains("--verbose is ignored under --dry-run"),
            "verbose override message missing: got {msgs:?}"
        );
    }
}

mod signal_shutdown_tests {
    use crate::run_cmd::{run_until_signal, PlanOutcome};
    #[cfg(unix)]
    use crate::run_cmd::{SIGINT_SIGNO, SIGTERM_SIGNO};
    use crate::shell_exit_code_for_signal;

    #[cfg(unix)]
    #[test]
    fn signal_exit_codes_follow_the_128_plus_signo_convention() {
        assert_eq!(shell_exit_code_for_signal(SIGINT_SIGNO), crate::SIGINT_EXIT);
        assert_eq!(shell_exit_code_for_signal(SIGINT_SIGNO), 130);
        assert_eq!(shell_exit_code_for_signal(SIGTERM_SIGNO), 143);
    }

    #[test]
    #[serial_test::serial]
    fn plan_completes_normally_when_no_signal_arrives() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let outcome = rt.block_on(run_until_signal(async { 7_u32 }));
        assert!(matches!(outcome, PlanOutcome::Completed(7)));
    }

    /// One test on purpose: the `SIG_DFL` reset it asserts is process-global and
    /// tokio will not reinstall a handler, so a second signalling test would kill an
    /// in-process `cargo test` binary. `#[serial]`: the signal hits the whole process.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn sigterm_interrupts_the_plan_and_restores_default_dispositions() {
        fn disposition(signo: i32) -> libc::sighandler_t {
            let mut current = std::mem::MaybeUninit::<libc::sigaction>::uninit();
            // SAFETY: a null `act` makes `sigaction` a pure query; `oldact` points at
            // aligned, writable storage owned by this frame.
            let rc = unsafe { libc::sigaction(signo, std::ptr::null(), current.as_mut_ptr()) };
            assert_eq!(rc, 0, "sigaction query failed for signal {signo}");
            // SAFETY: `sigaction` returned 0, so `current` is initialised.
            unsafe { current.assume_init() }.sa_sigaction
        }

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let outcome = rt.block_on(run_until_signal(async {
            // Raised inside the plan: `run_until_signal` installs both handlers before its
            // first poll, so there is no installation race.
            //
            // SAFETY: `kill` on our own pid with a valid signal touches no memory.
            unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
            std::future::pending::<()>().await;
        }));
        match outcome {
            PlanOutcome::Interrupted(signo) => {
                assert_eq!(signo, SIGTERM_SIGNO);
                assert_eq!(shell_exit_code_for_signal(signo), 143);
            }
            PlanOutcome::Completed(()) => panic!("the plan future can only end via the signal"),
        }

        for signo in [libc::SIGINT, libc::SIGTERM] {
            assert_eq!(
                disposition(signo),
                libc::SIG_DFL,
                "signal {signo} must be back on SIG_DFL after the shutdown path, \
                 otherwise a second Ctrl-C cannot escape a wedged teardown"
            );
        }
    }
}
