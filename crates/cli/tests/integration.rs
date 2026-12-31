//! Integration tests for ops CLI, spawning the real binary.

// Test scaffolding: a panic on a broken fixture is the desired failure mode.
#![allow(clippy::expect_used)]
// `{spinner}` etc. in the theme fixtures are `indicatif` placeholders.
#![allow(clippy::literal_string_with_formatting_args)]

use assert_cmd::Command;
use predicates::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tempfile::TempDir;

#[test]
fn cli_config_check_names_the_rejected_field_and_the_minimum() {
    with_ops_toml(
        "[commands.a]\nprogram = \"x\"\n[commands.b]\nclone = \"a\"\nargs = [\"z\"]\n",
        |dir| {
            ops()
                .current_dir(dir)
                .args(["config", "check", "--as", "0.85.1"])
                .assert()
                .failure()
                .stdout(predicate::str::contains("commands.b.args (beside clone) needs ops 0.86.0"))
                .stdout(predicate::str::contains("Minimum ops version for this config: 0.86.0"));
        },
    );
}

#[test]
fn cli_config_check_refuses_a_version_that_names_no_release() {
    with_ops_toml("", |dir| {
        ops()
            .current_dir(dir)
            .args(["config", "check", "--as", "latest"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("not a release version"));
    });
}

/// The exit codes tell a refused message from a broken config and from a git failure.
#[test]
fn cli_lint_commits_exit_codes() {
    with_ops_toml("[bump.types]\ndoc = \"Docs\"\n", |dir| {
        let lint = |args: &[&str]| ops().current_dir(dir).arg("lint-commits").args(args).assert();
        lint(&["--message", "doc: x"]).code(0);
        lint(&["--message", "--json"]).code(2);
        lint(&["--message=-x"]).code(1).stdout(predicate::str::contains("no type: -x"));
        lint(&["--message", "feat: x", "HEAD"]).code(2);
        lint(&["HEAD"]).code(3);
        lint(&["--file", "missing"]).code(3);
    });
    with_ops_toml("[bump]\nnot_a_key = 1\n", |dir| {
        ops()
            .current_dir(dir)
            .args(["lint-commits", "--message", "feat: x"])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("not_a_key"));
    });
}

/// A refusal is told apart from a git failure.
#[test]
fn cli_bump_exit_codes() {
    with_ops_toml("", |dir| {
        let bump = |args: &[&str]| ops().current_dir(dir).arg("bump").args(args).assert();
        ops()
            .current_dir(dir)
            .args(["bump", "--github-output"])
            .env_remove("GITHUB_OUTPUT")
            .assert()
            .code(2)
            .stderr(predicate::str::contains("$GITHUB_OUTPUT"));
        bump(&[]).code(3);
        bump(&["--dry-run", "--version", "v1"])
            .code(2)
            .stderr(predicate::str::contains("plain x.y.z"));
        bump(&["--dry-run"]).code(3);
    });
}

fn with_ops_toml(content: &str, f: impl FnOnce(&Path)) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join(".ops.toml"), content).expect("write .ops.toml");
    f(dir.path());
}

fn temp_dir() -> TempDir {
    tempfile::tempdir().expect("tempdir")
}

fn write_ops_toml(dir: &Path, content: &str) {
    std::fs::write(dir.join(".ops.toml"), content).expect("write .ops.toml");
}

fn read_ops_toml(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(".ops.toml")).expect("read .ops.toml")
}

// HOME / XDG_CONFIG_HOME point at a process-wide empty dir so a developer's
// user config cannot leak into tests.
fn isolated_home() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let dir = tempfile::Builder::new()
            .prefix("ops-isolated-home-")
            .tempdir()
            .expect("isolated home tempdir");
        // Leaked on purpose: lives as long as the test binary.
        dir.keep()
    })
}

// Every test that spawns `ops` goes through this, so results match CI
// regardless of the developer's environment.
#[allow(deprecated)]
fn ops() -> Command {
    let mut cmd = Command::cargo_bin("ops").expect("ops binary");
    let home = isolated_home();
    cmd.env("HOME", home);
    cmd.env("XDG_CONFIG_HOME", home);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("OPS_") {
            cmd.env_remove(key);
        }
    }
    cmd
}

#[test]
fn cli_version() {
    ops().arg("--version").assert().success().stdout(predicate::str::contains("ops")).stdout(
        predicate::function(|s: &str| s.contains("ops") && s.chars().any(|c| c.is_ascii_digit())),
    );
}

#[test]
fn cli_help() {
    ops()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Batteries-included"))
        .stdout(predicate::str::contains("Usage:"))
        .stdout(predicate::str::contains("Commands:"));
}

#[test]
fn cli_init_creates_ops_toml() {
    let dir = temp_dir();
    ops().arg("init").current_dir(dir.path()).assert().success();

    assert!(dir.path().join(".ops.toml").exists());
}

/// Without `--force` the template is kept, but `[backlog]` is still inserted
/// and the tasks tree created.
#[test]
fn cli_init_no_overwrite_without_force() {
    let dir = temp_dir();
    write_ops_toml(dir.path(), "[output]\ntheme = \"compact\"\n");

    ops().arg("init").current_dir(dir.path()).assert().success();

    let content = read_ops_toml(dir.path());
    assert!(
        content.starts_with("[output]\ntheme = \"compact\"\n"),
        "existing settings must survive: {content}"
    );
    assert!(content.contains("[backlog]"), "backlog is bootstrapped");
    assert!(dir.path().join(".backlog/tasks").is_dir());
}

/// A malformed `.ops.toml` is left untouched but does not abort `ops init`;
/// the tasks tree is still created.
#[test]
fn cli_init_over_malformed_ops_toml_still_creates_the_backlog_tree() {
    let dir = temp_dir();
    write_ops_toml(dir.path(), "not [ valid toml");

    ops()
        .arg("init")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("warning: backlog config left untouched"))
        .stdout(predicate::str::contains("Created .backlog/tasks/"));

    assert_eq!(read_ops_toml(dir.path()), "not [ valid toml");
    assert!(dir.path().join(".backlog/tasks").is_dir());
}

#[test]
fn cli_init_force_overwrites() {
    let dir = temp_dir();
    write_ops_toml(dir.path(), "existing content");

    ops().arg("init").arg("--force").current_dir(dir.path()).assert().success();

    assert!(read_ops_toml(dir.path()).contains("[output]"));
}

#[test]
fn cli_init_in_rust_project_with_commands_flag_writes_stack_commands() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\nversion = \"0.1.0\"\n")
        .expect("write Cargo.toml");

    ops().args(["init", "--commands"]).current_dir(dir.path()).assert().success();

    let content = read_ops_toml(dir.path());
    assert!(
        content.contains("[commands.build]"),
        "init --commands in Rust project must write [commands.build]"
    );
    assert!(
        content.contains("[commands.clippy]"),
        "init --commands in Rust project must write [commands.clippy]"
    );
    assert!(
        content.contains("[commands.verify]"),
        "init --commands in Rust project must write [commands.verify]"
    );
}

#[test]
fn cli_init_default_writes_minimal_output_only() {
    let dir = temp_dir();

    ops().arg("init").current_dir(dir.path()).assert().success();

    let content = read_ops_toml(dir.path());
    assert!(content.contains("[output]"), "init must write base [output]");
    assert!(
        !content.contains("[themes.classic]"),
        "default init should not include theme definitions"
    );
    assert!(!content.contains("[commands.build]"), "default init should not add stack commands");
}

#[test]
fn cli_init_with_themes_flag_includes_themes() {
    let dir = temp_dir();

    ops().args(["init", "--themes"]).current_dir(dir.path()).assert().success();

    let content = read_ops_toml(dir.path());
    assert!(content.contains("[themes.classic]"), "init --themes must include classic theme");
    assert!(content.contains("[themes.compact]"), "init --themes must include compact theme");
}

#[test]
fn cli_run_unknown_command_fails() {
    // Assert the specific failure so an unrelated failure cannot pass.
    with_ops_toml(
        r#"
[commands.echo_test]
program = "echo"
args = ["hello"]
"#,
        |path| {
            ops()
                .arg("nonexistent_command")
                .current_dir(path)
                .assert()
                .failure()
                .stderr(predicate::str::contains("unknown command: nonexistent_command"));
        },
    );
}

#[test]
fn cli_run_echo_reports_resolved_command_and_timing_in_stderr() {
    // The runner consumes the child's stdout, so pin the command line and
    // timing suffix on stderr instead.
    with_ops_toml(
        r#"
[commands.echo_test]
program = "echo"
args = ["integration_test_output"]
"#,
        |path| {
            ops()
                .arg("echo_test")
                .current_dir(path)
                .assert()
                .success()
                .stderr(predicate::str::contains("echo integration_test_output"))
                .stderr(predicate::str::contains(" in "));
        },
    );
}

