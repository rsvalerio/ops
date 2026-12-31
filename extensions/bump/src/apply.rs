//! Making a planned release: the files, the hooks, the commit and the tag, all of them or none.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::Context as _;
use ops_backlog::cmd::git;

use crate::error::BumpError;
use crate::files;

/// Neither the developer's git hooks nor their signing may change what a release is.
const PLAIN: [&str; 8] = [
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "commit.gpgSign=false",
    "-c",
    "gc.auto=0",
];

/// A release that passed every check.
#[derive(Debug)]
pub struct Release {
    pub root: PathBuf,
    pub branch: String,
    /// The commit the release goes on top of.
    pub base: String,
    /// The new contents of each file, by its path from the root.
    pub files: Vec<(PathBuf, String)>,
    /// Shell commands, with their placeholders filled in.
    pub hooks: Vec<String>,
    pub message: String,
    pub tag: String,
}

impl Release {
    /// Write, run the hooks, commit, tag, and then `report`. Whatever fails, the bump is undone.
    ///
    /// # Errors
    ///
    /// [`BumpError::Hook`] when a hook fails, [`BumpError::Failed`] when anything else does.
    pub fn make(&self, report: impl FnOnce() -> anyhow::Result<()>) -> Result<(), BumpError> {
        let before = Snapshot::take(&self.root)?;
        let made = self
            .write()
            .map_err(BumpError::from)
            .and_then(|()| self.run_hooks())
            .and_then(|()| Ok(self.commit_and_tag(&before)?))
            .and_then(|()| Ok(report()?));
        let Err(err) = made else {
            return Ok(());
        };
        match self.undo(&before) {
            Ok(()) => Err(err),
            Err(undo) => Err(BumpError::Failed(anyhow::anyhow!(
                "{err}; undoing the bump failed too: {undo:#}. {} was at {}",
                self.branch,
                self.base
            ))),
        }
    }

    fn write(&self) -> anyhow::Result<()> {
        for (file, content) in &self.files {
            let path = self.root.join(file);
            let written = if path.try_exists()? {
                ops_core::config::atomic_write(&path, content.as_bytes())
            } else {
                std::fs::write(&path, content)
            };
            written.with_context(|| format!("writing {}", path.display()))?;
        }
        Ok(())
    }

    fn run_hooks(&self) -> Result<(), BumpError> {
        for hook in &self.hooks {
            let mut command = Command::new("sh");
            command
                .args(["-c", hook])
                .current_dir(&self.root)
                // Cargo would probe rustc through the wrapper, which a release runner lacks.
                .env("RUSTC_WRAPPER", "")
                .env("RUSTC_WORKSPACE_WRAPPER", "")
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE")
                // Stdout is the report's.
                .stdout(Stdio::from(std::io::stderr()));
            let status = ops_core::subprocess::status_locked(&mut command)
                .with_context(|| format!("running the hook `{hook}`"))?;
            if !status.success() {
                return Err(BumpError::Hook(format!("the hook `{hook}` failed: {status}")));
            }
        }
        Ok(())
    }

    fn commit_and_tag(&self, before: &Snapshot) -> anyhow::Result<()> {
        let root = &self.root;
        let head = run(root, &["rev-parse", "HEAD"])?;
        let branch = run(root, &["branch", "--show-current"])?;
        anyhow::ensure!(
            head.trim() == self.base && branch.trim_end() == self.branch,
            "a hook moved HEAD or changed the branch"
        );
        // Whatever a hook staged: the commit is made of the files as they are now.
        run(root, &["reset", "-q"])?;
        run(root, &["add", "-u"])?;
        let written = self.files.iter().map(|(file, _)| file.clone());
        let new: BTreeSet<PathBuf> =
            untracked(root)?.difference(&before.untracked).cloned().chain(written).collect();
        // `-f`, because an ignore rule must not leave the changelog out of the release.
        let args = PLAIN.iter().chain(&["add", "-f", "--"]).map(Path::new);
        git::run(root, args.chain(new.iter().map(PathBuf::as_path)))?;
        run(root, &["commit", "-q", "--no-verify", "--cleanup=verbatim", "-m", &self.message])?;
        let commit = run(root, &["rev-parse", "HEAD"])?;
        // The empty old value makes git refuse a tag that exists by now.
        run(root, &["update-ref", &format!("refs/tags/{}", self.tag), commit.trim(), ""])?;
        Ok(())
    }

