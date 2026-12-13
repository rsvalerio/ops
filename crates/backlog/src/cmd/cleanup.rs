//! `cleanup`: move terminal-status tasks older than a cutoff from `tasks/`
//! to `completed/`.
//!
//! The non-interactive shape of the backlog CLI's cleanup, with its `[y/N]`
//! confirmation kept. Files move unchanged; git staging stays with the caller.

use std::io::Write;
use std::path::Path;

use anyhow::Context as _;
use jiff::Timestamp;

use crate::config::BacklogConfig;
use crate::store::{Store, TaskEntry};

/// Filters for `cleanup`.
#[derive(Debug, Clone)]
pub struct CleanupOptions {
    /// Move tasks whose date is strictly older than this many calendar days.
    pub older_than_days: u32,
    /// Report what would move without touching the tree.
    pub dry_run: bool,
}

/// The clock the age cutoff reads and the stream the confirmation answer
/// comes from; tests inject fixed values.
struct CleanupEnv<'a> {
    now: Timestamp,
    input: &'a mut dyn std::io::BufRead,
}

/// Run cleanup against the host clock and stdin.
///
/// The moves run under the store's allocation lock, the one `task edit`
/// holds, after re-reading the selection under it.
///
/// # Errors
///
/// A task file does not parse, writing `out` or reading the answer failed,
/// the lock cannot be taken, or the selection changed between the preview
/// and the locked re-read (nothing is moved then).
pub fn run_cleanup<W: Write>(
    store: &Store,
    cfg: &BacklogConfig,
    opts: &CleanupOptions,
    out: &mut W,
) -> anyhow::Result<()> {
    let now = super::wall_clock()?;
    let mut input = std::io::stdin().lock();
    let mut env = CleanupEnv { now, input: &mut input };
    let result = cleanup_with(store, cfg, opts, &mut env, out);
    // Release the stdin lock early (significant_drop_tightening).
    drop(input);
    result
}

/// [`run_cleanup`] against an explicit environment.
fn cleanup_with<W: Write>(
    store: &Store,
    cfg: &BacklogConfig,
    opts: &CleanupOptions,
    env: &mut CleanupEnv<'_>,
    out: &mut W,
) -> anyhow::Result<()> {
    let Some(terminal) = terminal_status(&cfg.statuses) else {
        writeln!(out, "No terminal status configured for cleanup.")
            .context("printing the no-terminal-status notice")?;
        return Ok(());
    };

    let entries = store.scan_tasks()?;
    let cutoff = env
        .now
        .checked_sub(super::utc_days(i64::from(opts.older_than_days)))
        .context("computing the cleanup cutoff")?;
    let aged = preview_aged_tasks(&entries, terminal, cutoff, opts.older_than_days, out)?;
    if aged.is_empty() {
        return Ok(());
    }

    if opts.dry_run {
        writeln!(out, "Dry run: no files moved.").context("printing the dry-run notice")?;
        return Ok(());
    }

    if !crate::cmd::confirm(
        &format!("Move {} tasks to completed folder?", aged.len()),
        env.input,
        out,
    )? {
        writeln!(out, "Cleanup cancelled.").context("printing the cancellation notice")?;
        return Ok(());
    }

    // The preview ran unlocked so the prompt never blocks writers. Move only
    // if the locked re-read matches, so an edit and the move never leave two
    // files with one id.
    let _lock = store.lock_allocation()?;
    let locked_entries = store.scan_tasks()?;
    let locked_aged = select_aged_tasks(&locked_entries, terminal, cutoff);
    anyhow::ensure!(
        same_selection(&aged, &locked_aged),
        "the tasks to clean up changed while confirming; nothing was moved, rerun cleanup"
    );
    move_aged_tasks(&locked_aged, store)?;
    writeln!(out, "Moved {} tasks to completed folder.", locked_aged.len())
        .context("printing the moved summary")?;
    Ok(())
}

/// The terminal-status tasks older than `cutoff`, in scan order.
fn select_aged_tasks<'a>(
    entries: &'a [TaskEntry],
    terminal: &str,
    cutoff: Timestamp,
) -> Vec<&'a TaskEntry> {
    entries
        .iter()
        .filter(|e| e.doc.frontmatter.status.eq_ignore_ascii_case(terminal))
        .filter(|e| is_older_than(e, cutoff))
        .collect()
}