#[test]
fn cli_run_failing_command() {
    let dir = temp_dir();
    let program = if cfg!(windows) { "cmd" } else { "false" };
    let args: Vec<&str> = if cfg!(windows) { vec!["/C", "exit", "1"] } else { vec![] };

    let args_toml = if args.is_empty() {
        String::new()
    } else {
        format!(
            "args = [{}]",
            args.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(", ")
        )
    };

    write_ops_toml(
        dir.path(),
        &format!(
            r#"
[commands.fail_cmd]
program = "{program}"
{args_toml}
"#
        ),
    );

    ops()
        .arg("fail_cmd")
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains(" in "));
}

#[test]
fn cli_run_composite_command() {
    with_ops_toml(
        r#"
[commands.echo_a]
program = "echo"
args = ["a"]

[commands.echo_b]
program = "echo"
args = ["b"]

[commands.both]
commands = ["echo_a", "echo_b"]
"#,
        |path| {
            ops()
                .arg("both")
                .current_dir(path)
                .assert()
                .success()
                .stderr(predicate::str::contains(" in "));
        },
    );
}

// Each child writes its marker then waits for the other's: sequential
// scheduling deadlocks until the wait times out. Unix-only (`sh`).
#[cfg(unix)]
#[test]
fn cli_run_parallel_composite_command_runs_concurrently() {
    let dir = temp_dir();
    let marker_dir = dir.path().join("markers");
    std::fs::create_dir_all(&marker_dir).expect("create marker dir");
    let a = marker_dir.join("a");
    let b = marker_dir.join("b");

    // ~5s bound (100 * 50ms); parallel runs resolve in <100ms.
    let waiter = |self_marker: &Path, peer_marker: &Path| {
        format!(
            "touch {self_q} && for _ in $(seq 1 100); do \
             [ -f {peer_q} ] && exit 0; sleep 0.05; done; \
             echo 'parallel rendezvous timed out' >&2; exit 1",
            self_q = shell_quote(self_marker),
            peer_q = shell_quote(peer_marker),
        )
    };

    write_ops_toml(
        dir.path(),
        &format!(
            r#"
[commands.echo_a]
program = "sh"
args = ["-c", {script_a}]

[commands.echo_b]
program = "sh"
args = ["-c", {script_b}]

[commands.par]
commands = ["echo_a", "echo_b"]
parallel = true
"#,
            script_a = toml_string(&waiter(&a, &b)),
            script_b = toml_string(&waiter(&b, &a)),
        ),
    );

    ops()
        .arg("par")
        .current_dir(dir.path())
        .assert()
        .success()
        .stderr(predicate::str::contains(" in "));

    assert!(a.exists(), "marker a not written");
    assert!(b.exists(), "marker b not written");
}

#[cfg(unix)]
fn shell_quote(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\'', r"'\''");
    format!("'{s}'")
}

#[cfg(unix)]
fn toml_string(s: &str) -> String {
    // Enough for the snippets above: no control chars or unicode escapes.
    let mut out = String::with_capacity(s.len().saturating_add(2));
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

// The child never exits on its own, so only the timeout can end it.

#[test]
fn cli_run_command_with_timeout() {
    let dir = temp_dir();
    let blocker = if cfg!(windows) {
        r#"program = "ping"
args = ["-n", "999", "127.0.0.1"]"#
    } else {
        r#"program = "tail"
args = ["-f", "/dev/null"]"#
    };
    write_ops_toml(
        dir.path(),
        &format!(
            r"
[commands.slow_cmd]
{blocker}
timeout_secs = 1
"
        ),
    );

    ops()
        .arg("slow_cmd")
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains(" in "));
}

#[test]
fn cli_a_stack_default_does_not_run_over_a_config_that_fails_to_load() {
    with_ops_toml("stack = \"rust\"\n[skip.qa]\nrelease-lnt = \"x\"\n", |dir| {
        for args in [&["qa"][..], &["--dry-run", "qa"]] {
            ops()
                .current_dir(dir)
                .args(args)
                .assert()
                .failure()
                .stderr(predicate::str::contains("has no such step"))
                .stderr(predicate::str::contains("no command was run"));
        }
        ops()
            .current_dir(dir)
            .args(["explain", "qa", "--json"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("nothing to explain"));
        ops().current_dir(dir).arg("--help").assert().success();
    });
}

#[test]
fn cli_run_with_malformed_toml() {
    // Must cite the parse error, not just any non-zero exit.
    with_ops_toml(
        r#"
[commands.broken
program = "echo"
"#,
        |path| {
            ops()
                .arg("broken")
                .current_dir(path)
                .assert()
                .failure()
                .stderr(predicate::str::contains(".ops.toml\": TOML parse error"));
        },
    );
}

#[test]
fn cli_run_before_commit_with_malformed_toml_fails() {
    with_ops_toml(
        r#"
[commands.broken
program = "echo"
"#,
        |path| {
            ops()
                .arg("run-before-commit")
                .current_dir(path)
                .assert()
                .failure()
                .stderr(predicate::str::contains(".ops.toml\": TOML parse error"));
        },
    );
}

#[test]
fn cli_theme_list() {
    let dir = temp_dir();
    write_ops_toml(
        dir.path(),
        r#"[output]
theme = "classic"
"#,
    );

    ops()
        .arg("theme")
        .arg("list")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("classic"));
}

#[test]
fn cli_theme_list_with_custom_theme() {
    let dir = temp_dir();
    write_ops_toml(
        dir.path(),
        r#"
[output]
theme = "classic"

[themes.my-custom]
icon_pending = "○"
icon_running = ""
icon_succeeded = "●"
icon_failed = "✗"
icon_skipped = "—"
separator_char = '.'
step_indent = "  "
running_template = "  {spinner:.cyan}{msg} {elapsed:.dim}"
tick_chars = "⠁⠂⠄ "
running_template_overhead = 7
plan_header_style = "plain"
summary_prefix = "→ "
summary_separator = ""
"#,
    );

    ops()
        .arg("theme")
        .arg("list")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("my-custom"));
}

#[test]
fn cli_dry_run_shows_program_and_args() {
    with_ops_toml(
        r#"
[commands.build]
program = "cargo"
args = ["build", "--release"]
"#,
        |path| {
            ops()
                .arg("--dry-run")
                .arg("build")
                .current_dir(path)
                .assert()
                .success()
                .stdout(predicate::str::contains("cargo"))
                .stdout(predicate::str::contains("build --release"));
        },
    );
}

#[test]
fn cli_dry_run_redacts_sensitive_env() {
    with_ops_toml(
        r#"
[commands.secret_cmd]
program = "echo"
args = ["hello"]

[commands.secret_cmd.env]
API_KEY = "super_secret_value"
NORMAL_VAR = "visible"
"#,
        |path| {
            ops()
                .arg("--dry-run")
                .arg("secret_cmd")
                .current_dir(path)
                .assert()
                .success()
                .stdout(predicate::str::contains("***REDACTED***"))
                .stdout(predicate::str::contains("visible"))
                // The raw secret must never reach stdout or stderr.
                .stdout(predicate::str::contains("super_secret_value").not())
                .stderr(predicate::str::contains("super_secret_value").not());
        },
    );
}

#[test]
fn cli_dry_run_shows_timeout() {
    with_ops_toml(
        r#"
[commands.slow]
program = "sleep"
args = ["10"]
timeout_secs = 5
"#,
        |path| {
            ops()
                .arg("--dry-run")
                .arg("slow")
                .current_dir(path)
                .assert()
                .success()
                .stdout(predicate::str::contains("timeout: 5s"));
        },
    );
}

// About smoke tests (require --features stack-rust).

/// `project` is a stable about-card marker; "ops" appears on any run.
#[test]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "the about header is only populated by the rust stack provider"
)]
fn cli_about_shows_header() {
    let dir = temp_dir();
    write_ops_toml(
        dir.path(),
        r#"
[output]
theme = "classic"

[about]
fields = ["project"]
"#,
    );
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"[package]
name = "demo"
version = "0.1.0"
edition = "2021"
"#,
    )
    .expect("write Cargo.toml");
    ops()
        .arg("about")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("project"))
        .stdout(predicate::str::contains("demo"));
}

/// `[about].fields` is seeded so the field filter keeps the `project` marker.
#[test]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "--refresh only has an observable effect with the rust stack provider"
)]
fn cli_about_refresh_flag() {
    let dir = temp_dir();
    write_ops_toml(
        dir.path(),
        r#"
[output]
theme = "classic"

[about]
fields = ["project"]
"#,
    );
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"[package]
name = "demo"
version = "0.1.0"
edition = "2021"
"#,
    )
    .expect("write Cargo.toml");
    ops()
        .arg("about")
        .arg("--refresh")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("project"))
        .stdout(predicate::str::contains("demo"));
}

