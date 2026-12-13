//! Backlog tree store: directory scan, scoped task lookup, and id
//! allocation over the `.backlog` markdown tree.
//!
//! `task list` and `search` scan `tasks/` only, like the backlog CLI;
//! `task view` resolves ids across `tasks/` → `completed/` →
//! `archive/tasks/`, since the latter two can hold colliding ids.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use crate::model::TaskDoc;

/// backlog.md directories (relative to the backlog root) that can hold task
/// markdown files. None is required to exist; all are scanned so id
/// allocation never collides with a completed or archived task.
pub const TASK_DIRS: &[&str] = &["tasks", "completed", "archive/tasks", "archive/completed"];

/// Directories searched, in precedence order, to resolve one task id.
const LOOKUP_DIRS: &[&str] = &["tasks", "completed", "archive/tasks"];

/// One task file found by a scan: its path and parsed document.
#[derive(Debug)]
pub struct TaskEntry {
    pub path: PathBuf,
    pub doc: TaskDoc,
}

/// Which [`TASK_DIRS`] directory a task file lives in. "Archived" is a
/// location, not a frontmatter status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskLocation {
    /// `tasks/`: every live task regardless of status.
    Tasks,
    /// `completed/`: terminal-status tasks moved by cleanup.
    Completed,
    /// `archive/tasks/`, written by the external backlog CLI.
    ArchiveTasks,
    /// `archive/completed/`, written by the external backlog CLI.
    ArchiveCompleted,
}

impl TaskLocation {
    /// Map a [`TASK_DIRS`] relative directory name to its location.
    #[must_use = "mapping without using the result discards the parse"]
    pub fn from_dir(dir: &str) -> Option<Self> {
        match dir {
            "tasks" => Some(Self::Tasks),
            "completed" => Some(Self::Completed),
            "archive/tasks" => Some(Self::ArchiveTasks),
            "archive/completed" => Some(Self::ArchiveCompleted),
            _ => None,
        }
    }

    /// True for `tasks/`, the only directory whose ids are unique.
    #[must_use = "the answer exists to be branched on"]
    pub const fn is_live(self) -> bool {
        matches!(self, Self::Tasks)
    }
}

/// One task file found by an all-dirs scan, tagged with its directory.
#[derive(Debug)]
pub struct LocatedTask {
    pub path: PathBuf,
    pub location: TaskLocation,
    pub doc: TaskDoc,
}

/// An exclusive advisory lock over task allocation, held until dropped.
///
/// Serializes check-then-create across processes; the OS releases it when
/// the handle closes, so a crashed holder never wedges the backlog.
#[derive(Debug)]
#[must_use = "the lock is released as soon as the guard is dropped"]
pub struct AllocationLock {
    _handle: std::fs::File,
}

/// The backlog tree rooted at one backlog directory (`.backlog` by default).
#[derive(Debug, Clone)]
pub struct Store {
    backlog_root: PathBuf,
}

impl Store {
    /// Open the store rooted at `backlog_root`; the tree need not exist.
    ///
    /// # Errors
    ///
    /// `<backlog_root>/tasks` exists but is not a directory.
    pub fn open(backlog_root: &Path) -> anyhow::Result<Self> {
        let tasks_dir = backlog_root.join("tasks");
        if tasks_dir.exists() && !tasks_dir.is_dir() {
            anyhow::bail!("{} exists but is not a directory", tasks_dir.display());
        }
        Ok(Self { backlog_root: backlog_root.to_path_buf() })
    }

    /// Every parseable task in `tasks/`, sorted by numeric id ascending.
    ///
    /// # Errors
    ///
    /// `tasks/` or one of its entries cannot be read, or a task file does not
    /// parse.
    pub fn scan_tasks(&self) -> anyhow::Result<Vec<TaskEntry>> {
        read_task_dir(&self.backlog_root.join("tasks"), BadFile::Fail, |_| true)
    }

