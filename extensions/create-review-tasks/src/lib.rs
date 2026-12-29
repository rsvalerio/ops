//! Generic engine for `ops backlog create-review-tasks` and
//! `create-skill-tasks`: queries the `review_targets`
//! provider a stack-specific crate registers, allocates backlog ids and writes
//! backlog.md task files.

// `forbid` rather than the workspace `deny` so no scoped `#[allow]` can lift it;
// crate-root because Cargo cannot merge a lints table with `workspace = true`.
#![forbid(unsafe_code)]

mod backlog;
mod components;
mod skill;

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use ops_core::config::Config;
use ops_extension::{Context, DataProviderError, DataRegistry};
use serde::Deserialize;

use ops_backlog::clock::UtcStamp;

pub use components::disambiguate_target_names;
pub use skill::{
    SkillKind, SkillName, SkillRequest, run_create_skill_tasks, run_delete_skill_tasks,
};

/// Name of the data provider stack-specific extensions register for this engine.
pub const DATA_PROVIDER_NAME: &str = "review_targets";

/// Whether a run writes task files or only reports them. A dry run does every
/// other step, so its success predicts the real run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    /// Write the task files under `.backlog/tasks/`.
    Write,
    /// Report the tasks that would be created, touching nothing on disk.
    DryRun,
}

/// Payload contract of the [`DATA_PROVIDER_NAME`] provider. Unknown fields are
/// rejected so a drifting provider fails loudly.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewTargets {
    /// Skill name the subtask titles reference, e.g. `code-review-rust`.
    pub skill: String,
    /// Review targets, one subtask each.
    pub targets: Vec<ReviewTarget>,
}

/// One review target: a unique display name and its workspace-relative path.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewTarget {
    /// Display name used in the subtask title.
    pub name: String,
    /// Member path relative to the workspace root (summary context only).
    pub path: String,
}

/// The kind of review request a run files. Only these strings differ between
/// schemes; allocation, the claim re-check and rollback are shared.
#[derive(Debug, Clone, Copy)]
pub struct RequestScheme {
    /// Main-task title stem; `<n>` in `<stem>-<date>-<n>` counts per stem and day.
    pub stem: &'static str,
    /// Main-task frontmatter labels, in order.
    pub main_labels: &'static [&'static str],
    /// Subtask frontmatter labels, in order.
    pub subtask_labels: &'static [&'static str],
    /// The subtask title for one target, given the provider's `skill`.
    pub subtask_title: fn(skill: &str, target: &ReviewTarget) -> String,
    /// The main task's Description section; empty writes no body.
    pub main_description: fn(skill: &str, main_id: &str) -> String,
    /// The subtask's Description section; empty writes no body.
    pub subtask_description: fn(subtask: &SubtaskRef<'_>) -> String,
}

/// What a scheme may cite in one subtask's description.
#[derive(Debug, Clone, Copy)]
pub struct SubtaskRef<'a> {
    /// Skill name from the provider payload, e.g. `code-review-rust`.
    pub skill: &'a str,
    /// The review target this subtask covers.
    pub target: &'a ReviewTarget,
    /// The subtask's own dotted id: the main id plus its position.
    pub id: &'a str,
    /// The main task's id.
    pub parent_id: &'a str,
}

/// The `create-review-tasks` scheme: a fan-out main task plus one
/// `REVIEW: Run skill <skill> against <target>` subtask per target.
pub const SKILL_REVIEW: RequestScheme = RequestScheme {
    stem: "review-request",
    main_labels: &["code-review-request", "code-review", "qa"],
    subtask_labels: &["code-review", "qa"],
    subtask_title: |skill, target| format!("REVIEW: Run skill {skill} against {}", target.name),
    main_description: skill_review_fan_out,
    subtask_description: skill_review_steps,
};

/// Most review subagents run at once; each reads a whole crate.
const MAX_CONCURRENT_REVIEWS: usize = 4;

/// The main task's body: a bounded fan-out over open subtasks, then a checked close.
fn skill_review_fan_out(skill: &str, main_id: &str) -> String {
    format!(
        "Execute this review request by running one subagent per open subtask. Each subtask \
         is one review target; its review is the `{skill}` skill in formal mode, which files \
         every finding as a Triage task and never as a prose report.\n\n\
         1. List the subtasks still to run: \
         `ops backlog task list --parent {main_id} --status \"To Do\" --plain`.\n\
         2. Mark this task started: \
         `ops backlog task edit {main_id} -s \"In Progress\" --plain`.\n\
         3. Spawn one subagent per listed subtask, **at most {MAX_CONCURRENT_REVIEWS} at a \
         time**; start the next one as soon as one returns. Give each the prompt: \
         \"Run a formal review with the `{skill}` skill against `<path>` (`<name>`). \
         Tracking task: `<subtask-id>`.\" — the subtask's description has its name, path and \
         id. The skill links its findings to the tracking task and marks the subtask Done.\n\
         4. Wait for every subagent to return. Never end the turn with one still running.\n\
         5. Check the result: `ops backlog task list --parent {main_id} --plain`. Rerun a \
         subtask that is not Done once; if it fails again, leave it open and record why.\n\
         6. Close this task with \
         `ops backlog task edit {main_id} -s Done --append-notes \"<subtasks run, findings \
         filed per subtask>\" --plain` — only when every subtask is Done. Otherwise append \
         the same note and leave it In Progress.\n\
         7. Print `ops backlog task list --status Triage --plain` and stop. Grouping the \
         findings into waves (`code-review-triage`) is a separate step."
    )
}

/// One subtask's body: the single review it stands for, runnable on its own.
fn skill_review_steps(subtask: &SubtaskRef<'_>) -> String {
    let SubtaskRef { skill, target, id, parent_id } = *subtask;
    let (name, path) = (&target.name, &target.path);
    format!(
        "Run a formal review with the `{skill}` skill against `{path}` (`{name}`), with this \
         task, `{id}`, as its tracking task. The skill files each finding via \
         `ops backlog task create --plain`, links it here with \
         `ops backlog task edit <new-id> --parent {id} --plain`, and marks this task Done \
         with a note on what it filed.\n\n\
         {parent_id} runs this as one of its subagents. To run this target alone, ask for: \
         run skill `{skill}` against `{path}`, tracking task `{id}`."
    )
}

/// Bound on allocation retries. Each retry rescans and so strictly advances;
/// this only guards against a pathological concurrent writer.
const MAX_ALLOCATION_ATTEMPTS: u32 = 32;

