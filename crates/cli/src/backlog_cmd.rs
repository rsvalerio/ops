//! `ops backlog …` dispatch: resolves the backlog config, opens the store,
//! and maps the clap actions onto the ops-backlog handlers.
//!
//! Config precedence: a non-empty `[backlog]` section in `.ops.toml` wins
//! entirely; otherwise `backlog.config.yml`; otherwise the defaults.

use std::io::Write;
use std::path::Path;

use anyhow::Context as _;
use ops_backlog::cmd;
use ops_backlog::config::BacklogConfig;
use ops_backlog::store::Store;
use ops_core::config::{BacklogSection, Config};

use crate::args::{BacklogAction, BacklogTaskAction, BacklogWaveAction};

/// A present-but-empty section counts as absent, and an empty `statuses`
/// list is ignored (as `BacklogConfig::parse` does).
///
/// # Errors
///
/// The yml fallback is taken and `backlog.config.yml` is unparseable.
fn resolve_backlog_config(
    cwd: &Path,
    section: Option<&BacklogSection>,
) -> anyhow::Result<BacklogConfig> {
    let Some(section) = section.filter(|s| **s != BacklogSection::default()) else {
        return BacklogConfig::load(cwd);
    };
    let mut cfg = BacklogConfig::default();
    if let Some(v) = &section.default_status {
        cfg.default_status.clone_from(v);
    }
    if let Some(list) = section.statuses.as_ref().filter(|l| !l.is_empty()) {
        cfg.statuses.clone_from(list);
    }
    if let Some(n) = section.zero_padded_ids {
        cfg.zero_padded_ids = n;
    }
    if let Some(v) = &section.task_prefix {
        cfg.task_prefix.clone_from(v);
    }
    if let Some(v) = &section.backlog_directory {
        cfg.backlog_directory.clone_from(v);
    }
    Ok(cfg)
}

/// The config on disk now, read from the two files init writes rather than
/// the full loader chain.
///
/// # Errors
///
/// `.ops.toml` or `backlog.config.yml` is unparseable.
fn effective_backlog_config(cwd: &Path) -> anyhow::Result<BacklogConfig> {
    let overlay = ops_core::config::read_config_file(&cwd.join(".ops.toml"))?;
    resolve_backlog_config(cwd, overlay.as_ref().and_then(|o| o.backlog.as_ref()))
}

/// Which config file `ops backlog init` writes beside the tasks tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitConfig {
    TreeOnly,
    OpsToml,
    BacklogMd,
}

/// `ops backlog init` writing to stdout.
///
/// # Errors
///
/// As [`run_backlog_init_to`].
pub fn run_backlog_init(cwd: &Path, config: InitConfig) -> anyhow::Result<()> {
    run_backlog_init_to(cwd, config, &mut std::io::stdout())
}

/// The init flow: config, then tasks tree. Idempotent and never destructive.
///
/// # Errors
///
/// As the two steps.
pub fn run_backlog_init_to(
    cwd: &Path,
    config: InitConfig,
    out: &mut dyn Write,
) -> anyhow::Result<()> {
    ensure_backlog_config_to(cwd, config, out)?;
    ensure_tasks_tree_to(cwd, out)
}

/// The config half of init. `--ops-toml` inserts the section only when the
/// backlog is not configured anywhere: an existing `backlog.config.yml` keeps
/// ownership, since the section would shadow it at resolve time.
///
/// # Errors
///
/// A config file is unparseable (refused before any write), or a write fails.
pub fn ensure_backlog_config_to(
    cwd: &Path,
    config: InitConfig,
    out: &mut dyn Write,
) -> anyhow::Result<()> {
    if config == InitConfig::TreeOnly {
        return Ok(());
    }
    if config == InitConfig::BacklogMd {
        let yml = cwd.join("backlog.config.yml");
        if yml.try_exists().with_context(|| format!("checking {}", yml.display()))? {
            writeln!(out, "backlog.config.yml already exists, left unchanged")
                .context("printing the already-exists notice")?;
        } else {
            // No-clobber atomic link: a file appearing since the check fails
            // the claim instead of being overwritten.
            ops_backlog::config::write_config_yml(cwd, &BacklogConfig::default())?;
            writeln!(out, "Created backlog.config.yml")
                .context("printing the created-config notice")?;
        }
        return Ok(());
    }

    let yml = cwd.join("backlog.config.yml");
    if yml.try_exists().with_context(|| format!("checking {}", yml.display()))? {
        writeln!(out, "backlog.config.yml already configures the backlog, left unchanged")
            .context("printing the yml-owns-the-config notice")?;
        return Ok(());
    }

    let path = cwd.join(".ops.toml");
    let existed = path.try_exists().with_context(|| format!("checking {}", path.display()))?;
    // Missing file → empty document; malformed → hard error rather than
    // an edit that could clobber the user's config.
    let mut doc = ops_core::config::read_ops_toml(&path)?;
    if doc.contains_key("backlog") {
        writeln!(out, ".ops.toml already configures [backlog], left unchanged")
            .context("printing the already-configured notice")?;
        return Ok(());
    }
    let section = BacklogSection::sane_defaults();
    let table = ops_core::config::ensure_table(&mut doc, "backlog")?;
    insert_backlog_section(table, &section)?;
    ops_core::config::write_ops_toml(&path, &doc)?;
    if existed {
        writeln!(out, "Added [backlog] to .ops.toml").context("printing the added-section notice")
    } else {
        writeln!(out, "Created .ops.toml with a [backlog] section")
            .context("printing the created-config notice")
    }
}

