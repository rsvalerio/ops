use super::*;
use ops_about::units::PROJECT_UNITS_PROVIDER;
use ops_core::project_identity::ProjectUnit;
use ops_extension::{Context, DataProvider, DataProviderError};

use crate::DATA_PROVIDER_NAME;

struct Fixed(&'static str, serde_json::Value);

impl DataProvider for Fixed {
    fn name(&self) -> &'static str {
        self.0
    }

    fn provide(&self, _ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        Ok(self.1.clone())
    }
}

fn registry_with(name: &'static str, payload: serde_json::Value) -> DataRegistry {
    let mut registry = DataRegistry::new();
    let _ = registry.register(name, Box::new(Fixed(name, payload)));
    registry
}

fn review_registry() -> DataRegistry {
    registry_with(
        DATA_PROVIDER_NAME,
        serde_json::json!({
            "skill": "code-review-rust",
            "targets": [
                { "name": "ops-core", "path": "crates/core" },
                { "name": "ops-cli", "path": "crates/cli" }
            ]
        }),
    )
}

fn units_registry(units: &[(&str, &str)]) -> DataRegistry {
    let units: Vec<ProjectUnit> =
        units.iter().map(|(name, path)| ProjectUnit::new(*name, *path)).collect();
    registry_with(PROJECT_UNITS_PROVIDER, serde_json::to_value(units).expect("units serialize"))
}

/// A project with a stable name, an empty backlog and every fixture component.
fn scratch_project() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("shop");
    for path in [
        ".backlog/tasks",
        "crates/core",
        "crates/cli",
        "apps/web",
        "packages/utils",
        "tools/utils",
        "a",
    ] {
        std::fs::create_dir_all(root.join(path)).expect("project dir");
    }
    (dir, root)
}

fn stamp() -> UtcStamp {
    UtcStamp { date: "2026-08-20".to_string(), minutes: "19:02".to_string() }
}

fn skill(name: &str) -> SkillName {
    name.parse().expect("valid skill name")
}

fn run(root: &Path, registry: &DataRegistry, request: &SkillRequest<'_>) -> anyhow::Result<String> {
    let mut out = Vec::new();
    run_create_skill_tasks_at(registry, root, &mut out, request, &stamp())?;
    Ok(String::from_utf8(out)?)
}

const fn write_all(skill: &SkillName) -> SkillRequest<'_> {
    SkillRequest { skill, kind: None, only: &[], mode: RunMode::Write }
}

fn task_files(root: &Path) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = std::fs::read_dir(root.join(".backlog/tasks"))
        .expect("tasks dir")
        .map(|entry| {
            let entry = entry.expect("entry");
            let content = std::fs::read_to_string(entry.path()).expect("task file");
            (entry.file_name().to_string_lossy().into_owned(), content)
        })
        .collect();
    files.sort();
    files
}

#[test]
fn skill_names_accept_plugin_prefixes_and_a_leading_slash() {
    assert_eq!(skill("/simplify").as_str(), "simplify");
    assert_eq!(skill("dev:code-review-rust").as_str(), "dev:code-review-rust");
}

#[test]
fn skill_names_reject_anything_outside_the_charset() {
    let long = "a".repeat(MAX_SKILL_CHARS + 1);
    for name in ["", "/", "--", "a b", "a`b", "a/b", "../x", "a\nb", "a\u{202e}b", "é1", &long] {
        assert!(name.parse::<SkillName>().is_err(), "{name:?} must be rejected");
    }
}

#[test]
fn review_skills_default_to_review_and_others_to_edit() {
    for name in ["code-review", "code-review-rust", "dev:code-review-web"] {
        assert_eq!(skill(name).default_kind(), SkillKind::Review, "{name}");
    }
    for name in ["simplify", "dev:comment-cleanup", "security-review"] {
        assert_eq!(skill(name).default_kind(), SkillKind::Edit, "{name}");
    }
}

