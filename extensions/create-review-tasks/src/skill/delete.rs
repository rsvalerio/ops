//! `ops backlog create-skill-tasks --delete`: undo a request nobody has used.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use ops_backlog::clock::UtcStamp;
use ops_backlog::store::{LocatedTask, Store, same_task_id, task_id_key};
use ops_extension::DataRegistry;

use super::{SkillRequest, skill_targets};
use crate::{RequestScheme, ReviewTarget, ReviewTargets, RunMode, TaskPlan, plan_at, report_tasks};

/// Delete the newest task set filed for the request's skill, when the same
/// `request` would have created it.
///
/// An older set is never deleted in place of a newest one that does not match.
/// Only an untouched set is deleted: every file must still hold the bytes
/// `create` writes, and no other task may refer to it. So nothing is lost that
/// running `create` again would not bring back.
///
/// # Errors
///
/// - No set was filed for the skill and kind, or the newest one has other
///   components, was renamed, moved or is incomplete.
/// - The tasks directory is outside `workspace_root`.
/// - The set was edited or started, or another task refers to it.
/// - The components or the backlog cannot be read, or a file not removed.
pub fn run_delete_skill_tasks(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    request: &SkillRequest<'_>,
) -> anyhow::Result<()> {
    let (targets, _) = skill_targets(registry, workspace_root, request)?;
    let backlog_root = workspace_root.join(".backlog");
    let tasks_dir = backlog_root.join("tasks");
    if !tasks_dir.is_dir() {
        return Err(no_match(request));
    }
    if !tasks_dir.canonicalize()?.starts_with(workspace_root.canonicalize()?) {
        anyhow::bail!(
            "{} is outside the project; --delete does not follow symlinks out of it",
            tasks_dir.display()
        );
    }
    let store = Store::open(&backlog_root)?;
    let _lock = match request.mode {
        RunMode::Write => Some(store.lock_allocation()?),
        RunMode::DryRun => None,
    };

    let tasks = store.scan_all_tasks()?;
    let newest = newest_request(&tasks, request).ok_or_else(|| no_match(request))?;
    let (plan, stamp) =
        matching_plan(newest, &tasks, &targets, request.scheme()).ok_or_else(|| {
            let main = &newest.doc.frontmatter;
            anyhow::anyhow!(
                "the newest request for skill {} is {} {}, and it does not match these options: \
                 it has other components, or its tasks were changed since — nothing was deleted",
                request.skill.as_str(),
                main.id,
                main.title
            )
        })?;
    refuse_if_used(&plan, &stamp, &tasks, &tasks_dir)?;

    let verb = match request.mode {
        RunMode::DryRun => "would delete",
        RunMode::Write => {
            remove_files(&plan, &stamp, &tasks_dir)?;
            "deleted"
        }
    };
    match report_tasks(out, &plan, verb) {
        // Failing after the deletion would invite a retry, which deletes the
        // next older set.
        Err(err) if request.mode == RunMode::Write => {
            tracing::warn!(
                error = %err,
                main_id = %plan.main_id,
                "task set was deleted but the report could not be written"
            );
            Ok(())
        }
        reported => Ok(reported?),
    }
}

fn no_match(request: &SkillRequest<'_>) -> anyhow::Error {
    anyhow::anyhow!(
        "no {} for skill {}; pass the same --name and --kind it was created with — nothing was \
         deleted",
        request.scheme().stem,
        request.skill.as_str()
    )
}

/// The newest main task filed for the request's scheme and skill, wherever it is
/// now. A subtask title is enough to recognize one, and so is its own title or
/// label with a description that names the skill, so that editing one of them
/// does not hide the request.
fn newest_request<'a>(
    tasks: &'a [LocatedTask],
    request: &SkillRequest<'_>,
) -> Option<&'a LocatedTask> {
    let skill = request.skill.as_str();
    let scheme = request.scheme();
    let no_target = ReviewTarget { name: String::new(), path: String::new() };
    let subtask_prefix = (scheme.subtask_title)(skill, &no_target);
    let in_description = format!("`{skill}` skill");
    let with_subtasks: HashSet<u32> = tasks
        .iter()
        .filter(|task| task.doc.frontmatter.title.starts_with(&subtask_prefix))
        .filter_map(|task| match task_id_key(&task.doc.frontmatter.id)? {
            (number, Some(_)) => Some(number),
            (_, None) => None,
        })
        .collect();
    let is_described = |task: &LocatedTask| {
        let frontmatter = &task.doc.frontmatter;
        let is_request = request_title(&frontmatter.title, scheme).is_some()
            || frontmatter.labels.iter().any(|label| scheme.main_labels.first() == Some(&&**label));
        is_request && task.doc.body.description().is_some_and(|text| text.contains(&in_description))
    };
    tasks
        .iter()
        .filter_map(|task| {
            let (number, None) = task_id_key(&task.doc.frontmatter.id)? else {
                return None;
            };
            (with_subtasks.contains(&number) || is_described(task)).then_some((number, task))
        })
        .max_by_key(|(number, task)| (*number, task.location.is_live()))
        .map(|(_, task)| task)
}

