//! `.ops.d/*.toml` overlay walking and merging.

use std::path::{Path, PathBuf};

use anyhow::Context;
use tracing::debug;

use super::super::{merge::merge_config, Config};

/// Read sorted `.toml` files from a directory; `Ok(None)` only when it does not exist.
///
/// Any other failure, including on a single `DirEntry`, is an `Err`: a skipped
/// overlay would yield a config different from what the operator authored.
pub(in crate::config) fn read_conf_d_files(dir: &Path) -> anyhow::Result<Option<Vec<PathBuf>>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(e)
                .with_context(|| format!("failed to read .ops.d directory: {:?}", dir.display()));
        }
    };
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let entry = entry.with_context(|| {
            format!("failed to read entry in .ops.d directory: {:?}", dir.display())
        })?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "toml") {
            files.push(path);
        }
    }
    files.sort();
    Ok(Some(files))
}

/// Merge every `.ops.d/*.toml` overlay, in sorted order.
///
/// Any parse or IO error on an overlay is a hard error, including a file
/// `read_dir` listed that then reads as missing (a delete/rename race).
/// Symlinks stay refused: `.ops.d` is repo-supplied, unlike the global config
/// (see [`super::SymlinkPolicy`]).
pub(super) fn merge_conf_d(config: &mut Config, workspace_root: &Path) -> anyhow::Result<()> {
    let Some(files) = read_conf_d_files(&workspace_root.join(".ops.d"))? else {
        return Ok(());
    };
    for path in files {
        match super::read_config_file(&path) {
            Ok(Some(overlay)) => {
                debug!(path = ?path.display(), "merging conf.d config");
                merge_config(config, overlay);
            }
            Ok(None) => {
                anyhow::bail!(
                    "config overlay listed in .ops.d disappeared or is a broken symlink: {:?}",
                    path.display()
                );
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn read_conf_d_files_sorts_and_filters() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(crate::test_utils::canonical_root(&dir).join("b.toml"), "").unwrap();
        fs::write(crate::test_utils::canonical_root(&dir).join("a.toml"), "").unwrap();
        fs::write(crate::test_utils::canonical_root(&dir).join("readme.md"), "").unwrap();

        let files = read_conf_d_files(&crate::test_utils::canonical_root(&dir)).unwrap().unwrap();
        assert_eq!(files.len(), 2);
        assert!(files[0].ends_with("a.toml"));
        assert!(files[1].ends_with("b.toml"));
    }

    /// Paths flow through the `?` formatter so control characters cannot forge logs.
    #[test]
    fn conf_d_path_debug_escapes_control_characters() {
        let p = PathBuf::from("malicious\n[fake] info: pwned\u{1b}[31m.toml");
        let rendered = format!("{:?}", p.display());
        assert!(!rendered.contains('\n'), "raw newline must be escaped, got: {rendered}");
        assert!(!rendered.contains('\u{1b}'), "ANSI escape must be escaped, got: {rendered}");
        assert!(
            rendered.contains("\\n"),
            "newline must render as escape sequence, got: {rendered}"
        );
    }

    #[test]
    fn read_conf_d_files_missing_dir_returns_none() {
        let result = read_conf_d_files(std::path::Path::new("/nonexistent/ops.d")).unwrap();
        assert!(result.is_none());
    }

    #[test]
    #[serial_test::serial]
    fn merge_conf_d_applies_overlays() {
        let dir = tempfile::tempdir().unwrap();
        let ops_d = crate::test_utils::canonical_root(&dir).join(".ops.d");
        fs::create_dir(&ops_d).unwrap();
        fs::write(
            ops_d.join("extra.toml"),
            r#"
[commands.extra]
program = "echo"
args = ["hello"]
"#,
        )
        .unwrap();

        let mut config = Config::default();
        merge_conf_d(&mut config, &crate::test_utils::canonical_root(&dir)).unwrap();

        assert!(config.commands.contains_key("extra"));
    }

    #[cfg(unix)]
    #[test]
    fn read_conf_d_files_propagates_read_dir_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let unreadable = crate::test_utils::canonical_root(&dir).join("locked");
        fs::create_dir(&unreadable).unwrap();
        // Strip read+execute bits so read_dir fails with EACCES.
        let mut perms = fs::metadata(&unreadable).unwrap().permissions();
        perms.set_mode(0o000);
        fs::set_permissions(&unreadable, perms).unwrap();

        let result = read_conf_d_files(&unreadable);

        // Restore perms before asserting so tempdir cleanup succeeds.
        let mut restore = fs::metadata(&unreadable).unwrap().permissions();
        restore.set_mode(0o700);
        fs::set_permissions(&unreadable, restore).ok();

        let err = result.expect_err("unreadable .ops.d must error");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("locked") && msg.contains(".ops.d"),
            "error must name the offending directory, got: {msg}"
        );
    }

    /// Pins the `O_NOFOLLOW` refusal message: a dangling symlink yields `ELOOP`,
    /// not `NotFound`.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn merge_conf_d_rejects_broken_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let ops_d = crate::test_utils::canonical_root(&dir).join(".ops.d");
        fs::create_dir(&ops_d).unwrap();
        std::os::unix::fs::symlink(
            crate::test_utils::canonical_root(&dir).join("does-not-exist.toml"),
            ops_d.join("dangling.toml"),
        )
        .unwrap();

        let mut config = Config::default();
        let result = merge_conf_d(&mut config, &crate::test_utils::canonical_root(&dir));

        let err = result.expect_err("broken symlink overlay must error");
        let msg = format!("{err:#}");
        assert!(msg.contains("dangling.toml"), "error must name the broken overlay, got: {msg}");
        assert!(
            msg.contains("refusing to follow symlink"),
            "a dangling symlink must take the SEC-25 refusal branch (ELOOP), \
             not the disappeared-overlay bail, got: {msg}"
        );
    }

    /// The global-config symlink relaxation must not reach repo-supplied `.ops.d`.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn merge_conf_d_refuses_symlink_to_a_real_file() {
        let dir = tempfile::tempdir().unwrap();
        let ops_d = crate::test_utils::canonical_root(&dir).join(".ops.d");
        fs::create_dir(&ops_d).unwrap();
        let target = crate::test_utils::canonical_root(&dir).join("real.toml");
        fs::write(&target, "[commands.linked]\nprogram = \"echo\"\n").unwrap();
        std::os::unix::fs::symlink(&target, ops_d.join("linked.toml")).unwrap();

        let mut config = Config::default();
        let err = merge_conf_d(&mut config, &crate::test_utils::canonical_root(&dir))
            .expect_err("a symlinked .ops.d fragment must still be refused");

        assert!(
            format!("{err:#}").contains("refusing to follow symlink"),
            "workspace-relative config paths keep the SEC-25 policy, got: {err:#}"
        );
        assert!(
            !config.commands.contains_key("linked"),
            "the refused overlay must not have been merged"
        );
    }

    #[test]
    #[serial_test::serial]
    fn merge_conf_d_propagates_parse_error() {
        let dir = tempfile::tempdir().unwrap();
        let ops_d = crate::test_utils::canonical_root(&dir).join(".ops.d");
        fs::create_dir(&ops_d).unwrap();
        fs::write(ops_d.join("broken.toml"), "not = = valid {{{").unwrap();

        let mut config = Config::default();
        let result = merge_conf_d(&mut config, &crate::test_utils::canonical_root(&dir));

        let err = result.expect_err("parse failure should surface");
        assert!(format!("{err:#}").contains("broken.toml"));
    }
}
