//! `ops bump --dry-run`: the release the commits since the latest tag call for.

use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use globset::GlobBuilder;
use ops_backlog::cmd::git;
use ops_core::config::BumpSection;
use semver::Version;
use serde::Serialize;

use crate::commit::parse;
use crate::error::BumpError;
use crate::history::{
    commits, count_with_merges, is_shallow, latest_tag, prerelease_above, tag_in_the_way,
};
use crate::version::{Level, level, next};
use crate::{files, manifest};

/// What to release and how to report it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BumpOptions {
    /// Release this version instead of the one the commits call for.
    pub version: Option<String>,
    /// Print a JSON object instead of text.
    pub json: bool,
}

/// What a bump comes to, as `--json` prints it.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Report {
    outcome: &'static str,
    dry_run: bool,
    tag: Option<String>,
    version: Option<String>,
    /// The latest stable tag.
    previous: Option<String>,
    /// HEAD before the bump.
    base: String,
    /// `None` with an explicit version.
    bump: Option<String>,
    commits: usize,
    /// Commits `ops lint-commits` would refuse; they do not count towards the version.
    skipped: usize,
}

/// Check everything a bump checks and report what it would release to `out`, writing nothing.
///
/// # Errors
///
/// [`BumpError::Refused`] when the bump would not go ahead, [`BumpError::Failed`] when `git` or
/// a file read fails.
pub fn preview_bump(
    dir: &Path,
    config: &BumpSection,
    options: &BumpOptions,
    out: &mut dyn Write,
) -> Result<(), BumpError> {
    let report = plan(dir, config, options.version.as_deref())?;
    write_report(&report, options.json, out).context("writing the report")?;
    Ok(())
}

fn plan(dir: &Path, config: &BumpSection, wanted: Option<&str>) -> Result<Report, BumpError> {
    let wanted = wanted.map(plain_version).transpose()?;
    let root = check_repository(dir, config)?;

    let prefix = config.tag_prefix();
    let latest = latest_tag(&root, prefix)?;
    let base_version = latest.as_ref().map_or(Version::new(0, 0, 0), |tag| tag.version.clone());
    if let Some(tag) = prerelease_above(&root, prefix, &base_version)? {
        return Err(BumpError::refused(format!(
            "the pre-release tag {tag} is above the latest stable version, {base_version}"
        )));
    }
    let previous = latest.map(|tag| tag.name);
    let range =
        previous.as_ref().map_or_else(|| "HEAD".to_owned(), |tag| format!("refs/tags/{tag}..HEAD"));
    let commits = commits(&root, &range)?;
    let parsed: Vec<_> =
        commits.iter().filter_map(|commit| parse(&commit.message, config).ok()).collect();
    let called_for = parsed.iter().filter_map(|c| level(&c.kind, c.breaking, &base_version)).max();

    let (version, bump) = match wanted {
        Some(version) => {
            check_wanted(&version, &base_version, count_with_merges(&root, &range)?)?;
            (Some(version), None)
        }
        None => (called_for.map(|level| next(&base_version, level)), called_for),
    };
    let tag = version.as_ref().map(|version| format!("{prefix}{version}"));
    if let Some(tag) = &tag
        && let Some(other) = tag_in_the_way(&root, tag)?
    {
        return Err(BumpError::refused(if other == *tag {
            format!("the tag {tag} already exists, on a commit that is not in this branch")
        } else {
            format!("git cannot create the tag {tag} beside the tag {other}")
        }));
    }
    Ok(Report {
        outcome: if tag.is_some() { "released" } else { "nothing" },
        dry_run: true,
        tag,
        version: version.map(|version| version.to_string()),
        previous,
        base: git::run(&root, ["rev-parse", "HEAD"])?.trim().to_owned(),
        bump: bump.map(|level: Level| level.to_string()),
        commits: commits.len(),
        skipped: commits.len().saturating_sub(parsed.len()),
    })
}

/// The refusals that do not depend on the version. Returns the repository's root.
fn check_repository(dir: &Path, config: &BumpSection) -> Result<PathBuf, BumpError> {
    let root = git::toplevel(dir)?;
    let dir = dir.canonicalize().with_context(|| format!("resolving {}", dir.display()))?;
    if dir != root {
        return Err(BumpError::refused(format!(
            "run ops bump from the root of the repository, {}",
            root.display()
        )));
    }
    if is_shallow(&root)? {
        return Err(BumpError::refused(
            "a shallow clone hides tags and commits; fetch the full history \
             (`git fetch --unshallow --tags`)",
        ));
    }
    check_branch(&root, &config.branches())?;
    check_tag_prefix(&root, config.tag_prefix())?;
    files::check_clean(&root)?;
    check_origin(&root)?;
    let mut written = manifest::files_to_write(&root)?;
    let changelog = PathBuf::from(config.changelog());
    // Whatever its directory or, for a file system that ignores it, its case.
    let is_cargos = |name: &OsStr| {
        ["Cargo.toml", "Cargo.lock"].iter().any(|cargo| name.eq_ignore_ascii_case(cargo))
    };
    if changelog.file_name().is_some_and(is_cargos) {
        return Err(BumpError::refused(format!(
            "[bump] changelog is {}, which belongs to cargo",
            changelog.display()
        )));
    }
    written.insert(changelog);
    files::check_writable(&root, &written)?;
    Ok(root)
}