/// Create the review-request task set: one main task plus one subtask per
/// review target.
///
/// All-or-nothing: any failure removes the files this run staged, and the
/// report is printed only once the whole set is on disk.
///
/// # Errors
///
/// - No `.backlog/tasks` directory, or no `review_targets` provider.
/// - The provider failed, or its payload is malformed or fails validation.
/// - The host clock reads before 1970-01-01.
/// - A task file could not be written, or every allocation attempt lost the
///   race to a concurrent writer (never in [`RunMode::DryRun`]).
/// - The report could not be written in [`RunMode::DryRun`]; in
///   [`RunMode::Write`] that only logs a warning, since the set is committed.
pub fn run_create_review_tasks(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    mode: RunMode,
) -> anyhow::Result<()> {
    run_create_review_tasks_with_clock(registry, workspace_root, out, mode, UtcStamp::now)
}

/// Which request to file, for which targets, and whether to write it.
#[derive(Debug, Clone, Copy)]
pub struct RequestOptions<'a> {
    /// Write the set, or only report it.
    pub mode: RunMode,
    /// The request scheme, e.g. [`SKILL_REVIEW`].
    pub scheme: &'a RequestScheme,
    /// Target names to keep, in provider order; empty keeps every target.
    pub only: &'a [String],
}

/// [`run_create_review_tasks`] for any [`RequestScheme`], optionally narrowed
/// to [`RequestOptions::only`].
///
/// # Errors
///
/// As [`run_create_review_tasks`], plus a name in `only` matching no target.
pub fn run_create_request_tasks(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    request: &RequestOptions<'_>,
) -> anyhow::Result<()> {
    let stamp = UtcStamp::now()?;
    run_create_tasks_at(registry, workspace_root, out, request, &stamp)
}

/// [`run_create_review_tasks`] against an explicit clock; a clock failure aborts
/// before any allocation so a set is never dated `1970-01-01`.
fn run_create_review_tasks_with_clock(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    mode: RunMode,
    clock: impl FnOnce() -> anyhow::Result<UtcStamp>,
) -> anyhow::Result<()> {
    let stamp = clock()?;
    run_create_review_tasks_at(registry, workspace_root, out, mode, &stamp)
}

/// [`SKILL_REVIEW`] over every target at a pinned `stamp`.
fn run_create_review_tasks_at(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    mode: RunMode,
    stamp: &UtcStamp,
) -> anyhow::Result<()> {
    let request = RequestOptions { mode, scheme: &SKILL_REVIEW, only: &[] };
    run_create_tasks_at(registry, workspace_root, out, &request, stamp)
}

/// Core of [`run_create_request_tasks`] at a pinned `stamp`.
fn run_create_tasks_at(
    registry: &DataRegistry,
    workspace_root: &Path,
    out: &mut dyn Write,
    request: &RequestOptions<'_>,
    stamp: &UtcStamp,
) -> anyhow::Result<()> {
    backlog::require_backlog_tasks_dir(workspace_root)?;
    let targets = fetch_review_targets(registry, workspace_root)?;
    file_task_set(targets, workspace_root, out, request, stamp)
}

/// Narrow validated `targets` to the request, then write or preview their
/// task set and report it.
fn file_task_set(
    targets: ReviewTargets,
    workspace_root: &Path,
    out: &mut dyn Write,
    request: &RequestOptions<'_>,
    stamp: &UtcStamp,
) -> anyhow::Result<()> {
    let RequestOptions { mode, scheme, only } = *request;
    let targets = select_targets(targets, only)?;

    let plan = match mode {
        // A dry run allocates like a real run, so it reports the ids the next run takes.
        RunMode::DryRun => plan_task_set(workspace_root, &targets, scheme, stamp)?,
        RunMode::Write => commit_task_set(workspace_root, &targets, scheme, stamp)?,
    };
    // Reported only once the set exists. After a Write commit a report failure
    // must not fail the run: a non-zero exit invites a retry that duplicates the
    // request, and the warning keeps the ids recoverable.
    if let Err(report_err) = report(out, &plan, mode) {
        if mode == RunMode::Write {
            tracing::warn!(
                error = %report_err,
                main_id = %plan.main_id,
                "task set was created but the report could not be written; \
                 recover the ids with `ops backlog task list --parent <main_id>`"
            );
            return Ok(());
        }
        return Err(report_err);
    }
    Ok(())
}

/// Keep the targets named in `only`, in provider order; empty keeps all.
///
/// # Errors
///
/// No target is left, or a name in `only` matches none.
pub fn select_targets(
    mut targets: ReviewTargets,
    only: &[String],
) -> anyhow::Result<ReviewTargets> {
    if targets.targets.is_empty() {
        anyhow::bail!(
            "review_targets provider returned no targets — nothing to create review tasks for"
        );
    }
    if only.is_empty() {
        return Ok(targets);
    }
    if let Some(unknown) =
        only.iter().find(|name| !targets.targets.iter().any(|target| &target.name == *name))
    {
        let known: Vec<&str> = targets.targets.iter().map(|t| t.name.as_str()).collect();
        anyhow::bail!("no review target named {unknown:?}; known targets: {}", known.join(", "));
    }
    targets.targets.retain(|target| only.contains(&target.name));
    Ok(targets)
}

/// Query the provider, decode its payload and validate every string in it.
///
/// # Errors
///
/// No provider, it failed, or its payload is malformed or invalid.
pub fn fetch_review_targets(
    registry: &DataRegistry,
    workspace_root: &Path,
) -> anyhow::Result<ReviewTargets> {
    try_fetch_review_targets(registry, workspace_root)?
        .with_context(|| {
            format!(
                "no {DATA_PROVIDER_NAME} provider registered — the detected stack has no \
                 create-review-tasks extension compiled in"
            )
        })
        .with_context(|| format!("collecting {DATA_PROVIDER_NAME}"))
}

/// A provider context for `workspace_root`. The target providers read only the
/// working directory, so an empty Config suffices.
fn provider_context(workspace_root: &Path) -> Context {
    Context::new(Arc::new(Config::empty()), workspace_root.to_path_buf())
}

