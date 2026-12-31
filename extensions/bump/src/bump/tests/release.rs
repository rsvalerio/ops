//! The bumps that write: what they leave behind, and that a failed one leaves nothing.

use std::collections::BTreeMap;

use super::*;

fn output(dir: &Path, args: &[&str]) -> String {
    git::run(dir, args).expect("git")
}

/// A repository released as v0.1.0, with a lockfile, a changelog-less history and a `feat` since.
fn releasable() -> TempDir {
    let dir = repo();
    let root = dir.path();
    write(root, "Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    write(root, "Cargo.lock", "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\n");
    write(root, "src/lib.rs", "");
    git(root, &["add", "."]);
    commit(root, "chore: a crate");
    git(root, &["tag", "v0.1.0"]);
    commit(root, "feat: something to release");
    dir
}

fn files(root: &Path, dir: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            if path.file_name() != Some(OsStr::new(".git")) {
                let name = path.strip_prefix(root).expect("below the root").to_owned();
                found.insert(name, b"a directory".to_vec());
                files(root, &path, found);
            }
        } else {
            let name = path.strip_prefix(root).expect("below the root").to_owned();
            found.insert(name, std::fs::read(&path).expect("read"));
        }
    }
}

/// Everything a bump may touch: HEAD, the refs, the index, the files and the directories.
fn state(root: &Path) -> (String, String, String, BTreeMap<PathBuf, Vec<u8>>) {
    let mut found = BTreeMap::new();
    files(root, root, &mut found);
    (
        output(root, &["symbolic-ref", "HEAD"]),
        output(
            root,
            &["for-each-ref", "--format=%(refname) %(objectname)", "refs/tags", "refs/heads/main"],
        ),
        output(root, &["status", "--porcelain"]),
        found,
    )
}

fn with_hook(hook: &str) -> BumpSection {
    BumpSection { pre_hooks: Some(vec![hook.to_owned()]), ..BumpSection::default() }
}

#[test]
fn a_release_is_one_commit_and_a_lightweight_tag() {
    let dir = releasable();
    let root = dir.path();
    write(root, "notes.txt", "mine");
    let base = output(root, &["rev-parse", "HEAD"]);
    let out = bump(root, &BumpSection::default(), &BumpOptions::default()).expect("released");
    assert_eq!(out, "v0.2.0 (minor, 1 commit, 0 skipped)\n");

    assert_eq!(output(root, &["rev-parse", "HEAD^"]), base);
    assert_eq!(output(root, &["cat-file", "-t", "v0.2.0"]), "commit\n");
    assert_eq!(output(root, &["rev-parse", "v0.2.0"]), output(root, &["rev-parse", "HEAD"]));
    assert_eq!(output(root, &["log", "-1", "--format=%B"]).trim_end(), "chore(version): v0.2.0");
    assert_eq!(output(root, &["status", "--porcelain"]), "?? notes.txt\n");
    let changed = output(root, &["show", "--format=", "--name-status", "HEAD"]);
    assert_eq!(changed, "A\tCHANGELOG.md\nM\tCargo.lock\nM\tCargo.toml\n");
    for file in ["Cargo.toml", "Cargo.lock"] {
        let text = std::fs::read_to_string(root.join(file)).expect("read");
        assert!(text.contains("version = \"0.2.0\""), "{text}");
    }

    assert_eq!(text(root), "nothing to release\n");
    commit(root, "fix: something else");
    bump(root, &BumpSection::default(), &BumpOptions::default()).expect("released again");
    let log = std::fs::read_to_string(root.join("CHANGELOG.md")).expect("changelog");
    let (newer, older) = log.split_once("## [v0.2.0]").expect("the first section");
    assert!(newer.contains("- - -\n## [v0.2.1](https://github.com/o/r/compare/"), "{newer}");
    assert!(older.ends_with("cocogitto).\n"), "{older}");
}