/// Whether two selections name the same files, in the same order.
fn same_selection(confirmed: &[&TaskEntry], locked: &[&TaskEntry]) -> bool {
    confirmed.len() == locked.len() && confirmed.iter().zip(locked).all(|(a, b)| a.path == b.path)
}

/// Narrate the selection and return the tasks cleanup would move. An empty
/// selection has already said why.
fn preview_aged_tasks<'a, W: Write>(
    entries: &'a [TaskEntry],
    terminal: &str,
    cutoff: Timestamp,
    older_than_days: u32,
    out: &mut W,
) -> anyhow::Result<Vec<&'a TaskEntry>> {
    let terminal_tasks: Vec<&TaskEntry> = entries
        .iter()
        .filter(|e| e.doc.frontmatter.status.eq_ignore_ascii_case(terminal))
        .collect();
    if terminal_tasks.is_empty() {
        writeln!(out, "No {terminal} tasks found to clean up.")
            .context("printing the no-terminal-tasks notice")?;
        return Ok(Vec::new());
    }
    writeln!(out, "Found {} tasks marked as {terminal}.", terminal_tasks.len())
        .context("printing the terminal-status count")?;

    let aged = select_aged_tasks(entries, terminal, cutoff);
    if aged.is_empty() {
        writeln!(out, "No tasks found that are older than {older_than_days} days.")
            .context("printing the no-aged-tasks notice")?;
        return Ok(Vec::new());
    }

    writeln!(out, "Found {} tasks older than {older_than_days} days:", aged.len())
        .context("printing the aged-task count")?;
    for entry in &aged {
        let fm = &entry.doc.frontmatter;
        let date = fm.updated_date.as_deref().unwrap_or(&fm.created_date);
        writeln!(out, "  - {}: {} ({date})", fm.id, fm.title)
            .context("printing an aged-task row")?;
    }
    Ok(aged)
}

/// Move the aged selection into `completed/`, preflighting every destination
/// first so a collision cannot leave a partial cleanup.
fn move_aged_tasks(aged: &[&TaskEntry], store: &Store) -> anyhow::Result<()> {
    let completed = store.completed_dir();
    std::fs::create_dir_all(&completed)
        .with_context(|| format!("creating {}", completed.display()))?;
    for entry in aged {
        let to = destination_for(&entry.path, &completed)?;
        ensure_destination_free(&entry.path, &to)?;
    }
    for entry in aged {
        move_to_completed(&entry.path, &completed)?;
    }
    Ok(())
}

/// The terminal status: the last configured column, when it carries a
/// non-blank name.
pub(crate) fn terminal_status(statuses: &[String]) -> Option<&str> {
    statuses.last().map(String::as_str).filter(|s| !s.trim().is_empty())
}

/// A task's age reads `updated_date`, falling back to `created_date`; an
/// absent or unparseable date excludes the task.
fn is_older_than(entry: &TaskEntry, cutoff: Timestamp) -> bool {
    let fm = &entry.doc.frontmatter;
    let raw = fm.updated_date.as_deref().unwrap_or(fm.created_date.as_str());
    parse_frontmatter_date(raw).is_some_and(|dt| dt < cutoff)
}

/// Parse a `'YYYY-MM-DD HH:MM'` frontmatter date, seconds optional, as UTC.
pub(crate) fn parse_frontmatter_date(raw: &str) -> Option<Timestamp> {
    ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"]
        .iter()
        .find_map(|fmt| jiff::civil::DateTime::strptime(fmt, raw.trim()).ok())
        .and_then(|dt| jiff::tz::TimeZone::UTC.to_timestamp(dt).ok())
}

/// The `completed/` path one task file would move to, under the same name.
fn destination_for(from: &Path, completed: &Path) -> anyhow::Result<std::path::PathBuf> {
    let name =
        from.file_name().and_then(|n| n.to_str()).context("task file name is not valid UTF-8")?;
    Ok(completed.join(name))
}