/// [`fetch_review_targets`], with `None` when no provider is registered.
fn try_fetch_review_targets(
    registry: &DataRegistry,
    workspace_root: &Path,
) -> anyhow::Result<Option<ReviewTargets>> {
    let payload = match registry.provide(DATA_PROVIDER_NAME, &mut provider_context(workspace_root))
    {
        Ok(payload) => payload,
        Err(DataProviderError::NotFound(_)) => return Ok(None),
        Err(err) => {
            return Err(anyhow::Error::new(err).context(format!("collecting {DATA_PROVIDER_NAME}")));
        }
    };
    let targets: ReviewTargets = serde_json::from_value(payload)
        .with_context(|| format!("decoding {DATA_PROVIDER_NAME} payload"))?;
    validate(&targets).with_context(|| format!("validating {DATA_PROVIDER_NAME} payload"))?;
    Ok(Some(targets))
}

/// Longest accepted `skill` or target `name`, in characters.
const MAX_NAME_CHARS: usize = 200;
/// Longest accepted target `path`, in characters.
const MAX_PATH_CHARS: usize = 1_024;

/// Validate the payload at its one entry rather than at each sink (YAML,
/// filename, terminal report): the repository under review controls these
/// strings, and a newline, ANSI escape or bidi override would forge output.
fn validate(targets: &ReviewTargets) -> anyhow::Result<()> {
    validate_field("skill", &targets.skill, MAX_NAME_CHARS)?;
    for (position, target) in targets.targets.iter().enumerate() {
        let index = position.saturating_add(1);
        validate_field(&format!("targets[{index}].name"), &target.name, MAX_NAME_CHARS)?;
        validate_field(&format!("targets[{index}].path"), &target.path, MAX_PATH_CHARS)?;
    }
    Ok(())
}

/// Reject an empty, over-long or unsafe-display string; the value is echoed
/// with `{:?}` so the rejection itself cannot forge terminal output.
fn validate_field(field: &str, value: &str, max_chars: usize) -> anyhow::Result<()> {
    if value.is_empty() {
        anyhow::bail!("{field} is empty");
    }
    let chars = value.chars().count();
    if chars > max_chars {
        anyhow::bail!("{field} is {chars} characters long, over the {max_chars}-character bound");
    }
    if let Some(rejected) = value.chars().find(|&ch| ops_core::text::is_unsafe_display_char(ch)) {
        // `Zl`/`Zp` are neither control nor format.
        let class = match rejected {
            '\u{2028}' | '\u{2029}' => "separator",
            ch if ch.is_control() => "control",
            _ => "format",
        };
        anyhow::bail!(
            "{field} contains the {class} character {rejected:?}, which cannot appear in a task \
             title, filename or report line: {value:?}"
        );
    }
    Ok(())
}

/// The task set one run allocates, every id fixed by a single scan.
struct TaskPlan<'a> {
    /// Main-task number; the id and both filename families share it.
    main_number: u32,
    main_id: String,
    main_title: String,
    /// Main-task Description section; empty for none.
    main_description: String,
    scheme: &'a RequestScheme,
    /// Subtasks, index-aligned with the provider's targets.
    subtasks: Vec<PlannedSubtask<'a>>,
}

/// One planned subtask.
struct PlannedSubtask<'a> {
    /// 1-based position among the sibling subtasks.
    index: usize,
    id: String,
    title: String,
    /// Subtask Description section; empty for none.
    description: String,
    /// Review target path; report context only, never part of a filename.
    path: &'a str,
}

/// Allocate the ids for one attempt; a dry run and a real run reach identical
/// plans from identical state.
fn plan_task_set<'a>(
    workspace_root: &Path,
    targets: &'a ReviewTargets,
    scheme: &'a RequestScheme,
    stamp: &UtcStamp,
) -> anyhow::Result<TaskPlan<'a>> {
    let backlog::NextIds { number: main_number, sequence } =
        backlog::next_ids(workspace_root, scheme.stem, &stamp.date)?;
    Ok(plan_at(targets, scheme, &stamp.date, main_number, sequence))
}

/// The task set for `targets` under already chosen ids.
fn plan_at<'a>(
    targets: &'a ReviewTargets,
    scheme: &'a RequestScheme,
    date: &str,
    main_number: u32,
    sequence: u32,
) -> TaskPlan<'a> {
    let main_id = backlog::main_task_id(main_number);
    let subtasks = targets
        .targets
        .iter()
        .enumerate()
        .map(|(position, target)| {
            let index = position.saturating_add(1);
            let id = backlog::subtask_id(main_number, index);
            let description = (scheme.subtask_description)(&SubtaskRef {
                skill: &targets.skill,
                target,
                id: &id,
                parent_id: &main_id,
            });
            PlannedSubtask {
                index,
                id,
                title: (scheme.subtask_title)(&targets.skill, target),
                description,
                path: &target.path,
            }
        })
        .collect();
    TaskPlan {
        main_number,
        main_description: (scheme.main_description)(&targets.skill, &main_id),
        main_id,
        main_title: format!("{}-{date}-{sequence}", scheme.stem),
        scheme,
        subtasks,
    }
}

impl TaskPlan<'_> {
    /// The main task's file.
    fn main_file(&self) -> TaskFile<'_> {
        TaskFile {
            name: backlog::main_task_file_name(self.main_number, &self.main_title),
            id: &self.main_id,
            title: &self.main_title,
            content: backlog::TaskContent {
                subtask_of: None,
                labels: self.scheme.main_labels,
                description: &self.main_description,
            },
        }
    }

    /// Every subtask's file, in order.
    fn subtask_files(&self) -> impl Iterator<Item = TaskFile<'_>> {
        self.subtasks.iter().map(|subtask| TaskFile {
            name: backlog::subtask_file_name(self.main_number, subtask.index, &subtask.title),
            id: &subtask.id,
            title: &subtask.title,
            content: backlog::TaskContent {
                subtask_of: Some((&self.main_id, subtask.index)),
                labels: self.scheme.subtask_labels,
                description: &subtask.description,
            },
        })
    }
}