#[test]
fn a_developers_hooks_and_signing_change_nothing() {
    let dir = releasable();
    let root = dir.path();
    for hook in
        ["pre-commit", "commit-msg", "prepare-commit-msg", "post-commit", "reference-transaction"]
    {
        let path = format!(".git/hooks/{hook}");
        write(root, &path, "#!/bin/sh\ntouch \"$(git rev-parse --git-dir)/ran\"\nexit 1\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(root.join(path), mode).expect("chmod");
        }
    }
    for (key, value) in
        [("commit.gpgsign", "true"), ("tag.gpgsign", "true"), ("gpg.program", "no-such-gpg")]
    {
        git(root, &["config", key, value]);
    }
    bump(root, &BumpSection::default(), &BumpOptions::default()).expect("released");
    assert!(!root.join(".git/ran").exists(), "a git hook ran");
    assert!(!output(root, &["cat-file", "-p", "HEAD"]).contains("gpgsig"));
    assert_eq!(output(root, &["cat-file", "-t", "v0.2.0"]), "commit\n");
}

#[test]
fn hooks_get_the_versions_and_their_changes_are_committed() {
    let dir = releasable();
    let root = dir.path();
    write(root, "mine.txt", "mine");
    write(root, ".gitignore", "ignored\n");
    git(root, &["add", ".gitignore"]);
    commit(root, "chore: ignore");
    let config = config(
        "skip_ci = \"[no ci]\"\npre_hooks = [\n\
         \"echo {{version}} {{ version_tag }} {{latest}} {{latest_tag}} > made.txt\",\n\
         \"grep -q 0.2.0 Cargo.toml && echo '//' >> src/lib.rs && touch ignored && git add mine.txt\",\n]",
    );
    let options = BumpOptions { skip_ci: true, ..BumpOptions::default() };
    bump(root, &config, &options).expect("released");
    let made = std::fs::read_to_string(root.join("made.txt")).expect("made");
    assert_eq!(made, "0.2.0 v0.2.0 0.1.0 v0.1.0\n");
    let changed = output(root, &["show", "--format=%s", "--name-only", "HEAD"]);
    let expected = "chore(version): v0.2.0 [no ci]\n\nCHANGELOG.md\nCargo.lock\nCargo.toml\nmade.txt\nsrc/lib.rs\n";
    assert_eq!(changed, expected);
    assert_eq!(output(root, &["status", "--porcelain"]), "?? mine.txt\n");
}

#[test]
fn an_unknown_placeholder_is_refused_even_with_nothing_to_release() {
    let dir = repo();
    let root = dir.path();
    let options = BumpOptions::default();
    let unknown = with_hook("x {{verison}}");
    assert_refused(preview(root, &unknown, &options), "{{verison}}");
    assert_refused(preview(root, &with_hook("x {{latest}}"), &options), "there is none yet");
    let braces = with_hook("x {{");
    assert_eq!(preview(root, &braces, &options).expect("preview"), "nothing to release\n");
}

/// Forge's runners have no such wrapper, and cargo probes rustc through it.
#[test]
fn a_rustc_wrapper_does_not_reach_the_hooks() {
    let dir = releasable();
    let root = dir.path();
    write(root, ".cargo/config.toml", "[build]\nrustc-wrapper = \"no-such-wrapper\"\n");
    git(root, &["add", ".cargo"]);
    commit(root, "chore: a wrapper");
    let check =
        "[ \"${RUSTC_WRAPPER-unset}\" = '' ] && [ \"${RUSTC_WORKSPACE_WRAPPER-unset}\" = '' ]";
    let metadata = "cargo metadata --format-version 1 --offline > /dev/null";
    let hooks = vec![check.to_owned(), metadata.to_owned()];
    let config = BumpSection { pre_hooks: Some(hooks), ..BumpSection::default() };
    bump(root, &config, &BumpOptions::default()).expect("released");
}

#[test]
fn a_failing_hook_undoes_everything_it_and_the_bump_did() {
    let undone = "mkdir -p made/deep && touch new made/deep/by-hook empty/new;";
    for (hook, reason) in [
        ("exit 7", "exit 7"),
        ("rm Cargo.toml src/lib.rs; git add -A; exit 1", "failed"),
        ("git tag -d v0.1.0; git tag extra; git tag v0.2.0; exit 1", "failed"),
        ("git commit -qam mine; exit 1", "failed"),
        ("git switch -qc other; git commit -qam mine; exit 1", "failed"),
    ] {
        let dir = releasable();
        let root = dir.path();
        write(root, "mine.txt", "mine");
        std::fs::create_dir(root.join("empty")).expect("dir");
        let before = state(root);
        let config = with_hook(&format!("{undone} {hook}"));
        match bump(root, &config, &BumpOptions::default()) {
            Err(BumpError::Hook(message)) => assert!(message.contains(reason), "{message}"),
            other => panic!("expected a failed hook for {hook:?}, got {other:?}"),
        }
        assert_eq!(state(root), before, "{hook}");
    }
}

