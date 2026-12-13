//! `wave`: the code-review wave convention as first-class commands.
//!
//! | Concept | Representation |
//! |---|---|
//! | a wave | task carrying the marker label (`code-review-wave`) |
//! | wave → members | the wave's `dependencies:` list |
//! | member → wave | the member's `parent_task_id` |
//!
//! `list` and `members` also read the legacy assignee shape, so a
//! half-migrated tree still answers correctly.

use std::io::Write;

use anyhow::Context as _;

use crate::clock::UtcStamp;
use crate::config::BacklogConfig;
use crate::model::TaskDoc;
use crate::render;
use crate::store::{same_task_id, task_id_key, Store, TaskEntry};

/// The label (and, before migration, the assignee) that marks a wave parent.
pub const DEFAULT_WAVE_MARKER: &str = "code-review-wave";

/// Filters for `wave list`.
#[derive(Debug, Clone)]
pub struct WaveListOptions {
    pub marker: String,
    /// Statuses to keep (case-insensitive); empty = all.
    pub statuses: Vec<String>,
    pub json: bool,
}

/// Arguments of `wave members`.
#[derive(Debug, Clone)]
pub struct WaveMembersOptions {
    pub wave_id: String,
    pub json: bool,
}

/// Arguments of `wave migrate`.
#[derive(Debug, Clone)]
pub struct WaveMigrateOptions {
    pub marker: String,
    /// Report what would change without writing anything.
    pub dry_run: bool,
}

/// List wave parents, grouped by status like `task list`.
///
/// Waves in the terminal status collapse to a one-line total in the plain
/// listing, since finished waves pile up and bury open work.
///
/// # Errors
///
/// A task file in `tasks/` does not parse, or writing `out` failed.
pub fn run_wave_list<W: Write>(
    store: &Store,
    cfg: &BacklogConfig,
    opts: &WaveListOptions,
    out: &mut W,
) -> anyhow::Result<()> {
    let entries = store.scan_tasks()?;
    let waves: Vec<TaskEntry> = entries
        .into_iter()
        .filter(|entry| is_wave(entry, &opts.marker))
        .filter(|entry| {
            opts.statuses.is_empty()
                || opts
                    .statuses
                    .iter()
                    .any(|wanted| wanted.eq_ignore_ascii_case(&entry.doc.frontmatter.status))
        })
        .collect();
    if opts.json {
        return render::list_json(out, &waves, &cfg.statuses).context("writing wave list JSON");
    }
    // An explicit filter for the terminal status lists those rows after all.
    let terminal = super::cleanup::terminal_status(&cfg.statuses)
        .filter(|t| !opts.statuses.iter().any(|wanted| wanted.eq_ignore_ascii_case(t)));
    let (done, open): (Vec<TaskEntry>, Vec<TaskEntry>) = match terminal {
        Some(terminal) => waves
            .into_iter()
            .partition(|entry| entry.doc.frontmatter.status.eq_ignore_ascii_case(terminal)),
        None => (Vec::new(), waves),
    };
    render::list_plain(out, &open, &cfg.statuses).context("writing wave list")?;
    if let Some(terminal) = terminal.filter(|_| !done.is_empty()) {
        writeln!(
            out,
            "{terminal}: {} waves, hidden (pass --status {terminal} to list them)",
            done.len()
        )
        .context("printing the done-waves total")?;
    }
    Ok(())
}

/// List one wave's members.
///
/// Members are the union of its `dependencies:`, tasks whose `parent_task_id`
/// names it, and tasks still carrying its id as assignee. Any one link alone under-reports on a partly written or unmigrated wave.
///
/// # Errors
///
/// The wave id resolves to nothing, a directory cannot be read, a task file
/// does not parse, or writing `out` failed.
pub fn run_wave_members<W: Write>(
    store: &Store,
    cfg: &BacklogConfig,
    opts: &WaveMembersOptions,
    out: &mut W,
) -> anyhow::Result<()> {
    let wave = store
        .find(&opts.wave_id)?
        .ok_or_else(|| anyhow::anyhow!("task {} not found", opts.wave_id))?;

    let entries = store.scan_tasks()?;
    let deps = &wave.doc.frontmatter.dependencies;
    let missing: Vec<String> = deps
        .iter()
        .filter(|dep| !entries.iter().any(|e| same_task_id(&e.doc.frontmatter.id, dep)))
        .cloned()
        .collect();
    let members: Vec<TaskEntry> =
        entries.into_iter().filter(|entry| is_member(entry, &wave.doc)).collect();

    if opts.json {
        render::list_json(out, &members, &cfg.statuses).context("writing wave member JSON")?;
    } else {
        render::list_plain(out, &members, &cfg.statuses).context("writing wave members")?;
        if !missing.is_empty() {
            writeln!(out, "Missing dependencies: {}", missing.join(", "))
                .context("printing the missing-dependency line")?;
        }
    }
    Ok(())
}

/// Is `entry` a member of `wave` through any of the three links?
pub(crate) fn is_member(entry: &TaskEntry, wave: &TaskDoc) -> bool {
    let fm = &entry.doc.frontmatter;
    let wave_id = &wave.frontmatter.id;
    let is_dependency = wave.frontmatter.dependencies.iter().any(|dep| same_task_id(dep, &fm.id));
    let links_here =
        fm.extra_scalar("parent_task_id").is_some_and(|parent| same_task_id(parent, wave_id));
    let assigned_here = assigned_to_task(&entry.doc, wave_id);
    is_dependency || links_here || assigned_here
}

/// Arguments of `wave overlap`.
#[derive(Debug, Clone)]
pub struct WaveOverlapOptions {
    /// Waves to report on; empty = every open wave.
    pub wave_ids: Vec<String>,
    pub marker: String,
    pub json: bool,
}