/// Allocate and write the whole task set under the backlog allocation lock
/// shared with `ops backlog task create`. For writers outside the lock, files
/// are published no-clobber and [`backlog::conflicting_claim`] re-checks once
/// the main file exists; a loser rolls back and rescans.
fn commit_task_set<'a>(
    workspace_root: &Path,
    targets: &'a ReviewTargets,
    scheme: &'a RequestScheme,
    stamp: &UtcStamp,
) -> anyhow::Result<TaskPlan<'a>> {
    let _lock =
        ops_backlog::store::Store::open(&workspace_root.join(".backlog"))?.lock_allocation()?;
    for _ in 0..MAX_ALLOCATION_ATTEMPTS {
        let plan = plan_task_set(workspace_root, targets, scheme, stamp)?;
        if write_task_set(workspace_root, &plan, stamp)? {
            return Ok(plan);
        }
    }
    anyhow::bail!(
        "gave up allocating a free {} id after {MAX_ALLOCATION_ATTEMPTS} attempts — \
         another process is creating tasks in {} concurrently",
        scheme.stem,
        workspace_root.join(".backlog").join("tasks").display()
    )
}

/// Write one attempt's task set. `Ok(false)` means another run holds one of its
/// ids and the caller must reallocate; unless `Ok(true)`, its files are removed.
fn write_task_set(
    workspace_root: &Path,
    plan: &TaskPlan<'_>,
    stamp: &UtcStamp,
) -> anyhow::Result<bool> {
    let tasks_dir = workspace_root.join(".backlog").join("tasks");
    let mut staged = StagedTasks::new();

    let main = plan.main_file();
    if !stage_task_file(&mut staged, &tasks_dir, &main, stamp)? {
        return Ok(false);
    }
    // The main file is now a visible reservation: re-read the tree to catch an
    // unlocked writer that took the same number or sequence under another name.
    let claim = backlog::MainTaskClaim {
        file_name: &main.name,
        number: plan.main_number,
        title: &plan.main_title,
    };
    if let Some(other) = backlog::conflicting_claim(workspace_root, &claim)? {
        tracing::debug!(
            conflict = %other,
            claimed = %plan.main_title,
            "review-request id claimed concurrently; reallocating"
        );
        return Ok(false);
    }
    for file in plan.subtask_files() {
        if !stage_task_file(&mut staged, &tasks_dir, &file, stamp)? {
            return Ok(false);
        }
    }
    staged.keep();
    Ok(true)
}

/// One task file to create.
struct TaskFile<'a> {
    /// Filename inside `.backlog/tasks/`.
    name: String,
    id: &'a str,
    title: &'a str,
    /// Place in the set, labels and description.
    content: backlog::TaskContent<'a>,
}

impl TaskFile<'_> {
    fn render(&self, stamp: &UtcStamp) -> String {
        backlog::render_task_file(self.id, self.title, stamp, &self.content)
    }
}

/// Render and publish one task file no-clobber, tracking it in `staged` for
/// rollback. `Ok(false)` means the name was taken. Errors name the path.
fn stage_task_file(
    staged: &mut StagedTasks,
    tasks_dir: &Path,
    file: &TaskFile<'_>,
    stamp: &UtcStamp,
) -> anyhow::Result<bool> {
    let path = tasks_dir.join(&file.name);
    match ops_backlog::cmd::atomic_write_noclobber(&path, &file.render(stamp)) {
        Ok(()) => {
            staged.track(path);
            Ok(true)
        }
        Err(err) if err.downcast_ref::<ops_backlog::cmd::DestinationTaken>().is_some() => Ok(false),
        Err(err) => Err(err),
    }
}

/// Task files one attempt created; dropped without [`StagedTasks::keep`] they
/// are deleted, since a half-created set is worse than none.
struct StagedTasks {
    /// Paths created so far, in creation order.
    paths: Vec<std::path::PathBuf>,
    /// Set once the whole set is on disk; suppresses the rollback.
    committed: bool,
}

impl StagedTasks {
    const fn new() -> Self {
        Self { paths: Vec::new(), committed: false }
    }

    fn track(&mut self, path: std::path::PathBuf) {
        self.paths.push(path);
    }

    /// Keep every staged file: the set is complete.
    const fn keep(&mut self) {
        self.committed = true;
    }
}

impl Drop for StagedTasks {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        for path in self.paths.iter().rev() {
            // Best effort, so cleanup cannot mask the caller's outcome, but surface
            // the leftover half-created set as a warning.
            if let Err(err) = std::fs::remove_file(path) {
                tracing::warn!(
                    path = ?path.display(),
                    error = %err,
                    "failed to remove staged task file during rollback; backlog tree may be left partially populated"
                );
            }
        }
    }
}

/// Print the run report. Every provider string here passed [`validate`].
fn report(out: &mut dyn Write, plan: &TaskPlan<'_>, mode: RunMode) -> anyhow::Result<()> {
    let verb = match mode {
        RunMode::Write => "created",
        RunMode::DryRun => "would create",
    };
    report_tasks(out, plan, verb)?;
    // Printed in both modes so the filter is usable as soon as the tasks exist.
    writeln!(out, "list subtasks: ops backlog task list --parent {}", plan.main_id)?;
    Ok(())
}