#[test]
fn edit_request_runs_one_component_at_a_time() {
    let (_dir, root) = scratch_project();
    let name = skill("/simplify");
    let out = run(&root, &review_registry(), &write_all(&name)).expect("run");
    assert_eq!(
        out,
        concat!(
            "created TASK-0001 skill-request-2026-08-20-1 (2 subtasks)\n",
            "created TASK-0001.01 SKILL: Run skill simplify against ops-core (crates/core)\n",
            "created TASK-0001.02 SKILL: Run skill simplify against ops-cli (crates/cli)\n",
            "list subtasks: ops backlog task list --parent TASK-0001\n",
        )
    );
    let files = task_files(&root);
    let [(_, main), (_, first), _] = files.as_slice() else {
        panic!("expected three task files, got {files:?}");
    };
    assert!(main.contains("**one at a time**"), "got: {main}");
    for needle in [
        "all of `crates/core`, not the current diff",
        "Do not edit anything outside `crates/core`",
        "`ops backlog task edit TASK-0001.01 -s Done",
    ] {
        assert!(first.contains(needle), "subtask must say {needle:?}; got: {first}");
    }
    for (file, content) in &files {
        assert!(!content.contains("code-review"), "{file} must not look like a review: {content}");
    }
}

/// `create-skill-tasks` replaces `create-review-tasks`, so both must file the same bytes.
#[test]
fn stack_review_skill_matches_create_review_tasks() {
    let (_old_dir, old_root) = scratch_project();
    let (_new_dir, new_root) = scratch_project();
    let registry = review_registry();
    let mut old_out = Vec::new();
    crate::run_create_review_tasks_at(&registry, &old_root, &mut old_out, RunMode::Write, &stamp())
        .expect("old command");
    let name = skill("code-review-rust");
    let new_out = run(&new_root, &registry, &write_all(&name)).expect("new command");

    assert_eq!(new_out.as_bytes(), old_out);
    assert_eq!(task_files(&new_root), task_files(&old_root));
}

#[test]
fn other_review_skills_are_told_how_to_file_findings() {
    let (_dir, root) = scratch_project();
    let name = skill("security-review");
    let request = SkillRequest { kind: Some(SkillKind::Review), ..write_all(&name) };
    let out = run(&root, &review_registry(), &request).expect("run");
    assert!(out.starts_with("created TASK-0001 review-request-2026-08-20-1"), "got: {out}");
    let files = task_files(&root);
    let (_, first) = files.get(1).expect("first subtask");
    for needle in [
        "`ops backlog task create",
        "-s Triage",
        "--parent TASK-0001.01 --plain",
        "Change no code",
        "`ops backlog task edit TASK-0001.01 -s Done",
    ] {
        assert!(first.contains(needle), "subtask must say {needle:?}; got: {first}");
    }
}

#[test]
fn explicit_kind_overrides_the_default() {
    let (_dir, root) = scratch_project();
    let name = skill("code-review-rust");
    let request = SkillRequest { kind: Some(SkillKind::Edit), ..write_all(&name) };
    let out = run(&root, &review_registry(), &request).expect("run");
    assert!(out.starts_with("created TASK-0001 skill-request-"), "got: {out}");
}

#[test]
fn project_units_serve_stacks_without_review_targets() {
    let (_dir, root) = scratch_project();
    let registry = units_registry(&[
        ("web", "apps/web"),
        ("utils", "packages/utils"),
        ("utils", "tools/utils"),
        ("web again", "./apps/web"),
        ("sibling", "../sibling"),
    ]);
    let name = skill("simplify");
    let request = SkillRequest { mode: RunMode::DryRun, ..write_all(&name) };
    let out = run(&root, &registry, &request).expect("run");
    assert_eq!(
        out,
        concat!(
            "would create TASK-0001 skill-request-2026-08-20-1 (3 subtasks)\n",
            "would create TASK-0001.01 SKILL: Run skill simplify against web (apps/web)\n",
            "would create TASK-0001.02 SKILL: Run skill simplify against ",
            "utils (packages/utils) (packages/utils)\n",
            "would create TASK-0001.03 SKILL: Run skill simplify against ",
            "utils (tools/utils) (tools/utils)\n",
            "list subtasks: ops backlog task list --parent TASK-0001\n",
        )
    );
    assert!(task_files(&root).is_empty(), "a dry run must write nothing");
}

