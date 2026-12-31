//! The scaffolded hooks, run by git in throwaway clones, with stand-ins for mise and the tools.

use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::path::PathBuf;
use std::process::Command;

use ops_core::subprocess::output_locked;
use ops_core::test_utils::{git_fixture, skip_precondition};

use super::*;

/// Logs its name and arguments, and fails when `$FAIL` names it.
const STAND_IN: &str = "#!/bin/sh\n\
    echo \"${0##*/} $*\" >>\"$LOG\"\n\
    [ \"${0##*/}\" != \"${FAIL:-}\" ]\n";
const MISE_STAND_IN: &str =
    "#!/bin/sh\n[ \"$1 $2\" = 'exec --' ] || exit 9\nshift 2\nexec \"$@\"\n";
/// A hook as `ops run-before-push install` leaves in git's own directory.
const OWN: &str = "#!/bin/sh\necho \"own ${0##*/} $#\" >>\"$LOG\"\n[ \"${FAIL:-}\" != own ]\n";
const OWN_PUSH: &str = "#!/bin/sh\necho \"own pre-push $1 $(cut -d' ' -f3)\" >>\"$LOG\"\n";

struct Clone {
    dir: tempfile::TempDir,
    main: PathBuf,
    linked: PathBuf,
}

fn script(path: &Path, text: &str) {
    std::fs::write(path, text).expect("script");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

impl Clone {
    /// A repository with the scaffold committed, a linked worktree, and a remote to push to.
    fn new() -> Self {
        let dir = canonical_tempdir().expect("tempdir");
        let (main, linked) = (dir.path().join("main"), dir.path().join("linked tree"));
        let bin = dir.path().join("bin");
        std::fs::create_dir(&main).expect("main");
        std::fs::create_dir(&bin).expect("bin");
        for tool in [GITLEAKS, "ops"] {
            script(&bin.join(tool), STAND_IN);
        }
        script(&bin.join("mise"), MISE_STAND_IN);

        std::fs::write(main.join(MISE), MISE_TOML).expect("mise.toml");
        scaffold_commits(&main, false, None).expect("scaffold");
        let git = |args: &[&str]| git_fixture(&main, args).expect("git");
        git(&["init", "-q", "-b", "main", "."]);
        git(&["config", "user.name", "t"]);
        git(&["config", "user.email", "t@example.invalid"]);
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "feat: scaffold"]);
        git(&["worktree", "add", "-q", "-b", "topic", linked.to_str().expect("utf-8")]);
        git(&["init", "-q", "--bare", "../remote"]);
        git(&["remote", "add", "origin", "../remote"]);
        let hooks = main.join(".git/hooks");
        std::fs::create_dir_all(&hooks).expect("hooks");
        Self { dir, main, linked }
    }

    fn own(&self, name: &str, text: &str) -> PathBuf {
        let path = self.main.join(".git/hooks").join(name);
        script(&path, text);
        path
    }

    /// Run `argv` in `cwd` with the stand-ins first on `PATH`; its success, stderr and the log.
    fn run(&self, cwd: &Path, argv: &[&str], fail: &str) -> (bool, String, Vec<String>) {
        let log = self.dir.path().join("log");
        std::fs::write(&log, "").expect("log");
        let path = std::env::join_paths(
            std::iter::once(self.dir.path().join("bin"))
                .chain(std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))),
        )
        .expect("PATH");
        let output = output_locked(
            Command::new(argv[0])
                .args(&argv[1..])
                .current_dir(cwd)
                .env("PATH", path)
                .env("LOG", &log)
                .env("FAIL", fail)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE"),
        )
        .expect("spawn");
        let log = std::fs::read_to_string(&log).expect("log");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            log.lines().map(str::to_owned).collect(),
        )
    }

    /// Run `[commands.hooks]` as `.ops.toml` declares it.
    fn enable(&self, cwd: &Path) -> (bool, String) {
        let config: toml::Table =
            std::fs::read_to_string(cwd.join(OPS_TOML)).expect("read").parse().expect("parse");
        let spec = &config["commands"]["hooks"];
        let mut argv = vec![spec["program"].as_str().expect("program")];
        argv.extend(spec["args"].as_array().expect("args").iter().filter_map(Value::as_str));
        let (ok, stderr, _) = self.run(cwd, &argv, "");
        (ok, stderr)
    }

    fn hooks_path(&self) -> Option<String> {
        let config = std::fs::read_to_string(self.main.join(".git/config")).expect("config");
        config.lines().find_map(|l| Some(l.trim().strip_prefix("hooksPath = ")?.to_owned()))
    }

    fn commit(&self, cwd: &Path, fail: &str) -> (bool, String, Vec<String>) {
        self.run(cwd, &["git", "commit", "-q", "--allow-empty", "-m", "feat: x"], fail)
    }
}