/// One line per task of `plan`, saying what happened to it.
fn report_tasks(out: &mut dyn Write, plan: &TaskPlan<'_>, verb: &str) -> std::io::Result<()> {
    writeln!(
        out,
        "{verb} {} {} ({} subtasks)",
        plan.main_id,
        plan.main_title,
        plan.subtasks.len()
    )?;
    for subtask in &plan.subtasks {
        writeln!(out, "{verb} {} {} ({})", subtask.id, subtask.title, subtask.path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_extension::DataProvider;

    /// Fixed-payload provider standing in for a stack-specific crate.
    struct FixedTargets(serde_json::Value);

    impl DataProvider for FixedTargets {
        fn name(&self) -> &'static str {
            DATA_PROVIDER_NAME
        }

        fn provide(&self, _ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
            Ok(self.0.clone())
        }
    }

    fn registry_with(payload: serde_json::Value) -> DataRegistry {
        let mut registry = DataRegistry::new();
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(FixedTargets(payload)));
        registry
    }

    fn sample_payload() -> serde_json::Value {
        serde_json::json!({
            "skill": "code-review-rust",
            "targets": [
                { "name": "ops-core", "path": "crates/core" },
                { "name": "ops-cli", "path": "crates/cli" }
            ]
        })
    }

    fn fixed_stamp() -> UtcStamp {
        UtcStamp { date: "2026-08-20".to_string(), minutes: "19:02".to_string() }
    }

    fn scratch_backlog() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join(".backlog").join("tasks")).expect("tasks dir");
        dir
    }

    fn run(
        dir: &tempfile::TempDir,
        registry: &DataRegistry,
        mode: RunMode,
    ) -> (String, anyhow::Result<()>) {
        let mut out = Vec::new();
        let result =
            run_create_review_tasks_at(registry, dir.path(), &mut out, mode, &fixed_stamp());
        (String::from_utf8(out).expect("utf8"), result)
    }

    #[test]
    fn writes_main_task_and_one_subtask_per_target() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let (out, result) = run(&dir, &registry, RunMode::Write);
        result.expect("run must succeed");

        let tasks_dir = dir.path().join(".backlog").join("tasks");
        let main_path = tasks_dir.join("task-0001 - review-request-2026-08-20-1.md");
        let main = std::fs::read_to_string(&main_path).expect("main task file");
        assert!(main.contains("id: TASK-0001\n"), "got: {main}");
        assert!(main.contains("title: 'review-request-2026-08-20-1'\n"));
        assert!(main.contains("ordinal: 1000\n"));
        assert!(!main.contains("parent_task_id"));

        let sub1 = std::fs::read_to_string(
            tasks_dir.join("task-0001.01 - REVIEW-Run-skill-code-review-rust-against-ops-core.md"),
        )
        .expect("subtask 1 file");
        assert!(sub1.contains("id: TASK-0001.01\n"), "got: {sub1}");
        assert!(sub1.contains("parent_task_id: 'TASK-0001'\n"));
        assert!(sub1.contains("ordinal: 2001\n"));

        let sub2 = std::fs::read_to_string(
            tasks_dir.join("task-0001.02 - REVIEW-Run-skill-code-review-rust-against-ops-cli.md"),
        )
        .expect("subtask 2 file");
        assert!(sub2.contains("id: TASK-0001.02\n"));
        assert!(sub2.contains("ordinal: 2002\n"));

        assert!(main.contains("## Description"), "got: {main}");
        for needle in [
            "`ops backlog task list --parent TASK-0001 --status \"To Do\" --plain`",
            "the `code-review-rust` skill in formal mode",
            "at most 4 at a time",
            "Never end the turn with one still running",
            "`ops backlog task edit TASK-0001 -s Done",
        ] {
            assert!(main.contains(needle), "main task must say {needle:?}; got: {main}");
        }
        for needle in [
            "`code-review-rust` skill against `crates/core` (`ops-core`)",
            "`ops backlog task edit <new-id> --parent TASK-0001.01 --plain`",
            "tracking task `TASK-0001.01`",
        ] {
            assert!(sub1.contains(needle), "subtask must say {needle:?}; got: {sub1}");
        }
        assert!(sub2.contains("against `crates/cli` (`ops-cli`)"), "got: {sub2}");

        assert_eq!(
            out,
            concat!(
                "created TASK-0001 review-request-2026-08-20-1 (2 subtasks)\n",
                "created TASK-0001.01 REVIEW: Run skill code-review-rust against ops-core (crates/core)\n",
                "created TASK-0001.02 REVIEW: Run skill code-review-rust against ops-cli (crates/cli)\n",
                "list subtasks: ops backlog task list --parent TASK-0001\n",
            )
        );
    }

    #[test]
    fn second_run_same_day_increments_number_and_sequence() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let (_out1, result1) = run(&dir, &registry, RunMode::Write);
        result1.expect("first run");
        let (out2, result2) = run(&dir, &registry, RunMode::Write);
        result2.expect("second run");

        assert!(
            out2.starts_with("created TASK-0002 review-request-2026-08-20-2 (2 subtasks)\n"),
            "got: {out2}"
        );
        assert!(
            dir.path().join(".backlog/tasks/task-0002 - review-request-2026-08-20-2.md").exists()
        );
        assert!(
            dir.path().join(".backlog/tasks/task-0001 - review-request-2026-08-20-1.md").exists()
        );
    }

    /// Stands in for a closed stdout, broken pipe or terminated pager.
    struct FailingWriter;

    impl std::io::Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "failing writer"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "failing writer"))
        }
    }

    /// A non-zero exit after commit would invite a duplicate-request retry.
    #[test]
    fn report_write_failure_after_commit_still_succeeds() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let result = run_create_review_tasks_at(
            &registry,
            dir.path(),
            &mut FailingWriter,
            RunMode::Write,
            &fixed_stamp(),
        );
        result.expect("run must succeed once the set is committed");
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        assert!(tasks_dir.join("task-0001 - review-request-2026-08-20-1.md").is_file());
        assert!(
            tasks_dir
                .join("task-0001.01 - REVIEW-Run-skill-code-review-rust-against-ops-core.md")
                .is_file()
        );
        assert!(
            tasks_dir
                .join("task-0001.02 - REVIEW-Run-skill-code-review-rust-against-ops-cli.md")
                .is_file()
        );
    }

    #[test]
    fn report_write_failure_in_dry_run_fails_the_run() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let result = run_create_review_tasks_at(
            &registry,
            dir.path(),
            &mut FailingWriter,
            RunMode::DryRun,
            &fixed_stamp(),
        );
        let err = result.expect_err("dry run with a failing writer must fail");
        assert!(
            err.to_string().contains("failing writer"),
            "error should carry the io failure, got: {err}"
        );
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        assert!(
            std::fs::read_dir(&tasks_dir).is_ok_and(|mut d| d.next().is_none()),
            "dry run must leave no task files behind"
        );
    }

    #[test]
    fn missing_backlog_tree_errors_with_hint() {
        let dir = tempfile::tempdir().expect("tempdir");
        let registry = registry_with(sample_payload());
        let (_out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("must fail");
        assert!(
            err.to_string().contains("backlog init"),
            "error must hint at backlog init, got: {err:#}"
        );
    }

    #[test]
    fn missing_provider_errors_naming_the_provider() {
        let dir = scratch_backlog();
        let registry = DataRegistry::new();
        let (_out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("no review_targets provider registered"),
            "error must name the missing provider, got: {rendered}"
        );
    }

    #[test]
    fn empty_targets_is_an_error() {
        let dir = scratch_backlog();
        let registry = registry_with(serde_json::json!({
            "skill": "code-review-rust",
            "targets": []
        }));
        let (_out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("must fail");
        assert!(
            err.to_string().contains("no targets"),
            "error must explain the empty target list, got: {err:#}"
        );
    }

    #[test]
    fn malformed_payload_is_a_decoding_error() {
        let dir = scratch_backlog();
        let registry = registry_with(serde_json::json!({ "skill": "code-review-rust" }));
        let (_out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("must fail");
        assert!(
            format!("{err:#}").contains("decoding review_targets payload"),
            "error must carry decoding context, got: {err:#}"
        );
    }

    #[test]
    fn dry_run_reports_without_writing() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let (out, result) = run(&dir, &registry, RunMode::DryRun);
        result.expect("dry run must succeed");

        assert_eq!(
            out,
            concat!(
                "would create TASK-0001 review-request-2026-08-20-1 (2 subtasks)\n",
                "would create TASK-0001.01 REVIEW: Run skill code-review-rust against ops-core (crates/core)\n",
                "would create TASK-0001.02 REVIEW: Run skill code-review-rust against ops-cli (crates/cli)\n",
                "list subtasks: ops backlog task list --parent TASK-0001\n",
            )
        );
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        assert_eq!(
            std::fs::read_dir(&tasks_dir).expect("tasks dir").count(),
            0,
            "dry run must not write any task file"
        );
    }

    /// Nothing was consumed, so repeated dry runs report the same allocation.
    #[test]
    fn repeated_dry_runs_report_identical_allocation() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let (out1, result1) = run(&dir, &registry, RunMode::DryRun);
        result1.expect("first dry run");
        let (out2, result2) = run(&dir, &registry, RunMode::DryRun);
        result2.expect("second dry run");
        assert_eq!(out1, out2);
    }

    /// The pre-created `task-0001.02` stands in for a concurrent run's file
    /// written after this one scanned.
    #[test]
    fn taken_filename_reallocates_and_leaves_no_partial_set() {
        let dir = scratch_backlog();
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        let squatter =
            tasks_dir.join("task-0001.02 - REVIEW-Run-skill-code-review-rust-against-ops-cli.md");
        std::fs::write(&squatter, "not ours").expect("squatter file");

        let registry = registry_with(sample_payload());
        let (out, result) = run(&dir, &registry, RunMode::Write);
        result.expect("run must reallocate around the taken name");

        assert_eq!(
            std::fs::read_to_string(&squatter).expect("squatter"),
            "not ours",
            "the foreign file must not be truncated"
        );
        assert!(
            // Not a `review-request-` task: advances the number but not the sequence.
            out.starts_with("created TASK-0002 review-request-2026-08-20-1 (2 subtasks)\n"),
            "got: {out}"
        );
        assert!(
            !tasks_dir.join("task-0001 - review-request-2026-08-20-1.md").exists(),
            "the abandoned attempt's main task must be rolled back"
        );
        assert!(
            !tasks_dir
                .join("task-0001.01 - REVIEW-Run-skill-code-review-rust-against-ops-core.md")
                .exists(),
            "the abandoned attempt's first subtask must be rolled back"
        );
    }

    /// Driven at this level because the interleaving that yields such a plan cannot
    /// be forced through the public entry point; only the re-check catches it.
    #[test]
    fn write_task_set_rejects_a_claim_another_number_already_holds() {
        let dir = scratch_backlog();
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        let foreign = tasks_dir.join("task-0009 - review-request-2026-08-20-1.md");
        std::fs::write(&foreign, "another run").expect("foreign file");

        let targets: ReviewTargets = serde_json::from_value(sample_payload()).expect("payload");
        let plan = TaskPlan {
            main_number: 1,
            main_id: "TASK-0001".to_string(),
            main_title: "review-request-2026-08-20-1".to_string(),
            main_description: String::new(),
            scheme: &SKILL_REVIEW,
            subtasks: vec![PlannedSubtask {
                index: 1,
                id: "TASK-0001.01".to_string(),
                title: "REVIEW: Run skill code-review-rust against ops-core".to_string(),
                description: String::new(),
                path: &targets.targets[0].path,
            }],
        };

        let committed = write_task_set(dir.path(), &plan, &fixed_stamp()).expect("no io error");
        assert!(!committed, "a title another main number already claims must be rejected");
        assert_eq!(
            std::fs::read_dir(&tasks_dir).expect("tasks dir").count(),
            1,
            "the rejected attempt must roll back, leaving only the foreign file"
        );
        assert_eq!(
            std::fs::read_to_string(&foreign).expect("foreign"),
            "another run",
            "the foreign file must be untouched"
        );
    }

    /// Unknown keys fail at decode time, at the top level and inside a target.
    #[test]
    fn unknown_payload_keys_are_rejected_at_decode_time() {
        let dir = scratch_backlog();

        let drifted = serde_json::json!({
            "skill": "code-review-rust",
            "target": [
                { "name": "ops-core", "path": "crates/core" }
            ]
        });
        let (_out, result) = run(&dir, &registry_with(drifted), RunMode::DryRun);
        let err = result.expect_err("a renamed key must fail the run");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("target"),
            "the error must name the unexpected key; got: {rendered}"
        );

        let unknown_inner = serde_json::json!({
            "skill": "code-review-rust",
            "targets": [
                { "name": "ops-core", "path": "crates/core", "extra": 1 }
            ]
        });
        let (_out, result) = run(&dir, &registry_with(unknown_inner), RunMode::DryRun);
        let err = result.expect_err("an unknown key inside a target must fail the run");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("extra"),
            "the error must name the unexpected key; got: {rendered}"
        );
    }

    /// A failing write rolls the whole set back. The name at the validator's
    /// length bound makes the second subtask's filename 260 bytes, past the
    /// 255-byte component limit, so it fails after two files are on disk.
    #[test]
    fn failed_write_rolls_back_the_whole_set_and_reports_nothing() {
        let dir = scratch_backlog();
        let registry = registry_with(serde_json::json!({
            "skill": "code-review-rust",
            "targets": [
                { "name": "ops-core", "path": "crates/core" },
                { "name": "x".repeat(MAX_NAME_CHARS), "path": "crates/too-long" }
            ]
        }));
        let (out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("the oversized filename must fail the run");
        assert!(
            format!("{err:#}").contains("task-0001.02 - "),
            "error must name the file it could not create, got: {err:#}"
        );

        assert_eq!(out, "", "a rolled-back run must report no created tasks");
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        assert_eq!(
            std::fs::read_dir(&tasks_dir).expect("tasks dir").count(),
            0,
            "every staged task file must be removed, staging files included"
        );
    }

    /// A concurrent scan never sees a task file empty or half-written.
    #[test]
    fn concurrent_scans_never_see_a_partial_task_file() {
        const RUNS: usize = 6;
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let store =
            ops_backlog::store::Store::open(&dir.path().join(".backlog")).expect("open store");
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            let scanner = scope.spawn(|| {
                let mut scans = 0usize;
                while !done.load(std::sync::atomic::Ordering::Acquire) {
                    store.scan_tasks().expect("every visible task file parses");
                    scans = scans.saturating_add(1);
                }
                scans
            });
            for _ in 0..RUNS {
                let (_out, result) = run(&dir, &registry, RunMode::Write);
                result.expect("run must succeed");
            }
            done.store(true, std::sync::atomic::Ordering::Release);
            assert!(scanner.join().expect("scanner must not panic") > 0);
        });
        assert_eq!(store.scan_tasks().expect("scan").len(), RUNS * 3);
    }

    /// A run serialises with an `ops backlog` writer holding the allocation lock.
    #[test]
    fn a_run_waits_for_a_lock_holding_writer_and_takes_a_distinct_number() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let store =
            ops_backlog::store::Store::open(&dir.path().join(".backlog")).expect("open store");
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        let (locked_tx, locked_rx) = std::sync::mpsc::channel();
        let out = std::thread::scope(|scope| {
            scope.spawn(|| {
                // `ops backlog task create`'s critical section, paused between scan and
                // publish so an unlocked allocator would scan the same number.
                let _lock = store.lock_allocation().expect("lock");
                let number = store.next_task_number().expect("scan");
                locked_tx.send(number).expect("signal");
                std::thread::sleep(std::time::Duration::from_millis(200));
                std::fs::write(
                    tasks_dir.join(format!("task-{number:04} - cli-task.md")),
                    format!(
                        "---\nid: TASK-{number:04}\ntitle: 'cli'\nstatus: To Do\nassignee: []\n\
                         created_date: '2026-08-20 19:02'\nlabels: []\ndependencies: []\n---\n"
                    ),
                )
                .expect("publish");
            });
            let cli_number = locked_rx.recv().expect("writer holds the lock");
            let (out, result) = run(&dir, &registry, RunMode::Write);
            result.expect("run must succeed");
            (cli_number, out)
        });
        let (cli_number, out) = out;
        assert!(
            out.starts_with(&format!("created TASK-{:04} ", cli_number + 1)),
            "the run must allocate past the lock holder's TASK-{cli_number:04}, got: {out}"
        );
    }

    /// Concurrent runs each get their own number and complete set of files.
    #[test]
    fn concurrent_runs_allocate_disjoint_task_sets() {
        const RUNS: usize = 8;

        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let outputs: Vec<String> = std::thread::scope(|scope| {
            // The collect is load-bearing: spawn all RUNS threads before
            // joining any, or the runs serialise and stop racing.
            #[allow(clippy::needless_collect)]
            let handles: Vec<_> = (0..RUNS)
                .map(|_| {
                    scope.spawn(|| {
                        let (out, result) = run(&dir, &registry, RunMode::Write);
                        result.expect("concurrent run must succeed");
                        out
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("thread must not panic"))
                .collect()
        });

        /// `created TASK-<n> <title> (<k> subtasks)` → its `field`th word.
        fn reported(out: &str, field: usize) -> &str {
            out.split_whitespace().nth(field).expect("report names the id and title")
        }

        // Every run reported a distinct main id...
        let mut main_ids: Vec<&str> = outputs.iter().map(|out| reported(out, 1)).collect();
        main_ids.sort_unstable();
        main_ids.dedup();
        assert_eq!(main_ids.len(), RUNS, "main ids must be unique across runs");

        // ...and a distinct title. The interleaving itself is driven by
        // `write_task_set_rejects_a_claim_another_number_already_holds`.
        let mut titles: Vec<&str> = outputs.iter().map(|out| reported(out, 2)).collect();
        titles.sort_unstable();
        titles.dedup();
        assert_eq!(
            titles.len(),
            RUNS,
            "review-request titles must be unique across runs, got: {outputs:?}"
        );

        // ...and every reported file is on disk, complete and unmangled.
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        assert_eq!(
            std::fs::read_dir(&tasks_dir).expect("tasks dir").count(),
            RUNS * 3,
            "each run must leave exactly one main task plus two subtasks"
        );
        for main_id in main_ids {
            let number = main_id.strip_prefix("TASK-").expect("zero-padded main id").to_string();
            let main = std::fs::read_dir(&tasks_dir)
                .expect("tasks dir")
                .flatten()
                .map(|entry| entry.file_name().into_string().expect("utf8 name"))
                .filter(|name| name.starts_with(&format!("task-{number} ")))
                .count();
            assert_eq!(main, 1, "exactly one main task file for {main_id}");
            let subtasks = std::fs::read_dir(&tasks_dir)
                .expect("tasks dir")
                .flatten()
                .map(|entry| entry.file_name().into_string().expect("utf8 name"))
                .filter(|name| name.starts_with(&format!("task-{number}.")))
                .count();
            assert_eq!(subtasks, 2, "both subtask files present for {main_id}");
        }
    }

    #[test]
    fn dry_run_after_real_run_previews_next_allocation() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let (_out, result) = run(&dir, &registry, RunMode::Write);
        result.expect("real run");
        let (out, result) = run(&dir, &registry, RunMode::DryRun);
        result.expect("dry run");
        assert!(
            out.starts_with("would create TASK-0002 review-request-2026-08-20-2 (2 subtasks)\n"),
            "got: {out}"
        );
    }

    /// Driven through the real `UtcStamp` path, not a stubbed error.
    #[test]
    fn unreadable_clock_aborts_the_run_and_writes_nothing() {
        for mode in [RunMode::Write, RunMode::DryRun] {
            let dir = scratch_backlog();
            let registry = registry_with(sample_payload());
            let mut out = Vec::new();
            let pre_epoch = std::time::UNIX_EPOCH
                .checked_sub(std::time::Duration::from_secs(1))
                .expect("a pre-epoch SystemTime must be constructible");
            let result =
                run_create_review_tasks_with_clock(&registry, dir.path(), &mut out, mode, || {
                    UtcStamp::at(pre_epoch)
                });
            let err = result.expect_err("a pre-epoch clock must fail the run");
            let rendered = format!("{err:#}");
            assert!(
                rendered.contains("system clock reads before 1970-01-01"),
                "error must name the clock in {mode:?}, got: {rendered}"
            );
            assert!(out.is_empty(), "a failed clock read must report nothing");
            assert_eq!(
                std::fs::read_dir(dir.path().join(".backlog").join("tasks"))
                    .expect("tasks dir")
                    .count(),
                0,
                "no task file may be created in {mode:?}"
            );
        }
    }

    #[test]
    fn public_entry_point_writes_a_set_dated_by_the_host_clock() {
        let dir = scratch_backlog();
        let registry = registry_with(sample_payload());
        let mut out = Vec::new();
        run_create_review_tasks(&registry, dir.path(), &mut out, RunMode::Write)
            .expect("run must succeed");
        let report = String::from_utf8(out).expect("utf8");
        assert!(report.starts_with("created TASK-0001 review-request-"), "got: {report}");
        let names: Vec<String> = std::fs::read_dir(dir.path().join(".backlog").join("tasks"))
            .expect("tasks dir")
            .flatten()
            .map(|entry| entry.file_name().into_string().expect("utf8 name"))
            .collect();
        assert_eq!(names.len(), 3, "one main task plus two subtasks, got: {names:?}");
        assert!(
            names.iter().any(|name| name.starts_with("task-0001 - review-request-")),
            "got: {names:?}"
        );
    }

    /// Both maxima at `u32::MAX` saturate every attempt onto the squatter's filename.
    #[test]
    fn allocation_gives_up_after_max_attempts_and_rolls_back() {
        const SQUATTER: &str = "task-4294967295 - review-request-2026-08-20-4294967295.md";

        let dir = scratch_backlog();
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        std::fs::write(tasks_dir.join(SQUATTER), "another run").expect("squatter file");

        let registry = registry_with(sample_payload());
        let (out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("every attempt must lose the race");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains(&format!(
                "gave up allocating a free review-request id after {MAX_ALLOCATION_ATTEMPTS} attempts"
            )),
            "error must name the attempt count, got: {rendered}"
        );
        assert!(
            rendered.contains(&tasks_dir.display().to_string()),
            "error must name the tasks directory, got: {rendered}"
        );
        assert_eq!(out, "", "a run that never committed must report nothing");
        assert_eq!(
            std::fs::read_dir(&tasks_dir).expect("tasks dir").count(),
            1,
            "nothing from the final abandoned attempt may survive"
        );
        assert_eq!(
            std::fs::read_to_string(tasks_dir.join(SQUATTER)).expect("squatter"),
            "another run",
            "the foreign file must be untouched"
        );
    }

    #[test]
    fn control_characters_in_the_payload_are_rejected() {
        let dir = scratch_backlog();
        let registry = registry_with(serde_json::json!({
            "skill": "code-review-rust",
            "targets": [{ "name": "ops\ncore", "path": "crates/core" }]
        }));
        let (out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("a newline in a target name must fail the run");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("targets[1].name contains the control character"),
            "error must name the offending field, got: {rendered}"
        );
        assert!(
            !rendered.contains('\n'),
            "the offending value must be escaped, not echoed raw: {rendered}"
        );
        assert_eq!(out, "", "a rejected payload must report nothing");
        assert_eq!(
            std::fs::read_dir(dir.path().join(".backlog").join("tasks"))
                .expect("tasks dir")
                .count(),
            0,
            "no task file may be created"
        );
    }

    /// Format characters pass `char::is_control` but reorder or hide text.
    #[test]
    fn format_characters_in_the_payload_are_rejected() {
        // RIGHT-TO-LEFT OVERRIDE, an isolate, ZERO WIDTH SPACE, BOM.
        for hostile in ['\u{202E}', '\u{2066}', '\u{200B}', '\u{FEFF}'] {
            let dir = scratch_backlog();
            let registry = registry_with(serde_json::json!({
                "skill": "code-review-rust",
                "targets": [{ "name": format!("ops{hostile}core"), "path": "crates/core" }]
            }));
            let (out, result) = run(&dir, &registry, RunMode::Write);
            let err = result.expect_err("a format character in a target name must fail the run");
            let rendered = format!("{err:#}");
            assert!(
                rendered.contains("targets[1].name contains the format character"),
                "error must name the offending field, got: {rendered}"
            );
            assert!(
                !rendered.contains(hostile),
                "the offending value must be escaped, not echoed raw: {rendered:?}"
            );
            assert_eq!(out, "", "a rejected payload must report nothing");
            assert_eq!(
                std::fs::read_dir(dir.path().join(".backlog").join("tasks"))
                    .expect("tasks dir")
                    .count(),
                0,
                "no task file may be created"
            );
        }
    }

    #[test]
    fn separator_characters_in_the_payload_are_rejected() {
        // LINE SEPARATOR, PARAGRAPH SEPARATOR.
        for hostile in ['\u{2028}', '\u{2029}'] {
            let dir = scratch_backlog();
            let registry = registry_with(serde_json::json!({
                "skill": "code-review-rust",
                "targets": [{ "name": format!("ops{hostile}core"), "path": "crates/core" }]
            }));
            let (out, result) = run(&dir, &registry, RunMode::Write);
            let err = result.expect_err("a separator in a target name must fail the run");
            let rendered = format!("{err:#}");
            assert!(
                rendered.contains("targets[1].name contains the separator character"),
                "error must name the offending field, got: {rendered}"
            );
            assert!(
                !rendered.contains(hostile),
                "the offending value must be escaped, not echoed raw: {rendered:?}"
            );
            assert_eq!(out, "", "a rejected payload must report nothing");
            assert_eq!(
                std::fs::read_dir(dir.path().join(".backlog").join("tasks"))
                    .expect("tasks dir")
                    .count(),
                0,
                "no task file may be created"
            );
        }
    }

    /// The other two boundary rules the payload validator enforces.
    #[test]
    fn empty_and_oversized_payload_fields_are_rejected() {
        let dir = scratch_backlog();
        let registry = registry_with(serde_json::json!({
            "skill": "",
            "targets": [{ "name": "ops-core", "path": "crates/core" }]
        }));
        let (_out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("an empty skill must fail the run");
        assert!(format!("{err:#}").contains("skill is empty"), "got: {err:#}");

        let registry = registry_with(serde_json::json!({
            "skill": "code-review-rust",
            "targets": [{ "name": "x".repeat(MAX_NAME_CHARS + 1), "path": "crates/core" }]
        }));
        let (_out, result) = run(&dir, &registry, RunMode::Write);
        let err = result.expect_err("an over-long target name must fail the run");
        assert!(format!("{err:#}").contains("over the 200-character bound"), "got: {err:#}");
    }
}
