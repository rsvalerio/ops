//! Handler for the `ops init` command.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::Path;

use ops_core::config::atomic_write;
use ops_core::ui::sanitise_to_string;

/// Run `ops init`: write the starter `.ops.toml` for the chosen `sections`.
pub fn run_init(force: bool, sections: &ops_core::config::InitSections) -> anyhow::Result<()> {
    run_init_to(force, sections, &mut std::io::stdout())
}

fn run_init_to(
    force: bool,
    sections: &ops_core::config::InitSections,
    w: &mut dyn Write,
) -> anyhow::Result<()> {
    // One absolute path, so the create and the parent fsync target the same
    // directory even if cwd changes mid-call.
    let cwd = crate::cwd()?;
    let path = cwd.join(".ops.toml");
    let workspaces = nested_cargo_workspaces(&cwd);
    let mut content = ops_core::config::init_template(&cwd, sections)?;
    append_cargo_workspaces(&mut content, &workspaces);
    match write_init(&path, content.as_bytes(), force) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            // Debug-format so a hostile cwd cannot forge log records.
            tracing::warn!(
                path = ?path.display(),
                "ops.toml already exists; not overwriting (use --force to overwrite)"
            );
            // Also on stdout: a warn alone is invisible under `2>/dev/null`.
            writeln!(w, ".ops.toml already exists; pass --force to overwrite")?;
            // The backlog bootstrap still runs, and a `.ops.toml` it cannot parse
            // must not abort `ops init` (the early-load contract in `run()`).
            if let Err(err) = crate::backlog_cmd::run_backlog_init_to(
                &cwd,
                crate::backlog_cmd::InitConfig::OpsToml,
                w,
            ) {
                tracing::warn!(
                    error = %format!("{err:#}"),
                    "backlog bootstrap during ops init failed; creating the tasks tree from the yml-or-defaults config"
                );
                writeln!(w, "warning: backlog config left untouched ({err:#})")?;
                let cfg = ops_backlog::config::BacklogConfig::load(&cwd)?;
                crate::backlog_cmd::ensure_tasks_tree_with(&cwd, &cfg, w)?;
            }
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    }
    tracing::info!(path = ?path.display(), "created .ops.toml");
    // The template already carries `[backlog]`, so only the tree half is needed.
    crate::backlog_cmd::ensure_tasks_tree_to(&cwd, w)?;
    if sections.commands {
        let stack = ops_core::stack::Stack::detect(&cwd);
        if stack.is_some() {
            writeln!(
                w,
                "Created .ops.toml with default commands for the detected stack. Run `cargo ops <command>` (e.g. cargo ops build, cargo ops verify)."
            )?;
        } else {
            writeln!(w, "Created .ops.toml. Add commands in [commands.<name>] or run in a project with a detected stack, then run `cargo ops <command>`.")?;
        }
    } else {
        writeln!(w, "Created .ops.toml with output settings. Use `ops init --commands --themes` to include more sections.")?;
    }
    if !workspaces.is_empty() {
        let dirs: Vec<String> = workspaces.iter().map(|(dir, _)| sanitise_to_string(dir)).collect();
        writeln!(
            w,
            "Detected {} cargo workspaces (., {}); the Rust built-ins run over each, see [cargo] workspaces.",
            dirs.len().saturating_add(1),
            dirs.join(", ")
        )?;
    }
    Ok(())
}

/// The cargo workspaces nested in a Rust project at `root`, with the reason
/// each counts; empty outside a Rust project.
#[cfg(feature = "stack-rust")]
fn nested_cargo_workspaces(root: &Path) -> Vec<(String, String)> {
    if ops_core::stack::Stack::detect(root) != Some(ops_core::stack::Stack::Rust) {
        return Vec::new();
    }
    ops_cargo_toml::nested_workspaces(root)
        .into_iter()
        .map(|w| {
            let reason = w.reason();
            (w.dir, reason)
        })
        .collect()
}