fn starts(log: &[String], want: &[&str]) {
    assert_eq!(log.len(), want.len(), "{log:?}");
    for (line, want) in log.iter().zip(want) {
        assert!(line.starts_with(want), "{want:?} in {log:?}");
    }
}

#[test]
fn each_hook_checks_then_runs_the_clones_own_from_any_worktree() {
    let clone = Clone::new();
    clone.own("pre-commit", OWN);
    clone.own("commit-msg", OWN);
    clone.own("pre-push", OWN_PUSH);
    for cwd in [&clone.main, &clone.linked] {
        let (ok, stderr) = clone.enable(cwd);
        assert!(ok, "{stderr}");
        assert_eq!(clone.hooks_path().as_deref(), Some(".githooks"));

        let (ok, stderr, log) = clone.commit(cwd, "");
        assert!(ok, "{stderr}");
        starts(
            &log,
            &[
                "gitleaks git --pre-commit --staged",
                "own pre-commit 0",
                "ops lint-commits --file",
                "own commit-msg 1",
            ],
        );

        // The own hook reads the refs git writes to standard input.
        let (ok, stderr, log) = clone.run(cwd, &["git", "push", "-q", "origin", "HEAD"], "");
        assert!(ok, "{stderr}");
        let branch = if *cwd == clone.main { "main" } else { "topic" };
        assert_eq!(log, [format!("own pre-push origin refs/heads/{branch}")]);

        // Enabling again changes nothing.
        assert!(clone.enable(cwd).0);
        git_fixture(&clone.main, &["config", "--unset", "core.hooksPath"]).expect("unset");
    }
}

#[test]
fn a_failing_check_or_own_hook_refuses_the_commit() {
    let clone = Clone::new();
    clone.own("pre-commit", OWN);
    assert!(clone.enable(&clone.main).0);
    for cwd in [&clone.main, &clone.linked] {
        for (fail, want) in [
            (GITLEAKS, &["gitleaks"][..]),
            ("own", &["gitleaks", "own pre-commit"]),
            ("ops", &["gitleaks", "own pre-commit", "ops"]),
        ] {
            let (ok, _, log) = clone.commit(cwd, fail);
            assert!(!ok, "{fail} failed and the commit went through");
            starts(&log, want);
        }
    }
}

#[test]
fn an_own_hook_git_would_skip_or_that_is_the_same_file_does_not_run() {
    let clone = Clone::new();
    let inactive = clone.own("pre-commit", OWN);
    std::fs::set_permissions(&inactive, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    symlink("../../.githooks/commit-msg", clone.main.join(".git/hooks/commit-msg")).expect("link");
    // A copy left in place is run once by .githooks, and must not run itself again.
    clone.own("pre-push", include_str!("../../../templates/commits/pre-push"));
    assert!(clone.enable(&clone.main).0);

    let (ok, stderr, log) = clone.commit(&clone.main, "");
    assert!(ok, "{stderr}");
    starts(&log, &["gitleaks", "ops lint-commits"]);
    let (ok, stderr, _) = clone.run(&clone.main, &["git", "push", "-q", "origin", "HEAD"], "");
    assert!(ok, "{stderr}");
}

#[test]
fn hooks_refuses_when_another_hook_would_stop_running() {
    let clone = Clone::new();
    let other = clone.own("post-checkout", OWN);
    clone.own("prepare-commit-msg.sample", OWN);
    for cwd in [&clone.main, &clone.linked] {
        let (ok, stderr) = clone.enable(cwd);
        assert!(!ok);
        assert!(stderr.contains("stop running: post-checkout."), "{stderr}");
        assert_eq!(clone.hooks_path(), None);
    }
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    let (ok, stderr) = clone.enable(&clone.linked);
    assert!(ok, "an inactive hook and a sample are not in the way: {stderr}");
}

#[test]
fn hooks_refuses_when_git_would_skip_a_hook() {
    let clone = Clone::new();
    for cwd in [&clone.main, &clone.linked] {
        let hook = cwd.join(".githooks/pre-commit");
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o644)).expect("chmod");
        let (ok, stderr) = clone.enable(cwd);
        assert!(!ok && stderr.contains(".githooks/pre-commit is not executable"), "{stderr}");
        std::fs::remove_file(&hook).expect("rm");
        let (ok, stderr) = clone.enable(cwd);
        assert!(!ok && stderr.contains(".githooks/pre-commit is missing"), "{stderr}");
        assert_eq!(clone.hooks_path(), None);
    }
}

