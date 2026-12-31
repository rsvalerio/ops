//! `ops lint-commits`: check commit messages against the types a release understands.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use ops_backlog::cmd::git;
use ops_core::config::BumpSection;
use ops_core::ui::sanitise_to_string;
use serde::Serialize;

use crate::commit::{check, subject};
use crate::history::{RawCommit, commits, is_shallow, latest_tag};

/// What a run with no arguments checks.
const DEFAULT_RANGE: &str = "origin/main..HEAD";

/// The line `git commit --verbose` puts, after the comment string, above the diff.
const SCISSORS: &str = " ------------------------ >8 ------------------------";

/// Where the messages come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LintSource {
    /// A revision range, or a single revision for its whole history; `None` is
    /// `origin/main..HEAD`.
    Range(Option<String>),
    /// The commits since the latest stable tag, or every commit when there is none.
    FromLatestTag,
    /// A message file, as git hands one to a `commit-msg` hook.
    File(PathBuf),
    /// One message, such as a pull request's title.
    Message(String),
}

/// What to check and how to report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintOptions {
    /// Where the messages come from.
    pub source: LintSource,
    /// Print a JSON array of the refused messages instead of text.
    pub json: bool,
}

/// Whether every message passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LintOutcome {
    /// Nothing was refused.
    Clean,
    /// At least one message was refused.
    Refused,
}

/// One refused message, as `--json` prints it.
#[derive(Debug, Serialize)]
struct Finding {
    /// `None` for a message that is not a commit yet.
    hash: Option<String>,
    subject: String,
    reason: String,
}

/// Check every message `options.source` names and report the refused ones to `out`.
///
/// # Errors
///
/// A `git` command fails, a range does not resolve, the latest tag is wanted in a shallow clone,
/// or the message file cannot be read.
pub fn run_lint_commits(
    dir: &Path,
    config: &BumpSection,
    options: &LintOptions,
    out: &mut dyn Write,
) -> anyhow::Result<LintOutcome> {
    let (checked, findings) = match &options.source {
        LintSource::Range(range) => {
            lint_range(dir, config, range.as_deref().unwrap_or(DEFAULT_RANGE))?
        }
        LintSource::FromLatestTag => {
            anyhow::ensure!(
                !is_shallow(dir)?,
                "a shallow clone hides tags and commits from --from-latest-tag; fetch the full \
                 history (`git fetch --unshallow --tags`)"
            );
            let range = latest_tag(dir, config.tag_prefix())?
                .map_or_else(|| "HEAD".to_owned(), |tag| format!("refs/tags/{}..HEAD", tag.name));
            lint_range(dir, config, &range)?
        }
        LintSource::File(path) => {
            let message = pending_message(dir, path)?;
            let findings =
                message.iter().filter_map(|message| lint_message(None, message, config)).collect();
            (usize::from(message.is_some()), findings)
        }
        LintSource::Message(message) => {
            (1, lint_message(None, message, config).into_iter().collect())
        }
    };
    if options.json {
        serde_json::to_writer_pretty(&mut *out, &findings)?;
        writeln!(out)?;
    } else {
        write_text(out, checked, &findings)?;
    }
    Ok(if findings.is_empty() { LintOutcome::Clean } else { LintOutcome::Refused })
}

fn lint_range(
    dir: &Path,
    config: &BumpSection,
    range: &str,
) -> anyhow::Result<(usize, Vec<Finding>)> {
    let mut commits = commits(dir, range)?;
    commits.retain(|commit| !commit.is_merge);
    let findings = commits
        .iter()
        .filter_map(|RawCommit { hash, message, .. }| lint_message(Some(hash), message, config))
        .collect();
    Ok((commits.len(), findings))
}

fn lint_message(hash: Option<&str>, message: &str, config: &BumpSection) -> Option<Finding> {
    let problem = check(message, config).err()?;
    Some(Finding {
        hash: hash.map(str::to_owned),
        subject: subject(message).to_owned(),
        reason: problem.to_string(),
    })
}