/// The tree half of init: create `<backlog_directory>/tasks/` under the
/// config that now applies.
///
/// # Errors
///
/// A config file is unparseable, the directory cannot be created, or writing
/// `out` failed.
pub fn ensure_tasks_tree_to(cwd: &Path, out: &mut dyn Write) -> anyhow::Result<()> {
    let cfg = effective_backlog_config(cwd)?;
    ensure_tasks_tree_with(cwd, &cfg, out)
}

/// Create the tasks tree with the config already resolved; `ops init` uses it
/// when `.ops.toml` is malformed so the tree still lands.
///
/// # Errors
///
/// The directory cannot be created, or writing `out` failed.
pub fn ensure_tasks_tree_with(
    cwd: &Path,
    cfg: &BacklogConfig,
    out: &mut dyn Write,
) -> anyhow::Result<()> {
    let tasks = cwd.join(&cfg.backlog_directory).join("tasks");
    if tasks.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(&tasks).with_context(|| format!("creating {}", tasks.display()))?;
    writeln!(out, "Created {}/tasks/", cfg.backlog_directory.trim_end_matches('/'))
        .context("printing the created-tree notice")
}

/// Land the section's set keys in a fresh `[backlog]` table, in the yml
/// writer's key order.
///
/// # Errors
///
/// `zero_padded_ids` does not fit a TOML integer.
fn insert_backlog_section(
    table: &mut toml_edit::Table,
    section: &BacklogSection,
) -> anyhow::Result<()> {
    if let Some(v) = &section.default_status {
        table.insert("default_status", toml_edit::value(v));
    }
    if let Some(list) = &section.statuses {
        let mut arr = toml_edit::Array::new();
        for status in list {
            arr.push(status);
        }
        table.insert("statuses", toml_edit::value(arr));
    }
    if let Some(n) = section.zero_padded_ids {
        let n = i64::try_from(n).context("zero_padded_ids exceeds the TOML integer range")?;
        table.insert("zero_padded_ids", toml_edit::value(n));
    }
    if let Some(v) = &section.task_prefix {
        table.insert("task_prefix", toml_edit::value(v));
    }
    if let Some(v) = &section.backlog_directory {
        table.insert("backlog_directory", toml_edit::value(v));
    }
    Ok(())
}

/// Tree-writing actions with no preview mode, refused under the global
/// `--dry-run`. Matched exhaustively so a new action must be classified.
const fn unpreviewable_mutation(action: &BacklogAction) -> Option<&'static str> {
    match action {
        BacklogAction::Init { .. } => Some("init"),
        BacklogAction::Task { action } => match action {
            BacklogTaskAction::Create(_) => Some("task create"),
            BacklogTaskAction::Edit(_) => Some("task edit"),
            BacklogTaskAction::List { .. } | BacklogTaskAction::View { .. } => None,
        },
        BacklogAction::Wave { action } => match action {
            BacklogWaveAction::Create { .. } => Some("wave create"),
            BacklogWaveAction::Claim { .. } => Some("wave claim"),
            BacklogWaveAction::Park { .. } => Some("wave park"),
            BacklogWaveAction::List { .. }
            | BacklogWaveAction::Members { .. }
            | BacklogWaveAction::Overlap { .. }
            | BacklogWaveAction::Migrate { .. } => None,
        },
        BacklogAction::Commit { .. } => Some("commit"),
        BacklogAction::Search { .. }
        | BacklogAction::Cleanup { .. }
        | BacklogAction::CreateReviewTasks { .. }
        | BacklogAction::CreateSkillTasks { .. }
        | BacklogAction::CreateCoderabbitTasks { .. } => None,
    }
}

