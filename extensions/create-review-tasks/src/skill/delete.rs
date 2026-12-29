//! `ops backlog create-skill-tasks --delete`: undo a request nobody has used.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use ops_backlog::clock::UtcStamp;
use ops_backlog::store::{LocatedTask, Store, same_task_id, task_id_key};
use ops_extension::DataRegistry;

use super::{SkillRequest, skill_targets};
use crate::{
    RequestScheme, ReviewTargets, RunMode, TaskPlan, plan_at, report_tasks, select_targets,
};

/// Delete the newest task set that the same `request` would have created.
///
/// Only an untouched set is deleted: every file must still hold the bytes
/// `create` writes, and no other task may refer to it. So nothing is lost that
/// running `create` again would not bring back.
///
/// # Errors
///
/// - No set matches the request's skill, kind and components.
/// - The set was edited or started, or another task refers to it.
/// - The components or the backlog cannot be read, or a file not removed.
pub fn run_delete_skill_tasks(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    request: &SkillRequest<'_>,
) -> anyhow::Result<()> {
    let (targets, _) = skill_targets(registry, workspace_root, request.skill)?;
    let targets = select_targets(targets, request.only)?;
    let backlog_root = workspace_root.join(".backlog");
    let tasks_dir = backlog_root.join("tasks");
    if !tasks_dir.is_dir() {
        return Err(no_match(request));
    }
    let store = Store::open(&backlog_root)?;
    let _lock = match request.mode {
        RunMode::Write => Some(store.lock_allocation()?),
        RunMode::DryRun => None,
    };

    let tasks = store.scan_all_tasks()?;
    let (plan, stamp) = tasks
        .iter()
        .filter(|task| task.path.parent() == Some(tasks_dir.as_path()))
        .filter_map(|main| matching_plan(main, &tasks, &targets, request.scheme()))
        .max_by_key(|(plan, _)| plan.main_number)
        .ok_or_else(|| no_match(request))?;
    refuse_if_used(&plan, &stamp, &tasks, &tasks_dir)?;

    let verb = match request.mode {
        RunMode::DryRun => "would delete",
        RunMode::Write => {
            remove_files(&plan, &tasks_dir)?;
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
        "no {} for skill {} with these components; pass the same --name, --kind and --component \
         it was created with — nothing was deleted",
        request.scheme().stem,
        request.skill.as_str()
    )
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
    let (date, sequence) =
        frontmatter.title.strip_prefix(scheme.stem)?.strip_prefix('-')?.rsplit_once('-')?;
    let (created_date, minutes) = frontmatter.created_date.split_once(' ')?;
    let plan = plan_at(targets, scheme, date, number, sequence.parse().ok()?);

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

/// Remove every file of `plan`, the main task last so that an interrupted
/// deletion leaves the request visible.
fn remove_files(plan: &TaskPlan<'_>, tasks_dir: &Path) -> anyhow::Result<()> {
    let paths: Vec<PathBuf> = plan
        .subtask_files()
        .chain(std::iter::once(plan.main_file()))
        .map(|file| tasks_dir.join(file.name))
        .collect();
    for (removed, path) in paths.iter().enumerate() {
        std::fs::remove_file(path).with_context(|| {
            format!(
                "deleting {} ({removed} of {} task files were already deleted)",
                path.display(),
                paths.len()
            )
        })?;
    }
    Ok(())
}