#[test]
fn whole_project_is_the_fallback_component() {
    let empty_review = registry_with(
        DATA_PROVIDER_NAME,
        serde_json::json!({ "skill": "code-review-rust", "targets": [] }),
    );
    for registry in [DataRegistry::new(), units_registry(&[]), empty_review] {
        let (_dir, root) = scratch_project();
        let resolved = resolve_components(&registry, &root).expect("resolve");
        assert!(resolved.whole_project, "the guess must be reported");

        let name = skill("simplify");
        let out = run(&root, &registry, &write_all(&name)).expect("run");
        assert!(out.contains("Run skill simplify against shop (.)\n"), "got: {out}");
    }
}

#[test]
fn only_narrows_and_rejects_unknown_components() {
    let (_dir, root) = scratch_project();
    let name = skill("simplify");
    let keep = ["ops-cli".to_string()];
    let request = SkillRequest { only: &keep, ..write_all(&name) };
    let out = run(&root, &review_registry(), &request).expect("run");
    assert!(out.contains("(1 subtasks)") && out.contains("ops-cli"), "got: {out}");

    let unknown = ["nope".to_string()];
    let request = SkillRequest { only: &unknown, ..write_all(&name) };
    let err = run(&root, &review_registry(), &request).expect_err("must fail");
    assert!(err.to_string().contains("ops-core, ops-cli"), "got: {err:#}");
}

#[test]
fn unsafe_component_names_are_rejected() {
    let (_dir, root) = scratch_project();
    let name = skill("simplify");
    let err = run(&root, &units_registry(&[("a\u{1b}b", "a")]), &write_all(&name))
        .expect_err("must fail");
    assert!(format!("{err:#}").contains("control character"), "got: {err:#}");
    assert_eq!(task_files(&root).len(), 0, "a rejected run must write nothing");
}

fn delete(
    root: &Path,
    registry: &DataRegistry,
    request: &SkillRequest<'_>,
) -> anyhow::Result<String> {
    let mut out = Vec::new();
    run_delete_skill_tasks(registry, root, &mut out, request)?;
    Ok(String::from_utf8(out)?)
}

#[test]
fn delete_undoes_create_for_every_kind() {
    for (name, kind) in [
        ("simplify", None),
        ("code-review-rust", None),
        ("security-review", Some(SkillKind::Review)),
    ] {
        let (_dir, root) = scratch_project();
        let registry = review_registry();
        let name = skill(name);
        let request = SkillRequest { kind, ..write_all(&name) };
        run(&root, &registry, &request).expect("create");

        let preview = SkillRequest { mode: RunMode::DryRun, ..request };
        let out = delete(&root, &registry, &preview).expect("preview");
        assert!(out.starts_with("would delete TASK-0001 "), "got: {out}");
        assert_eq!(task_files(&root).len(), 3, "a dry run must delete nothing");

        let out = delete(&root, &registry, &request).expect("delete");
        assert!(out.starts_with("deleted TASK-0001 "), "got: {out}");
        assert!(out.contains("\ndeleted TASK-0001.02 "), "got: {out}");
        assert_eq!(task_files(&root).len(), 0);
    }
}

#[test]
fn delete_takes_only_the_newest_matching_request() {
    let (_dir, root) = scratch_project();
    let registry = review_registry();
    let (simplify, other) = (skill("simplify"), skill("comment-cleanup"));
    for name in [&simplify, &simplify, &other] {
        run(&root, &registry, &write_all(name)).expect("create");
    }
    let out = delete(&root, &registry, &write_all(&simplify)).expect("delete");
    assert!(out.starts_with("deleted TASK-0002 "), "got: {out}");
    let left = task_files(&root);
    assert_eq!(left.len(), 6);
    assert!(left.iter().all(|(file, _)| !file.starts_with("task-0002")), "got: {left:?}");
}