/// Report each wave's file scope, the paths it shares with every other open
/// wave, and a suggested merge order.
///
/// The least-overlapping wave goes first so the waves most likely to conflict
/// land last, onto a base that already carries their neighbours.
///
/// # Errors
///
/// A named wave id resolves to no task in `tasks/`, a task file does not
/// parse, or writing `out` failed.
pub fn run_wave_overlap<W: Write>(
    store: &Store,
    cfg: &BacklogConfig,
    opts: &WaveOverlapOptions,
    out: &mut W,
) -> anyhow::Result<()> {
    let entries = store.scan_tasks()?;
    let terminal = super::cleanup::terminal_status(&cfg.statuses);
    let (selected, compared) = select_waves(&entries, &opts.wave_ids, &opts.marker, terminal)?;
    let rows = overlap_rows(&entries, &selected, &compared);
    if opts.json {
        render::wave_overlap_json(out, &rows).context("writing wave overlap JSON")
    } else {
        render::wave_overlap_plain(out, &rows).context("writing wave overlap")
    }
}

/// The waves to report and the waves they are compared against: every named
/// wave whatever its status, plus every open wave.
fn select_waves<'a>(
    entries: &'a [TaskEntry],
    wave_ids: &[String],
    marker: &str,
    terminal: Option<&str>,
) -> anyhow::Result<(Vec<&'a TaskEntry>, Vec<&'a TaskEntry>)> {
    let mut selected: Vec<&TaskEntry> = Vec::new();
    for id in wave_ids {
        let wave = entries
            .iter()
            .find(|e| same_task_id(&e.doc.frontmatter.id, id))
            .ok_or_else(|| anyhow::anyhow!("task {id} not found"))?;
        if !selected.iter().any(|w| std::ptr::eq(*w, wave)) {
            selected.push(wave);
        }
    }
    let open_waves =
        entries.iter().filter(|entry| is_wave(entry, marker) && is_open(entry, terminal));
    let mut compared: Vec<&TaskEntry> = selected.clone();
    for wave in open_waves {
        if !compared.iter().any(|w| std::ptr::eq(*w, wave)) {
            compared.push(wave);
        }
    }
    if wave_ids.is_empty() {
        selected.clone_from(&compared);
    }
    Ok((selected, compared))
}

/// One row per selected wave, ordered least-overlapping first, ties on the
/// numeric task id.
fn overlap_rows<'a>(
    entries: &'a [TaskEntry],
    selected: &[&'a TaskEntry],
    compared: &[&'a TaskEntry],
) -> Vec<render::WaveOverlapRow> {
    let scopes: Vec<(&TaskEntry, std::collections::BTreeSet<&str>)> =
        compared.iter().map(|wave| (*wave, file_scope(entries, &wave.doc))).collect();
    let mut rows: Vec<(usize, render::WaveOverlapRow)> = selected
        .iter()
        .map(|wave| {
            let own = scopes
                .iter()
                .find(|(w, _)| std::ptr::eq(*w, *wave))
                .map_or_default(|(_, scope)| scope.clone());
            let mut overlaps: Vec<(String, Vec<String>)> = scopes
                .iter()
                .filter(|(other, _)| !std::ptr::eq(*other, *wave))
                .filter_map(|(other, scope)| {
                    let shared: Vec<String> =
                        own.intersection(scope).map(|p| (*p).to_string()).collect();
                    (!shared.is_empty()).then(|| (other.doc.frontmatter.id.clone(), shared))
                })
                .collect();
            overlaps.sort_by(|a, b| id_order(&a.0, &b.0));
            let weight = overlaps.iter().map(|(_, shared)| shared.len()).sum();
            let fm = &wave.doc.frontmatter;
            (
                weight,
                render::WaveOverlapRow {
                    id: fm.id.clone(),
                    title: fm.title.clone(),
                    status: fm.status.clone(),
                    files: own.iter().map(|p| (*p).to_string()).collect(),
                    overlaps,
                },
            )
        })
        .collect();
    rows.sort_by(|(wa, a), (wb, b)| wa.cmp(wb).then_with(|| id_order(&a.id, &b.id)));
    rows.into_iter().map(|(_, row)| row).collect()
}

fn is_open(entry: &TaskEntry, terminal: Option<&str>) -> bool {
    terminal.is_none_or(|t| !entry.doc.frontmatter.status.eq_ignore_ascii_case(t))
}

/// The union of the wave parent's own `modified_files` and its members'. The
/// parent's list counts so a wave whose members list no files still has a scope.
fn file_scope<'a>(
    entries: &'a [TaskEntry],
    wave: &'a TaskDoc,
) -> std::collections::BTreeSet<&'a str> {
    entries
        .iter()
        .filter(|entry| is_member(entry, wave))
        .flat_map(|entry| entry.doc.frontmatter.modified_files.iter())
        .chain(wave.frontmatter.modified_files.iter())
        .map(|path| path.trim())
        .filter(|path| !path.is_empty())
        .collect()
}

/// Task ids in numeric order (999 before 1000, then subtask); ids without a
/// [`task_id_key`] sort last.
fn id_order(a: &str, b: &str) -> std::cmp::Ordering {
    fn key(id: &str) -> (Option<(u32, Option<u32>)>, String) {
        (task_id_key(id), id.to_ascii_lowercase())
    }
    // `None` sorts before `Some`; flip it so the odd ids go last.
    let (ka, kb) = (key(a), key(b));
    match (ka.0, kb.0) {
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        _ => ka.cmp(&kb),
    }
}

struct PendingWrite {
    path: std::path::PathBuf,
    doc: TaskDoc,
}

