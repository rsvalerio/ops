use super::*;

mod release;

use ops_core::test_utils::{canonical_tempdir, git_fixture};
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) {
    git_fixture(dir, args).expect("git fixture");
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["commit", "-q", "--allow-empty", "-m", message]);
}

fn write(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
    std::fs::write(path, content).expect("write");
}

/// A one-crate repository on `main` with one `chore` commit.
fn repo() -> TempDir {
    let dir = canonical_tempdir().expect("tempdir");
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "t"]);
    git(root, &["config", "user.email", "t@example.com"]);
    git(root, &["config", "commit.gpgsign", "false"]);
    git(root, &["remote", "add", "origin", "https://github.com/o/r.git"]);
    write(root, "Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.0.0\"\n");
    git(root, &["add", "."]);
    commit(root, "chore: start");
    dir
}

fn config(toml: &str) -> BumpSection {
    toml::from_str(toml).expect("bump section")
}

fn bump(dir: &Path, config: &BumpSection, options: &BumpOptions) -> Result<String, BumpError> {
    let mut out = Vec::new();
    run_bump(dir, config, options, &mut out)?;
    Ok(String::from_utf8(out).expect("utf-8"))
}

fn preview(dir: &Path, config: &BumpSection, options: &BumpOptions) -> Result<String, BumpError> {
    bump(dir, config, &BumpOptions { dry_run: true, ..options.clone() })
}

fn text(dir: &Path) -> String {
    preview(dir, &BumpSection::default(), &BumpOptions::default()).expect("preview")
}

fn version(version: &str) -> BumpOptions {
    BumpOptions { version: Some(version.to_owned()), ..BumpOptions::default() }
}

#[track_caller]
fn assert_refused(result: Result<String, BumpError>, reason: &str) {
    match result {
        Err(BumpError::Refused(message)) => {
            assert!(message.contains(reason), "{message:?} does not mention {reason:?}");
        }
        other => panic!("expected a refusal about {reason:?}, got {other:?}"),
    }
}

#[track_caller]
fn assert_refuses(dir: &Path, reason: &str) {
    assert_refused(preview(dir, &BumpSection::default(), &BumpOptions::default()), reason);
}

#[test]
fn the_highest_release_called_for_wins_and_bad_messages_are_skipped() {
    let dir = repo();
    let root = dir.path();
    assert_eq!(text(root), "nothing to release\n");
    commit(root, "fix: a");
    assert_eq!(text(root), "v0.0.1 (patch, 2 commits, 0 skipped)\n");
    commit(root, "feat: b");
    commit(root, "fix: c");
    commit(root, "wave12: d");
    assert_eq!(text(root), "v0.1.0 (minor, 5 commits, 1 skipped)\n");
}

#[test]
fn the_range_starts_at_the_highest_reachable_stable_tag() {
    let dir = repo();
    let root = dir.path();
    git(root, &["tag", "v0.10.0"]);
    commit(root, "feat: a");
    git(root, &["tag", "v0.9.0"]);
    git(root, &["tag", "other-9.0.0"]);
    commit(root, "fix: b");
    assert_eq!(text(root), "v0.11.0 (minor, 2 commits, 0 skipped)\n");
    git(root, &["tag", "v0.11.0"]);
    assert_eq!(text(root), "nothing to release\n");
}

#[test]
fn a_breaking_change_is_minor_on_0_x_and_major_from_1_0() {
    let dir = repo();
    let root = dir.path();
    commit(root, "chore!: drop a");
    assert_eq!(text(root), "nothing to release\n", "a first release breaks nothing");
    git(root, &["tag", "v0.4.0"]);
    assert_eq!(text(root), "nothing to release\n");
    for breaking in ["chore!: b", "fix(api)!: b", "fix: b\n\nBREAKING CHANGE: c"] {
        commit(root, breaking);
        assert_eq!(text(root), "v0.5.0 (minor, 1 commit, 0 skipped)\n", "{breaking}");
        git(root, &["reset", "-q", "--hard", "v0.4.0"]);
    }
    commit(root, "fix: a\n\nfix!: is only quoted here");
    assert_eq!(text(root), "v0.4.1 (patch, 1 commit, 0 skipped)\n");
    git(root, &["tag", "v1.0.0"]);
    commit(root, "refactor: b\n\nBREAKING CHANGE: c");
    assert_eq!(text(root), "v2.0.0 (major, 1 commit, 0 skipped)\n");
}

