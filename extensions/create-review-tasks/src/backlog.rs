//! backlog.md task-file layout for `review-request-<date>-<n>` requests; the
//! generic shapes live in `ops-backlog`.

use std::ops::ControlFlow;
use std::path::Path;

use ops_backlog::clock::UtcStamp;
use ops_backlog::model::{Body, FmValue, Frontmatter, TaskDoc, render_body};
use ops_backlog::store::{TaskFileName, walk_task_files};

/// Ordinal the backlog CLI assigns to a freshly created parent task.
const MAIN_ORDINAL: u32 = 1_000;
/// Ordinal base the backlog CLI assigns to subtasks (child i → 2000 + i).
const SUBTASK_ORDINAL_BASE: u32 = 2_000;

/// Pinned rather than read from `BacklogConfig`: ids written here must be
/// byte-identical to the ones `ops backlog task create` writes beside them.
const TASK_PREFIX: &str = "TASK";
const ID_WIDTH: usize = 4;

/// Ensure the backlog tree this writer targets exists.
pub fn require_backlog_tasks_dir(workspace_root: &Path) -> anyhow::Result<()> {
    let tasks_dir = workspace_root.join(".backlog").join("tasks");
    if tasks_dir.is_dir() {
        Ok(())
    } else {
        anyhow::bail!(
            "no {} directory found — run `ops backlog init` in {} before creating review tasks",
            tasks_dir.display(),
            workspace_root.display()
        )
    }
}

/// Both ids one allocation attempt claims, read from a single scan.
#[derive(Debug)]
pub struct NextIds {
    /// Next free main-task number; 1 for an empty backlog.
    pub number: u32,
    /// Next `review-request-<date>-<n>` sequence for the date; 1 if none yet.
    pub sequence: u32,
}

/// Allocate the next task number and daily sequence from one walk of every
/// task directory, so the two maxima are consistent with each other.
///
/// # Errors
///
/// A task directory exists but cannot be read; allocating from a partial
/// listing could reuse an id.
pub fn next_ids(workspace_root: &Path, stem: &str, date: &str) -> anyhow::Result<NextIds> {
    let prefix = format!("{stem}-{date}-");
    let backlog_root = workspace_root.join(".backlog");
    let mut max_number = 0u32;
    let mut max_sequence = 0u32;
    walk_task_files::<()>(&backlog_root, |_dir, file_name| {
        let Some(parsed) = TaskFileName::parse(file_name) else {
            return ControlFlow::Continue(());
        };
        if let Some(number) = parsed.number {
            max_number = max_number.max(number);
        }
        if let Some(sequence) = review_request_sequence(parsed.slug, &prefix) {
            max_sequence = max_sequence.max(sequence);
        }
        ControlFlow::Continue(())
    })?;
    Ok(NextIds { number: max_number.saturating_add(1), sequence: max_sequence.saturating_add(1) })
}

/// Anchored at both ends so a title merely mentioning a review-request id
/// does not count toward that day's sequence.
fn review_request_sequence(slug: &str, prefix: &str) -> Option<u32> {
    let digits = slug.strip_prefix(prefix)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

/// Identifiers one run reserved by creating its main task file.
pub struct MainTaskClaim<'a> {
    /// Name of the main task file this run created, inside `tasks`.
    pub(crate) file_name: &'a str,
    /// Main-task number the run allocated.
    pub number: u32,
    /// Main-task title the run allocated.
    pub title: &'a str,
}

/// A task file, other than the claimant's own, already claiming its number or
/// title. Re-checked once the main file exists because allocation is not atomic
/// with the write: whichever run checks last sees both files.
///
/// # Errors
///
/// A task directory cannot be read; a partial listing could miss a conflict.
pub fn conflicting_claim(
    workspace_root: &Path,
    claim: &MainTaskClaim<'_>,
) -> anyhow::Result<Option<String>> {
    let backlog_root = workspace_root.join(".backlog");
    let own_slug = ops_backlog::model::slugify(claim.title);
    walk_task_files(&backlog_root, |dir, file_name| {
        // The claimant's own reservation lives in `tasks`; an identically
        // named file in `completed` or an archive is somebody else's.
        if dir == "tasks" && file_name == claim.file_name {
            return ControlFlow::Continue(());
        }
        let Some(parsed) = TaskFileName::parse(file_name) else {
            return ControlFlow::Continue(());
        };
        // A dotted subtask counts too: it means another run owns the number.
        let claims_number = parsed.number == Some(claim.number);
        let claims_title = parsed.slug == own_slug;
        (claims_number || claims_title)
            .then(|| file_name.to_string())
            .map_or(ControlFlow::Continue(()), ControlFlow::Break)
    })
}