/// Refuse a move whose destination already holds a file: ids can collide
/// across directories, and an overwrite would destroy one.
fn ensure_destination_free(from: &Path, to: &Path) -> anyhow::Result<()> {
    if to.try_exists().with_context(|| format!("checking {}", to.display()))? {
        anyhow::bail!(
            "{} already exists; refusing to overwrite it with {}",
            to.display(),
            from.display()
        );
    }
    Ok(())
}

/// Move one task file into `completed/` under the same name, claiming the
/// destination with [`super::link_noclobber`] before dropping the source.
fn move_to_completed(from: &Path, completed: &Path) -> anyhow::Result<()> {
    let to = destination_for(from, completed)?;
    super::link_noclobber(from, &to)?;
    std::fs::remove_file(from).with_context(|| {
        format!("removing {} after linking it as {}", from.display(), to.display())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_with(tasks: &[(&str, &str)]) -> (tempfile::TempDir, Store, BacklogConfig) {
        let dir = tempfile::tempdir().expect("tempdir");
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        std::fs::create_dir_all(&tasks_dir).expect("tasks dir");
        for &(name, fm) in tasks {
            std::fs::write(tasks_dir.join(name), fm).expect("seed task");
        }
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        (dir, store, BacklogConfig::default())
    }

    /// Frontmatter with the given dates; `None` omits the key entirely.
    fn fm(id: &str, status: &str, created: Option<&str>, updated: Option<&str>) -> String {
        use std::fmt::Write as _;
        let mut src = format!(
            "---\nid: {id}\ntitle: 'task {id}'\nstatus: {status}\nassignee: []\ncreated_date: '{}'\nlabels: []\ndependencies: []\n",
            created.unwrap_or("2026-01-01 00:00")
        );
        if let Some(updated) = updated {
            let _ = writeln!(src, "updated_date: '{updated}'");
        }
        src.push_str("---\n");
        src
    }

    /// Fixed clock: 2026-09-06 12:00 UTC.
    fn now() -> Timestamp {
        "2026-09-06T12:00:00Z".parse().expect("now")
    }

    fn run(
        store: &Store,
        cfg: &BacklogConfig,
        older_than: u32,
        dry_run: bool,
        answer: &str,
    ) -> String {
        let mut out = Vec::new();
        let mut input = answer.as_bytes();
        let mut env = CleanupEnv { now: now(), input: &mut input };
        cleanup_with(
            store,
            cfg,
            &CleanupOptions { older_than_days: older_than, dry_run },
            &mut env,
            &mut out,
        )
        .expect("cleanup");
        String::from_utf8(out).expect("utf8")
    }

    /// 30 days is the CLI's default `--older-than`.
    #[test]
    fn moves_terminal_tasks_older_than_the_cutoff() {
        let (dir, store, cfg) = scratch_with(&[
            (
                "task-0001 - old.md",
                &fm("TASK-0001", "Done", Some("2026-01-01 00:00"), Some("2026-08-06 11:59")),
            ),
            (
                "task-0002 - fresh.md",
                &fm("TASK-0002", "Done", Some("2026-01-01 00:00"), Some("2026-09-06 12:00")),
            ),
        ]);
        let text = run(&store, &cfg, 30, false, "y\n");
        assert!(text.contains("Found 2 tasks marked as Done."));
        assert!(text.contains("Found 1 tasks older than 30 days:"));
        assert!(text.contains("- TASK-0001: task TASK-0001 (2026-08-06 11:59)"));
        assert!(text.contains("Move 1 tasks to completed folder? [y/N]"));
        assert!(text.contains("Moved 1 tasks to completed folder."));
        let root = dir.path().join(".backlog");
        assert!(!root.join("tasks/task-0001 - old.md").exists());
        assert!(root.join("completed/task-0001 - old.md").exists());
        assert!(root.join("tasks/task-0002 - fresh.md").exists());
    }

    #[test]
    fn age_reads_updated_date_first_and_skips_unparseable_dates() {
        let (_dir, store, cfg) = scratch_with(&[
            // created long ago, updated yesterday: not old enough.
            (
                "task-0001 - refreshed.md",
                &fm("TASK-0001", "Done", Some("2020-01-01 00:00"), Some("2026-09-05 12:00")),
            ),
            // no updated_date: falls back to created_date, 2026-01-01.
            ("task-0002 - stale.md", &fm("TASK-0002", "Done", Some("2026-01-01 00:00"), None)),
            // seconds form parses too.
            (
                "task-0003 - seconds.md",
                &fm("TASK-0003", "Done", Some("2026-01-01 00:00"), Some("2026-01-02 03:04:05")),
            ),
            // unparseable: excluded.
            ("task-0004 - odd.md", &fm("TASK-0004", "Done", Some("back then"), None)),
        ]);
        let text = run(&store, &cfg, 30, false, "y\n");
        assert!(text.contains("TASK-0002"));
        assert!(text.contains("TASK-0003"));
        assert!(!text.contains("TASK-0001"));
        assert!(!text.contains("TASK-0004"));
    }

    #[test]
    fn terminal_status_is_the_last_column_matched_case_insensitively() {
        let (_dir, store, _cfg) = scratch_with(&[(
            "task-0001 - done.md",
            &fm("TASK-0001", "done", Some("2026-01-01 00:00"), None),
        )]);
        let cfg = BacklogConfig {
            statuses: vec!["To Do".to_string(), "In Progress".to_string(), "Done".to_string()],
            ..BacklogConfig::default()
        };
        let text = run(&store, &cfg, 30, false, "y\n");
        assert!(text.contains("Moved 1 tasks to completed folder."));
    }

    #[test]
    fn non_terminal_statuses_are_never_moved() {
        let (dir, store, cfg) = scratch_with(&[(
            "task-0001 - triage.md",
            &fm("TASK-0001", "Triage", Some("2020-01-01 00:00"), None),
        )]);
        let text = run(&store, &cfg, 30, false, "");
        assert!(text.contains("No Done tasks found to clean up."));
        assert!(dir.path().join(".backlog/tasks/task-0001 - triage.md").exists());
    }

    #[test]
    fn dry_run_moves_nothing() {
        let (dir, store, cfg) = scratch_with(&[(
            "task-0001 - old.md",
            &fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None),
        )]);
        let text = run(&store, &cfg, 30, true, "");
        assert!(text.contains("TASK-0001"));
        assert!(text.contains("Dry run: no files moved."));
        assert!(!text.contains("[y/N]"));
        assert!(dir.path().join(".backlog/tasks/task-0001 - old.md").exists());
        assert!(!dir.path().join(".backlog/completed").exists());
    }

    #[test]
    fn same_name_collision_is_an_error_naming_both_paths() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join(".backlog");
        std::fs::create_dir_all(root.join("tasks")).expect("tasks dir");
        std::fs::create_dir_all(root.join("completed")).expect("completed dir");
        std::fs::write(
            root.join("tasks/task-0001 - old.md"),
            fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None),
        )
        .expect("seed task");
        std::fs::write(root.join("completed/task-0001 - old.md"), "occupied").expect("seed target");

        let store = Store::open(&root).expect("open");
        let cfg = BacklogConfig::default();
        let mut out = Vec::new();
        let mut input: &[u8] = b"y\n";
        let mut env = CleanupEnv { now: now(), input: &mut input };
        let err = cleanup_with(
            &store,
            &cfg,
            &CleanupOptions { older_than_days: 30, dry_run: false },
            &mut env,
            &mut out,
        )
        .expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("refusing to overwrite"),
            "error must state the refusal, got: {rendered}"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("completed/task-0001 - old.md")).expect("target"),
            "occupied",
            "the existing completed file must be untouched"
        );
        assert!(
            root.join("tasks/task-0001 - old.md").exists(),
            "the source task must still be in tasks/"
        );
    }

    #[test]
    fn collision_preflight_moves_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join(".backlog");
        std::fs::create_dir_all(root.join("tasks")).expect("tasks dir");
        std::fs::create_dir_all(root.join("completed")).expect("completed dir");
        std::fs::write(
            root.join("tasks/task-0001 - free.md"),
            fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None),
        )
        .expect("seed 1");
        std::fs::write(
            root.join("tasks/task-0002 - blocked.md"),
            fm("TASK-0002", "Done", Some("2026-01-01 00:00"), None),
        )
        .expect("seed 2");
        std::fs::write(root.join("completed/task-0002 - blocked.md"), "occupied")
            .expect("seed target");

        let store = Store::open(&root).expect("open");
        let cfg = BacklogConfig::default();
        let mut out = Vec::new();
        let mut input: &[u8] = b"y\n";
        let mut env = CleanupEnv { now: now(), input: &mut input };
        let err = cleanup_with(
            &store,
            &cfg,
            &CleanupOptions { older_than_days: 30, dry_run: false },
            &mut env,
            &mut out,
        )
        .expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("refusing to overwrite"),
            "error must state the refusal, got: {rendered}"
        );
        assert!(
            root.join("tasks/task-0001 - free.md").exists(),
            "a later collision must keep the earlier task in tasks/ too"
        );
        assert!(
            root.join("tasks/task-0002 - blocked.md").exists(),
            "the colliding task must stay in tasks/"
        );
        assert!(
            !root.join("completed/task-0001 - free.md").exists(),
            "nothing may land in completed/ when the preflight aborts"
        );
    }

    #[test]
    fn moved_file_keeps_its_bytes_and_leaves_one_copy() {
        let (dir, store, cfg) = scratch_with(&[(
            "task-0001 - old.md",
            &fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None),
        )]);
        let seeded = fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None);
        let _ = run(&store, &cfg, 30, false, "y\n");
        let root = dir.path().join(".backlog");
        assert_eq!(
            std::fs::read_to_string(root.join("completed/task-0001 - old.md")).expect("moved"),
            seeded,
            "the completed file must be the seeded bytes"
        );
        assert!(!root.join("tasks/task-0001 - old.md").exists());
    }

    #[test]
    fn no_terminal_status_is_a_clean_no_op() {
        let (_dir, store, _cfg) = scratch_with(&[(
            "task-0001 - done.md",
            &fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None),
        )]);
        let cfg = BacklogConfig { statuses: Vec::new(), ..BacklogConfig::default() };
        let text = run(&store, &cfg, 30, false, "");
        assert!(text.contains("No terminal status configured for cleanup."));
    }

    #[test]
    fn declined_confirmation_cancels_without_moving() {
        let (dir, store, cfg) = scratch_with(&[(
            "task-0001 - old.md",
            &fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None),
        )]);
        let text = run(&store, &cfg, 30, false, "n\n");
        assert!(text.contains("Move 1 tasks to completed folder? [y/N]"));
        assert!(text.contains("Cleanup cancelled."));
        assert!(!text.contains("Moved"));
        assert!(dir.path().join(".backlog/tasks/task-0001 - old.md").exists());
    }

    #[test]
    fn empty_answer_defaults_to_no() {
        let (dir, store, cfg) = scratch_with(&[(
            "task-0001 - old.md",
            &fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None),
        )]);
        let text = run(&store, &cfg, 30, false, "");
        assert!(text.contains("Cleanup cancelled."));
        assert!(dir.path().join(".backlog/tasks/task-0001 - old.md").exists());
    }

    #[test]
    fn yes_is_case_insensitive_and_strict() {
        let (_dir, store, cfg) = scratch_with(&[(
            "task-0001 - old.md",
            &fm("TASK-0001", "Done", Some("2026-01-01 00:00"), None),
        )]);
        let text = run(&store, &cfg, 30, false, "YES\n");
        assert!(text.contains("Moved 1 tasks to completed folder."));

        let (dir, store, cfg) = scratch_with(&[(
            "task-0002 - old.md",
            &fm("TASK-0002", "Done", Some("2026-01-01 00:00"), None),
        )]);
        let text = run(&store, &cfg, 30, false, "yeah\n");
        assert!(text.contains("Cleanup cancelled."));
        assert!(dir.path().join(".backlog/tasks/task-0002 - old.md").exists());
    }

    /// 2025-01-01 00:00 UTC: old enough for every 30-day cutoff here.
    fn old_stamp() -> crate::clock::UtcStamp {
        crate::clock::UtcStamp::from_unix_secs(1_735_689_600).expect("stamp")
    }

    fn append_note(store: &Store, note: &str, stamp: &crate::clock::UtcStamp) {
        let edit = crate::cmd::edit::EditOptions {
            task_id: "TASK-0001".to_string(),
            append_notes: vec![note.to_string()],
            ..crate::cmd::edit::EditOptions::default()
        };
        crate::cmd::edit::edit_with(store, &edit, stamp, &mut std::io::sink()).expect("edit");
    }

    fn copies_of_task_one(dir: &tempfile::TempDir) -> Vec<std::path::PathBuf> {
        ["tasks", "completed"]
            .iter()
            .map(|sub| dir.path().join(".backlog").join(sub))
            .filter(|d| d.is_dir())
            .flat_map(|d| std::fs::read_dir(d).expect("read dir").map(|e| e.expect("entry").path()))
            .filter(|p| std::fs::read_to_string(p).is_ok_and(|s| s.contains("id: TASK-0001")))
            .collect()
    }

    /// Runs `edit` before answering yes: an edit landing between preview and
    /// move.
    struct EditThenYes<F: FnMut()> {
        edit: Option<F>,
        answer: &'static [u8],
    }

    impl<F: FnMut()> std::io::Read for EditThenYes<F> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if let Some(mut edit) = self.edit.take() {
                edit();
            }
            std::io::Read::read(&mut self.answer, buf)
        }
    }

    fn run_with_edit(store: &Store, cfg: &BacklogConfig, edit: impl FnMut()) -> anyhow::Result<()> {
        let mut input = std::io::BufReader::new(EditThenYes { edit: Some(edit), answer: b"y\n" });
        let mut env = CleanupEnv { now: now(), input: &mut input };
        cleanup_with(
            store,
            cfg,
            &CleanupOptions { older_than_days: 30, dry_run: false },
            &mut env,
            &mut std::io::sink(),
        )
    }

    #[test]
    fn edit_before_the_move_rides_into_completed() {
        let (dir, store, cfg) = scratch_with(&[(
            "task-0001 - old.md",
            &fm("TASK-0001", "Done", None, Some("2026-01-01 00:00")),
        )]);
        run_with_edit(&store, &cfg, || append_note(&store, "late note", &old_stamp()))
            .expect("cleanup");
        let copies = copies_of_task_one(&dir);
        assert_eq!(copies.len(), 1, "one file per id: {copies:?}");
        assert!(copies[0].starts_with(dir.path().join(".backlog/completed")));
        assert!(std::fs::read_to_string(&copies[0]).expect("read").contains("late note"));
    }

    #[test]
    fn edit_that_changes_the_selection_moves_nothing() {
        let (dir, store, cfg) = scratch_with(&[(
            "task-0001 - old.md",
            &fm("TASK-0001", "Done", None, Some("2026-01-01 00:00")),
        )]);
        let fresh = crate::clock::UtcStamp::from_unix_secs(1_788_696_000).expect("stamp");
        let err = run_with_edit(&store, &cfg, || append_note(&store, "fresh note", &fresh))
            .expect_err("selection changed");
        assert!(err.to_string().contains("nothing was moved"), "{err:#}");
        let copies = copies_of_task_one(&dir);
        assert_eq!(copies.len(), 1, "one file per id: {copies:?}");
        assert!(copies[0].starts_with(dir.path().join(".backlog/tasks")));
        assert!(std::fs::read_to_string(&copies[0]).expect("read").contains("fresh note"));
    }

    #[test]
    fn racing_edit_and_cleanup_leave_one_file_with_the_note() {
        for _ in 0..20 {
            let (dir, store, cfg) = scratch_with(&[(
                "task-0001 - old.md",
                &fm("TASK-0001", "Done", None, Some("2026-01-01 00:00")),
            )]);
            let barrier = std::sync::Barrier::new(2);
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    barrier.wait();
                    append_note(&store, "raced note", &old_stamp());
                });
                barrier.wait();
                let _ = run(&store, &cfg, 30, false, "y\n");
            });
            let copies = copies_of_task_one(&dir);
            assert_eq!(copies.len(), 1, "one file per id: {copies:?}");
            assert!(std::fs::read_to_string(&copies[0]).expect("read").contains("raced note"));
        }
    }
}