    /// Every parseable task in every existing [`TASK_DIRS`] directory, tagged
    /// with its location, in [`TASK_DIRS`] order then numeric id.
    ///
    /// Duplicate ids across directories are returned as-is; callers keying by
    /// id must use the live entries only.
    ///
    /// # Errors
    ///
    /// A directory or one of its entries cannot be read, or a task file does
    /// not parse.
    pub fn scan_all_tasks(&self) -> anyhow::Result<Vec<LocatedTask>> {
        let mut located = Vec::new();
        for dir in TASK_DIRS {
            let Some(location) = TaskLocation::from_dir(dir) else {
                continue;
            };
            let entries = read_task_dir(&self.backlog_root.join(dir), BadFile::Fail, |_| true)?;
            located.extend(entries.into_iter().map(|TaskEntry { path, doc }| LocatedTask {
                path,
                location,
                doc,
            }));
        }
        Ok(located)
    }

    /// Resolve one task id across `LOOKUP_DIRS` in precedence order, matching
    /// with [`same_task_id`].
    ///
    /// Files whose name keys to a different id are skipped unread. A file that
    /// fails to read or parse is skipped, so a damaged neighbour cannot hide an
    /// intact task elsewhere in the tree.
    ///
    /// # Errors
    ///
    /// A lookup directory exists but it, or one of its entries, cannot be read.
    pub fn find(&self, id: &str) -> anyhow::Result<Option<TaskEntry>> {
        let wanted_key = task_id_key(id);
        let is_candidate = |path: &Path| {
            let name_key = path.file_name().and_then(|n| n.to_str()).and_then(file_name_id_key);
            match (wanted_key, name_key) {
                (Some(wanted), Some(named)) => wanted == named,
                _ => true,
            }
        };
        for dir in LOOKUP_DIRS {
            let candidates =
                read_task_dir(&self.backlog_root.join(dir), BadFile::Skip, is_candidate)?;
            if let Some(found) =
                candidates.into_iter().find(|e| same_task_id(&e.doc.frontmatter.id, id))
            {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// Next free main-task number: one more than the highest `task-<n>` id
    /// across every [`TASK_DIRS`] directory, so a completed or archived number
    /// is never resurrected.
    ///
    /// # Errors
    ///
    /// A task directory or one of its entries cannot be read; allocating from a
    /// partial listing could reuse a number.
    pub fn next_task_number(&self) -> anyhow::Result<u32> {
        let mut max_number = 0u32;
        walk_task_files::<()>(&self.backlog_root, |_dir, name| {
            if let Some(number) = TaskFileName::parse(name).and_then(|parsed| parsed.number) {
                max_number = max_number.max(number);
            }
            ControlFlow::Continue(())
        })?;
        Ok(max_number.saturating_add(1))
    }

    /// Take the exclusive allocation lock, blocking until it is free.
    ///
    /// On Unix the lock is on the `tasks/` directory itself, so no lock file
    /// lands in the tree. Elsewhere it is a persistent `.allocation.lock`,
    /// never deleted: unlinking lets two holders lock different inodes.
    ///
    /// # Errors
    ///
    /// The lock target cannot be opened, or the platform refuses the lock.
    pub fn lock_allocation(&self) -> anyhow::Result<AllocationLock> {
        #[cfg(unix)]
        let (path, opened) = {
            let path = self.backlog_root.join("tasks");
            let opened = std::fs::File::open(&path);
            (path, opened)
        };
        #[cfg(not(unix))]
        let (path, opened) = {
            let path = self.backlog_root.join(".allocation.lock");
            let opened =
                std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path);
            (path, opened)
        };
        let handle = opened.map_err(|e| anyhow::anyhow!("opening {}: {e}", path.display()))?;
        handle.lock().map_err(|e| anyhow::anyhow!("locking {}: {e}", path.display()))?;
        Ok(AllocationLock { _handle: handle })
    }

    /// Path a new `task-<n> - <slug>.md` file would take in `tasks/`.
    #[must_use = "the path is derived; discarding it re-derives nothing"]
    pub fn task_path(&self, file_name: &str) -> PathBuf {
        self.backlog_root.join("tasks").join(file_name)
    }

    /// The backlog directory this store is rooted at (`.backlog` by default).
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.backlog_root
    }

    /// Absolute path of the `completed/` directory; created on demand by the
    /// caller.
    #[must_use = "the path is derived; discarding it re-derives nothing"]
    pub fn completed_dir(&self) -> PathBuf {
        self.backlog_root.join("completed")
    }
}

/// The `(number, subtask)` comparison key of a task id.
///
/// Tolerates any prefix, case or zero padding: `task-1764.02` and `1764.2` both key to
/// `(1764, Some(2))`. The subtask half keeps a parent from matching its
/// subtask.
#[must_use = "the key exists to be compared; discarding it re-parses nothing"]
pub fn task_id_key(id: &str) -> Option<(u32, Option<u32>)> {
    let numeric = id.rsplit_once('-').map_or(id, |(_, rest)| rest);
    let (main, sub) = numeric.split_once('.').map_or((numeric, None), |(m, s)| (m, Some(s)));
    let main = main.parse::<u32>().ok()?;
    let sub = match sub {
        Some(s) => Some(s.parse::<u32>().ok()?),
        None => None,
    };
    Some((main, sub))
}

/// Do `a` and `b` name the same task? Equal ignoring ASCII case, or equal
/// [`task_id_key`]s. Every command matches ids with this rule, so an id one
/// command accepts no other rejects.
#[must_use = "the answer exists to be branched on"]
pub fn same_task_id(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || task_id_key(a).is_some_and(|key| task_id_key(b) == Some(key))
}

/// A hashable form of an id, equal for exactly the ids [`same_task_id`]
/// matches.
#[must_use = "the key exists to index a map"]
pub fn task_id_lookup_key(id: &str) -> String {
    // The NUL prefix keeps a numeric key from colliding with a literal,
    // non-numeric id that happens to spell the same text.
    match task_id_key(id) {
        Some((number, Some(sub))) => format!("\0{number}.{sub}"),
        Some((number, None)) => format!("\0{number}"),
        None => id.to_ascii_lowercase(),
    }
}

/// Numeric id sort key: 999 before 1000, a parent before its subtasks.
fn id_sort_key(id: &str) -> (u32, Option<u32>) {
    task_id_key(id).unwrap_or((0, None))
}

/// The [`task_id_key`] of a task filename's id portion.
fn file_name_id_key(file_name: &str) -> Option<(u32, Option<u32>)> {
    task_id_key(TaskFileName::parse(file_name)?.id)
}

/// A backlog task filename split into id and slug:
/// `task-<n>[.<mm>] - <slug>.md`.
pub struct TaskFileName<'a> {
    /// The id portion before the `" - "` separator, verbatim.
    pub id: &'a str,
    /// Integer part of the `task-<n>` id, when the name carries one.
    pub number: Option<u32>,
    /// Slug between the `" - "` separator and the `.md` extension.
    pub slug: &'a str,
}