/// Spawned end to end: arg parsing, `rust-loc` provider, ingest and render.
/// The `#[cfg(test)]` block in the fixture must count as Test, not Production.
#[test]
#[cfg(feature = "sqlite")]
#[cfg_attr(not(feature = "stack-rust"), ignore)]
fn cli_about_loc_splits_production_from_test_lines() {
    let dir = temp_dir();
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"[package]
name = "demo"
version = "0.1.0"
edition = "2021"
"#,
    )
    .expect("write Cargo.toml");
    std::fs::create_dir_all(dir.path().join("src")).expect("mkdir src");
    std::fs::write(
        dir.path().join("src/lib.rs"),
        r"//! Demo crate.

pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::add;

    #[test]
    fn adds() {
        assert_eq!(add(1, 2), 3);
    }
}
",
    )
    .expect("write lib.rs");

    ops()
        .arg("about")
        .arg("loc")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Production"))
        .stdout(predicate::str::contains("Test"))
        .stdout(predicate::str::contains("Docs"))
        .stdout(predicate::str::contains("code lines in"));
}

/// Non-Rust stacks: say so and exit 0, not fail or print an empty table.
#[test]
#[cfg(feature = "sqlite")]
fn cli_about_loc_without_rust_reports_no_data() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("package.json"), "{}").expect("write package.json");

    ops()
        .arg("about")
        .arg("loc")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("No Rust LOC data available."));
}

#[test]
fn cli_with_invalid_ops_d_file() {
    let dir = temp_dir();
    write_ops_toml(
        dir.path(),
        r#"[output]
theme = "classic"
"#,
    );

    let ops_d = dir.path().join(".ops.d");
    std::fs::create_dir_all(&ops_d).expect("create .ops.d");
    std::fs::write(ops_d.join("invalid.toml"), "not valid toml [[[[").expect("write invalid");

    ops()
        .arg("build")
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid.toml\": TOML parse error"));
}

// Fixers and checkers exit non-zero when they change or reject a file, so a
// pre-commit hook fails the commit.

fn ops_in(dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    ops().args(args).current_dir(dir).assert()
}

#[test]
fn cli_trailing_whitespace_rewrites_and_exits_non_zero() {
    let dir = temp_dir();
    let file = dir.path().join("dirty.txt");
    std::fs::write(&file, "a  \nb\n").expect("write fixture");

    ops_in(dir.path(), &["trailing-whitespace"])
        .failure()
        .stdout(predicate::str::contains("dirty.txt"))
        .stdout(predicate::str::contains("1 changed"));
    assert_eq!(
        std::fs::read_to_string(&file).expect("read back"),
        "a\nb\n",
        "the file must actually be rewritten"
    );

    ops_in(dir.path(), &["trailing-whitespace"])
        .success()
        .stdout(predicate::str::contains("0 changed"));
}

/// A builtin that cannot preview refuses `--dry-run` rather than run.
#[test]
fn cli_dry_run_refuses_unpreviewable_builtins_and_writes_nothing() {
    let dir = temp_dir();
    let file = dir.path().join("dirty.txt");
    std::fs::write(&file, "a  \n").expect("write fixture");

    for argv in [
        ["--dry-run", "tw"].as_slice(),
        ["end-of-file-fixer", "--dry-run"].as_slice(),
        ["--dry-run", "init"].as_slice(),
    ] {
        ops_in(dir.path(), argv)
            .failure()
            .stderr(predicate::str::contains("--dry-run is not supported for `ops "));
    }
    assert_eq!(
        std::fs::read_to_string(&file).expect("read back"),
        "a  \n",
        "a refused dry run must not rewrite the file"
    );
    assert!(!dir.path().join(".ops.toml").exists(), "a refused dry run must not write .ops.toml");
}

#[test]
fn cli_trailing_whitespace_tw_alias_honours_the_same_contract() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("dirty.txt"), "a  \n").expect("write fixture");
    ops_in(dir.path(), &["tw"]).failure().stdout(predicate::str::contains("trailing-whitespace"));
    ops_in(dir.path(), &["tw"]).success();
}

#[test]
fn cli_end_of_file_fixer_rewrites_and_exits_non_zero() {
    let dir = temp_dir();
    let file = dir.path().join("no-newline.txt");
    std::fs::write(&file, "x").expect("write fixture");

    ops_in(dir.path(), &["end-of-file-fixer"])
        .failure()
        .stdout(predicate::str::contains("no-newline.txt"))
        .stdout(predicate::str::contains("1 changed"));
    assert_eq!(
        std::fs::read_to_string(&file).expect("read back"),
        "x\n",
        "the missing trailing newline must actually be added"
    );

    ops_in(dir.path(), &["end-of-file-fixer"])
        .success()
        .stdout(predicate::str::contains("0 changed"));
}

#[test]
fn cli_end_of_file_fixer_eof_alias_honours_the_same_contract() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("no-newline.txt"), "x").expect("write fixture");
    ops_in(dir.path(), &["eof"]).failure().stdout(predicate::str::contains("end-of-file-fixer"));
    ops_in(dir.path(), &["eof"]).success();
}

#[test]
fn cli_check_json_fails_on_malformed_and_passes_on_valid() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("bad.json"), "{bad").expect("write fixture");
    ops_in(dir.path(), &["check-json"])
        .failure()
        .stdout(predicate::str::contains("bad.json"))
        .stdout(predicate::str::contains("1 failed"));

    std::fs::remove_file(dir.path().join("bad.json")).expect("remove fixture");
    std::fs::write(dir.path().join("good.json"), "{\"a\": 1}\n").expect("write fixture");
    ops_in(dir.path(), &["check-json"]).success().stdout(predicate::str::contains("0 failed"));
}

#[test]
fn cli_check_yaml_fails_on_malformed_and_passes_on_valid() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("bad.yaml"), "a: [1\n").expect("write fixture");
    ops_in(dir.path(), &["check-yaml"])
        .failure()
        .stdout(predicate::str::contains("bad.yaml"))
        .stdout(predicate::str::contains("1 failed"));

    std::fs::remove_file(dir.path().join("bad.yaml")).expect("remove fixture");
    std::fs::write(dir.path().join("good.yaml"), "a: 1\n").expect("write fixture");
    ops_in(dir.path(), &["check-yaml"]).success().stdout(predicate::str::contains("0 failed"));
}

#[test]
fn cli_sec_dry_run_prints_the_plan_without_requiring_trivy() {
    let dir = temp_dir();
    // An empty PATH makes the Trivy probe fail deterministically.
    let empty = temp_dir();
    ops()
        .args(["sec", "--dry-run"])
        .env("PATH", empty.path())
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("ops sec — scan plan:"))
        .stdout(predicate::str::contains("[run ] secrets"))
        .stdout(predicate::str::contains("[skip] vulnerabilities"))
        .stdout(predicate::str::contains("[skip] misconfiguration"))
        .stdout(predicate::str::contains("skipping dirs:"))
        .stdout(predicate::str::contains("**/target"))
        .stderr(predicate::str::contains("trivy not found on PATH"));
}

#[test]
fn cli_sec_dry_run_no_default_skips_says_so() {
    let dir = temp_dir();
    let empty = temp_dir();
    ops()
        .args(["sec", "--dry-run", "--no-default-skips"])
        .env("PATH", empty.path())
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("--no-default-skips"))
        .stdout(predicate::str::contains("skipping dirs (any depth)").not());
}

#[test]
fn cli_sec_with_every_scan_skipped_fails_closed() {
    // Exit 0 would report a clean scan for a gate that never ran.
    let dir = temp_dir();
    let empty = temp_dir();
    ops()
        .args(["sec", "--skip", "secrets", "--skip", "vuln", "--skip", "misconfig"])
        .env("PATH", empty.path())
        .current_dir(dir.path())
        .assert()
        .failure()
        .stdout(predicate::str::contains("no scans ran"))
        .stdout(predicate::str::contains("skipped (--skip)"));
}

#[test]
fn cli_extension_list_renders_the_extension_table() {
    let dir = temp_dir();
    ops_in(dir.path(), &["extension", "list"])
        .success()
        .stdout(predicate::str::contains("Generic extensions:"))
        .stdout(predicate::str::contains("Name"))
        .stdout(predicate::str::contains("Description"))
        .stdout(predicate::str::contains("text-fixers"));
}

#[test]
fn cli_extension_show_renders_the_object_header() {
    let dir = temp_dir();
    ops_in(dir.path(), &["extension", "show", "text-fixers"])
        .success()
        .stdout(predicate::str::contains("EXTENSION: text-fixers"))
        .stdout(predicate::str::contains("Shortname:"))
        .stdout(predicate::str::contains("Commands:"));
}

#[test]
fn cli_extension_show_unknown_name_fails_and_lists_the_alternatives() {
    let dir = temp_dir();
    ops_in(dir.path(), &["extension", "show", "no-such-extension"])
        .failure()
        .stderr(predicate::str::contains("extension not found"))
        .stderr(predicate::str::contains("Available:"));
}

// Spawned processes have piped stdio, exercising the real non-TTY gate.

#[test]
fn cli_new_command_without_a_terminal_refuses() {
    let dir = temp_dir();
    ops_in(dir.path(), &["new-command"])
        .failure()
        .stderr(predicate::str::contains("new-command"))
        .stderr(predicate::str::contains("requires an interactive terminal"));
}

