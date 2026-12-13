//! `wave claim` / `wave park`: the wave runner's claim and park steps.
//!
//! `git worktree add -b` refusing an existing branch makes the claim
//! exclusive; the wave flips to In Progress only after it succeeds.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context as _;

use super::edit::{edit_with, EditOptions};
use super::git;
use crate::clock::UtcStamp;
use crate::store::Store;

/// The branch a wave is claimed on unless `--branch` says otherwise.
fn default_branch(wave_id: &str) -> String {
    format!("code-review/{wave_id}")
}

/// Arguments of `wave claim`.
#[derive(Debug, Clone)]
pub struct WaveClaimOptions {
    pub wave_id: String,
    pub marker: String,
    /// Branch to create; default `code-review/<wave-id>`.
    pub branch: Option<String>,
    /// Worktree path; default `<repo-parent>/.wave-<wave-id>`, a sibling so it
    /// never shows up as untracked files inside the repository.
    pub worktree: Option<PathBuf>,
}

/// Arguments of `wave park`.
#[derive(Debug, Clone)]
pub struct WaveParkOptions {
    pub wave_id: String,
    /// Why the wave was parked, recorded in the task notes.
    pub reason: String,
    /// Status to leave the wave in (`In Progress` or `To Do`).
    pub status: String,
    /// The wave's branch; default `code-review/<wave-id>`.
    pub branch: Option<String>,
}

/// Claim a wave: create its branch and worktree, then flip it to In Progress
/// and record both in its notes.
///
/// # Errors
///
/// The clock is unreadable; the id is not a wave; `cwd` is not in a git
/// working tree; the branch or worktree path is taken; `git worktree add`
/// fails; or the status edit fails, in which case the claim is undone.
pub fn run_wave_claim<W: Write>(
    store: &Store,
    cwd: &Path,
    opts: &WaveClaimOptions,
    out: &mut W,
) -> anyhow::Result<()> {
    // Read the clock before anything is created: a failure has nothing to undo.
    let stamp = UtcStamp::now()?;
    let wave = store
        .find(&opts.wave_id)?
        .ok_or_else(|| anyhow::anyhow!("task {} not found", opts.wave_id))?;
    if !super::wave::is_wave(&wave, &opts.marker) {
        anyhow::bail!("{} is not a wave (no {} label)", wave.doc.frontmatter.id, opts.marker);
    }
    let wave_id = wave.doc.frontmatter.id;
    let top = git::toplevel(cwd)?;
    let branch = opts.branch.clone().unwrap_or_else(|| default_branch(&wave_id));
    if branch.starts_with('-') || branch.trim().is_empty() {
        anyhow::bail!("invalid branch name {branch:?}");
    }
    let worktree = resolve_worktree(cwd, &top, opts.worktree.as_deref(), &wave_id);
    ensure_claimable(&top, &branch, &worktree, &wave_id)?;
    create_claim_worktree(&top, &branch, &worktree, &wave_id)?;

    let edit = EditOptions {
        task_id: wave_id.clone(),
        status: Some("In Progress".to_string()),
        append_notes: vec![format!("Branch: {branch}\nWorktree: {}", worktree.display())],
        ..EditOptions::default()
    };
    if let Err(err) = edit_with(store, &edit, &stamp, &mut std::io::sink()) {
        return Err(undo_failed_claim(err, &top, &worktree, &branch, &wave_id));
    }

    writeln!(out, "Claimed {wave_id}: branch {branch}, worktree {}", worktree.display())
        .context("printing the claim summary")?;
    Ok(())
}

/// The explicit `--worktree` path (relative to `cwd`) or the default sibling.
fn resolve_worktree(cwd: &Path, top: &Path, explicit: Option<&Path>, wave_id: &str) -> PathBuf {
    match explicit {
        Some(path) if path.is_absolute() => path.to_path_buf(),
        Some(path) => cwd.join(path),
        None => top.parent().unwrap_or(top).join(format!(".wave-{wave_id}")),
    }
}

/// Refuse a claim whose branch or worktree path is already taken.
fn ensure_claimable(
    top: &Path,
    branch: &str,
    worktree: &Path,
    wave_id: &str,
) -> anyhow::Result<()> {
    if git::branch_exists(top, branch)? {
        anyhow::bail!(
            "{wave_id} is already claimed: branch {branch} exists — pick another wave, \
             or resume the parked one from its worktree"
        );
    }
    if worktree.try_exists().with_context(|| format!("checking {}", worktree.display()))? {
        anyhow::bail!("{} already exists; refusing to claim {wave_id} over it", worktree.display());
    }
    Ok(())
}

