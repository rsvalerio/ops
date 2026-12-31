//! `ops bump`: the release the commits since the latest tag call for.

use std::ffi::OsStr;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use globset::GlobBuilder;
use ops_backlog::cmd::git;
use ops_core::config::BumpSection;
use semver::Version;
use serde::Serialize;

use crate::apply::Release;
use crate::changelog::{self, Repository};
use crate::commit::parse;
use crate::error::BumpError;
use crate::files;
use crate::history::{commits, is_shallow, latest_tag, prerelease_above, tag_in_the_way};
use crate::manifest::{self, Workspace};
use crate::version::{level, next};

/// What to release and how to report it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BumpOptions {
    /// Check and report, but write nothing and run no hooks.
    pub dry_run: bool,
    /// Release this version instead of the one the commits call for.
    pub version: Option<String>,
    /// Add the configured `skip_ci` marker to the commit message.
    pub skip_ci: bool,
    /// Print a JSON object instead of text.
    pub json: bool,
    /// Append the outcome to this file, the one `$GITHUB_OUTPUT` names.
    pub github_output: Option<PathBuf>,
}

/// What a bump comes to, as `--json` prints it.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Report {
    outcome: &'static str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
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

/// Release what the commits since the latest tag call for, and report it to `out`: set the
/// version, write the changelog, run the hooks, commit and tag. Nothing is pushed.
///
/// # Errors
///
/// [`BumpError::Refused`] before anything is written, and [`BumpError::Hook`] or
/// [`BumpError::Failed`] after the bump was undone.
pub fn run_bump(
    dir: &Path,
    config: &BumpSection,
    options: &BumpOptions,
    out: &mut dyn Write,
) -> Result<(), BumpError> {
    if options.dry_run && options.github_output.is_some() {
        return Err(BumpError::refused("--github-output has nothing to report in a dry run"));
    }
    let (report, release) = plan(dir, config, options)?;
    // Opened before the release, so that one it cannot be reported in is not made.
    let mut github_output = options.github_output.as_deref().map(open_github_output).transpose()?;
    let mut finish = || -> anyhow::Result<()> {
        write_report(&report, options.json, out).context("writing the report")?;
        github_output.as_mut().map_or(Ok(()), |file| write_github_output(&report, file))
    };
    match release {
        Some(release) if !options.dry_run => release.make(finish),
        _ => Ok(finish()?),
    }
}

/// Everything there is to check and to compute, before the first write.
fn plan(
    dir: &Path,
    config: &BumpSection,
    options: &BumpOptions,
) -> Result<(Report, Option<Release>), BumpError> {
    let wanted = options.version.as_deref().map(plain_version).transpose()?;
    let Checked { root, branch, repository, workspace, changelog } = check_repository(dir, config)?;

    let prefix = config.tag_prefix();
    let latest = latest_tag(&root, prefix)?;
    let base_version = latest.as_ref().map_or(Version::new(0, 0, 0), |tag| tag.version.clone());
    if let Some(tag) = prerelease_above(&root, prefix, &base_version)? {
        return Err(BumpError::refused(format!(
            "the pre-release tag {tag} is above the latest stable version, {base_version}"
        )));
    }
    let hooks = Hooks { config, latest: latest.as_ref().map(|_| &base_version) };
    // Before it is known whether there is a release, so that a bad hook shows on a quiet day too.
    hooks.render(&base_version)?;
    let previous = latest.as_ref().map(|tag| tag.name.clone());
    let range =
        previous.as_ref().map_or_else(|| "HEAD".to_owned(), |tag| format!("refs/tags/{tag}..HEAD"));
    let all = commits(&root, &range)?;
    let counted = all.iter().filter(|commit| !commit.is_merge).count();
    let parsed: Vec<_> = all
        .iter()
        .filter(|commit| !commit.is_merge)
        .filter_map(|commit| parse(&commit.message, config).ok())
        .collect();
    // A first release has nothing to break.
    let called_for = parsed
        .iter()
        .filter_map(|c| level(&c.kind, c.breaking && latest.is_some(), &base_version))
        .max();

    let (version, bump) = match wanted {
        Some(version) => {
            check_wanted(&version, &base_version, all.len())?;
            (Some(version), None)
        }
        None => (called_for.map(|level| next(&base_version, level)), called_for),
    };
    let base = git::run(&root, ["rev-parse", "HEAD"])?.trim().to_owned();
    let mut report = Report {
        outcome: "nothing",
        dry_run: options.dry_run,
        tag: None,
        version: None,
        previous,
        base: base.clone(),
        bump: bump.map(|level| level.to_string()),
        commits: counted,
        skipped: counted.saturating_sub(parsed.len()),
    };
    let Some(version) = version else {
        return Ok((report, None));
    };
    let tag = format!("{prefix}{version}");
    check_tag(&root, &tag)?;
    if workspace.version > version {
        return Err(BumpError::refused(format!(
            "the crates are at {} already, above {version}",
            workspace.version
        )));
    }

    let mut files = workspace.with_version(&root, &version)?;
    let section = changelog::section(&tag, &repository, &all, config)?;
    let existing = files::read(&root, &changelog)?;
    files.push((changelog, changelog::insert(existing.as_deref(), &section)?));
    let mut message = format!("chore(version): {tag}");
    if options.skip_ci {
        message.push(' ');
        message.push_str(config.skip_ci());
    }
    report.outcome = "released";
    report.tag = Some(tag.clone());
    report.version = Some(version.to_string());
    let hooks = hooks.render(&version)?;
    Ok((report, Some(Release { root, branch, base, files, hooks, message, tag })))
}