/// Actions that add task files, and so create the tasks tree on first use.
/// Matched exhaustively so a new action must be classified.
const fn bootstraps_tree(action: &BacklogAction) -> bool {
    match action {
        BacklogAction::Task { action } => matches!(action, BacklogTaskAction::Create(_)),
        BacklogAction::Wave { action } => match action {
            BacklogWaveAction::Create { .. }
            | BacklogWaveAction::Claim { .. }
            | BacklogWaveAction::Park { .. } => true,
            BacklogWaveAction::Migrate { dry_run, .. } => !*dry_run,
            BacklogWaveAction::List { .. }
            | BacklogWaveAction::Members { .. }
            | BacklogWaveAction::Overlap { .. } => false,
        },
        BacklogAction::CreateSkillTasks { delete, dry_run, .. } => !*delete && !*dry_run,
        BacklogAction::CreateReviewTasks { dry_run }
        | BacklogAction::CreateCoderabbitTasks { dry_run, .. } => !*dry_run,
        BacklogAction::Init { .. }
        | BacklogAction::Commit { .. }
        | BacklogAction::Search { .. }
        | BacklogAction::Cleanup { .. } => false,
    }
}

/// Dispatch one `ops backlog` action; `None` prints the overview. Under the
/// global `dry_run` nothing is written, the tasks tree included.
///
/// # Errors
///
/// `--dry-run` on an action that cannot preview, an unparseable config, a
/// tasks tree that cannot be created, or any handler error.
pub fn run_backlog(
    cwd: &Path,
    config: &Config,
    action: Option<BacklogAction>,
    dry_run: bool,
) -> anyhow::Result<()> {
    let Some(action) = action else {
        return run_about_backlog(cwd, &config.backlog);
    };
    if dry_run {
        if let Some(name) = unpreviewable_mutation(&action) {
            anyhow::bail!(
                "--dry-run is not supported for `ops backlog {name}`: it has no preview \
                 mode and would write the backlog; nothing was written — rerun without \
                 --dry-run"
            );
        }
    }
    if let BacklogAction::Init { ops_toml, backlog_md } = action {
        return run_backlog_init(cwd, init_config(ops_toml, backlog_md));
    }
    let cfg = resolve_backlog_config(cwd, Some(&config.backlog))?;
    // The global --dry-run promises nothing is written, the tasks tree
    // included, even for actions whose local preview flag is unset.
    if !dry_run && bootstraps_tree(&action) {
        ensure_tasks_tree_with(cwd, &cfg, &mut std::io::stdout())?;
    }
    // Store-less: the engine writes the task files itself and needs the full
    // config for the review_targets provider.
    if let BacklogAction::CreateReviewTasks { dry_run } = action {
        return crate::subcommands::run_create_review_tasks(config, dry_run);
    }
    if let BacklogAction::CreateSkillTasks { name, kind, components, delete, dry_run } = &action {
        let request = crate::subcommands::skill_request(name, *kind, components, *dry_run);
        return crate::subcommands::run_skill_tasks(config, &request, *delete);
    }
    if let BacklogAction::CreateCoderabbitTasks { crates, run: false, dry_run, .. } = &action {
        return crate::subcommands::run_create_coderabbit_request(config, crates, *dry_run);
    }
    let backlog_root = cwd.join(&cfg.backlog_directory);
    let store = Store::open(&backlog_root)?;
    run_with_store(&store, &cfg, cwd, config, action)
}

/// [`run_backlog`] once the store is open.
///
/// # Errors
///
/// Any error of the dispatched handler.
fn run_with_store(
    store: &Store,
    cfg: &BacklogConfig,
    cwd: &Path,
    config: &Config,
    action: BacklogAction,
) -> anyhow::Result<()> {
    match action {
        // Unreachable past the early return in `run_backlog`; the idempotent
        // call keeps the match total without panicking.
        BacklogAction::Init { ops_toml, backlog_md } => {
            run_backlog_init(cwd, init_config(ops_toml, backlog_md))
        }
        BacklogAction::CreateReviewTasks { dry_run } => {
            crate::subcommands::run_create_review_tasks(config, dry_run)
        }
        BacklogAction::CreateSkillTasks { name, kind, components, delete, dry_run } => {
            let request = crate::subcommands::skill_request(&name, kind, &components, dry_run);
            crate::subcommands::run_skill_tasks(config, &request, delete)
        }
        BacklogAction::CreateCoderabbitTasks { crates, run, fresh, use_credits, dry_run } => {
            if !run {
                return crate::subcommands::run_create_coderabbit_request(config, &crates, dry_run);
            }
            let opts = ops_create_coderabbit_tasks::RunOptions {
                only: &crates,
                fresh,
                use_credits,
                mode: if dry_run {
                    ops_create_review_tasks::RunMode::DryRun
                } else {
                    ops_create_review_tasks::RunMode::Write
                },
                program: std::ffi::OsStr::new(ops_create_coderabbit_tasks::CODERABBIT),
            };
            let backlog = ops_create_coderabbit_tasks::Backlog { store, cfg };
            crate::subcommands::run_create_coderabbit_reviews(config, backlog, &opts)
        }
        BacklogAction::Task { action } => run_task_action(store, cfg, cwd, action),
        BacklogAction::Search { query, modified_file, exclude_status, plain: _, json } => {
            let opts = cmd::SearchOptions {
                query,
                modified_file,
                exclude_status,
                format: cmd::OutputFormat::from_json_flag(json),
            };
            cmd::run_search(store, &opts, &mut std::io::stdout())
        }
        BacklogAction::Wave { action } => run_wave_action(store, cfg, cwd, action),
        BacklogAction::Commit { task_ids, message } => {
            let command: Vec<std::ffi::OsString> = std::env::args_os().collect();
            let _merge =
                crate::lock_cmd::hold_unless_inherited(cwd, COMMIT_SERIALIZES_WITH, &command)?;
            let opts = cmd::CommitOptions { task_ids, message };
            cmd::run_commit(store, cwd, &opts, &mut std::io::stdout())
        }
        BacklogAction::Cleanup { older_than, dry_run } => {
            let opts = cmd::CleanupOptions { older_than_days: older_than, dry_run };
            cmd::run_cleanup(store, cfg, &opts, &mut std::io::stdout())
        }
    }
}

