//! `ops backlog create-skill-tasks`: one task per component for any skill.

mod delete;

use std::io::Write;
use std::path::Path;
use std::str::FromStr;

use ops_backlog::clock::UtcStamp;
use ops_extension::DataRegistry;

use crate::components::{Components, require_target_dirs, resolve_components};
use crate::{
    MAX_CONCURRENT_REVIEWS, RequestOptions, RequestScheme, ReviewTarget, ReviewTargets, RunMode,
    SKILL_REVIEW, SubtaskRef, backlog, file_task_set, select_targets, validate,
};

pub use delete::run_delete_skill_tasks;

/// Longest accepted skill name; it is part of every subtask's filename.
const MAX_SKILL_CHARS: usize = 100;

/// A skill to run, such as `simplify` or `dev:code-review-rust`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillName(String);

impl SkillName {
    /// The name without a leading `/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name without its plugin prefix.
    fn base(&self) -> &str {
        self.0.rsplit(':').next().unwrap_or(&self.0)
    }

    /// Whether this is a `code-review-<stack>` skill, which files its own
    /// findings and closes its tracking task.
    fn files_its_findings(&self) -> bool {
        self.base().starts_with("code-review-")
    }

    /// The kind of work the skill does when the caller does not say.
    #[must_use]
    pub fn default_kind(&self) -> SkillKind {
        if self.base() == "code-review" || self.files_its_findings() {
            SkillKind::Review
        } else {
            SkillKind::Edit
        }
    }
}

impl FromStr for SkillName {
    type Err = anyhow::Error;

    /// The charset is narrow because the name lands in agent instructions,
    /// filenames and terminal output.
    fn from_str(value: &str) -> anyhow::Result<Self> {
        let name = value.strip_prefix('/').unwrap_or(value);
        if !name.chars().any(|ch| ch.is_ascii_alphanumeric()) {
            anyhow::bail!("a skill name needs at least one letter or digit, got {value:?}");
        }
        if let Some(rejected) =
            name.chars().find(|ch| !ch.is_ascii_alphanumeric() && !"-_.:".contains(*ch))
        {
            anyhow::bail!(
                "skill name {value:?} contains {rejected:?}; use only letters, digits and `-_.:`"
            );
        }
        if name.len() > MAX_SKILL_CHARS {
            anyhow::bail!("skill name is over the {MAX_SKILL_CHARS}-character bound");
        }
        Ok(Self(name.to_string()))
    }
}

/// What a skill does with a component; selects the task text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillKind {
    /// Changes the code, so components run one at a time.
    Edit,
    /// Only reads the code and files its findings as tasks.
    Review,
}

/// Which skill to file tasks for, and over which components.
#[derive(Debug, Clone, Copy)]
pub struct SkillRequest<'a> {
    /// The skill each subtask runs.
    pub skill: &'a SkillName,
    /// `None` uses [`SkillName::default_kind`].
    pub kind: Option<SkillKind>,
    /// Component names to keep, each one name or a comma-separated list;
    /// empty keeps every component.
    pub only: &'a [String],
    /// Write the set, or only report it.
    pub mode: RunMode,
}

impl SkillRequest<'_> {
    fn scheme(&self) -> &'static RequestScheme {
        match self.kind.unwrap_or_else(|| self.skill.default_kind()) {
            SkillKind::Edit => &SKILL_EDIT,
            SkillKind::Review if self.skill.files_its_findings() => &SKILL_REVIEW,
            SkillKind::Review => &SKILL_FINDINGS,
        }
    }
}

/// Create one main task plus one subtask per component for any skill.
///
/// All-or-nothing, like [`crate::run_create_review_tasks`].
///
/// # Errors
///
/// As [`crate::run_create_request_tasks`], except that a stack without
/// `review_targets` falls back to its project units or the whole project.
pub fn run_create_skill_tasks(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    request: &SkillRequest<'_>,
) -> anyhow::Result<()> {
    let stamp = UtcStamp::now()?;
    run_create_skill_tasks_at(registry, workspace_root, out, request, &stamp)
}

/// [`run_create_skill_tasks`] at a pinned `stamp`.
fn run_create_skill_tasks_at(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    request: &SkillRequest<'_>,
    stamp: &UtcStamp,
) -> anyhow::Result<()> {
    // A preview needs no tasks tree: allocation reads a missing one as empty.
    if request.mode == RunMode::Write {
        backlog::require_backlog_tasks_dir(workspace_root)?;
    }
    let (targets, whole_project) = skill_targets(registry, workspace_root, request)?;
    require_target_dirs(&targets.targets, workspace_root)?;
    if whole_project {
        ops_core::ui::note(
            "no workspace components found; using the whole project as one component (if you \
             expected more, check the root manifest)",
        );
    }
    // `targets` is already narrowed to `request.only`.
    let options = RequestOptions { mode: request.mode, scheme: request.scheme(), only: &[] };
    file_task_set(targets, workspace_root, out, &options, stamp)
}

/// The validated components `request` covers, and whether they are the
/// whole-project fallback.
fn skill_targets(
    registry: &DataRegistry,
    workspace_root: &Path,
    request: &SkillRequest<'_>,
) -> anyhow::Result<(ReviewTargets, bool)> {
    let Components { targets, whole_project } = resolve_components(registry, workspace_root)?;
    let targets = ReviewTargets { skill: request.skill.as_str().to_string(), targets };
    validate(&targets)?;
    let only = split_names(request.only, &targets.targets);
    Ok((select_targets(targets, &only)?, whole_project))
}