/// The date and sequence of a `<stem>-<date>-<n>` title.
fn request_title<'a>(title: &'a str, scheme: &RequestScheme) -> Option<(&'a str, u32)> {
    let (date, sequence) = title.strip_prefix(scheme.stem)?.strip_prefix('-')?.rsplit_once('-')?;
    Some((date, sequence.parse().ok()?))
}

/// The plan `main` was created from, when it is a `scheme` request whose
/// subtasks are exactly the ones `targets` yields.
fn matching_plan<'a>(
    main: &LocatedTask,
    tasks: &[LocatedTask],
    targets: &'a ReviewTargets,
    scheme: &'a RequestScheme,
) -> Option<(TaskPlan<'a>, UtcStamp)> {
    let frontmatter = &main.doc.frontmatter;
    let (number, None) = task_id_key(&frontmatter.id)? else {
        return None;
    };
    let (date, sequence) = request_title(&frontmatter.title, scheme)?;
    let (created_date, minutes) = frontmatter.created_date.split_once(' ')?;
    let plan = plan_at(targets, scheme, date, number, sequence);

    let mut subtasks: Vec<(u32, &str)> = tasks
        .iter()
        .filter_map(|task| match task_id_key(&task.doc.frontmatter.id) {
            Some((parent, Some(index))) if parent == number => {
                Some((index, task.doc.frontmatter.title.as_str()))
            }
            _ => None,
        })
        .collect();
    subtasks.sort_unstable();
    let planned = plan.subtasks.iter().map(|subtask| subtask.title.as_str());
    if !subtasks.iter().map(|(_, title)| *title).eq(planned) {
        return None;
    }
    let stamp = UtcStamp { date: created_date.to_string(), minutes: minutes.to_string() };
    Some((plan, stamp))
}

/// Fail unless every file of `plan` is as created and nothing refers to it.
fn refuse_if_used(
    plan: &TaskPlan<'_>,
    stamp: &UtcStamp,
    tasks: &[LocatedTask],
    tasks_dir: &Path,
) -> anyhow::Result<()> {
    let mut reasons = Vec::new();
    let mut own_ids = Vec::new();
    for file in std::iter::once(plan.main_file()).chain(plan.subtask_files()) {
        own_ids.push(file.id);
        // A file moved out of `tasks/` or renamed counts as changed too.
        let untouched = std::fs::read_to_string(tasks_dir.join(&file.name))
            .is_ok_and(|content| content == file.render(stamp));
        if !untouched {
            reasons.push(format!("{} changed", file.id));
        }
    }
    let is_own = |id: &str| own_ids.iter().any(|own| same_task_id(own, id));
    for task in tasks {
        let frontmatter = &task.doc.frontmatter;
        let refers = frontmatter.extra_scalar("parent_task_id").is_some_and(is_own)
            || frontmatter.dependencies.iter().any(|id| is_own(id));
        if refers && !is_own(&frontmatter.id) {
            reasons.push(format!("{} refers to it", frontmatter.id));
        }
    }
    if reasons.is_empty() {
        return Ok(());
    }
    anyhow::bail!(
        "not deleting {} {}: it is no longer as created ({}). It was edited, started or created \
         by another ops version — nothing was deleted",
        plan.main_id,
        plan.main_title,
        reasons.join(", ")
    )
}

/// Remove every file of `plan`, or none: on failure the ones already removed are
/// written back, which [`refuse_if_used`] made exact. The main task goes last so
/// that a killed run leaves the request visible.
fn remove_files(plan: &TaskPlan<'_>, stamp: &UtcStamp, tasks_dir: &Path) -> anyhow::Result<()> {
    let mut removed: Vec<(PathBuf, String)> = Vec::new();
    for file in plan.subtask_files().chain(std::iter::once(plan.main_file())) {
        let path = tasks_dir.join(&file.name);
        if let Err(err) = std::fs::remove_file(&path) {
            restore(&removed);
            return Err(err).with_context(|| format!("deleting {}", path.display()));
        }
        removed.push((path, file.render(stamp)));
    }
    Ok(())
}

fn restore(removed: &[(PathBuf, String)]) {
    for (path, content) in removed {
        if let Err(err) = ops_backlog::cmd::atomic_write_noclobber(path, content) {
            tracing::warn!(
                path = ?path.display(),
                error = %err,
                "failed to restore a task file after a failed deletion"
            );
        }
    }
}
