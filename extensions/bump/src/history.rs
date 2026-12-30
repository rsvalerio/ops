//! The commits and tags `git` reports.

use std::path::Path;

use anyhow::Context as _;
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

/// A stable release tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseTag {
    pub name: String,
    pub version: Version,
}

/// The highest stable `<prefix><semver>` tag reachable from HEAD, by version and not by date.
///
/// # Errors
///
/// `git` cannot run, or HEAD does not resolve.
pub fn latest_tag(dir: &Path, prefix: &str) -> anyhow::Result<Option<ReleaseTag>> {
    let raw = git::run(dir, ["for-each-ref", "--merged=HEAD", TAG_NAME, "refs/tags"])?;
    Ok(versions(&raw, prefix)
        .filter(|tag| tag.version.pre.is_empty() && tag.version.build.is_empty())
        .max_by(|a, b| a.version.cmp(&b.version)))
}

/// A pre-release tag above `version`, on any branch.
///
/// # Errors
///
/// `git` cannot run.
pub fn prerelease_above(
    dir: &Path,
    prefix: &str,
    version: &Version,
) -> anyhow::Result<Option<String>> {
    let raw = git::run(dir, ["for-each-ref", TAG_NAME, "refs/tags"])?;
    Ok(versions(&raw, prefix)
        .find(|tag| !tag.version.pre.is_empty() && tag.version > *version)
        .map(|tag| tag.name))
}

/// The tag, on any branch, that keeps git from creating `name`: `name` itself, or one that is a
/// directory of the other, as `release` is of `release/1.0.0`.
///
/// # Errors
///
/// `git` cannot run.
pub fn tag_in_the_way(dir: &Path, name: &str) -> anyhow::Result<Option<String>> {
    let is_under = |tag: &str, parent: &str| {
        tag.strip_prefix(parent).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    Ok(git::run(dir, ["for-each-ref", TAG_NAME, "refs/tags"])?
        .lines()
        .find(|tag| is_under(tag, name) || is_under(name, tag))
        .map(str::to_owned))
}

/// How many commits `range` selects, merge commits included.
///
/// # Errors
///
/// `git` cannot run, or `range` does not resolve.
pub fn count_with_merges(dir: &Path, range: &str) -> anyhow::Result<usize> {
    let raw = git::run(dir, ["rev-list", "--count", "--end-of-options", range, "--"])?;
    raw.trim().parse().context("reading the number of commits")
}

const TAG_NAME: &str = "--format=%(refname:strip=2)";

fn versions<'a>(tags: &'a str, prefix: &'a str) -> impl Iterator<Item = ReleaseTag> + 'a {
    tags.lines().filter_map(move |name| {
        let version = Version::parse(name.strip_prefix(prefix)?).ok()?;
        Some(ReleaseTag { name: name.to_owned(), version })
    })
}