#[test]
fn cli_import_makefile_without_a_terminal_refuses() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("Makefile"), "build:\n\techo hi\n").expect("write Makefile");
    ops_in(dir.path(), &["import-makefile"])
        .failure()
        .stderr(predicate::str::contains("import-makefile"))
        .stderr(predicate::str::contains("requires an interactive terminal"));
}

// `run-before-push` exit code decides whether a push proceeds.

/// Enough for Rust stack detection and one `review_targets` target.
const SOLO_CARGO_TOML: &str = r#"[package]
name = "demo"
version = "0.1.0"
edition = "2021"
"#;

/// `--dry-run` writes nothing. Rust-only: `review_targets` ships with that stack.
#[test]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "review_targets is only registered by the rust stack provider"
)]
fn cli_create_review_tasks_dry_run_reports_the_plan_without_writing() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("Cargo.toml"), SOLO_CARGO_TOML).expect("write Cargo.toml");
    let tasks = dir.path().join(".backlog/tasks");
    std::fs::create_dir_all(&tasks).expect("create .backlog/tasks");

    ops()
        .args(["backlog", "create-review-tasks", "--dry-run"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "use `ops backlog create-skill-tasks --name=code-review-rust --dry-run`",
        ))
        .stdout(predicate::str::contains("deprecated").not())
        .stdout(predicate::str::contains("would create TASK-0001 review-request-"))
        .stdout(predicate::str::contains("(1 subtasks)"))
        .stdout(predicate::str::contains(
            "would create TASK-0001.01 REVIEW: Run skill code-review-rust against demo",
        ))
        .stdout(predicate::str::contains(
            "list subtasks: ops backlog task list --parent TASK-0001",
        ));

    let written: Vec<_> = std::fs::read_dir(&tasks)
        .expect("read .backlog/tasks")
        .map(|e| e.expect("dir entry").file_name())
        .collect();
    assert!(written.is_empty(), "a dry run must not create task files, found: {written:?}");
}

/// "created" on stdout and the files under `.backlog/tasks` must agree.
#[test]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "review_targets is only registered by the rust stack provider"
)]
fn cli_create_review_tasks_writes_the_task_set() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("Cargo.toml"), SOLO_CARGO_TOML).expect("write Cargo.toml");
    let tasks = dir.path().join(".backlog/tasks");
    std::fs::create_dir_all(&tasks).expect("create .backlog/tasks");

    ops()
        .args(["backlog", "create-review-tasks"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "use `ops backlog create-skill-tasks --name=code-review-rust`",
        ))
        .stdout(predicate::str::contains("created TASK-0001 review-request-"))
        .stdout(predicate::str::contains(
            "created TASK-0001.01 REVIEW: Run skill code-review-rust against demo",
        ));

    let mut written: Vec<String> = std::fs::read_dir(&tasks)
        .expect("read .backlog/tasks")
        .map(|e| e.expect("dir entry").file_name().to_string_lossy().into())
        .collect();
    written.sort();
    assert_eq!(written.len(), 2, "one main task plus one subtask must exist, found: {written:?}");
    assert!(
        written[0].starts_with("task-0001 - review-request-"),
        "main task file must be named after the main task, found: {written:?}"
    );
    assert!(
        written[1].starts_with("task-0001.01 - REVIEW-"),
        "subtask file must be named after the subtask, found: {written:?}"
    );
}

#[test]
fn cli_backlog_help_lists_only_the_replacement_for_create_review_tasks() {
    ops()
        .args(["backlog", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("create-skill-tasks"))
        .stdout(predicate::str::contains("create-review-tasks").not());
}

#[test]
fn cli_create_review_tasks_without_a_backlog_tree_fails() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("Cargo.toml"), SOLO_CARGO_TOML).expect("write Cargo.toml");

    ops()
        .args(["backlog", "create-review-tasks", "--dry-run"])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains(".backlog/tasks"));
}

/// A git repo with one Rust package and an empty backlog, plus a stub
/// `coderabbit` in `bin/` that logs calls to `cr.log` and answers with `CR_FIXTURE`.
#[cfg(unix)]
fn coderabbit_fixture(review_exit: u8) -> TempDir {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = temp_dir();
    let root = dir.path().join("repo");
    std::fs::create_dir_all(root.join("src")).expect("mkdir src");
    std::fs::create_dir_all(root.join(".backlog/tasks")).expect("mkdir tasks");
    std::fs::write(root.join("Cargo.toml"), SOLO_CARGO_TOML).expect("write Cargo.toml");
    std::fs::write(root.join("src/lib.rs"), "pub fn demo() {}\n").expect("write lib.rs");
    for args in [
        ["init", "-q", "-b", "main"].as_slice(),
        ["config", "user.email", "t@example.com"].as_slice(),
        ["config", "user.name", "t"].as_slice(),
        ["config", "commit.gpgsign", "false"].as_slice(),
        ["add", "."].as_slice(),
        ["commit", "-q", "-m", "init"].as_slice(),
    ] {
        git_in(&root, args);
    }

    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir bin");
    std::fs::write(
        dir.path().join("agent.ndjson"),
        concat!(
            "{\"type\":\"review_context\",\"reviewType\":\"uncommitted\"}\n",
            "{\"type\":\"finding\",\"severity\":\"major\",\"fileName\":\"src/lib.rs\",",
            "\"codegenInstructions\":\"Document the public function.\",\"suggestions\":[],",
            "\"comment\":\"Public function `demo` has no doc comment.\"}\n",
            "{\"type\":\"complete\",\"findings\":1}\n",
        ),
    )
    .expect("write fixture");
    let stub = format!(
        "#!/bin/sh\n\
         echo \"$*\" >> '{log}'\n\
         case \"$1\" in\n\
         review) git status --porcelain --untracked-files=all >> '{log}'\n\
         cat '{fixture}'\n\
         exit {review_exit} ;;\n\
         *) exit 0 ;;\n\
         esac\n",
        log = dir.path().join("cr.log").display(),
        fixture = dir.path().join("agent.ndjson").display(),
    );
    let program = bin.join("coderabbit");
    std::fs::write(&program, stub).expect("write stub");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    dir
}

fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = ops_core::subprocess::output_locked(
        std::process::Command::new("git").arg("-C").arg(dir).args(args),
    )
    .expect("spawn git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[cfg(unix)]
fn ops_with_stub(dir: &TempDir) -> Command {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![dir.path().join("bin")];
    paths.extend(std::env::split_paths(&path));
    let mut cmd = ops();
    cmd.current_dir(dir.path().join("repo"))
        .env("PATH", std::env::join_paths(paths).expect("join PATH"));
    cmd
}

#[cfg(unix)]
fn assert_main_checkout_untouched(root: &Path) {
    assert_eq!(git_in(root, &["branch", "--show-current"]).trim(), "main");
    assert_eq!(git_in(root, &["status", "--porcelain"]), "");
    assert_eq!(git_in(root, &["worktree", "list"]).lines().count(), 1);
    assert_eq!(git_in(root, &["branch", "--list", "cr-full-*"]), "");
}

#[test]
#[cfg(unix)]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "review_targets is only registered by the rust stack provider"
)]
fn cli_create_coderabbit_tasks_run_files_commits_and_cleans_up() {
    let dir = coderabbit_fixture(0);
    let root = dir.path().join("repo");

    ops_with_stub(&dir)
        .args(["backlog", "create-coderabbit-tasks", "--run", "--fresh"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "created TASK-0001 CodeRabbit major: Public function demo has no doc comment.",
        ))
        .stdout(predicate::str::contains("Committed 1 task file(s)"))
        .stdout(predicate::str::contains("demo: 1 finding(s), 1 new, 0 already filed"));

    let log = std::fs::read_to_string(dir.path().join("cr.log")).expect("cr.log");
    assert!(
        log.starts_with(
            "auth status\nusage\nreview --agent --uncommitted --include-untracked --dir "
        ),
        "{log}"
    );
    assert!(log.contains(" --fresh\n"), "{log}");
    assert!(
        log.contains("?? src/lib.rs\n") && log.contains("?? Cargo.toml\n"),
        "every file must be untracked in the review worktree: {log}"
    );
    assert_eq!(
        git_in(&root, &["log", "-1", "--format=%s"]).trim(),
        "chore(backlog): file CodeRabbit findings for demo"
    );
    let committed = git_in(&root, &["show", "--name-only", "--format=", "HEAD"]);
    assert!(committed.starts_with(".backlog/tasks/task-0001 - "), "{committed}");
    let task = std::fs::read_to_string(root.join(committed.trim())).expect("task file");
    assert!(task.contains("status: Triage\n"), "{task}");
    assert!(task.contains("  - src/lib.rs\n"), "{task}");
    assert!(task.contains("dedup_key: 'coderabbit:demo:src/lib.rs:"), "{task}");
    assert_main_checkout_untouched(&root);

    let head = git_in(&root, &["rev-parse", "HEAD"]);
    ops_with_stub(&dir)
        .args(["backlog", "create-coderabbit-tasks", "--run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("exists TASK-0001"))
        .stdout(predicate::str::contains("0 new, 1 already filed"));
    assert_eq!(git_in(&root, &["rev-parse", "HEAD"]), head);
    assert_main_checkout_untouched(&root);
}

#[test]
#[cfg(unix)]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "review_targets is only registered by the rust stack provider"
)]
fn cli_create_coderabbit_tasks_failed_review_still_cleans_up() {
    let dir = coderabbit_fixture(1);
    let root = dir.path().join("repo");

    ops_with_stub(&dir)
        .args(["backlog", "create-coderabbit-tasks", "--run"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("coderabbit review of demo failed"));

    assert_main_checkout_untouched(&root);
    assert_eq!(
        std::fs::read_dir(root.join(".backlog/tasks")).expect("tasks").count(),
        0,
        "a failed review files nothing"
    );
}

#[test]
#[cfg(unix)]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "review_targets is only registered by the rust stack provider"
)]
fn cli_create_coderabbit_tasks_unauthenticated_fails_before_any_worktree() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = coderabbit_fixture(0);
    let root = dir.path().join("repo");
    let stub = dir.path().join("bin/coderabbit");
    std::fs::write(&stub, "#!/bin/sh\necho 'not logged in' >&2\nexit 1\n").expect("stub");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    ops_with_stub(&dir)
        .args(["backlog", "create-coderabbit-tasks", "--run"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("coderabbit is not authenticated"))
        .stderr(predicate::str::contains("not logged in"));
    assert_main_checkout_untouched(&root);
}