/// Render one task file through the shared `ops_backlog` renderer, so it
/// cannot drift from `ops backlog task create`.
#[must_use = "the rendered document is the whole point of the call"]
pub fn render_task_file(
    id: &str,
    title: &str,
    stamp: &UtcStamp,
    content: &TaskContent<'_>,
) -> String {
    let ordinal = match content.subtask_of {
        None => MAIN_ORDINAL,
        // Ordinals only order siblings, so `u32::MAX` (sort last) is a fine fallback.
        Some((_parent_id, index)) => {
            SUBTASK_ORDINAL_BASE.saturating_add(u32::try_from(index).unwrap_or(u32::MAX))
        }
    };
    let doc = TaskDoc {
        frontmatter: Frontmatter {
            id: id.to_string(),
            title: title.to_string(),
            status: "To Do".to_string(),
            assignees: Vec::new(),
            created_date: format!("{} {}", stamp.date, stamp.minutes),
            updated_date: None,
            labels: content.labels.iter().map(|label| (*label).to_string()).collect(),
            dependencies: Vec::new(),
            priority: Some("low".to_string()),
            modified_files: Vec::new(),
            ordinal: Some(ordinal.to_string()),
            extras: match content.subtask_of {
                None => Vec::new(),
                Some((parent_id, _)) => {
                    vec![("parent_task_id".to_string(), FmValue::Scalar(parent_id.to_string()))]
                }
            },
        },
        // An empty description ends the file at the closing `---`.
        body: if content.description.is_empty() {
            Body::default()
        } else {
            Body { raw: render_body(content.description, &[], &[], None, None) }
        },
    };
    doc.render()
}

/// What a task file holds beyond its id and title.
pub struct TaskContent<'a> {
    /// Parent id plus 1-based position for a subtask; `None` for a main task.
    pub subtask_of: Option<(&'a str, usize)>,
    /// Frontmatter labels, in order.
    pub labels: &'a [&'a str],
    /// Description section text; empty writes no body at all.
    pub description: &'a str,
}

/// Zero-padded task id string for a main-task number.
pub fn main_task_id(number: u32) -> String {
    ops_backlog::store::format_task_id(TASK_PREFIX, number, ID_WIDTH)
}

/// Filename for a main task: `task-0042 - <slug>.md`.
pub fn main_task_file_name(number: u32, title: &str) -> String {
    ops_backlog::store::main_task_file_name(number, ID_WIDTH, title)
}

/// Id for the subtask at 1-based `index` under main-task `number`.
pub fn subtask_id(number: u32, index: usize) -> String {
    format!("{}.{index:02}", ops_backlog::store::format_task_id(TASK_PREFIX, number, ID_WIDTH))
}