/// Create the claim's branch and worktree in one exclusive step.
fn create_claim_worktree(
    top: &Path,
    branch: &str,
    worktree: &Path,
    wave_id: &str,
) -> anyhow::Result<()> {
    git::run(
        top,
        [
            std::ffi::OsString::from("worktree"),
            "add".into(),
            "-b".into(),
            branch.to_string().into(),
            worktree.as_os_str().to_os_string(),
        ],
    )
    .with_context(|| format!("claiming {wave_id}"))?;
    Ok(())
}

/// Undo a just-made claim after the status edit failed. Never forces: a
/// refusal means someone already wrote into the worktree.
fn undo_failed_claim(
    err: anyhow::Error,
    top: &Path,
    worktree: &Path,
    branch: &str,
    wave_id: &str,
) -> anyhow::Error {
    let undo = git::run(
        top,
        [
            std::ffi::OsString::from("worktree"),
            "remove".into(),
            worktree.as_os_str().to_os_string(),
        ],
    )
    .and_then(|_| git::run(top, ["branch", "-d", branch]));
    match undo {
        Ok(_) => err.context(format!(
            "claiming {wave_id}: the status edit failed; branch and worktree removed again"
        )),
        Err(undo_err) => err.context(format!(
            "claiming {wave_id}: the status edit failed and undoing the claim failed too \
             ({undo_err:#}); branch {branch} and worktree {} are left in place",
            worktree.display()
        )),
    }
}

/// Park a wave: set its status and record why it did not land, keeping its
/// branch and worktree for resumption.
///
/// # Errors
///
/// The reason or status is blank; the clock is unreadable; the wave id
/// resolves to nothing; `cwd` is not in a git working tree; or the edit fails.
pub fn run_wave_park<W: Write>(
    store: &Store,
    cwd: &Path,
    opts: &WaveParkOptions,
    out: &mut W,
) -> anyhow::Result<()> {
    if opts.reason.trim().is_empty() {
        anyhow::bail!("a park reason is required");
    }
    if opts.status.trim().is_empty() {
        anyhow::bail!("the park status is empty");
    }
    let stamp = UtcStamp::now()?;
    let wave = store
        .find(&opts.wave_id)?
        .ok_or_else(|| anyhow::anyhow!("task {} not found", opts.wave_id))?;
    let wave_id = wave.doc.frontmatter.id;
    let top = git::toplevel(cwd)?;
    let branch = opts.branch.clone().unwrap_or_else(|| default_branch(&wave_id));

    let resume = if git::branch_exists(&top, &branch)? {
        worktree_of(&top, &branch)?.map_or_else(
            || format!("Resume from branch {branch} (no worktree checked out)"),
            |path| format!("Resume from branch {branch}, worktree {}", path.display()),
        )
    } else {
        format!("Branch {branch} does not exist; nothing to resume")
    };
    let edit = EditOptions {
        task_id: wave_id.clone(),
        status: Some(opts.status.clone()),
        append_notes: vec![format!("Parked: {}\n{resume}", opts.reason.trim())],
        ..EditOptions::default()
    };
    edit_with(store, &edit, &stamp, &mut std::io::sink())?;
    writeln!(out, "Parked {wave_id} ({}): {resume}", opts.status)
        .context("printing the park summary")?;
    Ok(())
}