/// The stub SIGINTs `ops` like a terminal Ctrl-C; the run must unwind
/// through the worktree guard.
#[test]
#[cfg(unix)]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "review_targets is only registered by the rust stack provider"
)]
fn cli_create_coderabbit_tasks_interrupt_still_cleans_up() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = coderabbit_fixture(0);
    let root = dir.path().join("repo");
    let stub = dir.path().join("bin/coderabbit");
    std::fs::write(
        &stub,
        "#!/bin/sh\ncase \"$1\" in\nreview) kill -INT $PPID; exit 130 ;;\n*) exit 0 ;;\nesac\n",
    )
    .expect("stub");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    ops_with_stub(&dir)
        .args(["backlog", "create-coderabbit-tasks", "--run"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("interrupted"));
    assert_main_checkout_untouched(&root);
}

#[test]
#[cfg(unix)]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "review_targets is only registered by the rust stack provider"
)]
fn cli_create_coderabbit_tasks_run_dry_run_calls_nothing() {
    let dir = coderabbit_fixture(0);
    let root = dir.path().join("repo");
    for argv in [
        ["backlog", "create-coderabbit-tasks", "--run", "--dry-run"].as_slice(),
        ["--dry-run", "backlog", "create-coderabbit-tasks", "--run"].as_slice(),
    ] {
        ops_with_stub(&dir).args(argv).assert().success().stdout(predicate::str::contains(
            "would review demo (.) with coderabbit in a throwaway worktree on branch cr-full-demo",
        ));
    }
    assert!(!dir.path().join("cr.log").exists(), "coderabbit must not run");
    assert_main_checkout_untouched(&root);
}

#[test]
#[cfg_attr(
    not(feature = "stack-node"),
    ignore = "node project_units is only registered by the node stack provider"
)]
fn cli_create_skill_tasks_files_one_task_per_node_package() {
    let dir = temp_dir();
    let write = |path: &str, content: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
        std::fs::write(path, content).expect("write manifest");
    };
    write("package.json", r#"{"name":"shop","workspaces":["packages/*"]}"#);
    write("packages/api/package.json", r#"{"name":"@shop/api"}"#);
    write("packages/web/package.json", r#"{"name":"@shop/web"}"#);

    ops()
        .args(["backlog", "create-skill-tasks", "--name=/simplify"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Created .backlog/tasks/"))
        .stdout(predicate::str::contains("created TASK-0001 skill-request-"))
        .stdout(predicate::str::contains(
            "SKILL: Run skill simplify against @shop/api (packages/api)",
        ))
        .stdout(predicate::str::contains(
            "SKILL: Run skill simplify against @shop/web (packages/web)",
        ));
}

#[test]
fn cli_create_skill_tasks_falls_back_to_the_whole_project() {
    let dir = temp_dir();
    ops()
        .args(["backlog", "create-skill-tasks", "--name=simplify"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("(1 subtasks)"))
        .stderr(predicate::str::contains("using the whole project as one component"));
}

#[test]
fn cli_create_skill_tasks_delete_undoes_the_same_command() {
    let dir = temp_dir();
    let run = |extra: &[&str]| {
        ops()
            .args(["backlog", "create-skill-tasks", "--name=simplify"])
            .args(extra)
            .current_dir(dir.path())
            .assert()
    };
    let tasks = dir.path().join(".backlog/tasks");

    run(&["--delete"]).failure().stderr(predicate::str::contains("nothing was deleted"));
    assert!(!tasks.exists(), "--delete must not create the tasks tree");

    run(&[]).success();
    run(&["--delete"]).success().stdout(predicate::str::contains("deleted TASK-0001 "));
    assert_eq!(std::fs::read_dir(&tasks).expect("tasks dir").count(), 0);
}

#[test]
#[cfg_attr(
    not(feature = "stack-rust"),
    ignore = "review_targets is only registered by the rust stack provider"
)]
fn cli_create_coderabbit_tasks_files_the_review_request() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("Cargo.toml"), SOLO_CARGO_TOML).expect("write Cargo.toml");
    let tasks = dir.path().join(".backlog/tasks");
    std::fs::create_dir_all(&tasks).expect("create .backlog/tasks");

    ops()
        .args(["backlog", "create-coderabbit-tasks", "--crate", "demo"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("created TASK-0001 coderabbit-review-request-"))
        .stdout(predicate::str::contains(
            "created TASK-0001.01 REVIEW: Run CodeRabbit full review against demo",
        ));

    let subtask = std::fs::read_dir(&tasks)
        .expect("read tasks")
        .map(|e| e.expect("entry").path())
        .find(|p| p.to_string_lossy().contains("task-0001.01 - "))
        .expect("subtask file");
    let body = std::fs::read_to_string(subtask).expect("subtask");
    assert!(body.contains("git checkout --orphan cr-full-demo"), "{body}");
    assert!(body.contains("--uncommitted --include-untracked"), "{body}");
    assert!(body.contains("  - coderabbit\n"), "{body}");

    ops()
        .args(["backlog", "create-coderabbit-tasks", "--crate", "nope", "--dry-run"])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("no review target named \"nope\"; known targets: demo"));
}

/// `SKIP_OPS_RUN_BEFORE_PUSH` is not an `OPS_*` var, so clear it here or an
/// ambient bypass makes the assertions vacuous.
fn ops_hook() -> Command {
    let mut cmd = ops();
    cmd.env_remove("SKIP_OPS_RUN_BEFORE_PUSH");
    cmd
}

#[test]
fn cli_run_before_push_propagates_the_configured_command_exit_code() {
    for (program, expect_success) in [("true", true), ("false", false)] {
        let dir = temp_dir();
        write_ops_toml(
            dir.path(),
            &format!(
                r#"
[commands.run-before-push]
program = "{program}"
"#
            ),
        );

        let assertion = ops_hook().arg("run-before-push").current_dir(dir.path()).assert();
        if expect_success {
            assertion.success();
        } else {
            assertion.failure();
        }
    }
}

/// An unconfigured hook must not exit 0, or git lets the push through.
#[test]
fn cli_run_before_push_without_a_configured_command_fails_closed() {
    let dir = temp_dir();
    write_ops_toml(
        dir.path(),
        r#"[output]
theme = "classic"
"#,
    );

    ops_hook()
        .arg("run-before-push")
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("no 'run-before-push' command configured"));
}

/// `.git` is required first: install resolves the repo before the TTY gate.
#[test]
fn cli_run_before_push_install_without_a_terminal_refuses() {
    let dir = temp_dir();
    let git_dir = dir.path().join(".git");
    std::fs::create_dir(&git_dir).expect("create .git");
    std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").expect("write HEAD");

    ops_hook()
        .args(["run-before-push", "install"])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("run-before-push install"))
        .stderr(predicate::str::contains("requires an interactive terminal"));
}

// `ops deps` resolves cargo via `$CARGO`; a `/bin/sh` shim stands in for
// cargo-edit and cargo-deny and keeps the test offline.

/// Empty `cargo upgrade` output means no upgrades; `cargo deny` replays
/// `deny_diagnostics` on stderr and exits `deny_exit`.
#[cfg(all(unix, feature = "stack-rust"))]
fn write_fake_cargo(dir: &Path, deny_exit: u8, deny_diagnostics: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;

    let path = dir.join("fake-cargo");
    // Namespaced heredoc delimiter so no diagnostic line closes it early.
    std::fs::write(
        &path,
        format!(
            r#"#!/bin/sh
case "$1 $2" in
  "upgrade --version") echo "cargo-upgrade 0.0.0-fake"; exit 0 ;;
  "deny --version") echo "cargo-deny 0.0.0-fake"; exit 0 ;;
  "upgrade --dry-run") exit 0 ;;