#[test]
fn merge_commits_do_not_count_but_the_commits_they_bring_do() {
    let dir = repo();
    let root = dir.path();
    git(root, &["tag", "v0.1.0"]);
    git(root, &["switch", "-q", "-c", "side"]);
    commit(root, "fix: side");
    git(root, &["switch", "-q", "main"]);
    git(root, &["merge", "-q", "--no-ff", "-m", "feat: merge side", "side"]);
    assert_eq!(text(root), "v0.1.1 (patch, 1 commit, 0 skipped)\n");
}

#[test]
fn json_reports_both_outcomes() {
    let dir = repo();
    let root = dir.path();
    git(root, &["tag", "v0.1.0"]);
    let json = |options: BumpOptions| -> serde_json::Value {
        let options = BumpOptions { json: true, ..options };
        let out = preview(root, &BumpSection::default(), &options).expect("preview");
        serde_json::from_str(&out).expect("json")
    };
    let nothing = json(BumpOptions::default());
    assert_eq!(nothing["outcome"], "nothing");
    assert_eq!(nothing["tag"], serde_json::Value::Null);

    commit(root, "feat: a");
    let base = git::run(root, ["rev-parse", "HEAD"]).expect("rev-parse");
    let expected = serde_json::json!({
        "outcome": "released", "dry_run": true, "tag": "v0.2.0", "version": "0.2.0",
        "previous": "v0.1.0", "base": base.trim(), "bump": "minor", "commits": 1, "skipped": 0,
    });
    assert_eq!(json(BumpOptions::default()), expected);
    assert_eq!(json(version("1.0.0"))["bump"], serde_json::Value::Null);
}

#[test]
fn an_explicit_version_must_be_plain_above_the_latest_and_have_commits() {
    let dir = repo();
    let root = dir.path();
    let ask = |v: &str| preview(root, &BumpSection::default(), &version(v));
    git(root, &["tag", "v0.2.0"]);
    assert_refused(ask("1.0.0"), "no commits since 0.2.0");
    commit(root, "docs: a");
    assert_eq!(ask("1.0.0").expect("preview"), "v1.0.0 (1 commit, 0 skipped)\n");
    for bad in ["v1.0.0", "1.0", "1.0.0-rc.1", "1.0.0+b", ""] {
        assert_refused(ask(bad), "plain x.y.z");
    }
    for low in ["0.2.0", "0.1.9"] {
        assert_refused(ask(low), "not above the latest version");
    }
}

#[test]
fn only_a_configured_branch_releases() {
    let dir = repo();
    let root = dir.path();
    git(root, &["switch", "-q", "-c", "release/1"]);
    assert_refuses(root, "the branch release/1 is not one to release from");
    let options = BumpOptions::default();
    let allowed = config("branches = [\"main\", \"release/*\"]");
    assert_eq!(preview(root, &allowed, &options).expect("preview"), "nothing to release\n");
    assert_refused(preview(root, &config("branches = [\"[\"]"), &options), "[bump] branches");
    git(root, &["checkout", "-q", "--detach"]);
    assert_refused(preview(root, &config("branches = [\"*\"]"), &options), "HEAD is detached");
}

#[test]
fn a_modified_tracked_file_is_refused_and_an_untracked_one_is_not() {
    let dir = repo();
    let root = dir.path();
    write(root, "notes.txt", "x");
    assert_eq!(text(root), "nothing to release\n");
    write(root, "Cargo.toml", "[package]\nname = \"b\"\nversion = \"0.1.0\"\n");
    assert_refuses(root, "Cargo.toml has uncommitted changes");
}