/// The worktree that has `branch` checked out, if any.
fn worktree_of(top: &Path, branch: &str) -> anyhow::Result<Option<PathBuf>> {
    let listing = git::run(top, ["worktree", "list", "--porcelain", "-z"])?;
    let wanted = format!("branch refs/heads/{branch}");
    let mut current: Option<PathBuf> = None;
    for record in listing.split('\0') {
        if let Some(path) = record.strip_prefix("worktree ") {
            current = Some(PathBuf::from(path));
        } else if record == wanted {
            return Ok(current);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::cmd::git::test_support::git;
    use crate::model::TaskDoc;

    fn wave_task(id: &str) -> String {
        format!(
            "---\nid: {id}\ntitle: 'wave {id}'\nstatus: To Do\nassignee: []\n\
             created_date: '2026-01-01 00:00'\nlabels:\n  - code-review-wave\n\
             dependencies: []\n---\n"
        )
    }

    fn repo() -> (tempfile::TempDir, PathBuf, Store) {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join("repo");
        std::fs::create_dir_all(root.join(".backlog/tasks")).expect("tasks");
        crate::cmd::git::test_support::init_repo(&root);
        std::fs::write(root.join(".backlog/tasks/task-1 - wave.md"), wave_task("TASK-1"))
            .expect("seed");
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "seed"]);
        let store = Store::open(&root.join(".backlog")).expect("open");
        (dir, root, store)
    }

    fn claim_opts() -> WaveClaimOptions {
        WaveClaimOptions {
            wave_id: "TASK-1".to_string(),
            marker: super::super::DEFAULT_WAVE_MARKER.to_string(),
            branch: None,
            worktree: None,
        }
    }

    fn wave_doc(root: &Path) -> TaskDoc {
        TaskDoc::parse(
            &std::fs::read_to_string(root.join(".backlog/tasks/task-1 - wave.md")).expect("read"),
        )
        .expect("parse")
    }

    #[test]
    fn claim_creates_branch_worktree_and_status() {
        let (dir, root, store) = repo();
        let mut out = Vec::new();
        run_wave_claim(&store, &root, &claim_opts(), &mut out).expect("claim");
        assert!(git::branch_exists(&root, "code-review/TASK-1").expect("show-ref"));
        assert!(dir.path().join(".wave-TASK-1/.git").exists());
        let doc = wave_doc(&root);
        assert_eq!(doc.frontmatter.status, "In Progress");
        let text =
            std::fs::read_to_string(root.join(".backlog/tasks/task-1 - wave.md")).expect("read");
        assert!(text.contains("Branch: code-review/TASK-1"), "got: {text}");
    }

    #[test]
    fn claim_on_an_existing_branch_changes_nothing() {
        let (dir, root, store) = repo();
        git(&root, &["branch", "code-review/TASK-1"]);
        let before =
            std::fs::read_to_string(root.join(".backlog/tasks/task-1 - wave.md")).expect("read");
        let err =
            run_wave_claim(&store, &root, &claim_opts(), &mut Vec::new()).expect_err("must refuse");
        assert!(format!("{err:#}").contains("already claimed"), "got: {err:#}");
        assert!(!dir.path().join(".wave-TASK-1").exists());
        assert_eq!(
            std::fs::read_to_string(root.join(".backlog/tasks/task-1 - wave.md")).expect("read"),
            before
        );
    }

    #[test]
    fn a_second_claim_is_refused() {
        let (_dir, root, store) = repo();
        run_wave_claim(&store, &root, &claim_opts(), &mut Vec::new()).expect("first");
        let err =
            run_wave_claim(&store, &root, &claim_opts(), &mut Vec::new()).expect_err("second");
        assert!(format!("{err:#}").contains("already claimed"), "got: {err:#}");
    }

    #[test]
    fn claim_refuses_a_task_that_is_not_a_wave() {
        let (_dir, root, store) = repo();
        std::fs::write(
            root.join(".backlog/tasks/task-2 - plain.md"),
            "---\nid: TASK-2\ntitle: plain\nstatus: To Do\nassignee: []\n\
             created_date: '2026-01-01 00:00'\nlabels: []\ndependencies: []\n---\n",
        )
        .expect("seed");
        let mut opts = claim_opts();
        opts.wave_id = "TASK-2".to_string();
        let err = run_wave_claim(&store, &root, &opts, &mut Vec::new()).expect_err("not a wave");
        assert!(format!("{err:#}").contains("not a wave"), "got: {err:#}");
        assert!(!git::branch_exists(&root, "code-review/TASK-2").expect("show-ref"));
    }

    #[test]
    fn park_keeps_branch_and_worktree_and_records_why() {
        let (dir, root, store) = repo();
        run_wave_claim(&store, &root, &claim_opts(), &mut Vec::new()).expect("claim");
        let mut out = Vec::new();
        run_wave_park(
            &store,
            &root,
            &WaveParkOptions {
                wave_id: "TASK-1".to_string(),
                reason: "integration verify failed".to_string(),
                status: "To Do".to_string(),
                branch: None,
            },
            &mut out,
        )
        .expect("park");
        assert!(git::branch_exists(&root, "code-review/TASK-1").expect("show-ref"));
        assert!(dir.path().join(".wave-TASK-1/.git").exists());
        assert_eq!(wave_doc(&root).frontmatter.status, "To Do");
        let text =
            std::fs::read_to_string(root.join(".backlog/tasks/task-1 - wave.md")).expect("read");
        assert!(text.contains("Parked: integration verify failed"), "got: {text}");
        assert!(text.contains(".wave-TASK-1"), "resume path recorded: {text}");
    }

    #[test]
    fn park_requires_a_reason() {
        let (_dir, root, store) = repo();
        let err = run_wave_park(
            &store,
            &root,
            &WaveParkOptions {
                wave_id: "TASK-1".to_string(),
                reason: "  ".to_string(),
                status: "In Progress".to_string(),
                branch: None,
            },
            &mut Vec::new(),
        )
        .expect_err("blank reason");
        assert!(format!("{err:#}").contains("reason"), "got: {err:#}");
    }
}