#[test]
fn delete_needs_the_parameters_used_to_create() {
    let (_dir, root) = scratch_project();
    let registry = review_registry();
    let (simplify, other) = (skill("simplify"), skill("comment-cleanup"));
    let request = write_all(&simplify);
    let err = delete(&root, &registry, &request).expect_err("nothing was created yet");
    assert!(err.to_string().contains("nothing was deleted"), "got: {err:#}");

    run(&root, &registry, &request).expect("create");
    let one = ["ops-cli".to_string()];
    for (mismatch, why) in [
        (write_all(&other), "pass the same --name"),
        (SkillRequest { kind: Some(SkillKind::Review), ..request }, "pass the same --name"),
        (SkillRequest { only: &one, ..request }, "other components"),
    ] {
        let err = delete(&root, &registry, &mismatch).expect_err("must not match");
        assert!(err.to_string().contains(why), "got: {err:#}");
    }
    assert_eq!(task_files(&root).len(), 3);
}

#[test]
fn delete_refuses_a_request_that_was_used() {
    let name = skill("simplify");
    let registry = review_registry();
    let subtask = "task-0001.01 - SKILL-Run-skill-simplify-against-ops-core.md";

    let (_dir, root) = scratch_project();
    run(&root, &registry, &write_all(&name)).expect("create");
    let path = root.join(".backlog/tasks").join(subtask);
    let content = std::fs::read_to_string(&path).expect("subtask");
    std::fs::write(&path, content.replace("status: To Do", "status: Done")).expect("edit");
    let err = delete(&root, &registry, &write_all(&name)).expect_err("edited");
    assert!(err.to_string().contains("TASK-0001.01 changed"), "got: {err:#}");
    assert_eq!(task_files(&root).len(), 3);

    let (_dir, root) = scratch_project();
    run(&root, &registry, &write_all(&name)).expect("create");
    std::fs::write(
        root.join(".backlog/tasks/task-0002 - finding.md"),
        "---\nid: TASK-0002\ntitle: finding\nstatus: Triage\n\
         created_date: '2026-08-20 19:03'\nparent_task_id: 'TASK-0001.01'\n---\n",
    )
    .expect("finding");
    let err = delete(&root, &registry, &write_all(&name)).expect_err("referenced");
    assert!(err.to_string().contains("TASK-0002 refers to it"), "got: {err:#}");
    assert_eq!(task_files(&root).len(), 4);
}

/// Undo must never fall through to an older request the user did not mean.
#[test]
fn delete_never_falls_back_to_an_older_request() {
    let name = skill("simplify");
    let registry = review_registry();
    let newest_sub = "task-0002.01 - SKILL-Run-skill-simplify-against-ops-core.md";
    let newest_main = "task-0002 - skill-request-2026-08-20-2.md";
    let change = |root: &Path, case: &str| {
        let tasks = root.join(".backlog/tasks");
        match case {
            "renamed" => {
                let content = std::fs::read_to_string(tasks.join(newest_sub)).expect("subtask");
                let content = content.replace("SKILL: Run skill simplify against", "mine:");
                std::fs::write(tasks.join(newest_sub), content).expect("rename");
            }
            "main renamed" => {
                let content = std::fs::read_to_string(tasks.join(newest_main)).expect("main");
                let content = content.replace("title: 'skill-request-2026-08-20-2'", "title: mine");
                std::fs::write(tasks.join(newest_main), content).expect("rename");
            }
            "partial" => std::fs::remove_file(tasks.join(newest_sub)).expect("remove"),
            _ => {
                let completed = root.join(".backlog/completed");
                std::fs::create_dir_all(&completed).expect("completed dir");
                std::fs::rename(tasks.join(newest_main), completed.join(newest_main))
                    .expect("move");
            }
        }
    };
    for case in ["renamed", "main renamed", "partial", "completed"] {
        let (_dir, root) = scratch_project();
        for _ in 0..2 {
            run(&root, &registry, &write_all(&name)).expect("create");
        }
        change(&root, case);
        let before = task_files(&root);
        let err = delete(&root, &registry, &write_all(&name)).expect_err(case);
        assert!(err.to_string().contains("TASK-0002"), "{case}: got {err:#}");
        assert_eq!(task_files(&root), before, "{case}: nothing may be deleted");
    }
}

