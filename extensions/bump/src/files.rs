//! The files a bump writes: inside the repository, reached through no symlink, and tracked.

use std::collections::{BTreeSet, HashSet};
use std::fs::Metadata;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use anyhow::Context as _;
use ops_backlog::cmd::git;

use crate::error::BumpError;

/// Options of every `git` call that reads the index: without them git may run the repository's
/// file-monitor hook, and rewrite the index to refresh it.
const READ_ONLY: [&str; 3] = ["-c", "core.fsmonitor=false", "--no-optional-locks"];

/// What `relative` is, or `None` when it does not exist. Refuses a path that leaves `root` or has
/// a symlink at any component below it.
pub fn metadata(root: &Path, relative: &Path) -> Result<Option<Metadata>, BumpError> {
    let shown = relative.display();
    let leaves = |component| !matches!(component, Component::CurDir | Component::Normal(_));
    if relative.components().any(leaves) {
        return Err(BumpError::refused(format!("{shown} is outside the repository")));
    }
    let mut path = root.to_path_buf();
    let mut last =
        std::fs::metadata(root).map(Some).with_context(|| format!("reading {}", root.display()))?;
    for component in without_dots(relative).components() {
        path.push(component);
        last = match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_symlink() => {
                return Err(BumpError::refused(format!(
                    "{shown} goes through a symlink, which ops bump does not follow"
                )));
            }
            Ok(meta) => Some(meta),
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            Err(err) => {
                return Err(anyhow::Error::new(err)
                    .context(format!("reading {}", path.display()))
                    .into());
            }
        };
    }
    Ok(last)
}

/// Whether the file `relative` exists; refuses what [`metadata`] refuses, and anything that is
/// not a file.
pub fn check_path(root: &Path, relative: &Path) -> Result<bool, BumpError> {
    let not_a_file = || BumpError::refused(format!("{} is not a file", relative.display()));
    if without_dots(relative).as_os_str().is_empty() {
        return Err(not_a_file());
    }
    match metadata(root, relative)? {
        Some(meta) if !meta.is_file() => Err(not_a_file()),
        meta => Ok(meta.is_some()),
    }
}

/// Refuse uncommitted changes to tracked files, and tracked files that git was told not to look
/// at, whose changes or absence it would not report.
pub fn check_clean(root: &Path) -> Result<(), BumpError> {
    let run = |args: &[&str]| -> anyhow::Result<Vec<String>> {
        let raw = git::run(root, READ_ONLY.iter().chain(args))
            .context("looking for uncommitted changes")?;
        Ok(git::nul_records(&raw))
    };
    if let Some(entry) = run(&["status", "--porcelain", "-z", "--untracked-files=no"])?.first() {
        return Err(BumpError::refused(format!(
            "{} has uncommitted changes",
            entry.get(3..).unwrap_or(entry)
        )));
    }
    // `-v` tags a skip-worktree file `S`, and puts an assume-unchanged one's tag in lower case.
    let listed = run(&["ls-files", "-v", "-z"])?;
    let hidden = listed
        .iter()
        .find(|entry| entry.starts_with(|tag: char| tag == 'S' || tag.is_ascii_lowercase()));
    if let Some(entry) = hidden {
        return Err(BumpError::refused(format!(
            "git does not check {}: this is a sparse checkout, or the file is marked \
             skip-worktree or assume-unchanged",
            entry.get(2..).unwrap_or(entry)
        )));
    }
    Ok(())
}

/// Read `relative`, or `None` when there is no such file.
pub fn read(root: &Path, relative: &Path) -> Result<Option<String>, BumpError> {
    if !check_path(root, relative)? {
        return Ok(None);
    }
    let path = root.join(relative);
    let text = ops_core::text::read_capped_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?;
    Ok(Some(text))
}

/// Refuse a file that exists but is not tracked: writing it would lose its contents, and the
/// release would go out without it.
pub fn check_writable(root: &Path, files: &BTreeSet<PathBuf>) -> Result<(), BumpError> {
    let mut existing = Vec::new();
    for file in files {
        if check_path(root, file)? {
            existing.push(file.as_path());
        }
    }
    let tracked = tracked(root, existing.iter().copied())?;
    // Git lists `./CHANGELOG.md` without its dot.
    if let Some(file) = existing.iter().find(|file| !tracked.contains(&without_dots(file))) {
        return Err(BumpError::refused(format!(
            "{} exists but git does not track it, and a bump would overwrite it",
            file.display()
        )));
    }
    Ok(())
}

/// Those of `files` that git tracks.
pub fn tracked<'a>(
    root: &Path,
    files: impl Iterator<Item = &'a Path>,
) -> anyhow::Result<HashSet<PathBuf>> {
    let mut files = files.peekable();
    // Without a path git lists every file.
    if files.peek().is_none() {
        return Ok(HashSet::new());
    }
    let listing = READ_ONLY.iter().chain(&["ls-files", "-z", "--"]).map(Path::new);
    let raw = git::run(root, listing.chain(files)).context("looking for untracked files")?;
    Ok(git::nul_records(&raw).into_iter().map(PathBuf::from).collect())
}

/// `path` without its `.` components, as git lists it.
pub fn without_dots(path: &Path) -> PathBuf {
    path.components().filter(|component| *component != Component::CurDir).collect()
}
