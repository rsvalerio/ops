//! `ops lint-commits`: check commit messages against the types a release understands.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use ops_backlog::cmd::git;
use ops_core::config::BumpSection;
use ops_core::ui::sanitise_to_string;
use serde::Serialize;

use crate::commit::{check, subject};
use crate::history::{RawCommit, commits, latest_tag};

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
/// A `git` command fails, a range does not resolve, or the message file cannot be read.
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
            let range = latest_tag(dir, config.tag_prefix())?
                .map_or_else(|| "HEAD".to_owned(), |tag| format!("refs/tags/{tag}..HEAD"));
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
    let commits = commits(dir, range)?;
    let findings = commits
        .iter()
        .filter_map(|RawCommit { hash, message }| lint_message(Some(hash), message, config))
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
    // `--git-path` finds the linked worktree's own MERGE_HEAD.
    let merge_head = git::run(dir, ["rev-parse", "--git-path", "MERGE_HEAD"])?;
    let merge_head = dir.join(merge_head.trim_end_matches(['\n', '\r']));
    if merge_head.try_exists().with_context(|| format!("reading {}", merge_head.display()))? {
        return Ok(None);
    }
    let path = dir.join(path);
    let raw = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    let message = strip_comments(&String::from_utf8_lossy(&raw), &comment_string(dir)?);
    let autosquash = AUTOSQUASH.iter().any(|prefix| message.starts_with(prefix));
    Ok((!autosquash).then_some(message))
}

/// The string that starts a comment line in a message file, `#` unless configured.
fn comment_string(dir: &Path) -> anyhow::Result<String> {
    // Git treats the two keys as one; `core.commentString` is the newer spelling.
    for key in ["core.commentString", "core.commentChar"] {
        let value = git::run(dir, ["config", "--default", "", "--get", key])?;
        let value = value.trim_end_matches(['\n', '\r']);
        // Under `auto` git starts from `#` and changes it only when the message uses it.
        if !value.is_empty() && value != "auto" {
            return Ok(value.to_owned());
        }
    }
    Ok("#".to_owned())
}

/// Drop comment lines, the diff below the scissors line, and leading blank lines.
fn strip_comments(raw: &str, comment: &str) -> String {
    let kept: Vec<&str> = raw
        .lines()
        .take_while(|line| line.strip_prefix(comment) != Some(SCISSORS))
        .filter(|line| !line.starts_with(comment))
        .skip_while(|line| line.trim().is_empty())
        .collect();
    kept.join("\n")
}

#[cfg(test)]
mod tests;