impl<'a> TaskFileName<'a> {
    /// Split `file_name`, or `None` when it is not a markdown file at all.
    ///
    /// A name with no `" - "` separator still yields its id (with an empty
    /// slug), so id allocation never hands out a slugless file's number.
    #[must_use = "parsing without using the split discards the scan it was parsed for"]
    pub fn parse(file_name: &'a str) -> Option<Self> {
        let stem = file_name.strip_suffix(".md")?;
        let (id, slug) = stem.split_once(" - ").unwrap_or((stem, ""));
        Some(Self { id, number: leading_task_number(id), slug })
    }
}

/// The integer part of a `task-<n>` / `task-<n>.<mm>` id, for id
/// allocation only; reads leading digits conservatively (`task-12abc`
/// still reserves 12).
fn leading_task_number(id: &str) -> Option<u32> {
    let digits = id
        .strip_prefix("task-")?
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .filter(|d| !d.is_empty())?;
    digits.parse::<u32>().ok()
}

/// Open `dir_path` for iteration, or `None` when it does not exist. Any
/// other failure surfaces, so an unlistable directory never reads as empty.
fn read_existing_dir(dir_path: &Path) -> anyhow::Result<Option<std::fs::ReadDir>> {
    match std::fs::read_dir(dir_path) {
        Ok(read) => Ok(Some(read)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(anyhow::anyhow!("reading {}: {err}", dir_path.display())),
    }
}

/// One entry yielded while iterating `dir_path`. An entry read failure
/// means the directory is unreadable, so it surfaces.
fn readable_entry(
    entry: std::io::Result<std::fs::DirEntry>,
    dir_path: &Path,
) -> anyhow::Result<std::fs::DirEntry> {
    entry.map_err(|err| anyhow::anyhow!("reading {}: {err}", dir_path.display()))
}

/// What [`read_task_dir`] does with a task file that cannot be read or
/// parsed.
#[derive(Debug, Clone, Copy)]
enum BadFile {
    /// Fail naming the file: a scan must not silently drop a task.
    Fail,
    /// Skip it: a damaged neighbour must not hide the task being looked up.
    Skip,
}

/// Read and parse the `.md` entries of `dir_path` that `keep` accepts,
/// sorted by numeric id ascending. A missing directory is empty.
fn read_task_dir(
    dir_path: &Path,
    bad_file: BadFile,
    mut keep: impl FnMut(&Path) -> bool,
) -> anyhow::Result<Vec<TaskEntry>> {
    let mut entries = Vec::new();
    let Some(read) = read_existing_dir(dir_path)? else {
        return Ok(entries);
    };
    for entry in read {
        let path = readable_entry(entry, dir_path)?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") || !keep(&path) {
            continue;
        }
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| anyhow::anyhow!("reading {}: {e}", path.display()))
            .and_then(|src| {
                TaskDoc::parse(&src)
                    .map_err(|e| anyhow::anyhow!("parsing {}: {e:#}", path.display()))
            });
        match (parsed, bad_file) {
            (Ok(doc), _) => entries.push(TaskEntry { path, doc }),
            (Err(_), BadFile::Skip) => {}
            (Err(err), BadFile::Fail) => return Err(err),
        }
    }
    entries.sort_by_key(|e| id_sort_key(&e.doc.frontmatter.id));
    Ok(entries)
}