#[cfg(not(feature = "stack-rust"))]
const fn nested_cargo_workspaces(_root: &Path) -> Vec<(String, String)> {
    Vec::new()
}

/// Append `[cargo] workspaces`, each commented with why it was picked. Written
/// as text because the template serializer cannot emit comments.
fn append_cargo_workspaces(content: &mut String, workspaces: &[(String, String)]) {
    use std::fmt::Write as _;
    if workspaces.is_empty() {
        return;
    }
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(
        "\n[cargo]\n\
         # Cargo workspaces the Rust built-ins (fmt, fmt-check, check, clippy, build,\n\
         # deps) run over, found by `ops init`; `ops init --rust --check` reports\n\
         # drift; to leave one out, delete it and waive\n\
         # `.ops.toml:cargo.workspaces.<dir>` in [foundation.waivers].\n\
         workspaces = [\n    \".\",\n",
    );
    for (dir, reason) in workspaces {
        let quoted = toml::Value::String(dir.clone()).to_string();
        // A newline in the reason would end the comment inside the array.
        let _ = writeln!(content, "    {quoted}, # {}", sanitise_to_string(reason));
    }
    content.push_str("]\n");
}

/// Without `--force`, `create_new` so nothing can slip in between check and
/// write; with it, `atomic_write`.
fn write_init(path: &Path, bytes: &[u8], force: bool) -> std::io::Result<()> {
    if force {
        return atomic_write(path, bytes);
    }
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    parent_fsync_after_create(path);
    Ok(())
}

/// Fsync the parent after `create_new` so a crash does not lose the new
/// `.ops.toml` link; `atomic_write` cannot be used here without losing the
/// `create_new` no-clobber guarantee.
#[cfg(unix)]
fn parent_fsync_after_create(path: &Path) {
    let Some(parent) = path.parent() else { return };
    let parent = if parent.as_os_str().is_empty() { Path::new(".") } else { parent };
    // Non-fatal, since the write succeeded, but warn: it is the only signal
    // that crash-safety is broken.
    match std::fs::File::open(parent) {
        Ok(dir) => {
            if let Err(e) = dir.sync_all() {
                tracing::warn!(
                    parent = ?parent.display(),
                    error = %e,
                    "directory fsync after .ops.toml create failed; new file may not survive a power loss"
                );
            }
        }
        Err(e) => {
            tracing::warn!(
                parent = ?parent.display(),
                error = %e,
                "could not open parent directory to fsync after .ops.toml create; new file may not survive a power loss"
            );
        }
    }
}