/// Held by a code-review wave across its `--ff-only` merge; a bookkeeping
/// commit landing in between would make the fast-forward fail.
const COMMIT_SERIALIZES_WITH: &str = "code-review-merge";

const fn init_config(ops_toml: bool, backlog_md: bool) -> InitConfig {
    if backlog_md {
        InitConfig::BacklogMd
    } else if ops_toml {
        InitConfig::OpsToml
    } else {
        InitConfig::TreeOnly
    }
}

/// `ops about backlog`: read-only overview through the same config load.
///
/// # Errors
///
/// A config or task file does not parse, or writing stdout failed.
pub fn run_about_backlog(cwd: &Path, section: &BacklogSection) -> anyhow::Result<()> {
    let cfg = resolve_backlog_config(cwd, Some(section))?;
    let backlog_root = cwd.join(&cfg.backlog_directory);
    let store = Store::open(&backlog_root)?;
    cmd::run_about_backlog(&store, &cfg, &mut std::io::stdout())
}

fn edit_options_from(edit: Box<crate::args::BacklogEditArgs>) -> cmd::EditOptions {
    let crate::args::BacklogEditArgs {
        task_id,
        status,
        assignee,
        set_label,
        add_label,
        remove_label,
        append_notes,
        priority,
        title,
        description,
        ac,
        check_ac,
        uncheck_ac,
        dod,
        check_dod,
        uncheck_dod,
        parent,
        clear_parent,
        add_dep,
        remove_dep,
        plain: _,
    } = *edit;
    cmd::EditOptions {
        task_id,
        status,
        assignees: assignee,
        set_labels: set_label,
        add_labels: add_label,
        remove_labels: remove_label,
        append_notes,
        priority,
        title,
        description,
        ac,
        check_ac,
        uncheck_ac,
        dod,
        check_dod,
        uncheck_dod,
        parent,
        clear_parent,
        add_dep,
        remove_dep,
    }
}

fn run_wave_action(
    store: &Store,
    cfg: &BacklogConfig,
    cwd: &Path,
    action: crate::args::BacklogWaveAction,
) -> anyhow::Result<()> {
    use crate::args::BacklogWaveAction;

    match action {
        BacklogWaveAction::List { status, marker, plain: _, json } => {
            let opts = cmd::WaveListOptions { marker, statuses: status, json };
            cmd::run_wave_list(store, cfg, &opts, &mut std::io::stdout())
        }
        BacklogWaveAction::Members { wave_id, plain: _, json } => {
            let opts = cmd::WaveMembersOptions { wave_id, json };
            cmd::run_wave_members(store, cfg, &opts, &mut std::io::stdout())
        }
        BacklogWaveAction::Overlap { wave_ids, marker, plain: _, json } => {
            let opts = cmd::WaveOverlapOptions { wave_ids, marker, json };
            cmd::run_wave_overlap(store, cfg, &opts, &mut std::io::stdout())
        }
        BacklogWaveAction::Create {
            title,
            members,
            description,
            status,
            member_status,
            priority,
            plan,
            notes,
            modified_file,
            marker,
        } => {
            let opts = cmd::WaveCreateOptions {
                title,
                members,
                marker,
                status: Some(status),
                member_status,
                description,
                priority,
                plan,
                notes,
                modified_files: modified_file,
            };
            cmd::run_wave_create(store, cfg, &opts, &mut std::io::stdout())
        }
        BacklogWaveAction::Claim { wave_id, branch, worktree, marker } => {
            let opts = cmd::WaveClaimOptions { wave_id, marker, branch, worktree };
            cmd::run_wave_claim(store, cwd, &opts, &mut std::io::stdout())
        }
        BacklogWaveAction::Park { wave_id, reason, status, branch } => {
            let opts = cmd::WaveParkOptions { wave_id, reason, status, branch };
            cmd::run_wave_park(store, cwd, &opts, &mut std::io::stdout())
        }
        BacklogWaveAction::Migrate { marker, dry_run } => {
            let opts = cmd::WaveMigrateOptions { marker, dry_run };
            cmd::run_wave_migrate(store, &opts, &mut std::io::stdout())
        }
    }
}

