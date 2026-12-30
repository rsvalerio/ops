//! The files a bump writes: inside the repository, reached through no symlink, and tracked.

use std::collections::{BTreeSet, HashSet};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use anyhow::Context as _;
use ops_backlog::cmd::git;

use crate::error::BumpError;

/// Refuse a `relative` path that leaves `root`, has a symlink at any component below it, or
/// names something other than a file. Returns whether the file exists.
pub fn check_path(root: &Path, relative: &Path) -> Result<bool, BumpError> {
    let shown = relative.display();
    let leaves = |component| !matches!(component, Component::CurDir | Component::Normal(_));
    if relative.components().any(leaves) {
        return Err(BumpError::refused(format!("{shown} is outside the repository")));
    }
    let mut path = root.to_path_buf();
    let mut last = None;
    for component in without_dots(relative).components() {
        path.push(component);
        last = match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_symlink() => {
                return Err(BumpError::refused(format!(
                    "{shown} goes through a symlink, which ops bump does not follow"
                )));
            }
            Ok(meta) => Some(meta),
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(false),
            Err(err) => {
                return Err(anyhow::Error::new(err)
                    .context(format!("reading {}", path.display()))
                    .into());
            }
        };
    }
    if last.is_some_and(|meta| meta.is_file()) {
        Ok(true)
    } else {
        Err(BumpError::refused(format!("{shown} is not a file")))
    }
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
    let listing = ["ls-files", "-z", "--"].map(Path::new);
    let raw = git::run(root, listing.iter().chain(&existing))?;
    let tracked: HashSet<PathBuf> = git::nul_records(&raw).into_iter().map(PathBuf::from).collect();
    // Git lists `./CHANGELOG.md` without its dot.
    if let Some(file) = existing.iter().find(|file| !tracked.contains(&without_dots(file))) {
        return Err(BumpError::refused(format!(
            "{} exists but git does not track it, and a bump would overwrite it",
            file.display()
        )));
    }
    Ok(())
}

fn without_dots(path: &Path) -> PathBuf {
    path.components().filter(|component| *component != Component::CurDir).collect()
}