fn write_text(out: &mut dyn Write, checked: usize, findings: &[Finding]) -> std::io::Result<()> {
    for Finding { hash, subject, reason } in findings {
        if let Some(hash) = hash {
            write!(out, "{} ", hash.get(..8).unwrap_or(hash))?;
        }
        writeln!(out, "{}: {}", sanitise_to_string(reason), sanitise_to_string(subject))?;
    }
    match (checked, findings.len()) {
        (0, _) => writeln!(out, "no commits to check"),
        (_, 0) => writeln!(out, "{checked} message(s): all conventional"),
        (_, refused) => writeln!(out, "{refused} of {checked} message(s) refused"),
    }
}

/// Subjects of commits `git rebase --autosquash` folds away before they are shared.
const AUTOSQUASH: [&str; 2] = ["fixup! ", "squash! "];

/// The message in `path` without what git strips from it, or `None` when there is nothing to
/// check: during a merge, which a range check skips too, and for an autosquash commit, which a
/// range check still refuses.
fn pending_message(dir: &Path, path: &Path) -> anyhow::Result<Option<String>> {
    // Read first, so a wrong path fails during a merge too.
    let path = dir.join(path);
    let raw = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    // `--git-path` finds the linked worktree's own MERGE_HEAD.
    let merge_head = git::run(dir, ["rev-parse", "--git-path", "MERGE_HEAD"])?;
    let merge_head = dir.join(merge_head.trim_end_matches(['\n', '\r']));
    if merge_head.try_exists().with_context(|| format!("reading {}", merge_head.display()))? {
        return Ok(None);
    }
    let raw = String::from_utf8_lossy(&raw);
    let message = clean_message(&raw, &comment_string(dir, &raw)?);
    // What follows the first paragraph of an `amend!` commit becomes the message of the commit
    // it names, as it stands: no second autosquash, so no exemption for a `fixup!` in it.
    if message.starts_with("amend! ") {
        let replacement = message.split_once("\n\n").map_or("", |(_, rest)| rest);
        return Ok(Some(replacement.trim_start_matches('\n').to_owned()));
    }
    let autosquash = AUTOSQUASH.iter().any(|prefix| message.starts_with(prefix));
    Ok((!autosquash).then_some(message))
}

/// The string that starts a comment line in the message file `raw`, `#` unless configured.
fn comment_string(dir: &Path, raw: &str) -> anyhow::Result<String> {
    let config = git::run(dir, ["config", "--list", "-z"])?;
    // Git treats the two keys as one, and the last value wins.
    let value = git::nul_records(&config)
        .iter()
        .filter_map(|record| record.split_once('\n'))
        .rfind(|(key, _)| matches!(*key, "core.commentchar" | "core.commentstring"))
        .map(|(_, value)| value.to_owned());
    Ok(match value {
        Some(value) if value == "auto" => auto_comment(raw),
        Some(value) if !value.is_empty() => value,
        _ => "#".to_owned(),
    })
}

/// The character git picked under `core.commentChar = auto`: it is not recorded anywhere, but
/// git's own comments come last in the file, above only the diff. A wrong guess drops lines and
/// may pass a bad message, which the range check still refuses; it does not block a good one.
fn auto_comment(raw: &str) -> String {
    const CANDIDATES: &str = "#;@!$%^&|:";
    raw.lines()
        .find_map(|line| line.strip_suffix(SCISSORS))
        .or_else(|| raw.lines().rfind(|line| !line.trim().is_empty()))
        .and_then(|line| line.chars().next())
        .filter(|first| CANDIDATES.contains(*first))
        .unwrap_or('#')
        .to_string()
}

/// Clean up as git does after the editor: drop comment lines, the diff below the scissors line,
/// leading blank lines and trailing whitespace.
fn clean_message(raw: &str, comment: &str) -> String {
    let kept: Vec<&str> = raw
        .lines()
        .take_while(|line| line.strip_prefix(comment) != Some(SCISSORS))
        .filter(|line| !line.starts_with(comment))
        // Git's idea of whitespace: a no-break space stays.
        .map(|line| line.trim_end_matches([' ', '\t', '\r']))
        .skip_while(|line| line.is_empty())
        .collect();
    kept.join("\n")
}

#[cfg(test)]
mod tests;