/// Resolved to what HEAD has, a merge leaves `git status` empty.
#[test]
fn a_pending_operation_is_refused() {
    let dir = repo();
    let root = dir.path();
    git(root, &["switch", "-q", "-c", "side"]);
    commit(root, "fix: side");
    git(root, &["switch", "-q", "main"]);
    commit(root, "feat: a");
    git(root, &["merge", "-q", "--no-ff", "--no-commit", "-s", "ours", "side"]);
    assert_refuses(root, "a merge is in progress");
    git(root, &["merge", "--abort"]);
    assert_eq!(text(root), "v0.1.0 (minor, 2 commits, 0 skipped)\n");
    write(root, ".git/CHERRY_PICK_HEAD", "");
    assert_refuses(root, "a cherry-pick is in progress");
}

#[test]
fn a_file_the_bump_would_write_must_be_tracked() {
    let dir = repo();
    let root = dir.path();
    write(root, "Cargo.lock", "");
    assert_refuses(root, "Cargo.lock exists but git does not track it");
    git(root, &["add", "Cargo.lock"]);
    commit(root, "chore: lock");
    write(root, "CHANGELOG.md", "");
    assert_refuses(root, "CHANGELOG.md exists but git does not track it");
    git(root, &["add", "CHANGELOG.md"]);
    commit(root, "chore: changelog");
    let dotted = config("changelog = \"./CHANGELOG.md\"");
    preview(root, &dotted, &BumpOptions::default()).expect("a leading dot is the same file");
}

#[test]
fn a_changelog_outside_the_repository_or_in_cargos_files_is_refused() {
    let dir = repo();
    for path in ["../CHANGELOG.md", "/tmp/CHANGELOG.md", "docs/../../x"] {
        let config = config(&format!("changelog = {path:?}"));
        let result = preview(dir.path(), &config, &BumpOptions::default());
        assert_refused(result, "is outside the repository");
    }
    for path in ["Cargo.toml", "./Cargo.lock", "crates/a/cargo.toml"] {
        let config = config(&format!("changelog = {path:?}"));
        let result = preview(dir.path(), &config, &BumpOptions::default());
        assert_refused(result, "belongs to cargo");
    }
    let result = preview(dir.path(), &config("changelog = \"\""), &BumpOptions::default());
    assert_refused(result, "is not a file");
}

#[cfg(unix)]
#[test]
fn a_symlink_on_the_way_to_a_written_file_is_refused() {
    let dir = repo();
    let root = dir.path();
    std::fs::create_dir(root.join("real")).expect("dir");
    std::os::unix::fs::symlink("real", root.join("docs")).expect("symlink");
    let config = config("changelog = \"docs/CHANGELOG.md\"");
    assert_refused(preview(root, &config, &BumpOptions::default()), "goes through a symlink");
}

#[test]
fn a_taken_tag_and_a_higher_pre_release_are_refused_on_any_branch() {
    let dir = repo();
    let root = dir.path();
    git(root, &["tag", "v0.1.0"]);
    git(root, &["switch", "-q", "-c", "side"]);
    commit(root, "feat: side");
    git(root, &["tag", "v0.2.0"]);
    git(root, &["switch", "-q", "main"]);
    commit(root, "feat: a");
    assert_refuses(root, "the tag v0.2.0 already exists");
    git(root, &["tag", "v0.1.0-rc.1", "side"]);
    assert_refuses(root, "the tag v0.2.0 already exists");
    git(root, &["tag", "v0.3.0-rc.1", "side"]);
    assert_refuses(root, "the pre-release tag v0.3.0-rc.1 is above");
}

#[test]
fn a_subdirectory_and_a_shallow_clone_are_refused() {
    let dir = repo();
    let root = dir.path();
    commit(root, "feat: a");
    std::fs::create_dir(root.join("sub")).expect("dir");
    assert_refuses(&root.join("sub"), "from the root of the repository");
    let url = format!("file://{}", root.display());
    git(root, &["clone", "-q", "--depth=1", &url, "clone"]);
    assert_refuses(&root.join("clone"), "a shallow clone");
}