/// Windows has no portable directory fsync, so this only records the gap.
#[cfg(not(unix))]
fn parent_fsync_after_create(path: &Path) {
    tracing::debug!(
        path = ?path.display(),
        "no portable directory fsync on this platform; new .ops.toml may not \
         survive a power loss until the OS flushes its metadata"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CwdGuard;

    fn all_sections() -> ops_core::config::InitSections {
        ops_core::config::InitSections::from_flags(true, true, true)
    }

    fn default_sections() -> ops_core::config::InitSections {
        ops_core::config::InitSections::from_flags(false, false, false)
    }

    #[cfg(feature = "stack-rust")]
    #[test]
    fn run_init_writes_detected_cargo_workspaces() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = []\nexclude = [\"fuzz\"]\n",
        )
        .unwrap();
        std::fs::create_dir(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[package]\nname = \"f\"\n[workspace]\nmembers = [\".\"]\n",
        )
        .unwrap();
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        let mut buf = Vec::new();
        run_init_to(false, &default_sections(), &mut buf).expect("run_init_to");

        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(
            content.contains("\"fuzz\", # own [workspace], excluded from the root workspace\n"),
            "{content}"
        );
        let parsed: ops_core::config::Config = toml::from_str(&content).expect("valid config");
        assert_eq!(parsed.cargo.workspaces(), [".", "fuzz"]);
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Detected 2 cargo workspaces (., fuzz)"), "{output}");
    }

    #[cfg(feature = "stack-rust")]
    #[test]
    fn run_init_with_commands_still_fans_out_over_workspaces() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = []\nexclude = [\"fuzz\"]\n",
        )
        .unwrap();
        std::fs::create_dir(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[package]\nname = \"f\"\n[workspace]\nmembers = [\".\"]\n",
        )
        .unwrap();
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        run_init_to(false, &all_sections(), &mut Vec::new()).expect("run_init_to");

        let config = ops_core::config::load_config_at(dir.path()).expect("load");
        for name in ops_core::config::WORKSPACE_COMMANDS {
            let Some(ops_core::config::CommandSpec::Exec(exec)) = config.commands.get(*name) else {
                panic!("{name} must be written by --commands");
            };
            let cells = exec.matrix_cells(name).expect("cells");
            assert_eq!(cells.len(), 2, "{name} must run over . and fuzz");
        }
    }

    #[test]
    fn append_cargo_workspaces_survives_a_newline_in_a_directory() {
        let mut content = String::new();
        append_cargo_workspaces(
            &mut content,
            &[("a\nb/c".to_string(), "excluded from the a\nb workspace".to_string())],
        );
        let parsed: ops_core::config::Config = toml::from_str(&content).expect("valid TOML");
        assert_eq!(parsed.cargo.workspaces(), [".", "a\nb/c"]);
        assert!(content.contains("# excluded from the a\\x0ab workspace"), "{content}");
    }

    #[test]
    fn append_cargo_workspaces_is_a_no_op_without_nested_workspaces() {
        let mut content = "[output]\n".to_string();
        append_cargo_workspaces(&mut content, &[]);
        assert_eq!(content, "[output]\n");
    }

    #[test]
    fn run_init_creates_minimal_ops_toml() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        run_init(false, &default_sections()).expect("run_init should succeed");
        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(content.contains("[output]"), "should contain output section");
        assert!(!content.contains("[themes.classic]"), "default init should not contain themes");
    }

    #[test]
    fn run_init_all_sections_includes_themes() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        run_init(false, &all_sections()).expect("run_init should succeed");
        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(content.contains("[output]"), "should contain output section");
        assert!(content.contains("[themes.classic]"), "should contain classic theme");
    }

    #[test]
    fn run_init_no_overwrite_without_force() {
        let (dir, _guard) = crate::test_utils::with_temp_config("[output]\ntheme = \"existing\"\n");
        run_init(false, &default_sections()).expect("run_init should succeed (noop)");
        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(
            content.starts_with("[output]\ntheme = \"existing\"\n"),
            "existing settings must survive: {content}"
        );
        assert!(content.contains("[backlog]"), "backlog is bootstrapped");
        assert!(dir.path().join(".backlog/tasks").is_dir());
    }

    #[test]
    fn run_init_force_overwrites() {
        let (dir, _guard) = crate::test_utils::with_temp_config("existing");
        run_init(true, &default_sections()).expect("run_init should succeed");
        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(content.contains("[output]"), "file should be overwritten with defaults");
    }

    #[test]
    fn write_init_force_and_no_force_produce_identical_bytes() {
        let dir_a = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let path_a = dir_a.path().join(".ops.toml");
        let bytes = b"[output]\ntheme = \"compact\"\n";
        write_init(&path_a, bytes, false).expect("no-force write");

        let dir_b = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let path_b = dir_b.path().join(".ops.toml");
        std::fs::write(&path_b, b"old content").expect("seed");
        write_init(&path_b, bytes, true).expect("force write");

        let a = std::fs::read(&path_a).expect("read a");
        let b = std::fs::read(&path_b).expect("read b");
        assert_eq!(a, b, "force and no-force paths must produce identical bytes");
        assert_eq!(a, bytes, "and the bytes must be exactly what was written");
    }

    #[test]
    fn run_init_to_output_message_no_flags() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        let mut buf = Vec::new();
        run_init_to(false, &default_sections(), &mut buf).expect("run_init_to");
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("Created .ops.toml with output settings"),
            "expected minimal message, got: {output}"
        );
    }

    #[test]
    fn run_init_force_overwrite_message() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::write(dir.path().join(".ops.toml"), "existing").unwrap();
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        let mut buf = Vec::new();
        run_init_to(true, &default_sections(), &mut buf).expect("run_init_to");
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("Created .ops.toml"),
            "force overwrite should produce creation message, got: {output}"
        );
        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(content.contains("[output]"), "should be new content, got: {content}");
    }

    #[test]
    fn run_init_to_output_message_commands_no_stack() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        let mut buf = Vec::new();
        let sections = ops_core::config::InitSections::from_flags(true, false, true);
        run_init_to(false, &sections, &mut buf).expect("run_init_to");
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Add commands"), "no-stack message expected, got: {output}");
    }

    #[test]
    fn run_init_over_malformed_ops_toml_warns_and_still_creates_the_tree() {
        let (dir, _guard) = crate::test_utils::with_temp_config("not [ valid toml");
        let mut buf = Vec::new();
        run_init_to(false, &default_sections(), &mut buf).expect("ops init must succeed");
        let output = String::from_utf8(buf).expect("utf8");
        assert!(
            output.contains("warning: backlog config left untouched"),
            "the diagnostic must surface, got: {output:?}"
        );
        assert!(
            output.contains("Created .backlog/tasks/"),
            "the tree must still be created, got: {output:?}"
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join(".ops.toml")).expect("read"),
            "not [ valid toml",
            "the malformed file must be byte-unchanged"
        );
    }

    /// Canonicalized because macOS tmpdirs go through a /private symlink.
    #[test]
    fn run_init_writes_to_captured_cwd_absolute_path() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).expect("mkdir sub");
        let _guard = CwdGuard::new(&sub).expect("CwdGuard sub");

        run_init(false, &default_sections()).expect("run_init should succeed");

        let landed = sub.join(".ops.toml");
        assert!(
            landed.is_file(),
            ".ops.toml must land in the captured cwd at {}",
            landed.display()
        );
        assert!(
            !dir.path().join(".ops.toml").exists(),
            "no .ops.toml should leak into the parent tempdir"
        );
    }

    #[test]
    fn init_cmd_path_debug_escapes_control_characters() {
        let raw = "/tmp/dir\n\u{1b}[31m/.ops.toml";
        let display = std::path::Path::new(raw).display().to_string();
        let rendered = format!("{display:?}");
        assert!(!rendered.contains('\n'));
        assert!(!rendered.contains('\u{1b}'));
        assert!(rendered.contains("\\n"));
    }

    #[test]
    fn run_init_to_already_exists_writes_hint_to_writer() {
        let (_dir, _guard) =
            crate::test_utils::with_temp_config("[output]\ntheme = \"existing\"\n");
        let mut buf = Vec::new();
        run_init_to(false, &default_sections(), &mut buf)
            .expect("run_init_to (already-exists noop)");
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("already exists"),
            "AlreadyExists arm must mirror the warn through the writer, got: {output:?}"
        );
        assert!(
            output.contains("--force"),
            "hint must mention the --force escape hatch, got: {output:?}"
        );
        assert!(
            output.contains("Added [backlog] to .ops.toml"),
            "the backlog bootstrap runs on the existing file, got: {output:?}"
        );
    }

    #[test]
    fn parent_fsync_after_create_runs_for_existing_parent() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let file = dir.path().join(".ops.toml");
        std::fs::write(&file, b"x").expect("seed");
        // Errors become tracing warnings, never a panic.
        parent_fsync_after_create(&file);
    }

    #[test]
    fn run_init_to_output_message_with_commands_and_rust_stack() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"test\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        let mut buf = Vec::new();
        let sections = ops_core::config::InitSections::from_flags(true, false, true);
        run_init_to(false, &sections, &mut buf).expect("run_init_to");
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("detected stack"), "expected stack message, got: {output}");
    }
}