    /// Put the branch, the tags and the files back. Ignored files a hook made, such as build
    /// output, stay.
    fn undo(&self, before: &Snapshot) -> anyhow::Result<()> {
        let root = &self.root;
        // A hook may have switched branches, and the reset must not move that one.
        run(root, &["symbolic-ref", "HEAD", &format!("refs/heads/{}", self.branch)])?;
        // Not `--hard`, which would delete an untracked file that a hook staged.
        run(root, &["reset", "-q", &self.base])?;
        run(root, &["checkout-index", "-q", "-f", "-a"])?;
        let tracked = files::tracked(root, self.files.iter().map(|(file, _)| file.as_path()))?;
        let created =
            self.files.iter().map(|(file, _)| file).filter(|file| !tracked.contains(*file));
        for file in untracked(root)?.difference(&before.untracked).chain(created) {
            match std::fs::remove_file(root.join(file)) {
                Err(err) if err.kind() != ErrorKind::NotFound => {
                    return Err(err).with_context(|| format!("removing {}", file.display()));
                }
                Ok(()) => self.remove_new_parents(file, before),
                // Gone already, or listed twice where the file system ignores case.
                Err(_) => {}
            }
        }
        let tags = tags(root)?;
        for name in tags.keys().filter(|name| !before.tags.contains_key(*name)) {
            run(root, &["update-ref", "--no-deref", "-d", name])?;
        }
        for (name, id) in before.tags.iter().filter(|(name, id)| tags.get(*name) != Some(id)) {
            run(root, &["update-ref", "--no-deref", name, id])?;
        }
        Ok(())
    }
}

impl Release {
    /// Remove the directories that held only `file` and were made for it. One that stays is no
    /// reason to call the undo failed.
    fn remove_new_parents(&self, file: &Path, before: &Snapshot) {
        for dir in file.ancestors().skip(1).filter(|dir| !dir.as_os_str().is_empty()) {
            let was_there = dir.ancestors().any(|dir| before.untracked_dirs.contains(dir));
            if was_there || std::fs::remove_dir(self.root.join(dir)).is_err() {
                return;
            }
        }
    }
}

/// What git does not bring back by itself.
struct Snapshot {
    untracked: BTreeSet<PathBuf>,
    /// The topmost directories without a tracked file, empty ones included.
    untracked_dirs: BTreeSet<PathBuf>,
    /// Object ids by full ref name.
    tags: BTreeMap<String, String>,
}

impl Snapshot {
    fn take(root: &Path) -> anyhow::Result<Self> {
        let raw = run(root, &["ls-files", "-z", "--others", "--directory"])?;
        let untracked_dirs = git::nul_records(&raw)
            .into_iter()
            .filter_map(|path| path.strip_suffix('/').map(PathBuf::from))
            .collect();
        Ok(Self { untracked: untracked(root)?, untracked_dirs, tags: tags(root)? })
    }
}

fn untracked(root: &Path) -> anyhow::Result<BTreeSet<PathBuf>> {
    let raw = run(root, &["ls-files", "-z", "--others", "--exclude-standard"])?;
    Ok(git::nul_records(&raw).into_iter().map(PathBuf::from).collect())
}

fn tags(root: &Path) -> anyhow::Result<BTreeMap<String, String>> {
    let raw = run(root, &["for-each-ref", "--format=%(objectname) %(refname)", "refs/tags"])?;
    Ok(raw
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(id, name)| (name.to_owned(), id.to_owned()))
        .collect())
}

fn run(root: &Path, args: &[&str]) -> anyhow::Result<String> {
    git::run(root, PLAIN.iter().chain(args))
        .with_context(|| format!("git {}", args.first().unwrap_or(&"")))
}