#[test]
fn dry_run_needs_no_tasks_tree() {
    let dir = tempfile::tempdir().expect("tempdir");
    let name = skill("simplify");
    let request = SkillRequest { mode: RunMode::DryRun, ..write_all(&name) };
    let out = run(dir.path(), &DataRegistry::new(), &request).expect("preview");
    assert!(out.starts_with("would create TASK-0001 "), "got: {out}");
    assert!(!dir.path().join(".backlog").exists(), "a preview must create nothing");
}

#[test]
fn components_without_a_directory_are_rejected() {
    let (_dir, root) = scratch_project();
    let name = skill("simplify");
    let registry = units_registry(&[("api", "api"), ("web", "apps/web")]);
    let err = run(&root, &registry, &write_all(&name)).expect_err("api has no directory");
    assert!(err.to_string().contains("run this from the project root"), "got: {err:#}");
    assert_eq!(task_files(&root).len(), 0);

    let only = ["web".to_string()];
    let request = SkillRequest { only: &only, ..write_all(&name) };
    run(&root, &registry, &request).expect("a component left out is not checked");
}

#[cfg(unix)]
#[test]
fn symlinks_out_of_the_project_are_not_followed() {
    let (dir, root) = scratch_project();
    let name = skill("simplify");
    let outside = dir.path().join("outside");
    std::fs::create_dir_all(outside.join("tasks")).expect("outside dir");
    std::os::unix::fs::symlink(&outside, root.join("linked")).expect("symlink");
    let err = run(&root, &units_registry(&[("linked", "linked")]), &write_all(&name))
        .expect_err("component resolves outside");
    assert!(err.to_string().contains("outside the project"), "got: {err:#}");

    std::fs::remove_dir_all(root.join(".backlog")).expect("remove backlog");
    std::os::unix::fs::symlink(&outside, root.join(".backlog")).expect("symlink");
    let err = delete(&root, &review_registry(), &write_all(&name)).expect_err("external backlog");
    assert!(err.to_string().contains("outside the project"), "got: {err:#}");
}

#[test]
fn component_names_may_contain_commas() {
    let (_dir, root) = scratch_project();
    let name = skill("simplify");
    let registry = units_registry(&[
        ("Web, public", "apps/web"),
        ("core", "crates/core"),
        ("cli", "crates/cli"),
    ]);
    let only = ["Web, public".to_string(), "core,cli".to_string()];
    let request = SkillRequest { only: &only, mode: RunMode::DryRun, ..write_all(&name) };
    let out = run(&root, &registry, &request).expect("run");
    assert!(out.contains("(3 subtasks)"), "got: {out}");
}

#[test]
fn delete_ignores_other_requests_that_mention_the_skill_in_notes() {
    let (_dir, root) = scratch_project();
    let registry = review_registry();
    let (simplify, other) = (skill("simplify"), skill("comment-cleanup"));
    run(&root, &registry, &write_all(&simplify)).expect("create simplify");
    run(&root, &registry, &write_all(&other)).expect("create other");
    let path = root.join(".backlog/tasks/task-0002 - skill-request-2026-08-20-2.md");
    let source = std::fs::read_to_string(&path).expect("main task");
    let mut doc = ops_backlog::model::TaskDoc::parse(&source).expect("parse");
    doc.body.append_notes("run the `simplify` skill first");
    std::fs::write(&path, doc.render()).expect("add notes");

    let out = delete(&root, &registry, &write_all(&simplify)).expect("delete");
    assert!(out.starts_with("deleted TASK-0001 "), "got: {out}");
}