/// Split comma-separated names, keeping whole any value that is itself a
/// component name: Maven display names can contain commas.
fn split_names(only: &[String], targets: &[ReviewTarget]) -> Vec<String> {
    let mut names = Vec::new();
    for value in only {
        if targets.iter().any(|target| target.name == *value) {
            names.push(value.clone());
        } else {
            names.extend(value.split(',').map(str::to_string));
        }
    }
    names
}

/// A skill that changes code.
const SKILL_EDIT: RequestScheme = RequestScheme {
    stem: "skill-request",
    main_labels: &["skill-request"],
    subtask_labels: &["skill-run"],
    subtask_title: |skill, target| format!("SKILL: Run skill {skill} against {}", target.name),
    main_description: edit_main,
    subtask_description: edit_steps,
};

/// A review skill that does not file its own findings.
const SKILL_FINDINGS: RequestScheme = RequestScheme {
    main_description: findings_main,
    subtask_description: findings_steps,
    ..SKILL_REVIEW
};

fn edit_main(skill: &str, main_id: &str) -> String {
    format!(
        "Run the `{skill}` skill over the project, one component per subtask. The skill edits \
         code in this checkout, so run the subtasks **one at a time**.\n\n\
         1. List the subtasks still to run: \
         `ops backlog task list --parent {main_id} --status \"To Do\" --plain`.\n\
         2. Mark this task started: \
         `ops backlog task edit {main_id} -s \"In Progress\" --plain`.\n\
         3. For each listed subtask, spawn one subagent with the prompt: \"Do backlog task \
         `<subtask-id>`; read it with `ops backlog task view <subtask-id> --plain`.\" Wait for \
         it to return before starting the next one.\n\
         4. Check the result: `ops backlog task list --parent {main_id} --plain`. Rerun a \
         subtask that is not Done once; if it fails again, leave it open and record why.\n\
         5. Run the project's checks and fix what the edits broke.\n\
         6. Close this task with \
         `ops backlog task edit {main_id} -s Done --append-notes \"<what changed per \
         component>\" --plain` — only when every subtask is Done. Otherwise append the same \
         note and leave it In Progress.\n\
         7. Print the same summary and stop. Leave the edits uncommitted for review, unless \
         the skill itself commits."
    )
}

fn edit_steps(subtask: &SubtaskRef<'_>) -> String {
    let SubtaskRef { skill, target, id, parent_id } = *subtask;
    let (name, path) = (&target.name, &target.path);
    format!(
        "Run the `{skill}` skill against the component `{name}` at `{path}`.\n\n\
         - **Scope:** all of `{path}`, not the current diff, even if the skill normally works \
         on changed code. Do not edit anything outside `{path}`.\n\
         - **Missing skill:** if `{skill}` is not available, stop, leave this task open and say \
         so. Do not improvise its work.\n\
         - **Finish:** when the skill is done, close this task with \
         `ops backlog task edit {id} -s Done --append-notes \"<what changed, or that nothing \
         needed to>\" --plain`.\n\n\
         {parent_id} runs this as one of its subagents, never two at once."
    )
}

fn findings_main(skill: &str, main_id: &str) -> String {
    format!(
        "Review the project with the `{skill}` skill, one component per subtask. Reviews change \
         no code; every finding becomes a Triage task, never a prose report.\n\n\
         1. List the subtasks still to run: \
         `ops backlog task list --parent {main_id} --status \"To Do\" --plain`.\n\
         2. Mark this task started: \
         `ops backlog task edit {main_id} -s \"In Progress\" --plain`.\n\
         3. Spawn one subagent per listed subtask, **at most {MAX_CONCURRENT_REVIEWS} at a \
         time**, with the prompt: \"Do backlog task `<subtask-id>`; read it with \
         `ops backlog task view <subtask-id> --plain`.\" Start the next one as soon as one \
         returns, and wait for all of them.\n\
         4. Check the result: `ops backlog task list --parent {main_id} --plain`. Rerun a \
         subtask that is not Done once; if it fails again, leave it open and record why.\n\
         5. Close this task with \
         `ops backlog task edit {main_id} -s Done --append-notes \"<findings filed per \
         subtask>\" --plain` — only when every subtask is Done. Otherwise append the same note \
         and leave it In Progress.\n\
         6. Print `ops backlog task list --status Triage --plain` and stop. Fixing the findings \
         is a separate step."
    )
}

fn findings_steps(subtask: &SubtaskRef<'_>) -> String {
    let SubtaskRef { skill, target, id, parent_id } = *subtask;
    let (name, path) = (&target.name, &target.path);
    format!(
        "Review the component `{name}` at `{path}` with the `{skill}` skill.\n\n\
         - **Scope:** all of `{path}`, not the current diff, even if the skill normally works \
         on changed code. Change no code.\n\
         - **Missing skill:** if `{skill}` is not available, stop, leave this task open and say \
         so. Do not improvise its work.\n\
         - **Findings:** file each one with \
         `ops backlog task create \"<title>\" -d \"<where, what is wrong, why it matters>\" \
         -s Triage -l code-review --priority <critical|high|medium|low> \
         --modified-file <path> --unless-exists \"{skill}:<file>:<item>:<problem>\" \
         --parent {id} --plain`. `Exists <id>` means it was already filed.\n\
         - **Finish:** close this task with \
         `ops backlog task edit {id} -s Done --append-notes \"<findings filed, or none>\" \
         --plain`.\n\n\
         {parent_id} runs this as one of its subagents."
    )
}

#[cfg(test)]
mod tests;
