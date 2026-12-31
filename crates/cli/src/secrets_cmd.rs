//! `ops secrets`: [gitleaks](https://github.com/gitleaks/gitleaks) over the git history, or over
//! what is staged. `ops sec` scans the files as they are now, so it misses a secret that a later
//! commit removed.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use anyhow::Context;
use ops_backlog::cmd::git;

const GITLEAKS: &str = "gitleaks";

/// How to install gitleaks, as `ops explain --json` reports it.
pub const GITLEAKS_INSTALL: &str = "`mise use gitleaks` or `brew install gitleaks`";

/// `HEAD`, because gitleaks scans every local branch by default, stashes included. `remerge`
/// (git 2.36) shows what a merge commit changed beyond merging, which `git log -p` leaves out.
const HISTORY_ARGS: &[&str] = &["--log-opts=--diff-merges=remerge HEAD"];
const STAGED_ARGS: &[&str] = &["--pre-commit", "--staged"];

fn gitleaks_args(staged: bool) -> Vec<&'static str> {
    let source = if staged { STAGED_ARGS } else { HISTORY_ARGS };
    ["git", "--redact", "--no-banner", "--no-color", "--verbose"]
        .iter()
        .chain(source)
        .copied()
        .collect()
}

/// `ops secrets`: fail where a commit of `HEAD`'s history, or with `staged` the index, holds a
/// secret.
///
/// # Errors
///
/// `cwd` is not in a git work tree, the clone is shallow, or gitleaks could not be spawned.
pub fn run_secrets(cwd: &Path, staged: bool, dry_run: bool) -> anyhow::Result<ExitCode> {
    let args = gitleaks_args(staged);
    let line = ops_core::subprocess::shell_join(
        &std::iter::once(GITLEAKS)
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect::<Vec<_>>(),
    );
    let mut out = std::io::stdout().lock();
    if dry_run {
        writeln!(out, "{line}")?;
        return Ok(ExitCode::SUCCESS);
    }
    // gitleaks reads .gitleaks.toml and .gitleaksignore from its working directory.
    let root = git::run(cwd, ["rev-parse", "--show-toplevel"])?;
    let root = PathBuf::from(root.trim_end_matches(['\r', '\n']));
    if !staged {
        if !has_commits(&root)? {
            writeln!(out, "No commits yet, nothing to scan.")?;
            return Ok(ExitCode::SUCCESS);
        }
        refuse_shallow(&root)?;
        probe_history(&root)?;
    }
    out.flush()?;
    let status =
        ops_core::subprocess::status_locked(Command::new(GITLEAKS).args(&args).current_dir(&root));
    match status {
        Ok(status) if status.success() => Ok(ExitCode::SUCCESS),
        Ok(_) => {
            ops_core::ui::note(format!(
                "run `{}` to see what was found. Revoke a real secret; list the fingerprint of a \
                 false one in .gitleaksignore",
                if staged { "ops secrets --staged" } else { "ops secrets" }
            ));
            Ok(ExitCode::FAILURE)
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {
            anyhow::bail!("gitleaks not found on PATH. Install it: {GITLEAKS_INSTALL}")
        }
        Err(err) => Err(err).with_context(|| format!("failed to spawn {line}")),
    }
}

/// Whether `HEAD` has a commit; an orphan branch has none, whatever other branches hold.
fn has_commits(root: &Path) -> anyhow::Result<bool> {
    let args = ["status", "--porcelain=v2", "--branch", "--untracked-files=no"];
    Ok(!git::run(root, args)?.lines().any(|line| line == "# branch.oid (initial)"))
}

/// gitleaks exits 0 when the `git log` it starts fails, so run the same one on a single commit first.
fn probe_history(root: &Path) -> anyhow::Result<()> {
    git::run(root, ["log", "--max-count=1", "--format=", "--diff-merges=remerge", "HEAD"])
        .context("git cannot list the history for `ops secrets`, which needs git 2.36 or later")?;
    Ok(())
}

/// A shallow clone would pass on the few commits it has.
fn refuse_shallow(root: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(
        git::run(root, ["rev-parse", "--is-shallow-repository"])?.trim() != "true",
        "a shallow clone hides most of the history from `ops secrets`; fetch it all \
         (`git fetch --unshallow`, or `fetch-depth: 0` in actions/checkout)"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_in(dir: &Path, args: &[&str]) {
        let status = ops_core::subprocess::status_locked(
            Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
                .args(args)
                .current_dir(dir),
        )
        .expect("git");
        assert!(status.success(), "git {args:?}");
    }

    #[test]
    fn both_scans_redact_what_they_find() {
        for staged in [false, true] {
            let args = gitleaks_args(staged);
            assert_eq!(args.first(), Some(&"git"));
            assert!(args.contains(&"--redact"), "{args:?}");
            assert_eq!(args.contains(&"--staged"), staged, "{args:?}");
            let merges = args.iter().any(|arg| arg.contains("--diff-merges=remerge"));
            assert_eq!(merges, !staged, "{args:?}");
        }
    }

    #[test]
    fn a_shallow_clone_is_refused() {
        let dir = tempfile::tempdir().expect("tempdir");
        let origin = dir.path().join("origin");
        std::fs::create_dir(&origin).expect("mkdir");
        git_in(&origin, &["init", "-q"]);
        for message in ["one", "two"] {
            git_in(&origin, &["commit", "-q", "--allow-empty", "-m", message]);
        }
        let url = format!("file://{}", origin.display());
        git_in(dir.path(), &["clone", "-q", "--depth=1", &url, "clone"]);
        let err = run_secrets(&dir.path().join("clone"), false, false).expect_err("shallow");
        assert!(err.to_string().contains("shallow clone"), "{err}");
        refuse_shallow(&origin).expect("a full clone passes");
    }

    #[test]
    fn a_repository_without_commits_passes() {
        let dir = tempfile::tempdir().expect("tempdir");
        git_in(dir.path(), &["init", "-q"]);
        assert_eq!(run_secrets(dir.path(), false, false).expect("run"), ExitCode::SUCCESS);

        git_in(dir.path(), &["commit", "-q", "--allow-empty", "-m", "one"]);
        assert!(has_commits(dir.path()).expect("git status"));
        probe_history(dir.path()).expect("this git knows remerge");
        git_in(dir.path(), &["checkout", "-q", "--orphan", "fresh"]);
        assert_eq!(run_secrets(dir.path(), false, false).expect("run"), ExitCode::SUCCESS);
    }

    #[test]
    fn a_history_git_cannot_list_is_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        git_in(dir.path(), &["init", "-q"]);
        let err = probe_history(dir.path()).expect_err("HEAD names no commit").to_string();
        assert!(err.contains("git 2.36"), "{err}");
    }

    #[test]
    fn outside_a_repository_is_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(run_secrets(dir.path(), true, false).is_err());
    }
}