#[derive(PartialEq, Eq)]
struct WavePlan {
    id: String,
    title: String,
    add_label: bool,
    drop_assignee: bool,
    members: Vec<String>,
}

/// Move the marker from assignee onto the wave's labels and each member's
/// wave link into `parent_task_id`. Idempotent.
///
/// # Errors
///
/// A task file does not parse; a member already has a different
/// `parent_task_id`, names a missing wave, or is claimed by two waves (all
/// checked before any write); the clock, the answer or the lock is
/// unavailable; the plan changed under the lock; or a write failed (the
/// error names every path already written).
pub fn run_wave_migrate<W: Write>(
    store: &Store,
    opts: &WaveMigrateOptions,
    out: &mut W,
) -> anyhow::Result<()> {
    let stamp = UtcStamp::now()?;
    let mut input = std::io::stdin().lock();
    let result = migrate_with(store, opts, &stamp, &mut input, out);
    drop(input);
    result
}

/// [`run_wave_migrate`] with an explicit input stream and clock `stamp`.
fn migrate_with<W: Write>(
    store: &Store,
    opts: &WaveMigrateOptions,
    stamp: &UtcStamp,
    input: &mut dyn std::io::BufRead,
    out: &mut W,
) -> anyhow::Result<()> {
    let (plans, _) = scan_and_plan(store, &opts.marker)?;

    if plans.is_empty() {
        writeln!(out, "Nothing to migrate: no wave carries the assignee overload.")
            .context("printing the nothing-to-do notice")?;
        return Ok(());
    }

    let member_count: usize = plans.iter().map(|plan| plan.members.len()).sum();
    report_plan(&plans, out)?;
    if !migration_confirmed(&plans, member_count, opts, input, out)? {
        return Ok(());
    }

    // The plan was read unlocked so the prompt never blocks other writers;
    // re-plan under the lock and write only if it is still the confirmed plan.
    let _lock = store.lock_allocation()?;
    let (locked_plans, mut writes) = scan_and_plan(store, &opts.marker)?;
    anyhow::ensure!(
        locked_plans == plans,
        "the waves to migrate changed while confirming; nothing was written, rerun wave migrate"
    );
    let updated = format!("{} {}", stamp.date, stamp.minutes);
    write_migrations(&mut writes, &updated)?;
    writeln!(out, "Migrated {} waves and {member_count} members.", plans.len())
        .context("printing the migrated summary")?;
    Ok(())
}

fn scan_and_plan(
    store: &Store,
    marker: &str,
) -> anyhow::Result<(Vec<WavePlan>, Vec<PendingWrite>)> {
    let entries = store.scan_tasks()?;
    let wave_ids: Vec<String> = entries
        .iter()
        .filter(|entry| is_wave(entry, marker))
        .map(|entry| entry.doc.frontmatter.id.clone())
        .collect();

    // Preflight the whole tree first: a half-applied migration would split
    // membership across two conventions.
    preflight(&entries, &wave_ids, marker)?;
    Ok(plan_migration(&entries, &wave_ids, marker))
}

/// A dry run reports the plan and stops; a live run asks for confirmation
/// (default No).
fn migration_confirmed<W: Write>(
    plans: &[WavePlan],
    member_count: usize,
    opts: &WaveMigrateOptions,
    input: &mut dyn std::io::BufRead,
    out: &mut W,
) -> anyhow::Result<bool> {
    if opts.dry_run {
        writeln!(out, "Dry run: no files changed.").context("printing the dry-run notice")?;
        return Ok(false);
    }
    if !crate::cmd::confirm(
        &format!("Migrate {} waves / {member_count} members?", plans.len()),
        input,
        out,
    )? {
        writeln!(out, "Migration cancelled.").context("printing the cancellation notice")?;
        return Ok(false);
    }
    Ok(true)
}

/// Apply every queued write, stamping `updated_date`. Each file is swapped in
/// whole, so the first failure reports exactly which files already landed.
fn write_migrations(writes: &mut [PendingWrite], updated: &str) -> anyhow::Result<()> {
    let total = writes.len();
    let mut written: Vec<std::path::PathBuf> = Vec::new();
    for write in writes {
        write.doc.frontmatter.updated_date = Some(updated.to_string());
        let rendered = write.doc.render();
        if let Err(err) = crate::cmd::atomic_write(&write.path, &rendered) {
            return Err(err).with_context(|| {
                format!(
                    "migration stopped after {} of {total} writes; already written: {}",
                    written.len(),
                    already_written_summary(&written)
                )
            });
        }
        written.push(write.path.clone());
    }
    Ok(())
}

fn already_written_summary(written: &[std::path::PathBuf]) -> String {
    if written.is_empty() {
        "none".to_string()
    } else {
        written.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join(", ")
    }
}

