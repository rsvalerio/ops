//! The commits and tags `git` reports.

use std::path::Path;

use ops_backlog::cmd::git;
use semver::Version;

/// One commit's id and full message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCommit {
    pub hash: String,
    pub message: String,
}

/// The non-merge commits `git log <range>` selects, newest first.
///
/// # Errors
///
/// `git` cannot run, or `range` does not resolve.
pub fn commits(dir: &Path, range: &str) -> anyhow::Result<Vec<RawCommit>> {
    let raw = git::run(
        dir,
        [
            "log",
            "-z",
            "--no-merges",
            // `log.showSignature` would mix gpg's output into the records.
            "--no-show-signature",
            "--encoding=UTF-8",
            "--format=%H%n%B",
            "--end-of-options",
            range,
            "--",
        ],
    )?;
    Ok(git::nul_records(&raw)
        .iter()
        .map(|record| {
            let (hash, message) = record.split_once('\n').unwrap_or((record, ""));
            RawCommit { hash: hash.to_owned(), message: message.to_owned() }
        })
        .collect())
}

/// Whether the clone was cut off at some depth.
///
/// # Errors
///
/// `git` cannot run, or `dir` is not in a repository.
pub fn is_shallow(dir: &Path) -> anyhow::Result<bool> {
    Ok(git::run(dir, ["rev-parse", "--is-shallow-repository"])?.trim() == "true")
}

/// The highest stable `<prefix><semver>` tag reachable from HEAD, by version and not by date.
///
/// # Errors
///
/// `git` cannot run, or HEAD does not resolve.
pub fn latest_tag(dir: &Path, prefix: &str) -> anyhow::Result<Option<String>> {
    let raw = git::run(
        dir,
        ["for-each-ref", "--merged=HEAD", "--format=%(refname:strip=2)", "refs/tags"],
    )?;
    Ok(raw
        .lines()
        .filter_map(|tag| Some((stable_version(tag.strip_prefix(prefix)?)?, tag)))
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, tag)| tag.to_owned()))
}

fn stable_version(text: &str) -> Option<Version> {
    Version::parse(text).ok().filter(|v| v.pre.is_empty() && v.build.is_empty())
}