esac
if [ "$1" = "deny" ]; then
  cat >&2 <<'OPS_FAKE_DENY_EOF'
{deny_diagnostics}
OPS_FAKE_DENY_EOF
  exit {deny_exit}
fi
echo "fake cargo: unexpected invocation: $*" >&2
exit 127
"#
        ),
    )
    .expect("write fake cargo");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

/// One cargo-deny `error` advisory in its `--format json` shape.
#[cfg(all(unix, feature = "stack-rust"))]
const DENY_ADVISORY_DIAGNOSTIC: &str = r#"{"type":"diagnostic","fields":{"severity":"error","code":"vulnerability","message":"fixture advisory","advisory":{"id":"RUSTSEC-0000-0000","package":"demo","title":"fixture advisory"}}}"#;

#[cfg(all(unix, feature = "stack-rust"))]
fn deps_cmd(dir: &Path, deny_exit: u8, deny_diagnostics: &str) -> Command {
    std::fs::write(dir.join("Cargo.toml"), SOLO_CARGO_TOML).expect("write Cargo.toml");
    let cargo = write_fake_cargo(dir, deny_exit, deny_diagnostics);
    let mut cmd = ops();
    cmd.env("CARGO", cargo).arg("deps").current_dir(dir);
    cmd
}

#[test]
#[cfg(all(unix, feature = "stack-rust"))]
fn cli_deps_exits_zero_and_renders_the_report_on_stdout_when_clean() {
    let dir = temp_dir();
    deps_cmd(dir.path(), 0, "")
        .assert()
        .success()
        .stdout(predicate::str::contains("Dependency Health Report"))
        .stdout(predicate::str::contains("Advisories"))
        .stdout(predicate::str::contains("None"));
}

/// Actionable issues fail CI; the report stays on stdout and the error on
/// stderr, which pipelines rely on.
#[test]
#[cfg(all(unix, feature = "stack-rust"))]
fn cli_deps_fails_and_splits_report_from_error_when_issues_are_found() {
    let dir = temp_dir();
    deps_cmd(dir.path(), 1, DENY_ADVISORY_DIAGNOSTIC)
        .assert()
        .failure()
        .stdout(predicate::str::contains("Dependency Health Report"))
        .stdout(predicate::str::contains("Advisories"))
        .stdout(predicate::str::contains("1 error"))
        .stdout(predicate::str::contains("dependency issues found").not())
        .stderr(predicate::str::contains("dependency issues found"));
}

/// The cache is per-process, so a spawned run can only pin that `--refresh`
/// is accepted here and still renders.
#[test]
#[cfg(all(unix, feature = "stack-rust"))]
fn cli_deps_accepts_refresh_and_still_renders_the_report() {
    let dir = temp_dir();
    deps_cmd(dir.path(), 0, "")
        .arg("--refresh")
        .assert()
        .success()
        .stdout(predicate::str::contains("Dependency Health Report"));
}

fn backlog_dir() -> TempDir {
    let dir = temp_dir();
    std::fs::write(
        dir.path().join("backlog.config.yml"),
        "default_status: \"Triage\"\nstatuses: [\"Triage\", \"To Do\", \"In Progress\", \"Done\"]\nzero_padded_ids: 4\ntask_prefix: \"TASK\"\nbacklog_directory: \".backlog\"\n",
    )
    .expect("write config");
    std::fs::create_dir_all(dir.path().join(".backlog").join("tasks")).expect("tasks dir");
    dir
}

/// The create/list/view/edit loop the skills drive, including the
/// `File:` line run-wave extracts with sed.
#[test]
fn cli_backlog_create_list_view_edit_flow() {
    let dir = backlog_dir();

    ops_in(
        dir.path(),
        &[
            "backlog",
            "task",
            "create",
            "DUP-3: duplicated scaffold",
            "-d",
            "**File**: `crates/foo/src/lib.rs:42`",
            "-s",
            "Triage",
            "-l",
            "code-review-rust,duplication",
            "--priority",
            "high",
            "--modified-file",
            "crates/foo/src/lib.rs",
            "--ac",
            "criterion one",
            "--plain",
        ],
    )
    .success()
    .stdout(predicate::str::contains("Created TASK-0001"));

    ops_in(dir.path(), &["backlog", "task", "list", "--status", "Triage", "--plain"])
        .success()
        .stdout(predicate::str::contains(
            "  [HIGH] TASK-0001 - DUP-3: duplicated scaffold (ac: 0/1)",
        ));

    let view = ops_in(dir.path(), &["backlog", "task", "view", "TASK-0001", "--plain"])
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(view).expect("utf8");
    let first = text.lines().next().expect("first line");
    let path = first.strip_prefix("File: ").expect("File: prefix");
    assert!(
        std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("md")),
        "path names the task file: {path}"
    );
    let extracted = ops_core::subprocess::spawn_child_locked(
        std::process::Command::new("sed")
            .arg("-n")
            .arg("1s/^File: //p")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped()),
    )
    .and_then(|mut child| {
        use std::io::Write as _;
        child.stdin.take().expect("stdin").write_all(text.as_bytes()).ok();
        child.wait_with_output()
    })
    .expect("sed run");
    assert_eq!(
        String::from_utf8_lossy(&extracted.stdout).trim_end(),
        path,
        "sed -n '1s/^File: //p' must yield the path"
    );

    ops_in(dir.path(), &["backlog", "task", "edit", "TASK-0001", "-s", "To Do", "--plain"])
        .success()
        .stdout(predicate::str::contains("Updated TASK-0001"));

    ops_in(dir.path(), &["backlog", "task", "list", "-s", "To Do", "--plain"])
        .success()
        .stdout(predicate::str::contains("To Do:"))
        .stdout(predicate::str::contains("TASK-0001"));
}

#[test]
fn cli_backlog_view_plain_json_conflict_fails() {
    let dir = backlog_dir();
    ops_in(dir.path(), &["backlog", "task", "view", "TASK-0001", "--plain", "--json"]).failure();
}

