//! `.ops.toml` mutation for hook extensions: adds a `[commands.<name>]` composite entry.

use std::io::Write;
use std::path::Path;

use anyhow::Context;

use crate::HookConfig;

/// Ensure a `[commands.<name>]` entry exists in `.ops.toml`; a no-op if it already
/// exists or `selected_commands` is empty.
///
/// The entry hardcodes `fail_fast = true`. Operators may hand-edit it afterwards; the
/// existing-entry early return keeps that edit across reinstalls.
///
/// # Errors
///
/// If `.ops.toml` cannot be read, parsed, or written back.
pub fn ensure_config_command(
    config: &HookConfig,
    config_dir: &Path,
    selected_commands: &[String],
    w: &mut dyn Write,
) -> anyhow::Result<()> {
    if selected_commands.is_empty() {
        writeln!(w, "No commands selected; skipping .ops.toml update")?;
        return Ok(());
    }

    let config_path = config_dir.join(".ops.toml");

    let mut doc = ops_core::config::read_ops_toml(&config_path)?;

    if let Some(commands) = doc.get("commands").and_then(|c| c.as_table()) {
        if commands.contains_key(config.name) {
            writeln!(w, "Command '{}' already defined in .ops.toml", config.name)?;
            return Ok(());
        }
    }

    // An existing non-table `commands` is left alone and reported as an error.
    let commands = doc
        .entry("commands")
        .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()))
        .as_table_mut()
        // `config_dir` need not be the cwd, so name the file.
        .with_context(|| {
            format!(
                "{}: top-level TOML key `commands` is not a table \
                 (expected `[commands]` holding a `[commands.<name>]` entry per command)",
                config_path.display()
            )
        })?;

    let mut cmd = toml_edit::Table::new();
    let mut arr = toml_edit::Array::new();
    for name in selected_commands {
        arr.push(name.as_str());
    }
    cmd.insert("commands", toml_edit::value(arr));
    cmd.insert("fail_fast", toml_edit::value(true));
    cmd.insert("help", toml_edit::value(config.command_help));

    commands.insert(config.name, toml_edit::Item::Table(cmd));

    ops_core::config::write_ops_toml(&config_path, &doc)?;
    writeln!(w, "Added '{}' command to .ops.toml", config.name)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{commit_config, push_config};

    /// Canonicalize through macOS's symlinked `/var` so `open_refusing_symlinks` accepts it.
    fn canon(dir: &tempfile::TempDir) -> std::path::PathBuf {
        dir.path().canonicalize().unwrap()
    }
    #[test]
    fn ensure_config_creates_command_in_empty_file() {
        let cfg = commit_config();
        let dir = tempfile::tempdir().expect("tempdir");

        let selected = vec!["verify".to_string()];
        let mut buf = Vec::new();
        ensure_config_command(&cfg, &canon(&dir), &selected, &mut buf)
            .expect("ensure_config_command");

        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(content.contains("[commands.run-before-commit]"));
        assert!(content.contains("verify"));
        assert!(content.contains("fail_fast"));

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Added"));
    }

    #[test]
    fn ensure_config_creates_push_command() {
        let cfg = push_config();
        let dir = tempfile::tempdir().expect("tempdir");

        let selected = vec!["verify".to_string()];
        let mut buf = Vec::new();
        ensure_config_command(&cfg, &canon(&dir), &selected, &mut buf)
            .expect("ensure_config_command");

        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(content.contains("[commands.run-before-push]"));
    }

    #[test]
    fn ensure_config_preserves_existing_command() {
        let cfg = commit_config();
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join(".ops.toml"),
            "[commands.run-before-commit]\ncommands = [\"test\"]\n",
        )
        .unwrap();

        let selected = vec!["verify".to_string()];
        let mut buf = Vec::new();
        ensure_config_command(&cfg, &canon(&dir), &selected, &mut buf)
            .expect("ensure_config_command");

        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(content.contains(r#"commands = ["test"]"#));

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("already defined"));
    }

    #[test]
    fn ensure_config_appends_to_existing_config() {
        let cfg = commit_config();
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join(".ops.toml"),
            "[output]\ntheme = \"compact\"\n\n[commands.build]\nprogram = \"cargo\"\nargs = [\"build\"]\n",
        )
        .unwrap();

        let selected = vec!["build".to_string(), "test".to_string()];
        let mut buf = Vec::new();
        ensure_config_command(&cfg, &canon(&dir), &selected, &mut buf)
            .expect("ensure_config_command");

        let content = std::fs::read_to_string(dir.path().join(".ops.toml")).unwrap();
        assert!(content.contains("theme = \"compact\""));
        assert!(content.contains("[commands.build]"));
        assert!(content.contains("[commands.run-before-commit]"));
    }

    #[test]
    fn ensure_config_refuses_to_overwrite_malformed_toml() {
        // A parse error must not clobber the user's file.
        let cfg = commit_config();
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join(".ops.toml");
        let malformed = "not = = valid\n{{{";
        std::fs::write(&path, malformed).unwrap();

        let selected = vec!["verify".to_string()];
        let mut buf = Vec::new();
        let result = ensure_config_command(&cfg, &canon(&dir), &selected, &mut buf);

        assert!(result.is_err(), "malformed TOML should be a hard error");
        let err = format!("{:#}", result.unwrap_err());
        assert!(err.contains("TOML"), "err should mention TOML: {err}");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            malformed,
            "malformed .ops.toml must not be overwritten"
        );
    }

    /// The error names the `.ops.toml` path (need not be the cwd's) and the `commands` key.
    #[test]
    fn ensure_config_non_table_commands_error_names_path_and_key() {
        let cfg = commit_config();
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join(".ops.toml");
        std::fs::write(&path, "commands = \"verify\"\n").unwrap();

        let selected = vec!["verify".to_string()];
        let mut buf = Vec::new();
        let err = ensure_config_command(&cfg, &canon(&dir), &selected, &mut buf)
            .expect_err("a non-table `commands` must be an error");

        let rendered = format!("{err:#}");
        assert!(
            rendered.contains(&path.display().to_string()),
            "error must name the .ops.toml path: {rendered}"
        );
        assert!(
            rendered.contains("`commands`") && rendered.contains("table"),
            "error must name the offending key and the expected shape: {rendered}"
        );

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "commands = \"verify\"\n");
    }

    #[test]
    fn ensure_config_empty_selection_skips() {
        let cfg = commit_config();
        let dir = tempfile::tempdir().expect("tempdir");

        let mut buf = Vec::new();
        ensure_config_command(&cfg, dir.path(), &[], &mut buf).expect("ensure_config_command");

        assert!(!dir.path().join(".ops.toml").exists());

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("No commands selected"));
    }
}