/// Build every rewrite the migration would apply, without touching disk. A
/// wave with nothing left to change is left out, so a second run is a no-op.
fn plan_migration(
    entries: &[TaskEntry],
    wave_ids: &[String],
    marker: &str,
) -> (Vec<WavePlan>, Vec<PendingWrite>) {
    let mut plans: Vec<WavePlan> = Vec::new();
    let mut writes: Vec<PendingWrite> = Vec::new();
    for wave_id in wave_ids {
        let Some(wave) = entries.iter().find(|e| same_task_id(&e.doc.frontmatter.id, wave_id))
        else {
            continue;
        };
        let mut wave_doc = wave.doc.clone();
        let add_label = !has_label(&wave_doc, marker);
        let drop_assignee = has_assignee(&wave_doc, marker);
        if add_label {
            wave_doc.frontmatter.labels.push(marker.to_string());
        }
        if drop_assignee {
            retain_assignees_except(&mut wave_doc, marker);
        }

        let mut member_ids: Vec<String> = Vec::new();
        for entry in entries.iter().filter(|e| assigned_to_task(&e.doc, wave_id)) {
            let member_id = &entry.doc.frontmatter.id;
            let mut member_doc = entry.doc.clone();
            member_doc.frontmatter.set_extra_scalar("parent_task_id", wave_id);
            member_doc.frontmatter.assignees.retain(|assignee| !same_task_id(assignee, wave_id));
            // A member found only through the assignee must join the dependency list,
            // or it would vanish from `wave members` once the assignee goes.
            let deps = &mut wave_doc.frontmatter.dependencies;
            if !deps.iter().any(|dep| same_task_id(dep, member_id)) {
                deps.push(member_id.clone());
            }
            member_ids.push(member_id.clone());
            writes.push(PendingWrite { path: entry.path.clone(), doc: member_doc });
        }

        if !add_label && !drop_assignee && member_ids.is_empty() {
            continue;
        }
        plans.push(WavePlan {
            id: wave_doc.frontmatter.id.clone(),
            title: wave_doc.frontmatter.title.clone(),
            add_label,
            drop_assignee,
            members: member_ids,
        });
        writes.push(PendingWrite { path: wave.path.clone(), doc: wave_doc });
    }
    (plans, writes)
}

fn report_plan<W: Write>(plans: &[WavePlan], out: &mut W) -> anyhow::Result<()> {
    writeln!(out, "Found {} waves to migrate:", plans.len()).context("printing the wave count")?;
    for plan in plans {
        let mut changes: Vec<String> = Vec::new();
        if plan.add_label {
            changes.push("+label".to_string());
        }
        if plan.drop_assignee {
            changes.push("-assignee".to_string());
        }
        changes.push(format!("{} members", plan.members.len()));
        writeln!(out, "  - {}: {} ({})", plan.id, plan.title, changes.join(", "))
            .context("printing a wave row")?;
    }
    Ok(())
}

/// Abort before any write when a member cannot be relinked safely.
fn preflight(entries: &[TaskEntry], wave_ids: &[String], marker: &str) -> anyhow::Result<()> {
    for entry in entries {
        let fm = &entry.doc.frontmatter;
        let mut claimed_by: Vec<&String> = Vec::new();
        for assignee in &fm.assignees {
            if assignee.eq_ignore_ascii_case(marker) || !looks_like_task_id(assignee) {
                continue;
            }
            let Some(wave_id) = wave_ids.iter().find(|id| same_task_id(id, assignee)) else {
                anyhow::bail!(
                    "{} is assigned to {assignee}, which is not a wave in this tree — \
                     fix that assignee by hand, then re-run",
                    fm.id
                );
            };
            if let Some(parent) = fm.extra_scalar("parent_task_id") {
                if !same_task_id(parent, wave_id) {
                    anyhow::bail!(
                        "{} is assigned to wave {wave_id} but already has parent_task_id {parent} \
                         — resolve the conflict by hand, then re-run",
                        fm.id
                    );
                }
            }
            claimed_by.push(wave_id);
        }
        // `parent_task_id` holds one wave; planning two claims would queue two
        // writes to the same file and the later would win.
        if claimed_by.len() > 1 {
            anyhow::bail!(
                "{} is assigned to {} waves ({}) — a member can belong to one wave, so \
                 drop the assignees that no longer apply, then re-run",
                fm.id,
                claimed_by.len(),
                claimed_by.iter().map(|id| id.as_str()).collect::<Vec<_>>().join(", ")
            );
        }
    }
    Ok(())
}

/// Does this look like a task id rather than a person?
fn looks_like_task_id(value: &str) -> bool {
    value.contains('-') && task_id_key(value).is_some()
}

pub(crate) fn is_wave(entry: &TaskEntry, marker: &str) -> bool {
    has_label(&entry.doc, marker) || has_assignee(&entry.doc, marker)
}

fn has_label(doc: &TaskDoc, marker: &str) -> bool {
    doc.frontmatter.labels.iter().any(|label| label.eq_ignore_ascii_case(marker))
}

fn assigned_to_task(doc: &TaskDoc, task_id: &str) -> bool {
    doc.frontmatter.assignees.iter().any(|assignee| same_task_id(assignee, task_id))
}

fn has_assignee(doc: &TaskDoc, wanted: &str) -> bool {
    doc.frontmatter.assignees.iter().any(|assignee| assignee.eq_ignore_ascii_case(wanted))
}