fn run_task_action(
    store: &Store,
    cfg: &BacklogConfig,
    cwd: &Path,
    action: BacklogTaskAction,
) -> anyhow::Result<()> {
    match action {
        BacklogTaskAction::Create(create) => {
            let crate::args::BacklogCreateArgs {
                title,
                description,
                assignee,
                status,
                labels,
                priority,
                ac,
                dod,
                modified_file,
                plan,
                notes,
                depends_on,
                unless_exists,
                parent,
                plain: _,
            } = *create;
            let opts = cmd::CreateOptions {
                title,
                description,
                assignees: assignee,
                status,
                labels,
                priority,
                ac,
                dod,
                modified_files: modified_file,
                plan,
                notes,
                dependencies: depends_on,
                unless_exists,
                parent,
            };
            cmd::run_create(store, cfg, &opts, &mut std::io::stdout())
        }
        BacklogTaskAction::Edit(edit) => {
            let opts = edit_options_from(edit);
            cmd::run_edit(store, &opts, &mut std::io::stdout())
        }
        BacklogTaskAction::List {
            status,
            assignee,
            labels,
            parent,
            dependents,
            plain: _,
            json,
        } => {
            let opts = cmd::ListOptions {
                statuses: status,
                assignees: assignee,
                labels,
                parent,
                dependents,
                format: cmd::OutputFormat::from_json_flag(json),
            };
            cmd::run_list(store, cfg, &opts, &mut std::io::stdout())
        }
        BacklogTaskAction::View { task_id, plain: _, json } => {
            let opts =
                cmd::ViewOptions { task_id, format: cmd::OutputFormat::from_json_flag(json) };
            cmd::run_view(store, cfg, &opts, cwd, &mut std::io::stdout())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_init(dir: &std::path::Path, config: InitConfig) -> String {
        let mut out = Vec::new();
        run_backlog_init_to(dir, config, &mut out).expect("init");
        String::from_utf8(out).expect("utf8")
    }

    fn run_in(root: &Path, argv: &[&str]) -> anyhow::Result<()> {
        let config = ops_core::config::load_config_or_default_at(root, "test");
        run_backlog(root, &config, Some(parse_backlog(argv)), false)
    }

    #[test]
    fn bare_backlog_prints_the_overview_without_touching_the_tree() {
        use clap::Parser as _;

        let cli = crate::args::Cli::parse_from(["ops", "backlog"]);
        let Some(crate::args::CoreSubcommand::Backlog { action }) = cli.subcommand else {
            panic!("`ops backlog` must parse as the Backlog subcommand");
        };
        assert!(action.is_none(), "bare `ops backlog` carries no action");

        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        let config = ops_core::config::load_config_or_default_at(root.as_path(), "test");
        run_backlog(root.as_path(), &config, action, true)
            .expect("bare backlog is read-only, so --dry-run stays allowed");
        assert!(!root.join(".backlog").exists(), "the overview must not create the tree");
    }

    #[test]
    fn task_create_in_an_empty_workspace_bootstraps_the_tree() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        run_in(root.as_path(), &["ops", "backlog", "task", "create", "first"])
            .expect("create without init");
        assert!(root.join(".backlog/tasks").is_dir(), "the tree is created");
        assert!(!root.join(".ops.toml").exists(), "no config is written");
        assert!(!root.join("backlog.config.yml").exists());
        let store = Store::open(&root.join(".backlog")).expect("open");
        let task = store.find("TASK-0001").expect("find").expect("the created task is readable");
        assert_eq!(task.doc.frontmatter.title, "first");
    }

    #[test]
    fn read_only_actions_in_an_empty_workspace_succeed_without_creating_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        for argv in [
            ["ops", "backlog", "task", "list"].as_slice(),
            ["ops", "backlog", "search", "x"].as_slice(),
            ["ops", "backlog", "wave", "list"].as_slice(),
        ] {
            run_in(root.as_path(), argv).unwrap_or_else(|e| panic!("{argv:?}: {e:#}"));
        }
        assert!(!root.join(".backlog").exists(), "reading must not create");
        let err = run_in(root.as_path(), &["ops", "backlog", "task", "view", "TASK-1"])
            .expect_err("view of a missing task must fail");
        let msg = format!("{err:#}");
        assert!(msg.contains("TASK-1"), "the error names the task, got: {msg}");
    }

    #[test]
    fn bootstraps_tree_classifies_every_action() {
        for (argv, expected) in [
            (["ops", "backlog", "task", "create", "x"].as_slice(), true),
            (["ops", "backlog", "wave", "create", "w", "--members", "TASK-1"].as_slice(), true),
            (["ops", "backlog", "wave", "claim", "TASK-1"].as_slice(), true),
            (["ops", "backlog", "wave", "migrate"].as_slice(), true),
            (["ops", "backlog", "wave", "migrate", "--dry-run"].as_slice(), false),
            (["ops", "backlog", "create-review-tasks"].as_slice(), true),
            (["ops", "backlog", "create-review-tasks", "--dry-run"].as_slice(), false),
            (["ops", "backlog", "task", "edit", "TASK-1", "-s", "Done"].as_slice(), false),
            (["ops", "backlog", "task", "list"].as_slice(), false),
            (["ops", "backlog", "search"].as_slice(), false),
            (["ops", "backlog", "commit", "TASK-1", "-m", "x"].as_slice(), false),
            (["ops", "backlog", "cleanup"].as_slice(), false),
            (["ops", "backlog", "init"].as_slice(), false),
        ] {
            assert_eq!(bootstraps_tree(&parse_backlog(argv)), expected, "{argv:?}");
        }
    }

    #[test]
    fn init_default_writes_only_the_tasks_tree() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        let text = run_init(root.as_path(), InitConfig::TreeOnly);
        assert_eq!(text, "Created .backlog/tasks/\n");
        assert!(root.join(".backlog/tasks").is_dir());
        assert!(!root.join(".ops.toml").exists(), "no .ops.toml by default");
        assert!(!root.join("backlog.config.yml").exists());
        assert_eq!(
            effective_backlog_config(root.as_path()).expect("resolve"),
            BacklogConfig::default()
        );
        assert_eq!(run_init(root.as_path(), InitConfig::TreeOnly), "");
    }

    /// Each crate owns a copy of the defaults (init writes ops-core's, handlers
    /// read ops-backlog's), so they must agree.
    #[test]
    fn sane_defaults_agree_with_backlog_config_defaults() {
        let section = BacklogSection::sane_defaults();
        let defaults = BacklogConfig::default();
        assert_eq!(section.default_status.as_deref(), Some(defaults.default_status.as_str()));
        assert_eq!(section.statuses, Some(defaults.statuses.clone()));
        assert_eq!(section.zero_padded_ids, Some(defaults.zero_padded_ids));
        assert_eq!(section.task_prefix.as_deref(), Some(defaults.task_prefix.as_str()));
        assert_eq!(section.backlog_directory.as_deref(), Some(defaults.backlog_directory.as_str()));
    }

    #[test]
    fn ops_toml_section_wins_over_the_yml() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        std::fs::write(root.join(".ops.toml"), "[backlog]\ndefault_status = \"Triage\"\n")
            .expect("toml");
        std::fs::write(
            root.join("backlog.config.yml"),
            "default_status: \"To Do\"\ntask_prefix: \"ISSUE\"\n",
        )
        .expect("yml");
        let cfg = effective_backlog_config(root.as_path()).expect("resolve");
        assert_eq!(cfg.default_status, "Triage", ".ops.toml must win");
        assert_eq!(cfg.task_prefix, "TASK", "unset key = built-in default");
    }

    #[test]
    fn yml_applies_when_the_section_is_absent_or_empty() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        std::fs::write(root.join(".ops.toml"), "[output]\ntheme = \"classic\"\n").expect("toml");
        std::fs::write(
            root.join("backlog.config.yml"),
            "default_status: \"To Do\"\ntask_prefix: \"ISSUE\"\n",
        )
        .expect("yml");
        let cfg = effective_backlog_config(root.as_path()).expect("resolve");
        assert_eq!(cfg.default_status, "To Do");
        assert_eq!(cfg.task_prefix, "ISSUE");

        std::fs::write(root.join(".ops.toml"), "[backlog]\n").expect("toml");
        let cfg = effective_backlog_config(root.as_path()).expect("resolve");
        assert_eq!(cfg.default_status, "To Do", "empty section must not mask the yml");
    }

    #[test]
    fn init_ops_toml_creates_the_section_and_tasks_tree() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        let text = run_init(root.as_path(), InitConfig::OpsToml);
        assert!(text.contains("Created .ops.toml with a [backlog] section"), "got: {text}");
        assert!(text.contains("Created .backlog/tasks/"), "got: {text}");
        let toml = std::fs::read_to_string(root.join(".ops.toml")).expect("read");
        assert!(toml.contains("[backlog]"), "got: {toml}");
        assert!(toml.contains("default_status = \"Triage\""));
        assert!(root.join(".backlog/tasks").is_dir());
        assert_eq!(
            effective_backlog_config(root.as_path()).expect("resolve"),
            BacklogConfig::default()
        );
    }

    #[test]
    fn init_adds_the_section_to_an_existing_ops_toml_without_touching_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        let existing = "# my config\n[output]\ntheme = \"compact\"\n";
        std::fs::write(root.join(".ops.toml"), existing).expect("seed");
        let text = run_init(root.as_path(), InitConfig::OpsToml);
        assert!(text.contains("Added [backlog] to .ops.toml"), "got: {text}");
        let toml = std::fs::read_to_string(root.join(".ops.toml")).expect("read");
        assert!(toml.starts_with("# my config\n"), "comment must survive: {toml}");
        assert!(toml.contains("theme = \"compact\""));
        assert!(toml.contains("[backlog]"));
    }

    #[test]
    fn rerun_reports_and_changes_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        run_init(root.as_path(), InitConfig::OpsToml);
        let first = std::fs::read_to_string(root.join(".ops.toml")).expect("read");
        let text = run_init(root.as_path(), InitConfig::OpsToml);
        assert!(
            text.contains(".ops.toml already configures [backlog], left unchanged"),
            "got: {text}"
        );
        assert!(!text.contains("Created"), "nothing new is created: {text}");
        assert_eq!(
            std::fs::read_to_string(root.join(".ops.toml")).expect("reread"),
            first,
            "the file must be byte-unchanged"
        );
    }

    #[test]
    fn backlog_md_writes_the_yml_and_never_touches_ops_toml() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        let text = run_init(root.as_path(), InitConfig::BacklogMd);
        assert!(text.contains("Created backlog.config.yml"), "got: {text}");
        assert!(text.contains("Created .backlog/tasks/"), "got: {text}");
        assert!(!root.join(".ops.toml").exists(), "--backlog-md must not create .ops.toml");
        let yml = std::fs::read_to_string(root.join("backlog.config.yml")).expect("read");
        assert_eq!(
            yml,
            BacklogConfig::default().to_yaml(),
            "the yml is the five-key subset with the sane defaults"
        );
        std::fs::write(root.join("backlog.config.yml"), "kept").expect("seed");
        let text = run_init(root.as_path(), InitConfig::BacklogMd);
        assert!(text.contains("backlog.config.yml already exists, left unchanged"), "got: {text}");
        assert_eq!(
            std::fs::read_to_string(root.join("backlog.config.yml")).expect("reread"),
            "kept"
        );
    }

    #[test]
    fn tasks_tree_honours_an_existing_sections_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        std::fs::write(root.join(".ops.toml"), "[backlog]\nbacklog_directory = \"tasks-tree\"\n")
            .expect("seed");
        let text = run_init(root.as_path(), InitConfig::TreeOnly);
        assert!(
            root.join("tasks-tree/tasks").is_dir(),
            "tree must honour the section, got: {text}"
        );
    }

    #[test]
    fn existing_yml_keeps_ownership_of_the_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        std::fs::write(
            root.join("backlog.config.yml"),
            "default_status: \"To Do\"\ntask_prefix: \"ISSUE\"\n",
        )
        .expect("seed yml");
        let text = run_init(root.as_path(), InitConfig::OpsToml);
        assert!(text.contains("backlog.config.yml already configures the backlog"), "got: {text}");
        assert!(
            !root.join(".ops.toml").exists(),
            "no .ops.toml section may be written beside an existing yml"
        );
        assert!(root.join(".backlog/tasks").is_dir());
        assert_eq!(
            effective_backlog_config(root.as_path()).expect("resolve").task_prefix,
            "ISSUE",
            "the yml's values must stay in effect"
        );
    }

    #[test]
    fn malformed_ops_toml_is_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        std::fs::write(root.join(".ops.toml"), "not [ valid toml").expect("seed");
        let mut out = Vec::new();
        let err = run_backlog_init_to(root.as_path(), InitConfig::OpsToml, &mut out)
            .expect_err("must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("refusing to overwrite"),
            "error must state the refusal, got: {rendered}"
        );
    }

    fn parse_backlog(argv: &[&str]) -> BacklogAction {
        use clap::Parser as _;
        // The same argv pipeline `main` runs.
        let args: Vec<std::ffi::OsString> = argv.iter().map(std::ffi::OsString::from).collect();
        let cli = crate::args::Cli::parse_from(crate::args::expand_backlog_task_shorthand(
            crate::args::preprocess_args(args),
        ));
        let Some(crate::args::CoreSubcommand::Backlog { action }) = cli.subcommand else {
            panic!("{argv:?} must parse as a backlog action");
        };
        action.unwrap_or_else(|| panic!("{argv:?} must carry a backlog action"))
    }

    fn task_files(root: &Path) -> Vec<std::path::PathBuf> {
        std::fs::read_dir(root.join(".backlog/tasks"))
            .expect("read tasks dir")
            .map(|e| e.expect("dir entry").path())
            .collect()
    }

    #[test]
    fn dry_run_refuses_every_unpreviewable_mutation_and_writes_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        run_init(root.as_path(), InitConfig::OpsToml);
        let config = ops_core::config::load_config_or_default_at(root.as_path(), "test");
        run_backlog(
            root.as_path(),
            &config,
            Some(parse_backlog(&["ops", "backlog", "task", "create", "seed"])),
            false,
        )
        .expect("seed task");
        let before: Vec<_> = task_files(root.as_path())
            .into_iter()
            .map(|p| (p.clone(), std::fs::read(&p).expect("read task")))
            .collect();
        assert_eq!(before.len(), 1, "the seed task must exist");
        let ops_toml_before = std::fs::read(root.join(".ops.toml")).expect("read .ops.toml");

        for argv in [
            ["ops", "--dry-run", "backlog", "task", "create", "x"].as_slice(),
            ["ops", "backlog", "task", "create", "x", "--dry-run"].as_slice(),
            ["ops", "--dry-run", "backlog", "task", "edit", "TASK-1", "-s", "Done"].as_slice(),
            ["ops", "--dry-run", "backlog", "init"].as_slice(),
            ["ops", "--dry-run", "backlog", "commit", "TASK-1", "-m", "x"].as_slice(),
            ["ops", "--dry-run", "backlog", "wave", "create", "w", "--members", "TASK-1"]
                .as_slice(),
            ["ops", "--dry-run", "backlog", "wave", "claim", "TASK-1"].as_slice(),
            ["ops", "--dry-run", "backlog", "wave", "park", "TASK-1", "--reason", "x"].as_slice(),
        ] {
            let err = run_backlog(root.as_path(), &config, Some(parse_backlog(argv)), true)
                .expect_err("dry-run of an unpreviewable mutation must fail");
            let msg = format!("{err:#}");
            assert!(
                msg.contains("--dry-run is not supported for `ops backlog"),
                "{argv:?}: error must name the refusal, got: {msg}"
            );
        }

        let after: Vec<_> = task_files(root.as_path())
            .into_iter()
            .map(|p| (p.clone(), std::fs::read(&p).expect("read task")))
            .collect();
        assert_eq!(before, after, "no task file may be created or edited");
        assert_eq!(
            std::fs::read(root.join(".ops.toml")).expect("read .ops.toml"),
            ops_toml_before,
            "init must not touch .ops.toml under --dry-run"
        );
    }

    #[test]
    fn dry_run_allows_read_only_and_previewing_actions() {
        for argv in [
            ["ops", "backlog", "task", "list"].as_slice(),
            ["ops", "backlog", "task", "view", "TASK-1"].as_slice(),
            ["ops", "backlog", "search", "x"].as_slice(),
            ["ops", "backlog", "wave", "list"].as_slice(),
            ["ops", "backlog", "wave", "members", "TASK-1"].as_slice(),
            ["ops", "backlog", "wave", "overlap"].as_slice(),
            ["ops", "backlog", "wave", "migrate"].as_slice(),
            ["ops", "backlog", "cleanup"].as_slice(),
            ["ops", "backlog", "create-review-tasks"].as_slice(),
        ] {
            assert_eq!(
                unpreviewable_mutation(&parse_backlog(argv)),
                None,
                "{argv:?} must stay runnable under --dry-run"
            );
        }
    }

    #[test]
    fn task_id_shorthand_dispatches_as_view() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = crate::test_utils::canonical_root(&dir);
        run_in(root.as_path(), &["ops", "backlog", "task", "create", "shorthand target"])
            .expect("seed task");
        for argv in [
            ["ops", "backlog", "task", "1", "--plain"].as_slice(),
            ["ops", "backlog", "task", "TASK-0001"].as_slice(),
            ["ops", "backlog", "task", "task-0001", "--json"].as_slice(),
        ] {
            run_in(root.as_path(), argv).unwrap_or_else(|e| panic!("{argv:?}: {e:#}"));
        }
        let err = run_in(root.as_path(), &["ops", "backlog", "task", "9999"])
            .expect_err("an unknown id must fail like view does");
        let msg = format!("{err:#}");
        assert!(msg.contains("9999"), "the error names the id, got: {msg}");
    }
}