/// Any version makes as good a tag name as another, so one stands for all.
fn check_tag_prefix(root: &Path, prefix: &str) -> Result<(), BumpError> {
    let name = format!("refs/tags/{prefix}0.0.0");
    // `git tag` takes a leading dash for an option.
    if prefix.starts_with('-') || git::run(root, ["check-ref-format", &name]).is_err() {
        return Err(BumpError::refused(format!(
            "[bump] tag_prefix {prefix:?} does not make a valid tag name"
        )));
    }
    Ok(())
}

fn check_branch(root: &Path, globs: &[&str]) -> Result<(), BumpError> {
    let branch = git::run(root, ["branch", "--show-current"])?;
    let branch = branch.trim_end_matches(['\n', '\r']);
    let mut matches = false;
    for glob in globs {
        let matcher = GlobBuilder::new(glob)
            .build()
            .map_err(|err| BumpError::refused(format!("[bump] branches: {err}")))?
            .compile_matcher();
        matches |= matcher.is_match(branch);
    }
    let allowed = globs.join(", ");
    if branch.is_empty() {
        return Err(BumpError::refused(format!(
            "HEAD is detached, and releases come from a branch ({allowed})"
        )));
    }
    if matches {
        return Ok(());
    }
    Err(BumpError::refused(format!(
        "the branch {branch} is not one to release from; [bump] branches allows: {allowed}"
    )))
}

/// The changelog links to the owner and repository that `origin` names.
fn check_origin(root: &Path) -> Result<(), BumpError> {
    if !git::run(root, ["remote"])?.lines().any(|name| name == "origin") {
        return Err(BumpError::refused("there is no origin remote to name the repository"));
    }
    let url = git::run(root, ["remote", "get-url", "origin"])?;
    // The URL is left out of the message: it can hold a token.
    owner_and_repository(url.trim()).map(|_| ()).ok_or_else(|| {
        BumpError::refused("the URL of origin names no owner and repository on a host")
    })
}

/// `owner` and `repository` from `https://host/owner/repository.git` or
/// `git@host:owner/repository.git`.
fn owner_and_repository(url: &str) -> Option<(&str, &str)> {
    let (host, path) = match url.split_once("://") {
        Some(("https" | "http" | "ssh" | "git", rest)) => {
            let (authority, path) = rest.split_once('/')?;
            let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
            (host.split(':').next()?, path)
        }
        Some(_) => return None,
        None => {
            let (host, path) = url.split_once(':')?;
            // `./a:b` is a path and `C:/a/b` a drive.
            if host.contains('/') || (host.len() == 1 && path.starts_with(['/', '\\'])) {
                return None;
            }
            (host, path.trim_start_matches('/'))
        }
    };
    let path = path.trim_end_matches('/');
    let (owner, repository) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
    // Leaves out a further path segment, a query and a fragment.
    let is_name = |name: &str| {
        !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (!host.is_empty() && is_name(owner) && is_name(repository)).then_some((owner, repository))
}

fn plain_version(text: &str) -> Result<Version, BumpError> {
    Version::parse(text)
        .ok()
        .filter(|version| version.pre.is_empty() && version.build.is_empty())
        .ok_or_else(|| BumpError::refused(format!("--version takes a plain x.y.z, not {text:?}")))
}

fn check_wanted(version: &Version, base: &Version, commits: usize) -> Result<(), BumpError> {
    if version <= base {
        return Err(BumpError::refused(format!(
            "--version {version} is not above the latest version, {base}"
        )));
    }
    if commits == 0 {
        return Err(BumpError::refused(format!("there are no commits since {base} to release")));
    }
    Ok(())
}

fn write_report(report: &Report, json: bool, out: &mut dyn Write) -> anyhow::Result<()> {
    if json {
        serde_json::to_writer_pretty(&mut *out, report)?;
        writeln!(out)?;
        return Ok(());
    }
    let Some(tag) = &report.tag else {
        writeln!(out, "nothing to release")?;
        return Ok(());
    };
    let bump = report.bump.as_ref().map_or_else(String::new, |bump| format!("{bump}, "));
    let plural = if report.commits == 1 { "" } else { "s" };
    writeln!(out, "{tag} ({bump}{} commit{plural}, {} skipped)", report.commits, report.skipped)?;
    Ok(())
}

#[cfg(test)]
mod tests;
