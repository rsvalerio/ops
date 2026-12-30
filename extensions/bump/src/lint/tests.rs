use super::*;
use ops_core::test_utils::{canonical_tempdir, git_fixture};
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) {
    git_fixture(dir, args).expect("git fixture");
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["commit", "-q", "--allow-empty", "--allow-empty-message", "-m", message]);
}

fn repo() -> TempDir {
    let dir = canonical_tempdir().expect("tempdir");
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["config", "user.name", "t"]);
    git(dir.path(), &["config", "user.email", "t@example.com"]);
    // The code under test reads the developer's global config too; the repository's wins.
    git(dir.path(), &["config", "core.commentChar", "#"]);
    dir
}

fn lint(dir: &Path, source: LintSource, json: bool) -> anyhow::Result<(LintOutcome, String)> {
    let mut out = Vec::new();
    let options = LintOptions { source, json };
    let outcome = run_lint_commits(dir, &BumpSection::default(), &options, &mut out)?;
    Ok((outcome, String::from_utf8(out).expect("utf-8")))
}

fn text(dir: &Path, source: LintSource) -> (LintOutcome, String) {
    lint(dir, source, false).expect("lint")
}

fn range(range: &str) -> LintSource {
    LintSource::Range(Some(range.to_owned()))
}

/// Lint `message` as the file git hands to a `commit-msg` hook.
fn file(dir: &Path, message: &str) -> LintOutcome {
    std::fs::write(dir.join("MSG"), message).expect("write message");
    text(dir, LintSource::File("MSG".into())).0
}

