//! `commit`: commit exactly the named tasks' files, and nothing else.
//!
//! `git commit --only -- <files>` commits exactly those paths even if a
//! concurrent writer stages something meanwhile, leaving its entries staged.

use std::io::Write;
use std::path::Path;

use anyhow::Context as _;

use super::git;
use crate::model::TaskDoc;
use crate::store::{same_task_id, Store};

/// Arguments of `commit`.
#[derive(Debug, Clone)]
pub struct CommitOptions {
    pub task_ids: Vec<String>,
    pub message: String,
}

/// Commit the listed tasks' changed files as one commit.
///
/// # Errors
///
/// Missing ids or message; an id resolves to nothing; `cwd` is not in a git
/// working tree; the index holds a foreign path (nothing is touched); no task
/// file changed; or a git step failed.
pub fn run_commit<W: Write>(
    store: &Store,
    cwd: &Path,
    opts: &CommitOptions,
    out: &mut W,
) -> anyhow::Result<()> {
    if opts.task_ids.is_empty() {
        anyhow::bail!("no task ids given: name the tasks whose files to commit");
    }
    if opts.message.trim().is_empty() {
        anyhow::bail!("the commit message is empty");
    }
    let top = git::toplevel(cwd)?;
    let task_paths = resolve_task_paths(store, &top, &opts.task_ids)?;
    ensure_index_pure(&top, &task_paths)?;
    let changed = changed_task_paths(&top, &task_paths, &opts.task_ids)?;
    commit_changed_files(&top, &changed, &opts.message)?;
    print_commit_summary(&top, &changed, out)
}

/// The index must hold nothing but our own files; checked before any
/// mutation so a refusal leaves the index untouched.
fn ensure_index_pure(top: &Path, task_paths: &[String]) -> anyhow::Result<()> {
    let foreign: Vec<String> =
        git::staged_paths(top)?.into_iter().filter(|staged| !task_paths.contains(staged)).collect();
    if !foreign.is_empty() {
        anyhow::bail!(
            "refusing to commit: the index already holds paths that are not these tasks' \
             files: {} — unstage them (or commit them separately) and re-run",
            foreign.join(", ")
        );
    }
    Ok(())
}