/// No config and no tree reads as an empty backlog and creates nothing.
#[test]
fn cli_backlog_read_without_a_tree_is_an_empty_backlog() {
    let dir = temp_dir();
    ops_in(dir.path(), &["backlog", "task", "list", "--plain"])
        .success()
        .stdout(predicate::str::is_empty());
    ops_in(dir.path(), &["backlog", "search", "anything", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-").not());
    assert!(!dir.path().join(".backlog").exists(), "reading must not create the tree");
    ops_in(dir.path(), &["backlog", "task", "view", "TASK-1", "--plain"])
        .failure()
        .stderr(predicate::str::contains("TASK-1"));
}

/// No config and no tree: `task create` bootstraps `.backlog/tasks/` once.
#[test]
fn cli_backlog_task_create_without_init_bootstraps_the_tree() {
    let dir = temp_dir();
    ops_in(dir.path(), &["backlog", "task", "create", "first", "--plain"])
        .success()
        .stdout(predicate::str::contains("Created .backlog/tasks/"))
        .stdout(predicate::str::contains("Created TASK-0001"));
    assert!(dir.path().join(".backlog/tasks").is_dir());
    assert!(!dir.path().join(".ops.toml").exists(), "no config is written");
    assert!(!dir.path().join("backlog.config.yml").exists());

    ops_in(dir.path(), &["backlog", "task", "create", "second", "--plain"])
        .success()
        .stdout(predicate::str::contains("Created .backlog/tasks/").not())
        .stdout(predicate::str::contains("Created TASK-0002"));
    ops_in(dir.path(), &["backlog", "task", "view", "TASK-0001", "--plain"])
        .success()
        .stdout(predicate::str::contains("first"));
}

#[test]
fn cli_backlog_init_default_writes_only_the_tree() {
    let dir = temp_dir();
    ops_in(dir.path(), &["backlog", "init"])
        .success()
        .stdout(predicate::str::contains("Created .backlog/tasks/"))
        .stdout(predicate::str::contains(".ops.toml").not());
    assert!(dir.path().join(".backlog/tasks").is_dir());
    assert!(!dir.path().join(".ops.toml").exists(), "init must not write .ops.toml by default");
    assert!(!dir.path().join("backlog.config.yml").exists());
    ops_in(dir.path(), &["backlog", "init"]).success().stdout(predicate::str::is_empty());
}

#[test]
fn cli_backlog_init_ops_toml_writes_the_section() {
    let dir = temp_dir();

    ops_in(dir.path(), &["backlog", "init", "--ops-toml"])
        .success()
        .stdout(predicate::str::contains("Created .ops.toml with a [backlog] section"))
        .stdout(predicate::str::contains("Created .backlog/tasks/"));

    let toml = std::fs::read_to_string(dir.path().join(".ops.toml")).expect("read toml");
    assert!(toml.contains("[backlog]"), "section must land: {toml}");
    assert!(toml.contains("default_status = \"Triage\""));
    assert!(dir.path().join(".backlog/tasks").is_dir());

    ops_in(dir.path(), &["backlog", "task", "create", "first", "--plain"])
        .success()
        .stdout(predicate::str::contains("Created TASK-0001"));

    ops_in(dir.path(), &["backlog", "init", "--ops-toml"])
        .success()
        .stdout(predicate::str::contains(".ops.toml already configures [backlog], left unchanged"));
    assert_eq!(
        std::fs::read_to_string(dir.path().join(".ops.toml")).expect("reread toml"),
        toml,
        "rerun must be byte-unchanged"
    );
}

#[test]
fn cli_backlog_init_rejects_both_config_flags() {
    let dir = temp_dir();
    ops_in(dir.path(), &["backlog", "init", "--ops-toml", "--backlog-md"]).failure();
}

#[test]
fn cli_backlog_init_backlog_md_writes_the_yml() {
    let dir = temp_dir();

    ops_in(dir.path(), &["backlog", "init", "--backlog-md"])
        .success()
        .stdout(predicate::str::contains("Created backlog.config.yml"))
        .stdout(predicate::str::contains("Created .backlog/tasks/"));
    assert!(!dir.path().join(".ops.toml").exists(), "--backlog-md must not create .ops.toml");

    let yml = std::fs::read_to_string(dir.path().join("backlog.config.yml")).expect("read yml");
    assert!(yml.contains("default_status: \"Triage\""), "got: {yml}");
    assert!(yml.contains("backlog_directory: \".backlog\""));

    ops_in(dir.path(), &["backlog", "task", "create", "first", "--plain"])
        .success()
        .stdout(predicate::str::contains("Created TASK-0001"));
}

/// A `[backlog]` section's `default_status` beats `backlog.config.yml`.
#[test]
fn cli_backlog_default_status_precedence() {
    let toml_dir = temp_dir();
    std::fs::write(toml_dir.path().join("backlog.config.yml"), "default_status: \"To Do\"\n")
        .expect("yml");
    ops_in(toml_dir.path(), &["backlog", "init"]).success();
    std::fs::write(toml_dir.path().join(".ops.toml"), "[backlog]\ndefault_status = \"Triage\"\n")
        .expect("toml overrides");
    ops_in(toml_dir.path(), &["backlog", "task", "create", "who wins", "--plain"]).success();
    ops_in(toml_dir.path(), &["backlog", "task", "list", "-s", "Triage", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0001"));

    let yml_dir = temp_dir();
    std::fs::write(yml_dir.path().join("backlog.config.yml"), "default_status: \"To Do\"\n")
        .expect("yml");
    ops_in(yml_dir.path(), &["backlog", "init"]).success();
    assert!(!yml_dir.path().join(".ops.toml").exists(), "init writes no .ops.toml by default");
    ops_in(yml_dir.path(), &["backlog", "task", "create", "who wins", "--plain"]).success();
    ops_in(yml_dir.path(), &["backlog", "task", "list", "-s", "To Do", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0001"));
}

#[test]
fn cli_ops_init_includes_the_backlog_bootstrap() {
    let dir = temp_dir();
    ops_in(dir.path(), &["init"]).success();
    let toml = std::fs::read_to_string(dir.path().join(".ops.toml")).expect("read toml");
    assert!(toml.contains("[backlog]"), "ops init must include backlog: {toml}");
    assert!(dir.path().join(".backlog/tasks").is_dir());

    ops_in(dir.path(), &["backlog", "task", "create", "first", "--plain"])
        .success()
        .stdout(predicate::str::contains("Created TASK-0001"));
}

#[test]
fn cli_backlog_search_by_rule_id_and_modified_file() {
    let dir = backlog_dir();
    ops_in(
        dir.path(),
        &[
            "backlog",
            "task",
            "create",
            "ERR-5: unwrap in handler",
            "-d",
            "body",
            "--modified-file",
            "crates/foo/src/lib.rs",
            "--plain",
        ],
    )
    .success();
    ops_in(
        dir.path(),
        &[
            "backlog",
            "task",
            "create",
            "DUP-3: duplicated scaffold",
            "-d",
            "body",
            "--modified-file",
            "crates/bar/src/main.rs",
            "--plain",
        ],
    )
    .success();

    ops_in(dir.path(), &["backlog", "search", "DUP-3", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0002 - DUP-3: duplicated scaffold"))
        .stdout(predicate::str::contains("[score 0.300]"));

    ops_in(dir.path(), &["backlog", "search", "--modified-file", "crates/foo", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0001"))
        .stdout(predicate::str::contains("(Triage)"));
}

#[test]
fn cli_backlog_cleanup_moves_aged_done_tasks_to_completed() {
    let dir = backlog_dir();
    // Seeded long before the 30-day cutoff so the test ignores the wall clock.
    std::fs::write(
        dir.path().join(".backlog/tasks/task-0001 - aged.md"),
        "---\nid: TASK-0001\ntitle: 'aged finding'\nstatus: Done\nassignee: []\ncreated_date: '2026-01-01 00:00'\nlabels: []\ndependencies: []\n---\n",
    )
    .expect("seed aged task");
    ops_in(dir.path(), &["backlog", "task", "create", "fresh finding", "--plain"]).success();
    ops_in(dir.path(), &["backlog", "task", "edit", "TASK-0002", "-s", "Done", "--plain"])
        .success();

    ops_in(dir.path(), &["backlog", "cleanup", "--older-than", "30", "--dry-run"])
        .success()
        .stdout(predicate::str::contains("Found 2 tasks marked as Done."))
        .stdout(predicate::str::contains("Found 1 tasks older than 30 days:"))
        .stdout(predicate::str::contains("- TASK-0001: aged finding"))
        .stdout(predicate::str::contains("Dry run: no files moved."))
        .stdout(predicate::str::contains("[y/N]").not());
    assert!(
        dir.path().join(".backlog/tasks/task-0001 - aged.md").exists(),
        "dry run must not move the file"
    );

    ops()
        .args(["backlog", "cleanup"])
        .current_dir(dir.path())
        .write_stdin("n\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Move 1 tasks to completed folder? [y/N]"))
        .stdout(predicate::str::contains("Cleanup cancelled."));
    assert!(
        dir.path().join(".backlog/tasks/task-0001 - aged.md").exists(),
        "a declined confirmation must not move the file"
    );

    ops()
        .args(["backlog", "cleanup"])
        .current_dir(dir.path())
        .write_stdin("y\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Moved 1 tasks to completed folder."));
    assert!(
        dir.path().join(".backlog/completed/task-0001 - aged.md").exists(),
        "the aged task must land in completed/"
    );
    assert!(
        !dir.path().join(".backlog/tasks/task-0001 - aged.md").exists(),
        "the aged task must leave tasks/"
    );

    ops_in(dir.path(), &["backlog", "task", "list", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0002"))
        .stdout(predicate::str::contains("TASK-0001").not());
}

#[test]
fn cli_backlog_view_json_envelope() {
    let dir = backlog_dir();
    ops_in(dir.path(), &["backlog", "task", "create", "view me", "-d", "the body", "--plain"])
        .success();
    let out = ops_in(dir.path(), &["backlog", "task", "view", "TASK-0001", "--json"])
        .success()
        .get_output()
        .stdout
        .clone();
    let value: serde_json::Value = serde_json::from_slice(&out).expect("valid json");
    assert_eq!(value["schemaVersion"], 1);
    assert_eq!(value["kind"], "task-view");
    assert_eq!(value["task"]["id"], "TASK-0001");
    assert_eq!(value["task"]["description"], "the body");
    assert_eq!(value["task"]["path"], ".backlog/tasks/task-0001 - view-me.md");
}

#[test]
fn cli_backlog_structural_link_primitives() {
    let dir = backlog_dir();
    for title in ["wave parent", "member one", "member two"] {
        ops_in(dir.path(), &["backlog", "task", "create", title, "--plain"]).success();
    }

    ops_in(
        dir.path(),
        &["backlog", "task", "edit", "TASK-0002", "--parent", "TASK-0001", "--plain"],
    )
    .success()
    .stdout(predicate::str::contains("Updated TASK-0002"));
    ops_in(
        dir.path(),
        &[
            "backlog",
            "task",
            "edit",
            "TASK-0003",
            "--parent",
            "TASK-0001",
            "--add-dep",
            "TASK-0001",
            "--plain",
        ],
    )
    .success();

    ops_in(dir.path(), &["backlog", "task", "list", "-p", "TASK-0001", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0002"))
        .stdout(predicate::str::contains("TASK-0003"))
        .stdout(predicate::str::contains("TASK-0001").not());

    ops_in(dir.path(), &["backlog", "task", "list", "--dependents", "TASK-0001", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0003"))
        .stdout(predicate::str::contains("TASK-0002").not());
}

#[test]
fn cli_backlog_structural_unlink_primitives() {
    let dir = backlog_dir();
    for title in ["wave parent", "member one", "member two"] {
        ops_in(dir.path(), &["backlog", "task", "create", title, "--plain"]).success();
    }
    ops_in(
        dir.path(),
        &["backlog", "task", "edit", "TASK-0002", "--parent", "TASK-0001", "--plain"],
    )
    .success();
    ops_in(
        dir.path(),
        &[
            "backlog",
            "task",
            "edit",
            "TASK-0003",
            "--parent",
            "TASK-0001",
            "--add-dep",
            "TASK-0001",
            "--plain",
        ],
    )
    .success();

    ops_in(
        dir.path(),
        &["backlog", "task", "edit", "TASK-0003", "--remove-dep", "TASK-0001", "--plain"],
    )
    .success();
    ops_in(dir.path(), &["backlog", "task", "list", "--dependents", "TASK-0001", "--plain"])
        .success()
        .stdout(predicate::str::is_empty());
    for member in ["TASK-0002", "TASK-0003"] {
        ops_in(dir.path(), &["backlog", "task", "edit", member, "--clear-parent", "--plain"])
            .success();
    }
    ops_in(dir.path(), &["backlog", "task", "list", "-p", "TASK-0001", "--plain"])
        .success()
        .stdout(predicate::str::is_empty());
}

fn seed_backlog_task(dir: &TempDir, sub: &str, id: &str, status: &str) {
    let target = dir.path().join(".backlog").join(sub);
    std::fs::create_dir_all(&target).expect("subdir");
    let digits: String =
        id.trim_start_matches("TASK-").chars().take_while(char::is_ascii_digit).collect();
    std::fs::write(
        target.join(format!("task-{digits:0>4} - x.md")),
        format!(
            "---\nid: {id}\ntitle: 't {id}'\nstatus: {status}\nassignee: []\ncreated_date: '2026-01-01 00:00'\nlabels: []\ndependencies: []\n---\n"
        ),
    )
    .expect("seed task");
}

#[test]
fn cli_about_backlog_counts_completed_and_archived() {
    let dir = backlog_dir();
    seed_backlog_task(&dir, "tasks", "TASK-0001", "Triage");
    seed_backlog_task(&dir, "tasks", "TASK-0002", "Done");
    seed_backlog_task(&dir, "completed", "TASK-0003", "Done");
    seed_backlog_task(&dir, "archive/tasks", "TASK-0004", "Done");
    seed_backlog_task(&dir, "tasks", "TASK-0005", "To Do");

    ops_in(dir.path(), &["about", "backlog"])
        .success()
        .stdout(predicate::str::contains("Backlog overview — 5 tasks, 3 complete (60.0%)"))
        .stdout(predicate::str::contains("Status"))
        .stdout(predicate::str::contains("Live work"))
        .stdout(predicate::str::contains("Activity"));
}

#[test]
fn cli_about_backlog_empty_tree_is_the_notice() {
    let dir = backlog_dir();
    ops_in(dir.path(), &["about", "backlog"])
        .success()
        .stdout(predicate::str::contains("No backlog tasks found."));
}

#[test]
fn cli_about_backlog_missing_tree_is_an_empty_backlog() {
    let dir = temp_dir();
    ops_in(dir.path(), &["about", "backlog"])
        .success()
        .stdout(predicate::str::contains("No backlog tasks found."));
    assert!(!dir.path().join(".backlog").exists());
}

#[test]
fn cli_about_backlog_refresh_flag_is_accepted() {
    let dir = backlog_dir();
    seed_backlog_task(&dir, "tasks", "TASK-0001", "To Do");
    ops_in(dir.path(), &["about", "--refresh", "backlog"])
        .success()
        .stdout(predicate::str::contains("Backlog overview — 1 tasks"));
}

#[test]
fn cli_backlog_definition_of_done_round_trip() {
    let dir = backlog_dir();
    ops_in(
        dir.path(),
        &[
            "backlog",
            "task",
            "create",
            "gated task",
            "--ac",
            "criterion one",
            "--dod",
            "tests pass",
            "--dod",
            "docs updated",
            "--plain",
        ],
    )
    .success()
    .stdout(predicate::str::contains("Created TASK-0001"));

    ops_in(dir.path(), &["backlog", "task", "edit", "TASK-0001", "--check-dod", "2", "--plain"])
        .success();

    ops_in(dir.path(), &["backlog", "task", "view", "TASK-0001", "--plain"])
        .success()
        .stdout(predicate::str::contains("Definition of Done:"))
        .stdout(predicate::str::contains("- [ ] #1 tests pass"))
        .stdout(predicate::str::contains("- [x] #2 docs updated"))
        .stdout(predicate::str::contains("- [ ] #1 criterion one"));

    let json = ops_in(dir.path(), &["backlog", "task", "view", "TASK-0001", "--json"])
        .success()
        .get_output()
        .stdout
        .clone();
    let value: serde_json::Value =
        serde_json::from_slice(&json).expect("view --json is valid JSON");
    assert_eq!(value["task"]["definitionOfDone"][1]["text"], "docs updated");
    assert_eq!(value["task"]["definitionOfDone"][1]["checked"], true);

    ops_in(dir.path(), &["backlog", "task", "edit", "TASK-0001", "--check-dod", "9", "--plain"])
        .failure()
        .stderr(predicate::str::contains("no definition-of-done item #9"));
}

#[test]
fn cli_backlog_wave_list_members_and_dry_run_migrate() {
    let dir = backlog_dir();
    // Pre-migration shape: marker on the assignee.
    ops_in(
        dir.path(),
        &[
            "backlog",
            "task",
            "create",
            "code-review-plan-wave1",
            "-s",
            "To Do",
            "-l",
            "code-review-wave",
            "-a",
            "code-review-wave",
            "--plain",
        ],
    )
    .success();
    for title in ["member one", "member two"] {
        ops_in(dir.path(), &["backlog", "task", "create", title, "-s", "To Do", "--plain"])
            .success();
    }
    ops_in(
        dir.path(),
        &["backlog", "task", "edit", "TASK-0001", "--add-dep", "TASK-0002", "--plain"],
    )
    .success();
    ops_in(dir.path(), &["backlog", "task", "edit", "TASK-0003", "-a", "TASK-0001", "--plain"])
        .success();

    ops_in(dir.path(), &["backlog", "wave", "list", "-s", "To Do", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0001 - code-review-plan-wave1"))
        .stdout(predicate::str::contains("member one").not());

    ops_in(dir.path(), &["backlog", "wave", "members", "TASK-0001", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0002"));

    ops_in(dir.path(), &["backlog", "wave", "migrate", "--dry-run"])
        .success()
        .stdout(predicate::str::contains("Found 1 waves to migrate:"))
        .stdout(predicate::str::contains("Dry run: no files changed."));

    ops_in(dir.path(), &["backlog", "task", "list", "-a", "code-review-wave", "--plain"])
        .success()
        .stdout(predicate::str::contains("TASK-0001"));
}

// Previews never execute.

/// Every exec touches `ran-marker`, so a spawn under a preview leaves evidence.
const MARKER_HOOKS_CONFIG: &str = r#"
[commands.touch-marker]
program = "touch"
args = ["ran-marker"]

[commands.run-before-commit]
commands = ["touch-marker"]

[commands.run-before-push]
commands = ["touch-marker"]
"#;

#[test]
fn cli_dry_run_hooks_print_the_plan_and_run_nothing() {
    with_ops_toml(MARKER_HOOKS_CONFIG, |path| {
        for hook in ["run-before-commit", "run-before-push"] {
            ops()
                .args(["--dry-run", hook])
                .current_dir(path)
                .assert()
                .success()
                .stdout(predicate::str::contains(format!("Command: {hook}")))
                .stdout(predicate::str::contains("touch-marker"));
        }
        assert!(!path.join("ran-marker").exists(), "a hook step ran under --dry-run");
    });
}

#[test]
fn cli_explain_json_runs_nothing_and_is_versioned() {
    with_ops_toml(MARKER_HOOKS_CONFIG, |path| {
        let out = ops()
            .args(["explain", "run-before-commit", "run-before-push", "--json"])
            .current_dir(path)
            .output()
            .expect("run ops explain");
        assert!(out.status.success(), "{out:?}");
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
        assert_eq!(doc["schemaVersion"], 1);
        assert_eq!(doc["commands"][0]["name"], "run-before-commit");
        assert_eq!(doc["steps"][0]["program"], "touch");
        assert!(!path.join("ran-marker").exists(), "ops explain ran a step");
    });
}

#[test]
fn cli_backlog_task_create_dry_run_is_refused_and_writes_nothing() {
    let dir = temp_dir();
    ops().args(["backlog", "init"]).current_dir(dir.path()).assert().success();
    ops()
        .args(["backlog", "task", "create", "x", "--dry-run", "--plain"])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("--dry-run is not supported"));
    let tasks = std::fs::read_dir(dir.path().join(".backlog/tasks")).expect("tasks dir").count();
    assert_eq!(tasks, 0, "no task file may be written under --dry-run");
}
