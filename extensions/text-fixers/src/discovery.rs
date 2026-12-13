//! Enumerate candidate files for the text fixers.
//!
//! `walk` walks `root` honouring `.gitignore` (even without `.git`) and a
//! deny-list of VCS/build directories, so a build artifact regenerated earlier
//! in the same `ops verify` run is not "fixed" on every run. `tracked` lists
//! `git ls-files -z` and deliberately applies neither filter: the index is the
//! user's reviewed choice of what belongs to the repository.
//!
//! Symlinks are out of scope in both modes: `is_candidate` judges a path by
//! [`std::fs::symlink_metadata`], so a repository-controlled link can never
//! get its target (possibly outside `root`) rewritten, nor a FIFO read.

use std::ffi::OsStr;
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::Context;
use ignore::WalkBuilder;
use ops_core::bounded_read::{FileRunReport, report_walk_errors};

const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    ".terraform",
];

/// Where [`discover`] draws its candidates from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Walk the filesystem under the root.
    Walk,
    /// List the files git tracks, falling back to [`Scope::Walk`] with no index.
    Tracked,
}

/// Why a [`Scope::Tracked`] run fell back to the full walk, widening the
/// candidate set to untracked files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    /// No `git` executable on `PATH`.
    GitUnavailable,
    /// git ran and reported that `root` is not inside a repository.
    NotARepository,
}

impl fmt::Display for Fallback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GitUnavailable => f.write_str("git is not installed"),
            Self::NotARepository => f.write_str("not a git repository"),
        }
    }
}

/// The candidate set, plus what had to be given up to produce it.
#[derive(Debug, Default)]
pub struct Discovery {
    /// Regular files to consider, in discovery order.
    pub files: Vec<PathBuf>,
    /// `Some` when [`Scope::Tracked`] was requested and could not be honoured.
    pub fallback: Option<Fallback>,
    /// Tracked paths dropped as undecodable on this target (always 0 on Unix).
    pub undecodable_paths: usize,
    /// Rendered walk errors, reported so an unreadable directory cannot pass as clean.
    pub walk_errors: Vec<String>,
}

impl Discovery {
    /// Render discovery's notices on `writer`, fold their cost into `report`,
    /// and return the candidate files.
    ///
    /// Destructures `self` exhaustively so a new field must be handled here.
    ///
    /// # Errors
    ///
    /// If `writer` fails while rendering a notice.
    pub fn into_reported_files<R: FileRunReport>(
        self,
        report: &mut R,
        writer: &mut dyn Write,
        label: &str,
        root: &Path,
    ) -> anyhow::Result<Vec<PathBuf>> {
        let Self { files, fallback, undecodable_paths, walk_errors } = self;
        if let Some(fallback) = fallback {
            writeln!(
                writer,
                "{label}: --tracked unavailable ({fallback}); falling back to a full walk of {} — \
                 untracked files are candidates too",
                root.display()
            )
            .with_context(|| format!("{label}: writing the discovery fallback notice failed"))?;
        }
        report_walk_errors(report, writer, label, walk_errors)?;
        if undecodable_paths > 0 {
            writeln!(
                writer,
                "{label}: {undecodable_paths} tracked path(s) skipped: filename is not valid \
                 UTF-8 on this platform"
            )
            .with_context(|| format!("{label}: writing the undecodable-path notice failed"))?;
            report.add_skipped(undecodable_paths);
        }
        Ok(files)
    }
}

/// What `git ls-files` had to say.
enum Tracked {
    Files { files: Vec<PathBuf>, undecodable: usize },
    NotARepository,
    GitUnavailable,
}

