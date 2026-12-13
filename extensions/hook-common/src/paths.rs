//! Path canonicalization and validation for hook installation.

use std::path::{Path, PathBuf};

use anyhow::Context;

pub fn canonical_git_dir(git_dir: &Path) -> anyhow::Result<PathBuf> {
    let canonical = std::fs::canonicalize(git_dir)
        .with_context(|| format!("failed to canonicalize git_dir {}", git_dir.display()))?;
    if !is_accepted_git_dir(&canonical) {
        anyhow::bail!(
            "refusing to install hook: {} is not a .git directory or worktree gitdir",
            canonical.display()
        );
    }
    Ok(canonical)
}

pub fn canonical_subdir(parent: &Path, child: &Path) -> anyhow::Result<PathBuf> {
    let canonical = std::fs::canonicalize(child)
        .with_context(|| format!("failed to canonicalize {}", child.display()))?;
    let symlink_meta = std::fs::symlink_metadata(child)
        .with_context(|| format!("failed to stat {}", child.display()))?;
    if symlink_meta.file_type().is_symlink() {
        anyhow::bail!("refusing to install hook: {} is a symlink", child.display());
    }
    if !canonical.starts_with(parent) {
        anyhow::bail!(
            "refusing to install hook: {} resolves outside {}",
            canonical.display(),
            parent.display()
        );
    }
    Ok(canonical)
}

fn is_accepted_git_dir(path: &Path) -> bool {
    has_accepted_filename(path) && looks_like_git_dir(path)
}

fn has_accepted_filename(path: &Path) -> bool {
    if path.file_name().is_some_and(|n| n == ".git") {
        return true;
    }
    // Worktree gitdir: `<repo>/.git/worktrees/<name>`.
    let parent = path.parent();
    let grandparent = parent.and_then(Path::parent);
    parent.is_some_and(|p| p.file_name().is_some_and(|n| n == "worktrees"))
        && grandparent.is_some_and(|g| g.file_name().is_some_and(|n| n == ".git"))
}

/// Substance check: a real git dir has a `HEAD` regular file, so a directory
/// merely *named* `.git` is not accepted.
///
/// SAFETY (TOCTOU): a symlinked HEAD is rejected here and `canonical_subdir`
/// rejects a symlinked `hooks/`; the remaining ancestor-rename window before
/// the `create_new` open would need `openat`-style APIs and is accepted.
fn looks_like_git_dir(path: &Path) -> bool {
    let head = path.join("HEAD");
    std::fs::symlink_metadata(&head).is_ok_and(|meta| meta.file_type().is_file())
}