/// Filename for a subtask: `task-0042.03 - <slug>.md`.
pub fn subtask_file_name(number: u32, index: usize, title: &str) -> String {
    format!(
        "{} - {}.md",
        subtask_id(number, index).to_ascii_lowercase(),
        ops_backlog::model::file_slug(title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Date for cases asserting only on the main-task number.
    const ANY_DATE: &str = "2026-01-01";

    fn scratch_backlog(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for &(sub, name) in files {
            let d = dir.path().join(".backlog").join(sub);
            std::fs::create_dir_all(&d).expect("create dir");
            std::fs::write(d.join(name), "").expect("write file");
        }
        std::fs::create_dir_all(dir.path().join(".backlog").join("tasks")).expect("tasks dir");
        dir
    }

    #[test]
    fn next_number_starts_at_one_for_empty_backlog() {
        let dir = scratch_backlog(&[]);
        assert_eq!(next_ids(dir.path(), "review-request", ANY_DATE).expect("allocate").number, 1);
    }

    #[test]
    fn next_number_ignores_dotted_subtask_fraction() {
        let dir = scratch_backlog(&[("tasks", "task-0007.09 - child.md")]);
        assert_eq!(next_ids(dir.path(), "review-request", ANY_DATE).expect("allocate").number, 8);
    }

    /// Numbers in `completed` and the archives must never be reused.
    #[test]
    fn next_number_scans_completed_and_archive_dirs() {
        let dir = scratch_backlog(&[
            ("tasks", "task-0010 - open.md"),
            ("completed", "task-0500 - done.md"),
            ("archive/tasks", "task-1670 - archived.md"),
            ("archive/completed", "task-0003 - old.md"),
        ]);
        assert_eq!(
            next_ids(dir.path(), "review-request", ANY_DATE).expect("allocate").number,
            1671
        );
    }

    #[test]
    fn next_number_skips_non_task_files_and_bare_prefix() {
        let dir = scratch_backlog(&[
            ("tasks", "task-not-a-number.md"),
            ("tasks", "notes.md"),
            ("tasks", "task-0020 - real.md"),
        ]);
        assert_eq!(
            next_ids(dir.path(), "review-request", ANY_DATE).expect("allocate").number,
            21,
            "sanity: the fixture's highest slugged id is 20"
        );
        let dir = scratch_backlog(&[("tasks", "task-0030.md"), ("tasks", "task-0020 - real.md")]);
        assert_eq!(next_ids(dir.path(), "review-request", ANY_DATE).expect("allocate").number, 31);
    }

    #[test]
    fn daily_sequence_starts_at_one() {
        let dir = scratch_backlog(&[]);
        assert_eq!(
            next_ids(dir.path(), "review-request", "2026-08-20").expect("allocate").sequence,
            1
        );
    }

    #[test]
    fn daily_sequence_increments_past_same_day_requests() {
        let dir = scratch_backlog(&[
            ("tasks", "task-1671 - review-request-2026-08-20-1.md"),
            ("tasks", "task-1671.01 - REVIEW-Run-skill.md"),
            ("completed", "task-1600 - review-request-2026-08-20-2.md"),
        ]);
        assert_eq!(
            next_ids(dir.path(), "review-request", "2026-08-20").expect("allocate").sequence,
            3
        );
    }

    /// The trailing `-` in the prefix keeps `…-08-2-…` from matching `…-08-20-…`.
    #[test]
    fn daily_sequence_ignores_other_days() {
        let dir = scratch_backlog(&[
            ("tasks", "task-1600 - review-request-2026-08-19-4.md"),
            ("tasks", "task-1601 - review-request-2026-08-2-9.md"),
        ]);
        assert_eq!(
            next_ids(dir.path(), "review-request", "2026-08-20").expect("allocate").sequence,
            1
        );
    }

    #[test]
    fn daily_sequence_skips_non_numeric_suffix() {
        let dir = scratch_backlog(&[("tasks", "task-1600 - review-request-2026-08-20-notes.md")]);
        assert_eq!(
            next_ids(dir.path(), "review-request", "2026-08-20").expect("allocate").sequence,
            1
        );
    }

    /// The concurrent interleaving cannot be forced single-threaded, so the
    /// predicate is pinned here.
    #[test]
    fn conflicting_claim_detects_number_and_title_squatters() {
        const OWN: &str = "task-0001 - review-request-2026-08-20-1.md";

        let claim = |dir: &tempfile::TempDir| {
            conflicting_claim(
                dir.path(),
                &MainTaskClaim { file_name: OWN, number: 1, title: "review-request-2026-08-20-1" },
            )
            .expect("re-check")
        };

        let dir = scratch_backlog(&[("tasks", OWN)]);
        assert_eq!(claim(&dir), None, "own file must not count against itself");

        let dir = scratch_backlog(&[
            ("tasks", OWN),
            ("tasks", "task-0002 - review-request-2026-08-20-2.md"),
            ("tasks", "task-0003 - something-else.md"),
        ]);
        assert_eq!(claim(&dir), None, "distinct number and title must not clash");

        // Same number, different title: invisible to `create_new`.
        let dir = scratch_backlog(&[
            ("tasks", OWN),
            ("tasks", "task-0001 - review-request-2026-08-20-4.md"),
        ]);
        assert_eq!(
            claim(&dir).as_deref(),
            Some("task-0001 - review-request-2026-08-20-4.md"),
            "a second file claiming number 1 must be reported"
        );

        // A dotted subtask also claims its parent's number.
        let dir = scratch_backlog(&[("tasks", OWN), ("tasks", "task-0001.01 - REVIEW-other.md")]);
        assert_eq!(
            claim(&dir).as_deref(),
            Some("task-0001.01 - REVIEW-other.md"),
            "another run's subtask claims the number too"
        );

        // Same title, different number.
        let dir = scratch_backlog(&[
            ("tasks", OWN),
            ("tasks", "task-0009 - review-request-2026-08-20-1.md"),
        ]);
        assert_eq!(
            claim(&dir).as_deref(),
            Some("task-0009 - review-request-2026-08-20-1.md"),
            "a duplicate review-request title must be reported"
        );

        let dir = scratch_backlog(&[("tasks", OWN), ("completed", OWN)]);
        assert_eq!(
            claim(&dir).as_deref(),
            Some(OWN),
            "the own-file exemption must not extend to completed/archive"
        );
    }

    #[test]
    fn require_backlog_tasks_dir_rejects_missing_tree() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = require_backlog_tasks_dir(dir.path()).expect_err("must fail");
        assert!(
            err.to_string().contains("backlog init"),
            "error must hint at backlog init, got: {err:#}"
        );
    }

    #[test]
    fn require_backlog_tasks_dir_accepts_existing_tree() {
        let dir = scratch_backlog(&[]);
        require_backlog_tasks_dir(dir.path()).expect("must pass");
    }

    /// Golden test against the shape `backlog task create` writes.
    #[test]
    fn render_main_task_matches_cli_shape() {
        let stamp = UtcStamp { date: "2026-08-20".to_string(), minutes: "19:02".to_string() };
        let rendered = render_task_file(
            "TASK-1671",
            "review-request-2026-08-20-1",
            &stamp,
            &TaskContent {
                subtask_of: None,
                labels: &["code-review-request", "code-review", "qa"],
                description: "",
            },
        );
        let expected = concat!(
            "---\n",
            "id: TASK-1671\n",
            "title: 'review-request-2026-08-20-1'\n",
            "status: To Do\n",
            "assignee: []\n",
            "created_date: '2026-08-20 19:02'\n",
            "labels:\n",
            "  - code-review-request\n",
            "  - code-review\n",
            "  - qa\n",
            "dependencies: []\n",
            "modified_files: []\n",
            "priority: low\n",
            "ordinal: 1000\n",
            "---\n",
        );
        assert_eq!(rendered, expected);
    }

    #[test]
    fn render_subtask_matches_cli_shape() {
        let stamp = UtcStamp { date: "2026-08-20".to_string(), minutes: "19:02".to_string() };
        let rendered = render_task_file(
            "TASK-1671.01",
            "REVIEW: Run skill code-review-rust against ops-core",
            &stamp,
            &TaskContent {
                subtask_of: Some(("TASK-1671", 1)),
                labels: &["code-review", "qa"],
                description: "",
            },
        );
        let expected = concat!(
            "---\n",
            "id: TASK-1671.01\n",
            "title: 'REVIEW: Run skill code-review-rust against ops-core'\n",
            "status: To Do\n",
            "assignee: []\n",
            "created_date: '2026-08-20 19:02'\n",
            "labels:\n",
            "  - code-review\n",
            "  - qa\n",
            "dependencies: []\n",
            "parent_task_id: 'TASK-1671'\n",
            "modified_files: []\n",
            "priority: low\n",
            "ordinal: 2001\n",
            "---\n",
        );
        assert_eq!(rendered, expected);
    }

    #[test]
    fn file_name_helpers_format_ids_and_slugs() {
        assert_eq!(
            main_task_file_name(42, "review-request-2026-08-20-1"),
            "task-0042 - review-request-2026-08-20-1.md"
        );
        assert_eq!(subtask_id(42, 3), "TASK-0042.03");
        assert_eq!(
            subtask_file_name(42, 3, "REVIEW: Run against x"),
            "task-0042.03 - REVIEW-Run-against-x.md"
        );
    }

    #[test]
    fn daily_sequence_ignores_a_review_request_id_embedded_in_a_title() {
        let dir = scratch_backlog(&[
            ("tasks", "task-1900 - Fix-review-request-2026-08-27-3-flakiness.md"),
            ("tasks", "task-1901 - review-request-2026-08-27-1.md"),
        ]);
        assert_eq!(
            next_ids(dir.path(), "review-request", "2026-08-27").expect("allocate").sequence,
            2
        );
    }

    #[test]
    fn next_ids_reads_number_and_sequence_from_one_scan() {
        let dir = scratch_backlog(&[
            ("tasks", "task-0010 - review-request-2026-08-20-1.md"),
            ("completed", "task-0020 - review-request-2026-08-20-4.md"),
        ]);
        let ids = next_ids(dir.path(), "review-request", "2026-08-20").expect("allocate");
        assert_eq!(ids.number, 21);
        assert_eq!(ids.sequence, 5);
    }

    /// A file squatting where `completed/` belongs makes that directory unreadable.
    #[test]
    fn next_ids_read_failure_names_the_directory() {
        let dir = scratch_backlog(&[("tasks", "task-0001 - live.md")]);
        std::fs::write(dir.path().join(".backlog/completed"), "not a dir").expect("write file");
        let err = next_ids(dir.path(), "review-request", ANY_DATE).expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("completed"),
            "error must name the unreadable directory, got: {rendered}"
        );
    }

    #[test]
    fn conflicting_claim_read_failure_names_the_directory() {
        let dir = scratch_backlog(&[("tasks", "task-0001 - live.md")]);
        std::fs::write(dir.path().join(".backlog/completed"), "not a dir").expect("write file");
        let err = conflicting_claim(
            dir.path(),
            &MainTaskClaim { file_name: "task-0001 - live.md", number: 1, title: "anything" },
        )
        .expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("completed"),
            "error must name the unreadable directory, got: {rendered}"
        );
    }

    #[test]
    fn next_number_saturates_at_u32_max() {
        let dir = scratch_backlog(&[("tasks", "task-4294967295 - highest.md")]);
        assert_eq!(
            next_ids(dir.path(), "review-request", ANY_DATE).expect("allocate").number,
            u32::MAX
        );
    }

    #[test]
    fn slugify_and_file_names_pin_non_ascii_titles() {
        assert_eq!(ops_backlog::model::slugify("naïve-crate"), "na-ve-crate");
        assert_eq!(ops_backlog::model::slugify("日本語"), "");
        assert_eq!(
            main_task_file_name(42, "日本語"),
            "task-0042 - untitled.md",
            "an empty slug must not yield `task-0042 - .md`"
        );
        assert_eq!(subtask_file_name(42, 1, "日本語"), "task-0042.01 - untitled.md");
    }

    /// A single-quoted YAML scalar cannot encode a newline.
    #[test]
    fn control_characters_render_as_a_double_quoted_scalar() {
        let stamp = UtcStamp { date: "2026-08-20".to_string(), minutes: "19:02".to_string() };
        let rendered = render_task_file(
            "TASK-0001",
            "ops\ncore",
            &stamp,
            &TaskContent {
                subtask_of: None,
                labels: &["code-review-request", "code-review", "qa"],
                description: "",
            },
        );
        assert!(
            rendered.contains("title: \"ops\\ncore\"\n"),
            "the newline must be escaped inside the scalar, got: {rendered}"
        );
        assert_eq!(
            rendered.lines().filter(|line| *line == "---").count(),
            2,
            "the frontmatter must stay one document, got: {rendered}"
        );
    }
}