/// Walk every entry name in each existing [`TASK_DIRS`] directory, in
/// declaration order, until `f` breaks. Missing directories and non-UTF-8
/// names are skipped.
///
/// An unlistable directory errors, because allocating against a partial
/// listing could reuse an id. `f` gets the directory and entry name.
///
/// # Errors
///
/// A task directory or one of its entries cannot be read.
pub fn walk_task_files<B>(
    backlog_root: &Path,
    mut f: impl FnMut(&str, &str) -> ControlFlow<B>,
) -> anyhow::Result<Option<B>> {
    for dir in TASK_DIRS {
        let dir_path = backlog_root.join(dir);
        let Some(read) = read_existing_dir(&dir_path)? else {
            continue;
        };
        for entry in read {
            let name = readable_entry(entry, &dir_path)?.file_name();
            if let Some(name) = name.to_str() {
                if let ControlFlow::Break(found) = f(dir, name) {
                    return Ok(Some(found));
                }
            }
        }
    }
    Ok(None)
}

/// Zero-padded task id for a main-task number.
#[must_use = "formatting without using the string is dead work"]
pub fn format_task_id(prefix: &str, number: u32, pad: usize) -> String {
    format!("{prefix}-{number:0pad$}")
}

/// Filename for a main task: `task-0042 - <slug>.md`.
#[must_use = "the filename must reach the write that reserves the id"]
pub fn main_task_file_name(number: u32, pad: usize, title: &str) -> String {
    format!("task-{number:0pad$} - {}.md", crate::model::file_slug(title))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_backlog(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for &(sub, name) in files {
            let d = dir.path().join(".backlog").join(sub);
            std::fs::create_dir_all(&d).expect("create dir");
            let digits: String =
                name.trim_start_matches("task-").chars().take_while(char::is_ascii_digit).collect();
            let content = format!(
                "---\nid: TASK-{digits:0>4}\ntitle: 't'\nstatus: To Do\nassignee: []\ncreated_date: '2026-01-01 00:00'\nlabels: []\ndependencies: []\n---\n"
            );
            std::fs::write(d.join(name), content).expect("write file");
        }
        std::fs::create_dir_all(dir.path().join(".backlog").join("tasks")).expect("tasks dir");
        dir
    }

    #[test]
    fn open_tolerates_a_missing_tree_as_an_empty_backlog() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        assert!(store.scan_tasks().expect("scan").is_empty());
        assert!(store.find("TASK-0001").expect("find").is_none());
        assert!(!dir.path().join(".backlog").exists(), "open must not create the tree");
    }

    #[test]
    fn open_rejects_a_tasks_file_naming_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join(".backlog");
        std::fs::create_dir_all(&root).expect("root");
        std::fs::write(root.join("tasks"), "not a dir").expect("seed");
        let err = Store::open(&root).expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("tasks") && rendered.contains("not a directory"),
            "error must name the path, got: {rendered}"
        );
    }

    #[test]
    fn next_number_scans_all_four_dirs() {
        let dir = scratch_backlog(&[
            ("tasks", "task-0010 - open.md"),
            ("completed", "task-0500 - done.md"),
            ("archive/tasks", "task-1667 - archived.md"),
            ("archive/completed", "task-0003 - old.md"),
        ]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        assert_eq!(store.next_task_number().expect("allocate"), 1668);
    }

    #[test]
    fn next_number_starts_at_one_for_empty_backlog() {
        let dir = scratch_backlog(&[]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        assert_eq!(store.next_task_number().expect("allocate"), 1);
    }

    #[test]
    fn next_number_ignores_dotted_subtask_fraction() {
        let dir = scratch_backlog(&[("tasks", "task-0007.09 - child.md")]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        assert_eq!(store.next_task_number().expect("allocate"), 8);
    }

    /// The target is in `tasks` and non-matches in the later `completed`, so
    /// the visited count proves the walk stopped, independent of `read_dir` order.
    #[test]
    fn walk_task_files_stops_at_first_match() {
        let dir = scratch_backlog(&[
            ("tasks", "task-0002 - beta.md"),
            ("completed", "task-0001 - alpha.md"),
            ("completed", "task-0003 - gamma.md"),
        ]);
        let mut visited = 0usize;
        let found = walk_task_files(&dir.path().join(".backlog"), |_dir, name| {
            visited += 1;
            (name == "task-0002 - beta.md")
                .then(|| name.to_string())
                .map_or(ControlFlow::Continue(()), ControlFlow::Break)
        })
        .expect("walk");
        assert_eq!(found.as_deref(), Some("task-0002 - beta.md"));
        assert_eq!(visited, 1, "walk must stop at the match, not enumerate the rest of the tree");
    }

    #[test]
    fn walk_task_files_returns_none_when_nothing_matches() {
        let dir = scratch_backlog(&[
            ("tasks", "task-0001 - alpha.md"),
            ("completed", "task-0003 - gamma.md"),
        ]);
        let mut visited = 0usize;
        let found = walk_task_files(&dir.path().join(".backlog"), |_dir, _name| {
            visited += 1;
            ControlFlow::<String>::Continue(())
        })
        .expect("walk");
        assert!(found.is_none());
        assert_eq!(visited, 2, "both entries must have been examined");
    }

    #[test]
    fn walk_task_files_read_failure_names_the_directory() {
        let dir = scratch_backlog(&[("tasks", "task-0001 - live.md")]);
        let root = dir.path().join(".backlog");
        std::fs::write(root.join("completed"), "not a dir").expect("write file");
        let err = walk_task_files(&root, |_dir, _name| ControlFlow::<String>::Continue(()))
            .expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("completed"),
            "error must name the unreadable directory, got: {rendered}"
        );
    }

    #[test]
    fn find_prefers_tasks_then_completed_then_archive() {
        // completed/ and archive/tasks/ can hold different tasks under one id;
        // precedence must pick tasks/ first, completed/ second.
        let dir = scratch_backlog(&[
            ("tasks", "task-0059 - live.md"),
            ("completed", "task-0059 - done.md"),
            ("archive/tasks", "task-0059 - archived.md"),
        ]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let found = store.find("TASK-0059").expect("lookup").expect("must find");
        assert!(
            found.path.ends_with("task-0059 - live.md"),
            "tasks/ must win, got {}",
            found.path.display()
        );

        let dir = scratch_backlog(&[
            ("completed", "task-0060 - done.md"),
            ("archive/tasks", "task-0060 - archived.md"),
        ]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let found = store.find("task-0060").expect("lookup").expect("must find");
        assert!(
            found.path.ends_with("task-0060 - done.md"),
            "completed/ must beat archive/, got {}",
            found.path.display()
        );
    }

    #[test]
    fn find_is_case_insensitive_and_misses_cleanly() {
        let dir = scratch_backlog(&[("tasks", "task-0012 - x.md")]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        assert!(store.find("task-0012").expect("lookup").is_some());
        assert!(store.find("TASK-9999").expect("lookup").is_none());
    }

    #[test]
    fn find_accepts_bare_and_differently_padded_id_forms() {
        let dir = scratch_backlog(&[("tasks", "task-0012 - x.md")]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        assert!(store.find("12").expect("lookup").is_some(), "bare number must resolve");
        assert!(
            store.find("TASK-12").expect("lookup").is_some(),
            "an unpadded id must resolve against the padded one"
        );
        assert!(store.find("9999").expect("lookup").is_none());
    }

    #[test]
    fn find_keeps_a_dotted_subtask_distinct_from_its_parent() {
        let dir = tempfile::tempdir().expect("tempdir");
        let tasks = dir.path().join(".backlog").join("tasks");
        std::fs::create_dir_all(&tasks).expect("tasks dir");
        for (name, id) in
            [("task-1764 - parent.md", "TASK-1764"), ("task-1764.02 - sub.md", "TASK-1764.02")]
        {
            std::fs::write(
                tasks.join(name),
                format!(
                    "---\nid: {id}\ntitle: 't'\nstatus: To Do\nassignee: []\ncreated_date: \
                     '2026-01-01 00:00'\nlabels: []\ndependencies: []\n---\n"
                ),
            )
            .expect("seed");
        }
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let found = |id: &str| {
            store.find(id).expect("lookup").map(|e| e.doc.frontmatter.id).expect("must resolve")
        };
        assert_eq!(found("1764"), "TASK-1764", "bare parent number hits the parent only");
        assert_eq!(found("1764.02"), "TASK-1764.02");
        assert_eq!(found("1764.2"), "TASK-1764.02", "subtask padding is normalized");
        assert_eq!(found("TASK-1764.02"), "TASK-1764.02");
        assert!(
            store.find("1764.03").expect("lookup").is_none(),
            "an absent subtask must not fall back to its parent"
        );
    }

    #[test]
    fn same_task_id_owns_the_matching_rule() {
        let same = [
            ("TASK-12", "task-0012"),
            ("TASK-12", "12"),
            ("task-1764.02", "1764.2"),
            ("Foo", "foo"),
        ];
        for (a, b) in same {
            assert!(same_task_id(a, b), "{a} ~ {b}");
            assert_eq!(task_id_lookup_key(a), task_id_lookup_key(b), "{a} ~ {b}");
        }
        let different = [("TASK-12", "TASK-12.01"), ("TASK-12", "TASK-13"), ("foo", "bar")];
        for (a, b) in different {
            assert!(!same_task_id(a, b), "{a} !~ {b}");
            assert_ne!(task_id_lookup_key(a), task_id_lookup_key(b), "{a} !~ {b}");
        }
    }

    #[test]
    fn find_prefilters_by_file_name_and_falls_back_for_idless_names() {
        let dir = scratch_backlog(&[]);
        let tasks = dir.path().join(".backlog").join("tasks");
        let doc = |id: &str| {
            format!(
                "---\nid: {id}\ntitle: 't'\nstatus: To Do\nassignee: []\ncreated_date: '2026-01-01 00:00'\nlabels: []\ndependencies: []\n---\n"
            )
        };
        // Named for 0002 but carrying TASK-0001: never a candidate for 1.
        std::fs::write(tasks.join("task-0002 - decoy.md"), doc("TASK-0001")).expect("seed");
        // No derivable id in the name: read as the fallback.
        std::fs::write(tasks.join("notes.md"), doc("TASK-0003")).expect("seed");
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        assert!(store.find("TASK-0001").expect("find").is_none(), "decoy must be skipped unread");
        let found = store.find("3").expect("find").expect("idless name falls back to a parse");
        assert!(found.path.ends_with("notes.md"));
    }

    #[test]
    fn task_id_key_shapes() {
        assert_eq!(task_id_key("TASK-1765"), Some((1765, None)));
        assert_eq!(task_id_key("task-1764.02"), Some((1764, Some(2))));
        assert_eq!(task_id_key("1765"), Some((1765, None)));
        assert_eq!(task_id_key("1764.02"), Some((1764, Some(2))));
        assert_eq!(task_id_key("TASK-0042"), Some((42, None)), "padding normalizes");
        assert_eq!(task_id_key("ISSUE-42"), Some((42, None)), "any prefix is tolerated");
        assert_eq!(task_id_key("TASK-1764."), None, "empty subtask part is no id");
        assert_eq!(task_id_key("TASK-1764.x"), None);
        assert_eq!(task_id_key("create"), None, "a subcommand name is no id");
        assert_eq!(task_id_key(""), None);
        assert_eq!(task_id_key("1.2.3"), None, "two dots are no id");
    }

    #[test]
    fn find_read_failure_names_the_directory() {
        let dir = scratch_backlog(&[("tasks", "task-0001 - live.md")]);
        std::fs::write(dir.path().join(".backlog/completed"), "not a dir").expect("write file");
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let err = store.find("TASK-9999").expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("completed"),
            "error must name the unreadable directory, got: {rendered}"
        );
    }

    #[test]
    fn entry_read_failure_names_the_directory() {
        let dir_path = Path::new("/backlog/completed");
        let err = readable_entry(Err(std::io::Error::other("input/output error")), dir_path)
            .expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("/backlog/completed") && rendered.contains("input/output error"),
            "error must name the directory and the cause, got: {rendered}"
        );
    }

    #[test]
    fn next_number_read_failure_names_the_directory() {
        let dir = scratch_backlog(&[("tasks", "task-0001 - live.md")]);
        std::fs::write(dir.path().join(".backlog/completed"), "not a dir").expect("write file");
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let err = store.next_task_number().expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("completed"),
            "error must name the unreadable directory, got: {rendered}"
        );
    }

    #[test]
    fn walk_task_files_skips_absent_directories() {
        let dir = scratch_backlog(&[("tasks", "task-0001 - live.md")]);
        let mut seen = Vec::new();
        walk_task_files(&dir.path().join(".backlog"), |sub, name| {
            seen.push(format!("{sub}/{name}"));
            ControlFlow::<String>::Continue(())
        })
        .expect("walk");
        assert_eq!(seen, vec!["tasks/task-0001 - live.md".to_string()]);
    }

    #[test]
    fn scan_tasks_sorts_by_numeric_id_and_skips_non_md() {
        let dir = scratch_backlog(&[
            ("tasks", "task-0020 - b.md"),
            ("tasks", "task-0003 - a.md"),
            ("tasks", "notes.txt"),
        ]);
        std::fs::write(dir.path().join(".backlog/tasks/notes.txt"), "x").expect("write");
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let scanned = store.scan_tasks().expect("scan");
        let ids: Vec<&str> = scanned.iter().map(|e| e.doc.frontmatter.id.as_str()).collect();
        assert_eq!(ids, vec!["TASK-0003", "TASK-0020"]);
    }

    #[test]
    fn format_helpers() {
        assert_eq!(format_task_id("TASK", 42, 4), "TASK-0042");
        assert_eq!(
            main_task_file_name(42, 4, "REVIEW: Run against x"),
            "task-0042 - REVIEW-Run-against-x.md"
        );
    }

    #[test]
    fn next_number_reserves_slugless_names() {
        let dir = scratch_backlog(&[("tasks", "task-0030.md"), ("tasks", "task-0020 - real.md")]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        assert_eq!(store.next_task_number().expect("allocate"), 31);
    }

    #[test]
    fn scan_all_buckets_each_dir_and_orders_within_it() {
        let dir = scratch_backlog(&[
            ("tasks", "task-0020 - b.md"),
            ("tasks", "task-0003 - a.md"),
            ("completed", "task-0500 - done.md"),
            ("archive/tasks", "task-1667 - archived.md"),
            ("archive/completed", "task-0009 - old.md"),
            ("tasks", "notes.txt"),
        ]);
        std::fs::write(dir.path().join(".backlog/tasks/notes.txt"), "x").expect("write");
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let scanned = store.scan_all_tasks().expect("scan");
        let seen: Vec<(TaskLocation, &str)> =
            scanned.iter().map(|l| (l.location, l.doc.frontmatter.id.as_str())).collect();
        assert_eq!(
            seen,
            vec![
                (TaskLocation::Tasks, "TASK-0003"),
                (TaskLocation::Tasks, "TASK-0020"),
                (TaskLocation::Completed, "TASK-0500"),
                (TaskLocation::ArchiveTasks, "TASK-1667"),
                (TaskLocation::ArchiveCompleted, "TASK-0009"),
            ],
            "TASK_DIRS declaration order, numeric id within each dir, non-md skipped"
        );
    }

    #[test]
    fn scan_all_skips_absent_dirs() {
        let dir = scratch_backlog(&[("tasks", "task-0001 - only.md")]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let scanned = store.scan_all_tasks().expect("scan");
        assert_eq!(scanned.len(), 1);
        assert!(scanned[0].location.is_live());
    }

    #[test]
    fn scan_all_parse_failure_names_the_file() {
        let dir = scratch_backlog(&[]);
        std::fs::create_dir_all(dir.path().join(".backlog/archive/tasks")).expect("archive dir");
        std::fs::write(
            dir.path().join(".backlog/archive/tasks/task-0042 - broken.md"),
            "not frontmatter",
        )
        .expect("write broken file");
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let err = store.scan_all_tasks().expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("task-0042 - broken.md"),
            "error must name the file, got: {rendered}"
        );
    }

    #[test]
    fn scan_all_read_failure_names_the_directory() {
        let dir = scratch_backlog(&[]);
        std::fs::write(dir.path().join(".backlog/completed"), "not a dir").expect("write file");
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let err = store.scan_all_tasks().expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("completed"),
            "error must name the unreadable directory, got: {rendered}"
        );
    }

    /// Callers decide how to aggregate duplicate ids.
    #[test]
    fn scan_all_returns_duplicate_ids_across_dirs() {
        let dir = scratch_backlog(&[
            ("completed", "task-0059 - done.md"),
            ("archive/tasks", "task-0059 - archived.md"),
        ]);
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        let scanned = store.scan_all_tasks().expect("scan");
        assert_eq!(scanned.len(), 2);
        assert!(scanned.iter().all(|l| l.doc.frontmatter.id == "TASK-0059"));
    }
}