#[test]
fn a_tag_git_cannot_create_is_refused() {
    let dir = repo();
    let root = dir.path();
    let options = BumpOptions::default();
    for prefix in ["bad tag ", "-", "a..", "/"] {
        let config = config(&format!("tag_prefix = {prefix:?}"));
        assert_refused(preview(root, &config, &options), "does not make a valid tag name");
    }
    commit(root, "feat: a");
    git(root, &["tag", "release"]);
    let nested = config("tag_prefix = \"release/\"");
    assert_refused(preview(root, &nested, &options), "beside the tag release");
    git(root, &["tag", "v0.1.0/notes"]);
    assert_refuses(root, "beside the tag v0.1.0/notes");
}

#[test]
fn an_explicit_version_can_release_a_lone_merge() {
    let dir = repo();
    let root = dir.path();
    git(root, &["switch", "-q", "-c", "side"]);
    commit(root, "fix: side");
    git(root, &["tag", "v0.1.0"]);
    git(root, &["switch", "-q", "main"]);
    git(root, &["merge", "-q", "--no-ff", "-m", "Merge side", "side"]);
    assert_eq!(text(root), "nothing to release\n");
    let asked = preview(root, &BumpSection::default(), &version("0.2.0"));
    assert_eq!(asked.expect("preview"), "v0.2.0 (0 commits, 0 skipped)\n");
}

#[test]
fn files_git_does_not_check_are_refused() {
    let dir = repo();
    let root = dir.path();
    for (set, unset) in
        [("--skip-worktree", "--no-skip-worktree"), ("--assume-unchanged", "--no-assume-unchanged")]
    {
        git(root, &["update-index", set, "Cargo.toml"]);
        assert_refuses(root, "git does not check Cargo.toml");
        git(root, &["update-index", unset, "Cargo.toml"]);
    }
    assert_eq!(text(root), "nothing to release\n");
}

/// A stale index entry makes a plain `git status` ask the monitor and rewrite the index.
#[cfg(unix)]
#[test]
fn a_preview_runs_no_monitor_hook_and_leaves_the_index_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = repo();
    let root = dir.path();
    let hook = root.join("monitor");
    write(root, "monitor", "#!/bin/sh\ntouch \"$(dirname \"$0\")/ran\"\n");
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    git(root, &["config", "core.fsmonitor", hook.to_str().expect("utf-8")]);
    let manifest = std::fs::File::options().write(true).open(root.join("Cargo.toml"));
    manifest.expect("open").set_modified(std::time::UNIX_EPOCH).expect("set mtime");
    let index = || std::fs::read(root.join(".git/index")).expect("index");
    let before = index();
    assert_eq!(text(root), "nothing to release\n");
    assert!(index() == before, "the index was rewritten");
    assert!(!root.join("ran").exists(), "the monitor hook ran");
}

#[test]
fn origin_must_name_an_owner_and_a_repository() {
    let dir = repo();
    git(dir.path(), &["remote", "set-url", "origin", "/srv/secret"]);
    assert_refuses(dir.path(), "names no owner and repository");
    git(dir.path(), &["remote", "remove", "origin"]);
    assert_refuses(dir.path(), "no origin remote");

    for url in [
        "https://github.com/o/r",
        "https://token@github.com/o/r.git/",
        "ssh://git@github.com:22/o/r.git",
        "git@github.com:o/r.git",
        "h:o/r.git",
    ] {
        assert_eq!(owner_and_repository(url), Some(("o", "r")), "{url}");
    }
    for url in [
        "https://github.com/o",
        "https:///o/r.git",
        "https://token@/o/r",
        "https://github.com/o/r?x=1",
        "https://github.com/o/r#x",
        "file:///srv/o/r",
        "C:/o/r",
        "C:\\o\\r",
        "./a:b/c",
        "git@h:a/b/c",
        "",
    ] {
        assert_eq!(owner_and_repository(url), None, "{url}");
    }
}