#[test]
fn a_failure_after_the_hooks_undoes_the_bump() {
    for (hook, reason) in [
        ("git commit -qam mine", "a hook moved HEAD"),
        ("git switch -qc other", "changed the branch"),
        ("git config user.name ''", "git commit"),
        ("git tag v0.2.0", "git update-ref"),
    ] {
        let dir = releasable();
        let root = dir.path();
        let before = state(root);
        match bump(root, &with_hook(hook), &BumpOptions::default()) {
            Err(BumpError::Failed(err)) => {
                let message = format!("{err:#}");
                assert!(message.contains(reason), "{message:?} does not mention {reason:?}");
            }
            other => panic!("expected a failure for {hook:?}, got {other:?}"),
        }
        assert_eq!(state(root), before, "{hook}");
    }
}

#[test]
fn a_failed_write_undoes_the_ones_before_it() {
    let dir = releasable();
    let root = dir.path();
    let before = state(root);
    let release = Release {
        root: root.to_owned(),
        branch: "main".to_owned(),
        base: output(root, &["rev-parse", "HEAD"]).trim().to_owned(),
        files: ["Cargo.toml", "NEW.md", "no/such/dir"]
            .map(|file| (PathBuf::from(file), "changed".to_owned()))
            .to_vec(),
        hooks: Vec::new(),
        message: "chore(version): v0.2.0".to_owned(),
        tag: "v0.2.0".to_owned(),
    };
    let err = release.make(|| Ok(())).expect_err("no such directory");
    assert!(matches!(err, BumpError::Failed(_)), "{err:?}");
    assert_eq!(state(root), before);
}

#[test]
fn a_release_that_cannot_be_reported_is_undone() {
    struct Closed;
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let dir = releasable();
    let root = dir.path();
    let before = state(root);
    let options = BumpOptions::default();
    let result = run_bump(root, &BumpSection::default(), &options, &mut Closed);
    assert!(matches!(result, Err(BumpError::Failed(_))), "{result:?}");
    assert_eq!(state(root), before);
    let options = BumpOptions { github_output: Some(root.join("src")), ..options };
    let mut out = Vec::new();
    run_bump(root, &BumpSection::default(), &options, &mut out).expect_err("a directory");
    assert!(out.is_empty(), "a release was reported");
    assert_eq!(state(root), before);
}

#[test]
fn github_output_tells_a_release_from_a_quiet_day_and_from_a_failure() {
    let dir = releasable();
    let root = dir.path();
    let outputs = canonical_tempdir().expect("tempdir");
    let path = outputs.path().join("out");
    let options = BumpOptions { github_output: Some(path.clone()), ..BumpOptions::default() };
    bump(root, &with_hook("exit 1"), &options).expect_err("a failing hook");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "");
    assert_refused(preview(root, &BumpSection::default(), &options), "dry run");

    std::fs::write(&path, "earlier=1\n").expect("write");
    let base = output(root, &["rev-parse", "HEAD"]);
    bump(root, &BumpSection::default(), &options).expect("released");
    bump(root, &BumpSection::default(), &options).expect("nothing to release");
    let expected =
        format!("earlier=1\nbumped=true\ntag=v0.2.0\nversion=0.2.0\nbase={base}bumped=false\n");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), expected);
}

#[test]
fn crates_above_the_release_and_a_foreign_lockfile_are_refused() {
    let dir = releasable();
    let root = dir.path();
    let options = BumpOptions::default();
    write(root, "Cargo.lock", "version = 4\n");
    git(root, &["commit", "-qam", "chore: lock"]);
    assert_refuses(root, "cannot set the version in Cargo.lock: it has 0 packages named a");
    write(root, "Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.9.0\"\n");
    git(root, &["commit", "-qam", "chore: ahead"]);
    assert_refuses(root, "the crates are at 0.9.0 already, above 0.2.0");
    let nested = config("changelog = \"docs/CHANGELOG.md\"");
    assert_refused(preview(root, &nested, &options), "a directory that does not exist");
}