fn retain_assignees_except(doc: &mut TaskDoc, unwanted: &str) {
    doc.frontmatter.assignees.retain(|assignee| !assignee.eq_ignore_ascii_case(unwanted));
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fmt::Write as _;

    fn task(id: &str, assignees: &[&str], labels: &[&str], deps: &[&str]) -> String {
        fn list(src: &mut String, key: &str, items: &[&str]) {
            if items.is_empty() {
                let _ = writeln!(src, "{key}: []");
                return;
            }
            let _ = writeln!(src, "{key}:");
            for item in items {
                let _ = writeln!(src, "  - {item}");
            }
        }

        let mut src = format!("---\nid: {id}\ntitle: 'task {id}'\nstatus: To Do\n");
        list(&mut src, "assignee", assignees);
        let _ = writeln!(src, "created_date: '2026-01-01 00:00'");
        list(&mut src, "labels", labels);
        list(&mut src, "dependencies", deps);
        src.push_str("---\n");
        src
    }

    fn scratch(tasks: &[(&str, String)]) -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().expect("tempdir");
        let tasks_dir = dir.path().join(".backlog").join("tasks");
        std::fs::create_dir_all(&tasks_dir).expect("tasks dir");
        for (name, body) in tasks {
            std::fs::write(tasks_dir.join(name), body).expect("seed");
        }
        let store = Store::open(&dir.path().join(".backlog")).expect("open");
        (dir, store)
    }

    fn cfg() -> BacklogConfig {
        BacklogConfig::default()
    }

    fn reopen(dir: &tempfile::TempDir) -> Store {
        Store::open(&dir.path().join(".backlog")).expect("reopen")
    }

    fn doc_of(dir: &tempfile::TempDir, name: &str) -> TaskDoc {
        let path = dir.path().join(".backlog").join("tasks").join(name);
        TaskDoc::parse(&std::fs::read_to_string(path).expect("read")).expect("parse")
    }

    fn fixed_stamp() -> UtcStamp {
        UtcStamp::from_unix_secs(1_772_600_760).expect("stamp")
    }

    fn migrate(store: &Store, dry_run: bool, answer: &str) -> anyhow::Result<String> {
        let mut out = Vec::new();
        let mut input = answer.as_bytes();
        migrate_with(
            store,
            &WaveMigrateOptions { marker: DEFAULT_WAVE_MARKER.to_string(), dry_run },
            &fixed_stamp(),
            &mut input,
            &mut out,
        )?;
        Ok(String::from_utf8(out).expect("utf8"))
    }

    fn old_shape() -> Vec<(&'static str, String)> {
        vec![
            ("task-0119 - wave.md", task("TASK-0119", &["code-review-wave"], &[], &["TASK-0120"])),
            ("task-0120 - member.md", task("TASK-0120", &["TASK-0119"], &[], &[])),
            // Missing from the dependency list: migration must add it.
            ("task-0121 - stray.md", task("TASK-0121", &["TASK-0119"], &[], &[])),
        ]
    }

    #[test]
    fn migrate_moves_marker_to_label_and_membership_to_parent() {
        let (dir, store) = scratch(&old_shape());
        let text = migrate(&store, false, "y\n").expect("migrate");
        assert!(text.contains("Found 1 waves to migrate:"));
        assert!(text.contains("Migrated 1 waves and 2 members."));

        let wave = doc_of(&dir, "task-0119 - wave.md");
        assert!(
            wave.frontmatter.assignees.is_empty(),
            "expected empty: {:?}",
            wave.frontmatter.assignees
        );
        assert_eq!(wave.frontmatter.labels, vec!["code-review-wave".to_string()]);
        assert_eq!(
            wave.frontmatter.dependencies,
            vec!["TASK-0120".to_string(), "TASK-0121".to_string()],
            "a member found only through the assignee joins the dependency list"
        );

        for name in ["task-0120 - member.md", "task-0121 - stray.md"] {
            let member = doc_of(&dir, name);
            assert!(
                member.frontmatter.assignees.is_empty(),
                "expected empty: {:?}",
                member.frontmatter.assignees
            );
            assert_eq!(member.frontmatter.extra_scalar("parent_task_id"), Some("TASK-0119"));
            assert_eq!(member.frontmatter.updated_date.as_deref(), Some("2026-03-04 05:06"));
        }
        assert_eq!(wave.frontmatter.updated_date.as_deref(), Some("2026-03-04 05:06"));
    }

    #[test]
    fn migrate_is_idempotent() {
        let (dir, store) = scratch(&old_shape());
        migrate(&store, false, "y\n").expect("first run");
        let text = migrate(&reopen(&dir), false, "y\n").expect("second run");
        assert!(text.contains("Nothing to migrate"));
    }

    #[test]
    fn dry_run_and_decline_write_nothing() {
        let (dir, store) = scratch(&old_shape());
        let before = doc_of(&dir, "task-0119 - wave.md");

        let text = migrate(&store, true, "").expect("dry run");
        assert!(text.contains("Dry run: no files changed."));
        assert_eq!(doc_of(&dir, "task-0119 - wave.md"), before);

        let text = migrate(&reopen(&dir), false, "n\n").expect("declined");
        assert!(text.contains("Migration cancelled."));
        assert_eq!(doc_of(&dir, "task-0119 - wave.md"), before);
    }

    #[test]
    fn conflicting_parent_aborts_before_any_write() {
        let mut tasks = old_shape();
        let mut member = task("TASK-0120", &["TASK-0119"], &[], &[]);
        member = member.replacen(
            "dependencies: []\n",
            "dependencies: []\nparent_task_id: TASK-0999\n",
            1,
        );
        tasks[1] = ("task-0120 - member.md", member);
        let (dir, store) = scratch(&tasks);
        let before = doc_of(&dir, "task-0119 - wave.md");

        let err = migrate(&store, false, "y\n").expect_err("conflict");
        let message = err.to_string();
        assert!(message.contains("TASK-0120"), "{message}");
        assert!(message.contains("TASK-0999"), "{message}");
        assert_eq!(
            doc_of(&dir, "task-0119 - wave.md"),
            before,
            "preflight aborts before the first write"
        );
    }

    #[test]
    fn a_failing_write_reports_what_already_landed() {
        let (dir, store) = scratch(&old_shape());
        // Writes run member-first. A directory squatting on the second write's
        // staging path makes its `create_new` fail after the first member landed.
        let staging_squat = format!(".task-0121 - stray.md.{}.tmp", std::process::id());
        std::fs::create_dir(dir.path().join(".backlog/tasks").join(staging_squat))
            .expect("block the staging path");

        let err = migrate(&store, false, "y\n").expect_err("staging blocked");
        let message = format!("{err:#}");
        assert!(
            message.contains("already written"),
            "the report names what landed, got: {message}"
        );
        assert!(
            message.contains("task-0120 - member.md"),
            "the first member is named as written, got: {message}"
        );
        let member = doc_of(&dir, "task-0120 - member.md");
        assert_eq!(member.frontmatter.extra_scalar("parent_task_id"), Some("TASK-0119"));
        assert!(
            member.frontmatter.assignees.is_empty(),
            "expected empty: {:?}",
            member.frontmatter.assignees
        );
        let stray = doc_of(&dir, "task-0121 - stray.md");
        assert_eq!(
            stray.frontmatter.assignees,
            vec!["TASK-0119".to_string()],
            "the blocked file is untouched"
        );
    }

    #[test]
    fn assignee_naming_a_non_wave_task_aborts() {
        let tasks = vec![("task-0120 - member.md", task("TASK-0120", &["TASK-0777"], &[], &[]))];
        let (_dir, store) = scratch(&tasks);
        let err = migrate(&store, false, "y\n").expect_err("dangling wave");
        assert!(err.to_string().contains("TASK-0777"));
    }

    #[test]
    fn list_finds_waves_marked_either_way() {
        let (dir, store) = scratch(&old_shape());
        let render = |store: &Store| {
            let mut out = Vec::new();
            run_wave_list(
                store,
                &cfg(),
                &WaveListOptions {
                    marker: DEFAULT_WAVE_MARKER.to_string(),
                    statuses: vec!["To Do".to_string()],
                    json: false,
                },
                &mut out,
            )
            .expect("list");
            String::from_utf8(out).expect("utf8")
        };

        let before = render(&store);
        assert!(before.contains("TASK-0119"), "pre-migration: {before}");
        assert!(!before.contains("TASK-0120"), "members are not waves");

        migrate(&reopen(&dir), false, "y\n").expect("migrate");
        let after = render(&reopen(&dir));
        assert!(after.contains("TASK-0119"), "post-migration: {after}");
    }

    #[test]
    fn list_collapses_done_waves_to_a_total() {
        let (_dir, store) = scratch(&[
            ("task-10 - open.md", wave("TASK-10", "To Do", &["TASK-1"])),
            ("task-11 - done.md", wave("TASK-11", "Done", &["TASK-2"])),
            ("task-12 - done.md", wave("TASK-12", "Done", &["TASK-3"])),
            ("task-1 - m.md", member("TASK-1", &["a.rs"])),
            ("task-2 - m.md", member("TASK-2", &["b.rs"])),
            ("task-3 - m.md", member("TASK-3", &["c.rs"])),
        ]);
        let run = |statuses: Vec<String>, json: bool| {
            let mut out = Vec::new();
            run_wave_list(
                &store,
                &cfg(),
                &WaveListOptions { marker: DEFAULT_WAVE_MARKER.to_string(), statuses, json },
                &mut out,
            )
            .expect("list");
            String::from_utf8(out).expect("utf8")
        };

        let plain = run(vec![], false);
        assert!(plain.contains("TASK-10"), "open waves are listed: {plain}");
        assert!(
            plain.contains("Done: 2 waves, hidden (pass --status Done to list them)"),
            "done waves collapse to a total: {plain}"
        );
        assert!(!plain.contains("TASK-11"), "{plain}");
        assert!(!plain.contains("TASK-12"), "{plain}");

        let filtered = run(vec!["Done".to_string()], false);
        assert!(filtered.contains("TASK-11"), "{filtered}");
        assert!(filtered.contains("TASK-12"), "{filtered}");
        assert!(
            !filtered.contains("waves, hidden"),
            "no total line when the rows are shown: {filtered}"
        );

        let json = run(vec![], true);
        assert!(json.contains("TASK-11"), "json keeps every row: {json}");
        assert!(json.contains("TASK-12"), "{json}");
    }

    #[test]
    fn members_unions_dependencies_and_parent_links() {
        let (dir, store) = scratch(&old_shape());
        let render = |store: &Store| {
            let mut out = Vec::new();
            run_wave_members(
                store,
                &cfg(),
                &WaveMembersOptions { wave_id: "TASK-0119".to_string(), json: false },
                &mut out,
            )
            .expect("members");
            String::from_utf8(out).expect("utf8")
        };

        let before = render(&store);
        assert!(before.contains("TASK-0120"), "{before}");
        assert!(before.contains("TASK-0121"), "{before}");

        migrate(&reopen(&dir), false, "y\n").expect("migrate");
        let after = render(&reopen(&dir));
        assert!(after.contains("TASK-0120") && after.contains("TASK-0121"));
    }

    #[test]
    fn member_claimed_by_two_waves_aborts_before_any_write() {
        let tasks = vec![
            ("task-0119 - wave-a.md", task("TASK-0119", &["code-review-wave"], &[], &[])),
            ("task-0130 - wave-b.md", task("TASK-0130", &["code-review-wave"], &[], &[])),
            ("task-0120 - member.md", task("TASK-0120", &["TASK-0119", "TASK-0130"], &[], &[])),
        ];
        let (dir, store) = scratch(&tasks);
        let before = doc_of(&dir, "task-0120 - member.md");

        let err = migrate(&store, false, "y\n").expect_err("two waves claim one member");
        let message = err.to_string();
        assert!(message.contains("TASK-0120"), "{message}");
        assert!(message.contains("TASK-0119"), "{message}");
        assert!(message.contains("TASK-0130"), "{message}");

        assert_eq!(
            doc_of(&dir, "task-0120 - member.md"),
            before,
            "preflight aborts before the first write"
        );
        assert_eq!(
            doc_of(&dir, "task-0119 - wave-a.md").frontmatter.assignees,
            vec!["code-review-wave".to_string()],
            "no wave is half-migrated either"
        );
    }

    #[test]
    fn members_reports_a_dependency_that_no_longer_exists() {
        let tasks = vec![(
            "task-0119 - wave.md",
            task("TASK-0119", &[], &["code-review-wave"], &["TASK-0404"]),
        )];
        let (_dir, store) = scratch(&tasks);
        let mut out = Vec::new();
        run_wave_members(
            &store,
            &cfg(),
            &WaveMembersOptions { wave_id: "TASK-0119".to_string(), json: false },
            &mut out,
        )
        .expect("members");
        let text = String::from_utf8(out).expect("utf8");
        assert!(text.contains("Missing dependencies: TASK-0404"));
    }

    #[test]
    fn members_of_an_unknown_wave_names_the_id() {
        let (_dir, store) = scratch(&old_shape());
        let mut out = Vec::new();
        let err = run_wave_members(
            &store,
            &cfg(),
            &WaveMembersOptions { wave_id: "TASK-9999".to_string(), json: false },
            &mut out,
        )
        .expect_err("unknown wave");
        assert!(err.to_string().contains("TASK-9999"));
    }

    #[test]
    fn members_and_overlap_match_padded_and_bare_ids() {
        let tasks = vec![
            ("task-0119 - wave.md", task("TASK-0119", &[], &["code-review-wave"], &["task-120"])),
            ("task-0120 - member.md", task("TASK-0120", &[], &[], &[])),
        ];
        let (_dir, store) = scratch(&tasks);
        let mut out = Vec::new();
        run_wave_members(
            &store,
            &cfg(),
            &WaveMembersOptions { wave_id: "119".to_string(), json: false },
            &mut out,
        )
        .expect("members");
        let text = String::from_utf8(out).expect("utf8");
        assert!(text.contains("TASK-0120"), "{text}");
        assert!(!text.contains("Missing dependencies"), "{text}");
        let text = overlap(&store, &["119"], false);
        assert!(text.contains("TASK-0119"), "{text}");
    }

    #[test]
    fn id_order_is_numeric_with_subtasks_and_odd_ids_last() {
        let mut ids = vec!["TASK-1000", "foo", "TASK-999", "TASK-999.02", "TASK-999.1"];
        ids.sort_by(|a, b| id_order(a, b));
        assert_eq!(ids, vec!["TASK-999", "TASK-999.1", "TASK-999.02", "TASK-1000", "foo"]);
    }

    #[test]
    fn task_id_shape_is_told_apart_from_a_person() {
        assert!(looks_like_task_id("TASK-0119"));
        assert!(looks_like_task_id("TASK-12.03"), "dotted subtask ids are ids too");
        assert!(!looks_like_task_id("code-review-wave"));
        assert!(!looks_like_task_id("rodrigo"));
    }

    fn wave(id: &str, status: &str, members: &[&str]) -> String {
        task(id, &[], &["code-review-wave"], members)
            .replace("status: To Do", &format!("status: {status}"))
    }

    fn member(id: &str, files: &[&str]) -> String {
        let mut src = task(id, &[], &[], &[]);
        src.truncate(src.len().saturating_sub("---\n".len()));
        src.push_str("modified_files:\n");
        for file in files {
            let _ = writeln!(src, "  - {file}");
        }
        src.push_str("---\n");
        src
    }

    fn overlap_tree() -> (tempfile::TempDir, Store) {
        scratch(&[
            ("task-10 - w.md", wave("TASK-10", "To Do", &["TASK-1", "TASK-2"])),
            ("task-11 - w.md", wave("TASK-11", "To Do", &["TASK-3"])),
            ("task-12 - w.md", wave("TASK-12", "To Do", &["TASK-4"])),
            ("task-13 - w.md", wave("TASK-13", "Done", &["TASK-5"])),
            ("task-1 - m.md", member("TASK-1", &["a.rs", "b.rs"])),
            ("task-2 - m.md", member("TASK-2", &["b.rs", "c.rs"])),
            ("task-3 - m.md", member("TASK-3", &["c.rs", "d.rs"])),
            ("task-4 - m.md", member("TASK-4", &["z.rs"])),
            ("task-5 - m.md", member("TASK-5", &["a.rs"])),
        ])
    }

    fn overlap(store: &Store, ids: &[&str], json: bool) -> String {
        let mut out = Vec::new();
        run_wave_overlap(
            store,
            &cfg(),
            &WaveOverlapOptions {
                wave_ids: ids.iter().map(ToString::to_string).collect(),
                marker: DEFAULT_WAVE_MARKER.to_string(),
                json,
            },
            &mut out,
        )
        .expect("overlap");
        String::from_utf8(out).expect("utf8")
    }

    #[test]
    fn overlap_reports_scope_shared_paths_and_merge_order() {
        let (_dir, store) = overlap_tree();
        let text = overlap(&store, &[], false);
        assert!(text.contains("  files: a.rs, b.rs, c.rs\n"), "got: {text}");
        assert!(text.contains("  overlaps TASK-11: c.rs\n"), "got: {text}");
        assert!(text.contains("  overlaps TASK-10: c.rs\n"), "got: {text}");
        assert!(!text.contains("TASK-13"), "closed wave compared: {text}");
        assert!(
            text.ends_with("Suggested merge order: TASK-12, TASK-10, TASK-11\n"),
            "got: {text}"
        );
    }

    #[test]
    fn overlap_of_a_named_wave_compares_against_all_open_waves() {
        let (_dir, store) = overlap_tree();
        let text = overlap(&store, &["task-11"], false);
        assert!(text.starts_with("TASK-11 - "), "got: {text}");
        assert!(text.contains("  overlaps TASK-10: c.rs\n"), "got: {text}");
        assert!(text.ends_with("Suggested merge order: TASK-11\n"), "got: {text}");
    }

    #[test]
    fn overlap_json_carries_a_schema_version() {
        let (_dir, store) = overlap_tree();
        let text = overlap(&store, &[], true);
        let value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(value["schemaVersion"], 1);
        assert_eq!(value["kind"], "wave-overlap");
        assert_eq!(value["mergeOrder"], serde_json::json!(["TASK-12", "TASK-10", "TASK-11"]));
        assert_eq!(value["waves"][0]["overlaps"], serde_json::json!([]));
        assert_eq!(
            value["waves"][1]["overlaps"][0],
            serde_json::json!({"id": "TASK-11", "files": ["c.rs"]})
        );
    }

    #[test]
    fn overlap_unions_the_parent_scope_with_the_members() {
        let mut parent_only = wave("TASK-20", "To Do", &["TASK-2"]);
        parent_only.truncate(parent_only.len().saturating_sub("---\n".len()));
        parent_only.push_str("modified_files:\n  - c.rs\n  - p.rs\n---\n");
        let (_dir, store) = scratch(&[
            ("task-10 - w.md", wave("TASK-10", "To Do", &["TASK-1"])),
            ("task-20 - w.md", parent_only),
            ("task-1 - m.md", member("TASK-1", &["a.rs", "c.rs"])),
            ("task-2 - m.md", task("TASK-2", &[], &[], &[])),
        ]);
        let text = overlap(&store, &["task-20"], false);
        assert!(text.contains("  files: c.rs, p.rs\n"), "got: {text}");
        assert!(text.contains("  overlaps TASK-10: c.rs\n"), "got: {text}");
    }

    #[test]
    fn overlap_of_an_unknown_wave_names_the_id() {
        let (_dir, store) = overlap_tree();
        let err = run_wave_overlap(
            &store,
            &cfg(),
            &WaveOverlapOptions {
                wave_ids: vec!["TASK-404".to_string()],
                marker: DEFAULT_WAVE_MARKER.to_string(),
                json: false,
            },
            &mut Vec::new(),
        )
        .expect_err("unknown");
        assert!(err.to_string().contains("TASK-404"));
    }

    #[test]
    fn id_order_is_numeric() {
        assert_eq!(id_order("TASK-999", "TASK-1000"), std::cmp::Ordering::Less);
        assert_eq!(id_order("task-2", "TASK-2"), std::cmp::Ordering::Equal);
    }

    fn append_member_note(store: &Store, note: &str) {
        let edit = crate::cmd::edit::EditOptions {
            task_id: "TASK-0120".to_string(),
            append_notes: vec![note.to_string()],
            ..crate::cmd::edit::EditOptions::default()
        };
        crate::cmd::edit::edit_with(store, &edit, &fixed_stamp(), &mut std::io::sink())
            .expect("edit");
    }

    /// A confirmation answer that runs `edit` first: an edit landing between
    /// the migration's preview and its writes.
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

    fn migrate_with_edit(store: &Store, edit: impl FnMut()) -> anyhow::Result<()> {
        let mut input = std::io::BufReader::new(EditThenYes { edit: Some(edit), answer: b"y\n" });
        migrate_with(
            store,
            &WaveMigrateOptions { marker: DEFAULT_WAVE_MARKER.to_string(), dry_run: false },
            &fixed_stamp(),
            &mut input,
            &mut std::io::sink(),
        )
    }

    fn assert_member_migrated_with_note(dir: &tempfile::TempDir, note: &str) {
        let member = doc_of(dir, "task-0120 - member.md");
        assert_eq!(member.frontmatter.extra_scalar("parent_task_id"), Some("TASK-0119"));
        assert!(
            member.frontmatter.assignees.is_empty(),
            "expected empty: {:?}",
            member.frontmatter.assignees
        );
        let notes = member.body.notes().unwrap_or_default();
        assert!(notes.contains(note), "the edit was lost: {notes}");
    }

    #[test]
    fn edit_between_preview_and_write_survives_the_migration() {
        let (dir, store) = scratch(&old_shape());
        migrate_with_edit(&store, || append_member_note(&store, "late note")).expect("migrate");
        assert_member_migrated_with_note(&dir, "late note");
    }

    #[test]
    fn plan_changed_while_confirming_writes_nothing() {
        let (dir, store) = scratch(&old_shape());
        let before = doc_of(&dir, "task-0119 - wave.md");
        let unlink = || {
            let edit = crate::cmd::edit::EditOptions {
                task_id: "TASK-0121".to_string(),
                assignees: Some(vec![String::new()]),
                ..crate::cmd::edit::EditOptions::default()
            };
            crate::cmd::edit::edit_with(&store, &edit, &fixed_stamp(), &mut std::io::sink())
                .expect("edit");
        };
        let err = migrate_with_edit(&store, unlink).expect_err("plan changed");
        assert!(err.to_string().contains("nothing was written"), "{err:#}");
        assert_eq!(doc_of(&dir, "task-0119 - wave.md"), before);
        let member = doc_of(&dir, "task-0120 - member.md");
        assert_eq!(member.frontmatter.extra_scalar("parent_task_id"), None);
    }

    #[test]
    fn racing_member_edit_and_migration_both_survive() {
        for _ in 0..20 {
            let (dir, store) = scratch(&old_shape());
            let barrier = std::sync::Barrier::new(2);
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    barrier.wait();
                    append_member_note(&store, "raced note");
                });
                barrier.wait();
                migrate(&store, false, "y\n").expect("migrate");
            });
            assert_member_migrated_with_note(&dir, "raced note");
        }
    }
}