/// Enumerate the files the fixers may rewrite under `root`.
///
/// [`Scope::Tracked`] falls back to a walk only when git is absent or `root`
/// is not a repository. Any other git failure (e.g. `dubious ownership`) is an
/// error: falling back would silently widen which files get rewritten.
///
/// # Errors
///
/// Under [`Scope::Tracked`], if `git` cannot be spawned or `git ls-files`
/// fails for a reason other than "not a git repository".
pub fn discover(root: &Path, scope: Scope) -> io::Result<Discovery> {
    if scope == Scope::Tracked {
        match tracked_files(root)? {
            Tracked::Files { mut files, undecodable } => {
                retain_regular_files(&mut files);
                return Ok(Discovery {
                    files,
                    fallback: None,
                    undecodable_paths: undecodable,
                    walk_errors: Vec::new(),
                });
            }
            Tracked::NotARepository => return Ok(walked(root, Some(Fallback::NotARepository))),
            Tracked::GitUnavailable => return Ok(walked(root, Some(Fallback::GitUnavailable))),
        }
    }
    Ok(walked(root, None))
}

fn walked(root: &Path, fallback: Option<Fallback>) -> Discovery {
    let (files, walk_errors) = walk(root);
    Discovery { files, fallback, undecodable_paths: 0, walk_errors }
}

/// The one place that decides whether a discovered path is a candidate.
///
/// A symlink is judged by the link, never its target. A path that cannot be
/// stat'ed is kept, for the consumer to report. Stage files left by a killed
/// run are rejected in both modes: they are never repository content.
fn is_candidate(path: &Path) -> bool {
    if path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with(crate::atomic::STAGE_PREFIX))
    {
        return false;
    }
    std::fs::symlink_metadata(path).map_or(true, |md| md.file_type().is_file())
}

fn retain_regular_files(files: &mut Vec<PathBuf>) {
    files.retain(|p| is_candidate(p));
}

/// Walk `root`, returning candidate files and a rendered line per entry the
/// walk could not traverse.
fn walk(root: &Path) -> (Vec<PathBuf>, Vec<String>) {
    // `hidden(false)` keeps dotfiles (`.ops.toml`, `.gitignore`, …) in scope;
    // only ignore rules and the deny-list remove entries.
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .filter_entry(|entry| {
            // depth 0 is `root` itself: never filter it, or a project living
            // in a directory literally named `build`/`dist` would scan empty.
            entry.depth() == 0
                || !entry.file_type().is_some_and(|t| t.is_dir())
                || !SKIP_DIRS.iter().any(|d| *d == entry.file_name().to_string_lossy())
        })
        .build();
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for entry in walker {
        match entry {
            Ok(entry) => {
                if entry.file_type().is_some_and(|t| t.is_file()) {
                    out.push(entry.into_path());
                }
            }
            Err(e) => errors.push(e.to_string()),
        }
    }
    retain_regular_files(&mut out);
    (out, errors)
}

fn tracked_files(root: &Path) -> io::Result<Tracked> {
    let output = match ops_core::subprocess::output_locked(
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["ls-files", "-z"])
            // git localises the stderr matched below; pin C so it still matches.
            .env("LC_ALL", "C")
            .env("LANGUAGE", "C"),
    ) {
        Ok(output) => output,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Tracked::GitUnavailable),
        Err(e) => return Err(e),
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("not a git repository") {
            return Ok(Tracked::NotARepository);
        }
        return Err(io::Error::other(format!(
            "git ls-files in {} failed ({}): {}",
            root.display(),
            output.status,
            stderr.trim()
        )));
    }

    let mut files = Vec::new();
    let mut undecodable = 0usize;
    for chunk in output.stdout.split(|b| *b == 0) {
        if chunk.is_empty() {
            continue;
        }
        push_decoded(&mut files, &mut undecodable, root, chunk);
    }
    Ok(Tracked::Files { files, undecodable })
}

#[cfg(unix)]
fn push_decoded(files: &mut Vec<PathBuf>, _undecodable: &mut usize, root: &Path, chunk: &[u8]) {
    use std::os::unix::ffi::OsStrExt;
    files.push(root.join(OsStr::from_bytes(chunk)));
}

#[cfg(not(unix))]
fn push_decoded(files: &mut Vec<PathBuf>, undecodable: &mut usize, root: &Path, chunk: &[u8]) {
    // git emits UTF-8 on Windows; anything else is dropped and counted.
    match std::str::from_utf8(chunk) {
        Ok(rel) => files.push(root.join(rel)),
        Err(_) => *undecodable = undecodable.saturating_add(1),
    }
}

#[cfg(test)]
mod tests;