/// Only the task files with a change, including an untracked new file.
fn changed_task_paths(
    top: &Path,
    task_paths: &[String],
    task_ids: &[String],
) -> anyhow::Result<Vec<String>> {
    let mut status_args: Vec<String> = [
        "status",
        "--porcelain=v1",
        "-z",
        // Keep a staged rename as two records so the old path reads as a deletion.
        "--no-renames",
        "--untracked-files=all",
        "--",
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    status_args.extend(task_paths.iter().cloned());
    let status = git::run(top, &status_args)?;
    let changed_in_status: Vec<String> = git::nul_records(&status)
        .into_iter()
        .filter_map(|record| record.get(3..).map(str::to_string))
        .collect();
    let changed: Vec<String> =
        task_paths.iter().filter(|path| changed_in_status.contains(path)).cloned().collect();
    if changed.is_empty() {
        anyhow::bail!("nothing to commit: none of the files of {} changed", task_ids.join(", "));
    }
    Ok(changed)
}

/// Stage the still-present changed files and commit exactly them. Deletions
/// are left to `commit --only` (`git add` of a staged deletion fails); a
/// failed commit resets our files so the index is as it was found.
fn commit_changed_files(top: &Path, changed: &[String], message: &str) -> anyhow::Result<()> {
    let present: Vec<String> =
        changed.iter().filter(|path| top.join(path.as_str()).exists()).cloned().collect();
    if !present.is_empty() {
        let mut add_args: Vec<String> = vec!["add".to_string(), "--".to_string()];
        add_args.extend(present);
        git::run(top, &add_args)?;
    }
    let mut commit_args: Vec<String> = vec![
        "commit".to_string(),
        "--quiet".to_string(),
        "--only".to_string(),
        "-m".to_string(),
        message.to_string(),
        "--".to_string(),
    ];
    commit_args.extend(changed.iter().cloned());
    if let Err(err) = git::run(top, &commit_args) {
        let mut reset_args: Vec<String> =
            vec!["reset".to_string(), "-q".to_string(), "--".to_string()];
        reset_args.extend(changed.iter().cloned());
        git::run(top, &reset_args).ok();
        return Err(err);
    }
    Ok(())
}

fn print_commit_summary<W: Write>(
    top: &Path,
    changed: &[String],
    out: &mut W,
) -> anyhow::Result<()> {
    let sha = git::run(top, ["rev-parse", "--short", "HEAD"])?;
    writeln!(out, "Committed {} task file(s) as {}:", changed.len(), sha.trim())
        .context("printing the commit summary")?;
    for path in changed {
        writeln!(out, "  {path}").context("printing a committed path")?;
    }
    Ok(())
}

/// Each task id's file, repo-relative with `/` separators as git prints them.
fn resolve_task_paths(store: &Store, top: &Path, ids: &[String]) -> anyhow::Result<Vec<String>> {
    let mut paths: Vec<String> = Vec::new();
    for id in ids {
        let entry = store.find(id)?.ok_or_else(|| anyhow::anyhow!("task {id} not found"))?;
        let absolute = entry
            .path
            .canonicalize()
            .with_context(|| format!("resolving {}", entry.path.display()))?;
        let relative = absolute.strip_prefix(top).with_context(|| {
            format!("{} is outside the git working tree {}", absolute.display(), top.display())
        })?;
        let rel = relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if !paths.contains(&rel) {
            paths.push(rel);
        }
    }
    for path in deleted_task_paths(store, top, ids)? {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    Ok(paths)
}

/// Tracked backlog files gone from the working tree whose `HEAD` content
/// carries one of `ids`: the old path a rename or `cleanup` move left behind.
/// Without them `HEAD` would keep two files with one id.
fn deleted_task_paths(store: &Store, top: &Path, ids: &[String]) -> anyhow::Result<Vec<String>> {
    let root = store
        .root()
        .canonicalize()
        .with_context(|| format!("resolving {}", store.root().display()))?;
    let root_rel = root
        .strip_prefix(top)
        .with_context(|| {
            format!("{} is outside the git working tree {}", root.display(), top.display())
        })?
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    let pathspec = if root_rel.is_empty() { ".".to_string() } else { root_rel };
    // Unstaged deletions are still in the index; staged ones are only in `HEAD`.
    let mut candidates =
        git::nul_records(&git::run(top, ["ls-files", "--deleted", "-z", "--", pathspec.as_str()])?);
    candidates.extend(git::nul_records(&git::run(
        top,
        [
            "diff",
            "--cached",
            "--name-only",
            "--no-renames",
            "--diff-filter=D",
            "-z",
            "--",
            pathspec.as_str(),
        ],
    )?));
    // Match ids as `Store::find` does (bare or differently padded forms too), so
    // the old path is found whatever spelling the caller used.
    let mut found: Vec<String> = Vec::new();
    for path in candidates {
        if found.contains(&path)
            || Path::new(&path).extension().and_then(|e| e.to_str()) != Some("md")
        {
            continue;
        }
        // No `HEAD` blob or unparseable content: not our task file, skip it.
        let Ok(src) = git::run(top, ["show", &format!("HEAD:{path}")]) else {
            continue;
        };
        let Ok(doc) = TaskDoc::parse(&src) else {
            continue;
        };
        let stored = &doc.frontmatter.id;
        if ids.iter().any(|wanted| same_task_id(wanted, stored)) {
            found.push(path);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::cmd::git::test_support::{git, init_repo};

    fn task(id: &str) -> String {
        format!(
            "---\nid: {id}\ntitle: 'task {id}'\nstatus: To Do\nassignee: []\n\
             created_date: '2026-01-01 00:00'\nlabels: []\ndependencies: []\n---\n"
        )
    }

    fn repo() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        init_repo(root);
        let tasks = root.join(".backlog/tasks");
        std::fs::create_dir_all(&tasks).expect("tasks");
        for n in 1..=3 {
            std::fs::write(tasks.join(format!("task-{n} - t.md")), task(&format!("TASK-{n}")))
                .expect("seed");
        }
        git(root, &["add", "."]);
        git(root, &["commit", "-q", "-m", "seed"]);
        let store = Store::open(&root.join(".backlog")).expect("open");
        (dir, store)
    }

    fn edit(dir: &tempfile::TempDir, n: u32) {
        let path = dir.path().join(format!(".backlog/tasks/task-{n} - t.md"));
        let mut text = std::fs::read_to_string(&path).expect("read");
        text.push_str("\nedited\n");
        std::fs::write(path, text).expect("write");
    }

    fn commit(store: &Store, dir: &tempfile::TempDir, ids: &[&str]) -> anyhow::Result<String> {
        let mut out = Vec::new();
        run_commit(
            store,
            dir.path(),
            &CommitOptions {
                task_ids: ids.iter().map(ToString::to_string).collect(),
                message: "chore(backlog): test".to_string(),
            },
            &mut out,
        )?;
        Ok(String::from_utf8(out).expect("utf8"))
    }

    fn head_files(dir: &tempfile::TempDir) -> Vec<String> {
        git(dir.path(), &["show", "--name-only", "--no-renames", "--pretty=format:", "HEAD"])
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn commits_only_the_listed_changed_task_files() {
        let (dir, store) = repo();
        edit(&dir, 1);
        edit(&dir, 3); // not listed: another wave's edit
        let text = commit(&store, &dir, &["TASK-1", "TASK-2"]).expect("commit");
        assert!(text.contains("Committed 1 task file(s)"), "got: {text}");
        assert_eq!(head_files(&dir), vec![".backlog/tasks/task-1 - t.md"]);
        let status = git(dir.path(), &["status", "--porcelain"]);
        assert!(
            status.contains("task-3 - t.md"),
            "the unlisted edit must stay uncommitted: {status}"
        );
    }

    #[test]
    fn a_foreign_staged_path_aborts_and_leaves_the_index_alone() {
        let (dir, store) = repo();
        edit(&dir, 1);
        edit(&dir, 3);
        git(dir.path(), &["add", "--", ".backlog/tasks/task-3 - t.md"]);
        let before_index = git(dir.path(), &["diff", "--cached", "--name-only"]);
        let before_head = git(dir.path(), &["rev-parse", "HEAD"]);
        let err = commit(&store, &dir, &["TASK-1"]).expect_err("must refuse");
        assert!(format!("{err:#}").contains("task-3 - t.md"), "got: {err:#}");
        assert_eq!(git(dir.path(), &["diff", "--cached", "--name-only"]), before_index);
        assert_eq!(git(dir.path(), &["rev-parse", "HEAD"]), before_head);
    }

    #[test]
    fn no_changes_is_an_error_and_no_commit() {
        let (dir, store) = repo();
        let before_head = git(dir.path(), &["rev-parse", "HEAD"]);
        let err = commit(&store, &dir, &["TASK-1", "TASK-2"]).expect_err("must refuse");
        assert!(format!("{err:#}").contains("nothing to commit"), "got: {err:#}");
        assert_eq!(git(dir.path(), &["rev-parse", "HEAD"]), before_head);
    }

    #[test]
    fn own_staged_and_new_task_files_are_committed() {
        let (dir, store) = repo();
        edit(&dir, 1);
        git(dir.path(), &["add", "--", ".backlog/tasks/task-1 - t.md"]);
        std::fs::write(dir.path().join(".backlog/tasks/task-4 - t.md"), task("TASK-4"))
            .expect("new");
        commit(&store, &dir, &["TASK-1", "TASK-4"]).expect("commit");
        let mut files = head_files(&dir);
        files.sort();
        assert_eq!(files, vec![".backlog/tasks/task-1 - t.md", ".backlog/tasks/task-4 - t.md"]);
    }

    #[test]
    fn a_renamed_task_commits_the_old_paths_deletion() {
        let (dir, store) = repo();
        let tasks = dir.path().join(".backlog/tasks");
        std::fs::rename(tasks.join("task-1 - t.md"), tasks.join("task-1 - new.md"))
            .expect("rename");
        std::fs::remove_file(tasks.join("task-3 - t.md")).expect("unlisted delete");
        commit(&store, &dir, &["TASK-1"]).expect("commit");
        let mut files = head_files(&dir);
        files.sort();
        assert_eq!(files, vec![".backlog/tasks/task-1 - new.md", ".backlog/tasks/task-1 - t.md"]);
        let tree = git(dir.path(), &["ls-tree", "-r", "--name-only", "HEAD"]);
        assert!(!tree.contains("task-1 - t.md"), "old path gone: {tree}");
        assert!(tree.contains("task-3 - t.md"), "unlisted kept: {tree}");
    }

    #[test]
    fn a_renamed_tasks_deletion_resolves_from_bare_and_unpadded_ids() {
        for id in ["1", "TASK-1"] {
            let (dir, store) = repo();
            let tasks = dir.path().join(".backlog/tasks");
            std::fs::rename(tasks.join("task-1 - t.md"), tasks.join("task-1 - new.md"))
                .expect("rename");
            commit(&store, &dir, &[id]).expect("commit");
            let tree = git(dir.path(), &["ls-tree", "-r", "--name-only", "HEAD"]);
            assert!(tree.contains("task-1 - new.md"), "{id}: new path: {tree}");
            assert!(
                !tree.contains("task-1 - t.md"),
                "{id}: the old path must leave HEAD with the commit: {tree}"
            );
        }
    }

    #[test]
    fn a_staged_rename_is_the_tasks_own_path() {
        let (dir, store) = repo();
        git(
            dir.path(),
            &["mv", ".backlog/tasks/task-2 - t.md", ".backlog/tasks/task-2 - moved.md"],
        );
        commit(&store, &dir, &["TASK-2"]).expect("commit");
        let tree = git(dir.path(), &["ls-tree", "-r", "--name-only", "HEAD"]);
        assert!(tree.contains("task-2 - moved.md"), "new path: {tree}");
        assert!(!tree.contains("task-2 - t.md"), "old path gone: {tree}");
        assert_eq!(git(dir.path(), &["diff", "--cached", "--name-only"]), "");
    }

    #[test]
    fn unknown_task_id_is_named() {
        let (dir, store) = repo();
        let err = commit(&store, &dir, &["TASK-99"]).expect_err("unknown");
        assert!(format!("{err:#}").contains("TASK-99"), "got: {err:#}");
    }
}