#[test]
fn hooks_refuses_in_a_project_below_the_top_of_its_repository() {
    let clone = Clone::new();
    let project = clone.main.join("rust/app");
    std::fs::create_dir_all(&project).expect("project");
    std::fs::write(project.join(MISE), MISE_TOML).expect("mise.toml");
    scaffold_commits(&project, false, None).expect("scaffold");
    let (ok, stderr) = clone.enable(&project);
    assert!(!ok && stderr.contains("this project is in rust/app of its git"), "{stderr}");
    assert_eq!(clone.hooks_path(), None);
}

#[test]
fn hooks_refuses_to_replace_another_hooks_path() {
    let clone = Clone::new();
    git_fixture(&clone.main, &["config", "core.hooksPath", ".husky"]).expect("config");
    for cwd in [&clone.main, &clone.linked] {
        let (ok, stderr) = clone.enable(cwd);
        assert!(!ok);
        assert!(stderr.contains("already .husky"), "{stderr}");
        assert_eq!(clone.hooks_path().as_deref(), Some(".husky"));
    }
}

#[test]
fn the_scripts_run_under_sh_and_dash() {
    let clone = Clone::new();
    clone.own("commit-msg", OWN);
    std::fs::write(clone.linked.join("message"), "feat: x\n").expect("message");
    for shell in ["/bin/sh", "dash"] {
        if output_locked(Command::new(shell).args(["-c", ":"])).is_err() {
            skip_precondition(shell, "not installed");
            continue;
        }
        let run = |argv: &[&str], fail| clone.run(&clone.linked, argv, fail);
        let (ok, stderr, log) = run(&[shell, ".githooks/commit-msg", "message"], "");
        assert!(ok, "{shell}: {stderr}");
        assert_eq!(log, ["ops lint-commits --file message", "own commit-msg 1"], "{shell}");
        assert!(!run(&[shell, ".githooks/pre-commit"], GITLEAKS).0, "{shell}");
        let (ok, stderr, _) = run(&[shell, ".githooks/pre-commit"], "");
        assert!(ok && stderr.is_empty(), "{shell}: {stderr}");

        let other = clone.own("post-merge", OWN);
        let (ok, stderr, _) = run(&[shell, ".githooks/enable"], "");
        assert!(!ok && stderr.contains("post-merge"), "{shell}: {stderr}");
        std::fs::remove_file(other).expect("rm");
        let (ok, stderr, _) = run(&[shell, ".githooks/enable"], "");
        assert!(ok, "{shell}: {stderr}");
    }
}

#[test]
fn hooks_are_written_executable_and_the_check_wants_them_so() {
    let dir = scaffolded();
    let hook = dir.path().join(".githooks/pre-push");
    let mode = || std::fs::metadata(&hook).expect("hook").permissions().mode() & 0o777;
    assert_eq!(mode(), 0o755);
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    assert_eq!(drift(&dir), [".githooks/pre-push"]);
    scaffold_commits(dir.path(), true, None).expect("scaffold --force");
    assert_eq!(mode(), 0o755);
}

#[test]
fn a_symlink_out_of_the_repo_is_never_written_or_read_through() {
    let outside = canonical_tempdir().expect("tempdir");
    let target = outside.path().join("target");
    std::fs::write(&target, "outside\n").expect("target");

    let dir = project();
    symlink(outside.path(), dir.path().join(".githooks")).expect("link");
    scaffold_commits(dir.path(), true, None).expect_err("a symlinked directory");
    check_commits(dir.path(), &IndexMap::new()).expect_err("a symlinked directory");
    assert!(!outside.path().join("pre-commit").exists());

    let dir = scaffolded();
    let hook = dir.path().join(".githooks/pre-commit");
    std::fs::remove_file(&hook).expect("rm");
    symlink(&target, &hook).expect("link");
    let written = scaffold_commits(dir.path(), false, None).expect("scaffold");
    assert!(written.iter().all(|w| w.outcome == Outcome::Kept), "{written:?}");
    check_commits(dir.path(), &IndexMap::new()).expect_err("a symlinked hook");
    scaffold_commits(dir.path(), true, None).expect("scaffold --force");
    assert!(!hook.symlink_metadata().expect("hook").file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(&target).expect("target"), "outside\n");
    let mode = std::fs::metadata(&target).expect("target").permissions().mode();
    assert_eq!(mode & 0o111, 0, "the link's target was made executable");
}