fn check_tag(root: &Path, tag: &str) -> Result<(), BumpError> {
    match tag_in_the_way(root, tag)? {
        None => Ok(()),
        Some(other) if other == tag => Err(BumpError::refused(format!(
            "the tag {tag} already exists, on a commit that is not in this branch"
        ))),
        Some(other) => Err(BumpError::refused(format!(
            "git cannot create the tag {tag} beside the tag {other}"
        ))),
    }
}

/// The configured `pre_hooks` and what their placeholders stand for.
struct Hooks<'a> {
    config: &'a BumpSection,
    latest: Option<&'a Version>,
}

impl Hooks<'_> {
    fn render(&self, version: &Version) -> Result<Vec<String>, BumpError> {
        let prefix = self.config.tag_prefix();
        let latest = |hook: &str| {
            self.latest.ok_or_else(|| {
                BumpError::refused(format!(
                    "the hook `{hook}` asks for the latest release, and there is none yet"
                ))
            })
        };
        let render = |hook: &String| -> Result<String, BumpError> {
            let mut text = String::new();
            let mut rest = hook.as_str();
            while let Some((before, after)) = rest.split_once("{{") {
                let Some((name, after)) = after.split_once("}}") else {
                    break;
                };
                text.push_str(before);
                let value = match name.trim() {
                    "version" => version.to_string(),
                    "version_tag" => format!("{prefix}{version}"),
                    "latest" => latest(hook)?.to_string(),
                    "latest_tag" => format!("{prefix}{}", latest(hook)?),
                    other => {
                        return Err(BumpError::refused(format!(
                            "[bump] pre_hooks: {{{{{other}}}}} in `{hook}` is not one of version, \
                             version_tag, latest and latest_tag"
                        )));
                    }
                };
                text.push_str(&value);
                rest = after;
            }
            text.push_str(rest);
            Ok(text)
        };
        self.config.pre_hooks().iter().map(render).collect()
    }
}

/// A repository that a bump may write to.
struct Checked {
    root: PathBuf,
    branch: String,
    repository: Repository,
    workspace: Workspace,
    changelog: PathBuf,
}

/// The refusals that do not depend on the version.
fn check_repository(dir: &Path, config: &BumpSection) -> Result<Checked, BumpError> {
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
    let branch = check_branch(&root, &config.branches())?;
    check_tag_prefix(&root, config.tag_prefix())?;
    files::check_clean(&root)?;
    check_nothing_pending(&root)?;
    let repository = check_origin(&root)?;
    let workspace = manifest::read(&root)?;
    let changelog = Path::new(config.changelog());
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
    let mut written = workspace.files();
    written.insert(changelog.to_owned());
    files::check_writable(&root, &written)?;
    let changelog = files::without_dots(changelog);
    let directory = changelog.parent().unwrap_or_else(|| Path::new(""));
    if !files::metadata(&root, directory)?.is_some_and(|meta| meta.is_dir()) {
        return Err(BumpError::refused(format!(
            "[bump] changelog is {}, in a directory that does not exist",
            changelog.display()
        )));
    }
    Ok(Checked { root, branch, repository, workspace, changelog })
}

/// A merge or cherry-pick can wait for its commit with no file changed, and the release's own
/// commit would end it.
fn check_nothing_pending(root: &Path) -> Result<(), BumpError> {
    for (name, operation) in [
        ("MERGE_HEAD", "a merge"),
        ("CHERRY_PICK_HEAD", "a cherry-pick"),
        ("REVERT_HEAD", "a revert"),
        ("sequencer", "a cherry-pick or revert of several commits"),
        ("rebase-merge", "a rebase"),
        ("rebase-apply", "a rebase"),
    ] {
        let path = git::run(root, ["rev-parse", "--git-path", name])?;
        let path = root.join(path.trim_end_matches(['\r', '\n']));
        if path.try_exists().with_context(|| format!("reading {}", path.display()))? {
            return Err(BumpError::refused(format!("{operation} is in progress; finish it first")));
        }
    }
    Ok(())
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

/// The branch HEAD is on, which must match one of `globs`.
fn check_branch(root: &Path, globs: &[&str]) -> Result<String, BumpError> {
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
        return Ok(branch.to_owned());
    }
    Err(BumpError::refused(format!(
        "the branch {branch} is not one to release from; [bump] branches allows: {allowed}"
    )))
}

/// The changelog links to the owner and repository that `origin` names.
fn check_origin(root: &Path) -> Result<Repository, BumpError> {
    if !git::run(root, ["remote"])?.lines().any(|name| name == "origin") {
        return Err(BumpError::refused("there is no origin remote to name the repository"));
    }
    let url = git::run(root, ["remote", "get-url", "origin"])?;
    // The URL is left out of the message: it can hold a token.
    owner_and_repository(url.trim())
        .map(|(owner, name)| Repository { owner: owner.to_owned(), name: name.to_owned() })
        .ok_or_else(|| {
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

/// Append the step outputs forge's bump workflow reads.
fn write_github_output(report: &Report, file: &mut File) -> anyhow::Result<()> {
    let text = match (&report.tag, &report.version) {
        (Some(tag), Some(version)) => {
            format!("bumped=true\ntag={tag}\nversion={version}\nbase={}\n", report.base)
        }
        _ => "bumped=false\n".to_owned(),
    };
    file.write_all(text.as_bytes()).context("writing the step outputs")
}

fn open_github_output(path: &Path) -> anyhow::Result<File> {
    File::options()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("opening {}", path.display()))
}

#[cfg(test)]
mod tests;