#[test]
fn the_default_range_is_the_commits_not_on_origin_main() {
    let dir = repo();
    commit(dir.path(), "bad on main");
    git(dir.path(), &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let (outcome, out) = text(dir.path(), LintSource::Range(None));
    assert_eq!((outcome, out.as_str()), (LintOutcome::Clean, "no commits to check\n"));

    commit(dir.path(), "feat: a");
    commit(dir.path(), "feature: b");
    let (outcome, out) = text(dir.path(), LintSource::Range(None));
    assert_eq!(outcome, LintOutcome::Refused);
    assert!(out.contains(" unknown type \"feature\": feature: b\n"), "{out}");
    assert!(out.ends_with("1 of 2 message(s) refused\n"), "{out}");
}

#[test]
fn a_single_revision_means_its_whole_history() {
    let dir = repo();
    commit(dir.path(), "first");
    commit(dir.path(), "feat: second");
    assert_eq!(text(dir.path(), range("HEAD~1..HEAD")).0, LintOutcome::Clean);
    assert_eq!(text(dir.path(), range("HEAD")).0, LintOutcome::Refused);
}

#[test]
fn merge_commits_are_skipped_but_an_ordinary_merge_subject_is_not() {
    let dir = repo();
    commit(dir.path(), "feat: base");
    git(dir.path(), &["switch", "-q", "-c", "side"]);
    commit(dir.path(), "feat: side");
    git(dir.path(), &["switch", "-q", "main"]);
    git(dir.path(), &["merge", "-q", "--no-ff", "-m", "Merge branch 'side'", "side"]);
    let (outcome, out) = text(dir.path(), range("HEAD"));
    assert_eq!((outcome, out.as_str()), (LintOutcome::Clean, "2 message(s): all conventional\n"));

    commit(dir.path(), "Merge branch 'other'");
    assert_eq!(text(dir.path(), range("HEAD")).0, LintOutcome::Refused);
}

#[test]
fn from_latest_tag_picks_the_highest_stable_version() {
    let dir = repo();
    commit(dir.path(), "bad before 0.9.0");
    git(dir.path(), &["tag", "v0.9.0"]);
    commit(dir.path(), "bad before 0.10.0");
    git(dir.path(), &["tag", "v0.10.0"]);
    // Neither moves the range: a lower version, a pre-release, and tags that are no version.
    commit(dir.path(), "feat: after");
    for tag in ["v0.2.0", "v0.11.0-rc.1", "0.12.0", "v1", "vnext"] {
        git(dir.path(), &["tag", tag]);
    }
    let (outcome, out) = text(dir.path(), LintSource::FromLatestTag);
    assert_eq!((outcome, out.as_str()), (LintOutcome::Clean, "1 message(s): all conventional\n"));
}

#[test]
fn from_latest_tag_ignores_tags_head_does_not_reach_and_falls_back_to_all_history() {
    let dir = repo();
    commit(dir.path(), "bad");
    git(dir.path(), &["switch", "-q", "-c", "side"]);
    commit(dir.path(), "feat: side");
    git(dir.path(), &["tag", "v1.0.0"]);
    git(dir.path(), &["switch", "-q", "main"]);
    let (outcome, out) = text(dir.path(), LintSource::FromLatestTag);
    assert_eq!(outcome, LintOutcome::Refused);
    assert!(out.ends_with("1 of 1 message(s) refused\n"), "{out}");
}

#[test]
fn a_configured_tag_prefix_is_used() {
    let dir = repo();
    commit(dir.path(), "bad");
    git(dir.path(), &["tag", "rel-1.0.0"]);
    let config: BumpSection = toml::from_str("tag_prefix = \"rel-\"").expect("config");
    let options = LintOptions { source: LintSource::FromLatestTag, json: false };
    let outcome = run_lint_commits(dir.path(), &config, &options, &mut Vec::new()).expect("lint");
    assert_eq!(outcome, LintOutcome::Clean);
}

#[test]
fn a_range_that_does_not_resolve_is_an_error() {
    let dir = repo();
    commit(dir.path(), "feat: a");
    assert!(lint(dir.path(), LintSource::Range(None), false).is_err(), "no origin/main");
    assert!(lint(dir.path(), range("nope..HEAD"), false).is_err());
    assert!(lint(dir.path(), range("--all"), false).is_err(), "an option is not a range");
}

#[test]
fn json_lists_only_the_refused_commits() {
    let dir = repo();
    commit(dir.path(), "feat: a");
    commit(dir.path(), "bad \u{1b}[31m");
    let (_, out) = lint(dir.path(), range("HEAD"), true).expect("lint");
    let value: serde_json::Value = serde_json::from_str(&out).expect("json");
    let [finding] = value.as_array().expect("array").as_slice() else {
        panic!("one finding: {out}");
    };
    assert_eq!(finding["hash"].as_str().map(str::len), Some(40));
    assert_eq!(finding["subject"], "bad \u{1b}[31m");
    assert_eq!(finding["reason"], "no type");
    let (_, out) = lint(dir.path(), range("HEAD~1"), true).expect("lint");
    assert_eq!(out, "[]\n");
}

#[test]
fn text_output_escapes_a_hostile_subject() {
    let dir = repo();
    commit(dir.path(), "bad \u{1b}[31m");
    let (_, out) = text(dir.path(), range("HEAD"));
    assert!(!out.contains('\u{1b}'), "{out:?}");
}

#[test]
fn a_message_needs_no_repository() {
    let dir = canonical_tempdir().expect("tempdir");
    let message = |m: &str| text(dir.path(), LintSource::Message(m.to_owned())).0;
    assert_eq!(message("feat(cli): add login"), LintOutcome::Clean);
    assert_eq!(message("add login"), LintOutcome::Refused);
}

#[test]
fn a_message_file_is_read_without_comments_or_the_verbose_diff() {
    let dir = repo();
    assert_eq!(file(dir.path(), "\n# a hint\nfeat: a\n# another\n"), LintOutcome::Clean);
    assert_eq!(file(dir.path(), "# only a hint\n"), LintOutcome::Refused);
    let verbose = format!("feat: a\n#{SCISSORS}\n# Do not modify\ndiff --git a/x b/x\n");
    assert_eq!(file(dir.path(), &verbose), LintOutcome::Clean);
}

#[test]
fn a_configured_comment_character_is_honoured() {
    let dir = repo();
    git(dir.path(), &["config", "core.commentChar", ";"]);
    assert_eq!(file(dir.path(), "; hint\nfeat: a\n"), LintOutcome::Clean);
    assert_eq!(file(dir.path(), "# text\nfeat: a\n"), LintOutcome::Refused);
    // The two spellings are one setting: the last one set wins.
    git(dir.path(), &["config", "core.commentString", "//"]);
    assert_eq!(file(dir.path(), "// hint\nfeat: a\n"), LintOutcome::Clean);
}

#[test]
fn an_automatic_comment_character_is_read_off_the_file() {
    let dir = repo();
    git(dir.path(), &["config", "core.commentChar", "auto"]);
    let verbose = format!("feat: a\n\n#1 is real\n;{SCISSORS}\n; Do not modify\ndiff --git\n");
    for (message, expected) in [
        ("feat: a\n", LintOutcome::Clean),
        ("feat: a\n# hint\n", LintOutcome::Clean),
        ("feat: a\n\n#1 is real\n; hint\n", LintOutcome::Clean),
        ("#1 is the subject\n\nfeat: a\n; hint\n", LintOutcome::Refused),
        // The line that made git pick `;` may be gone by the time the hook runs.
        ("feat: a\n; hint\n", LintOutcome::Clean),
        (verbose.as_str(), LintOutcome::Clean),
    ] {
        assert_eq!(file(dir.path(), message), expected, "{message:?}");
    }
}

#[test]
fn a_separator_line_of_spaces_counts_as_blank() {
    let dir = repo();
    assert_eq!(file(dir.path(), "feat: a\n  \nbody\n"), LintOutcome::Clean);
    // Git keeps a line holding a no-break space.
    assert_eq!(file(dir.path(), "feat: a\n\u{a0}\nbody\n"), LintOutcome::Refused);
}

#[test]
fn from_latest_tag_refuses_a_shallow_clone() {
    let dir = repo();
    commit(dir.path(), "bad");
    commit(dir.path(), "feat: tip");
    let url = format!("file://{}", dir.path().display());
    let clone = canonical_tempdir().expect("tempdir");
    git(clone.path(), &["clone", "-q", "--depth=1", &url, "."]);
    let err = lint(clone.path(), LintSource::FromLatestTag, false).expect_err("shallow");
    assert!(format!("{err:#}").contains("shallow"), "{err:#}");
}

#[test]
fn a_message_file_passes_only_while_a_merge_is_in_progress() {
    let dir = repo();
    commit(dir.path(), "feat: base");
    git(dir.path(), &["switch", "-q", "-c", "side"]);
    commit(dir.path(), "feat: side");
    git(dir.path(), &["switch", "-q", "main"]);
    assert_eq!(file(dir.path(), "Merge branch 'side'\n"), LintOutcome::Refused);

    // From a linked worktree, where `.git` is a file.
    let linked = dir.path().join("linked");
    let linked_arg = linked.to_str().expect("utf-8 path");
    git(dir.path(), &["worktree", "add", "-q", "-b", "wt", linked_arg]);
    git(&linked, &["merge", "-q", "--no-ff", "--no-commit", "side"]);
    assert_eq!(file(&linked, "Merge branch 'side'\n"), LintOutcome::Clean);
    assert!(lint(&linked, LintSource::File("missing".into()), false).is_err());
    assert_eq!(file(dir.path(), "Merge branch 'side'\n"), LintOutcome::Refused);
}

#[test]
fn autosquash_commits_pass_in_a_message_file_only() {
    let dir = repo();
    for subject in ["fixup! feat: a", "squash! feat: a"] {
        assert_eq!(file(dir.path(), &format!("{subject}\n")), LintOutcome::Clean, "{subject}");
        let message = LintSource::Message(subject.to_owned());
        assert_eq!(text(dir.path(), message).0, LintOutcome::Refused, "{subject}");
        commit(dir.path(), subject);
        assert_eq!(text(dir.path(), range("HEAD")).0, LintOutcome::Refused, "{subject}");
    }
    assert_eq!(file(dir.path(), "fixup!\n"), LintOutcome::Refused);
}

#[test]
fn an_amend_commit_is_checked_by_its_replacement_message() {
    let dir = repo();
    for (message, expected) in [
        ("amend! feat: a\n\nfeat: b\n\nbody\n", LintOutcome::Clean),
        ("amend! bad\n\nfeat: b\n", LintOutcome::Clean),
        ("amend! feat: a\n\nadd login\n", LintOutcome::Refused),
        ("amend! feat: a\n", LintOutcome::Refused),
        ("amend! feat: add\nlogin\n\n\nfeat: b\n", LintOutcome::Clean),
        ("amend! feat: a\n\n feat: b\n", LintOutcome::Refused),
        ("amend! feat: a\n\nfixup! feat: b\n", LintOutcome::Refused),
    ] {
        assert_eq!(file(dir.path(), message), expected, "{message:?}");
    }
    commit(dir.path(), "amend! feat: a\n\nfeat: b");
    assert_eq!(text(dir.path(), range("HEAD")).0, LintOutcome::Refused);
}

#[test]
fn a_missing_message_file_is_an_error() {
    let dir = repo();
    let err = lint(dir.path(), LintSource::File("nope".into()), false).expect_err("no file");
    assert!(format!("{err:#}").contains("nope"), "{err:#}");
}
