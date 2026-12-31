//! Git hook file installation: canonicalised, symlink-refusing, and atomic
//! (staged in a randomised sibling, then renamed into place).

use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::Context;

use crate::paths::{canonical_git_dir, canonical_subdir};
use crate::HookConfig;

/// Install the git hook described by `config`, returning the hook path.
///
/// `git_dir` must be a real `.git` directory or a worktree gitdir; it is
/// canonicalized before any write and a non-`.git` target is refused.
///
/// # Errors
///
/// If the git directory cannot be canonicalized, `.git/hooks` cannot be
/// created, or the hook file cannot be written or made executable.
pub fn install_hook(
    config: &HookConfig,
    git_dir: &Path,
    w: &mut dyn Write,
) -> anyhow::Result<PathBuf> {
    let git_dir = common_dir(&canonical_git_dir(git_dir)?).to_path_buf();
    let hooks_dir = git_dir.join("hooks");
    std::fs::create_dir_all(&hooks_dir).with_context(|| {
        format!("failed to create .git/hooks directory {}", hooks_dir.display())
    })?;
    let hooks_dir = canonical_subdir(&git_dir, &hooks_dir)?;
    let hook_path = hooks_dir.join(config.hook_filename);
    reject_symlinked_hook(&hook_path)?;

    if let Some(installed) = write_new_hook(&hook_path, config, w)? {
        return Ok(installed);
    }
    handle_existing_hook(&hook_path, config, w)
}

/// Check that [`install_hook`] would not refuse the hook that is there, writing nothing: for an
/// install of several hooks, so a refused one stops it before the first is written.
///
/// # Errors
///
/// The git directory cannot be canonicalized, or the hook is a symlink, cannot be read or was not
/// installed by ops.
pub fn check_hook(config: &HookConfig, git_dir: &Path) -> anyhow::Result<()> {
    let git_dir = canonical_git_dir(git_dir)?;
    let hook_path = common_dir(&git_dir).join("hooks").join(config.hook_filename);
    reject_symlinked_hook(&hook_path)?;
    if hook_path.symlink_metadata().is_ok() {
        existing_ops_hook(&hook_path, config)?;
    }
    Ok(())
}

/// The repository's own `.git` for a linked worktree's gitdir (`.git/worktrees/<name>`), whose
/// `hooks` directory git never reads. Git marks one with a `commondir` file; the name alone would
/// also match the `.git` of a repository in a directory called `worktrees`.
fn common_dir(git_dir: &Path) -> &Path {
    git_dir
        .parent()
        .filter(|_| git_dir.join("commondir").is_file())
        .filter(|parent| parent.file_name().is_some_and(|name| name == "worktrees"))
        .and_then(Path::parent)
        .unwrap_or(git_dir)
}

/// Refuse to install over a symlinked hook file.
///
/// Reads follow the link but writes replace it, so the classified content is not the
/// file git runs: a matching target would be reported installed while living outside
/// the repo, and an upgrade's `rename(2)` would clobber the operator's link.
fn reject_symlinked_hook(hook_path: &Path) -> anyhow::Result<()> {
    if std::fs::symlink_metadata(hook_path).is_ok_and(|m| m.file_type().is_symlink()) {
        anyhow::bail!("refusing to install hook: {} is a symlink", hook_path.display());
    }
    Ok(())
}

/// Create the hook for the first time, atomically.
///
/// Writing straight into `hook_path` could leave a truncated (often empty) hook on
/// failure, which git runs and which exits 0, silently disabling every check.
/// Returns `Ok(None)` if a hook appeared concurrently (`persist_noclobber`).
fn write_new_hook(
    hook_path: &Path,
    config: &HookConfig,
    w: &mut dyn Write,
) -> anyhow::Result<Option<PathBuf>> {
    let tmp = stage_hook_payload(hook_path, config)?;
    match tmp.persist_noclobber(hook_path) {
        Ok(_file) => {
            // Fsync the parent so the new directory entry survives a power loss.
            sync_parent_dir(hook_path);
            writeln!(w, "Installed hook at {}", hook_path.display())?;
            Ok(Some(hook_path.to_path_buf()))
        }
        // A hook appeared between stage and link.
        Err(e) if e.error.kind() == ErrorKind::AlreadyExists => Ok(None),
        Err(e) => Err(anyhow::Error::from(e.error))
            .with_context(|| format!("failed to install hook at {}", hook_path.display())),
    }
}

/// How an already-present `<git_dir>/hooks/<name>` relates to ops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExistingHook {
    /// Byte-identical to the current ops script: nothing to do.
    Current,
    /// Carries a legacy ops marker: upgrade it in place.
    Legacy,
    /// Empty, whitespace-only, or a strict prefix of the current ops script.
    ///
    /// What an interrupted write leaves behind: ops's own artefact, safe to replace.
    Partial,
    /// Anything else: user-authored, refuse to touch it.
    Foreign,
}

fn classify_existing_hook(content: &str, config: &HookConfig) -> ExistingHook {
    if content == config.hook_script {
        ExistingHook::Current
    } else if content.trim().is_empty() || config.hook_script.starts_with(content) {
        ExistingHook::Partial
    } else if has_legacy_marker(content, config) {
        ExistingHook::Legacy
    } else {
        ExistingHook::Foreign
    }
}

/// Classification needs at most the current script plus this margin (markers live in
/// the first lines); the margin absorbs an older, slightly longer ops script.
const EXISTING_HOOK_READ_MARGIN_BYTES: usize = 4 * 1024;

/// No existing hook needs more bytes than this to be classified.
fn existing_hook_read_cap(config: &HookConfig) -> u64 {
    u64::try_from(config.hook_script.len().saturating_add(EXISTING_HOOK_READ_MARGIN_BYTES))
        .unwrap_or(u64::MAX)
}

/// Read the existing hook for classification, bounded by [`existing_hook_read_cap`].
///
/// Returns `Ok(None)` (only [`ExistingHook::Foreign`] possible) when over the cap or not
/// UTF-8, since ops scripts are short valid UTF-8. The open refuses symlinks and is
/// `O_NONBLOCK` with a regular-file check, so a FIFO errors instead of hanging.
fn read_existing_hook_capped(
    hook_path: &Path,
    config: &HookConfig,
) -> anyhow::Result<Option<String>> {
    use ops_core::text::{read_capped_bytes, CappedReadError};

    let cap = existing_hook_read_cap(config);
    let bytes = match read_capped_bytes(hook_path, cap) {
        Ok(bytes) => bytes,
        Err(CappedReadError::TooLarge { cap }) => {
            tracing::debug!(
                path = ?hook_path.display(),
                cap,
                "existing hook exceeds byte cap; classifying as foreign",
            );
            return Ok(None);
        }
        Err(err) => {
            return Err(anyhow::Error::new(err)
                .context(format!("failed to read existing hook {}", hook_path.display())));
        }
    };
    if let Ok(content) = String::from_utf8(bytes) {
        return Ok(Some(content));
    }
    tracing::debug!(
        path = ?hook_path.display(),
        "existing hook is not valid UTF-8; classifying as foreign",
    );
    Ok(None)
}

/// Classify the hook at `hook_path`; a foreign one is an error, so never returned.
fn existing_ops_hook(hook_path: &Path, config: &HookConfig) -> anyhow::Result<ExistingHook> {
    // Over-cap or non-UTF-8 content can only be foreign.
    let Some(existing) = read_existing_hook_capped(hook_path, config)? else {
        anyhow::bail!(
            "a {} hook already exists at {} and was not installed by ops \
             (content is not valid UTF-8 or exceeds the {}-byte read cap). \
             Remove it manually or back it up before running install.",
            config.hook_filename,
            hook_path.display(),
            existing_hook_read_cap(config),
        );
    };
    match classify_existing_hook(&existing, config) {
        ExistingHook::Foreign => {
            let first_line = existing.lines().next().unwrap_or("").trim();
            anyhow::bail!(
                "a {} hook already exists at {} and was not installed by ops \
                 (first line: {:?}). Remove it manually or back it up before \
                 running install.",
                config.hook_filename,
                hook_path.display(),
                first_line,
            );
        }
        ours => Ok(ours),
    }
}

fn handle_existing_hook(
    hook_path: &Path,
    config: &HookConfig,
    w: &mut dyn Write,
) -> anyhow::Result<PathBuf> {
    if existing_ops_hook(hook_path, config)? == ExistingHook::Current {
        writeln!(w, "Hook already installed at {}", hook_path.display())?;
        return Ok(hook_path.to_path_buf());
    }
    upgrade_legacy_hook(hook_path, config, w)
}

/// Match a legacy ops marker as the leading word (optionally after `exec `) of an
/// uncommented line, ending at a word boundary.
///
/// A substring match would also hit an `echo`, `printf` or here-doc that merely
/// mentions the marker, and clobber a user-authored hook.
fn has_legacy_marker(content: &str, config: &HookConfig) -> bool {
    content.lines().any(|line| {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return false;
        }
        let after_exec = trimmed.strip_prefix("exec ").map(str::trim_start);
        let candidates = [Some(trimmed), after_exec];
        config.legacy_markers.iter().any(|marker| {
            candidates.iter().flatten().any(|head| {
                let Some(rest) = head.strip_prefix(marker) else {
                    return false;
                };
                rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_whitespace())
            })
        })
    })
}

/// Replace a legacy ops hook with the current script via a staged sibling and an
/// atomic rename.
///
/// The original is re-read and re-classified just before the rename, so a user hook
/// written meanwhile is caught. Stage names are randomised because hooks dirs are shared
/// between worktrees: concurrent installs stage disjointly and the rename serialises.
fn upgrade_legacy_hook(
    hook_path: &Path,
    config: &HookConfig,
    w: &mut dyn Write,
) -> anyhow::Result<PathBuf> {
    let tmp = stage_hook_payload(hook_path, config)?;

    let message = match read_existing_hook_capped(hook_path, config)?
        .as_deref()
        .map(|content| classify_existing_hook(content, config))
    {
        Some(ExistingHook::Legacy) => "Updating outdated ops hook at",
        Some(ExistingHook::Partial) => "Replacing partially written ops hook at",
        // A concurrent installer won with the identical payload; erroring would fail one
        // of two honest simultaneous installs.
        Some(ExistingHook::Current) => {
            drop(tmp);
            writeln!(w, "Hook already installed at {}", hook_path.display())?;
            return Ok(hook_path.to_path_buf());
        }
        // Foreign, over-cap or non-UTF-8: dropping `tmp` unlinks the stage.
        _ => {
            anyhow::bail!(
                "refusing to upgrade {}: file changed during install and no longer \
                 looks like an ops-installed hook",
                hook_path.display()
            );
        }
    };

    writeln!(w, "{message} {}", hook_path.display())?;
    // Capture the stage path before `persist` consumes `tmp`; on error Drop unlinks it.
    let staged_path = tmp.path().to_path_buf();
    tmp.persist(hook_path).map_err(|e| {
        anyhow::Error::from(e.error).context(format!(
            "failed to rename staged hook {} into place at {}",
            staged_path.display(),
            hook_path.display()
        ))
    })?;
    // Fsync the parent so the rename itself is durable.
    sync_parent_dir(hook_path);
    Ok(hook_path.to_path_buf())
}

/// Fsync the parent directory of `path` (Unix only). Failures are logged, not returned:
/// the install already succeeded and some filesystems reject directory fsync.
fn sync_parent_dir(path: &Path) {
    #[cfg(not(unix))]
    let _ = path;
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        match File::open(parent) {
            Ok(dir) => {
                if let Err(e) = dir.sync_all() {
                    // Debug-format so newlines or ANSI escapes in a path cannot forge lines.
                    tracing::debug!(
                        parent = ?parent.display(),
                        error = ?e,
                        "fsync of hook parent directory failed; install kept",
                    );
                }
            }
            Err(e) => {
                // See above.
                tracing::debug!(
                    parent = ?parent.display(),
                    error = ?e,
                    "could not open hook parent for fsync; install kept",
                );
            }
        }
    }
}

/// Stage the hook payload in a randomised, `.`-prefixed sibling of `hook_path`, fsynced
/// and executable, ready to be renamed into place. On failure nothing is left behind.
fn stage_hook_payload(
    hook_path: &Path,
    config: &HookConfig,
) -> anyhow::Result<tempfile::NamedTempFile> {
    let parent = hook_path
        .parent()
        .with_context(|| format!("hook path {} has no parent directory", hook_path.display()))?;
    let file_name = hook_path
        .file_name()
        .and_then(|n| n.to_str())
        .with_context(|| format!("hook path {} has no filename", hook_path.display()))?;

    let tmp = tempfile::Builder::new()
        .prefix(&format!(".{file_name}.ops-tmp."))
        .tempfile_in(parent)
        .with_context(|| {
            format!("failed to create temp hook in {} for atomic rename", parent.display())
        })?;
    let tmp_path = tmp.path().to_path_buf();
    write_hook_payload(tmp.as_file(), &tmp_path, config).inspect_err(|_| {
        // Explicit, in case Drop-based unlinking is ever disabled.
        let _ = std::fs::remove_file(&tmp_path);
    })?;
    set_hook_executable(&tmp_path)?;
    Ok(tmp)
}

/// Write the hook script bytes into the already-open temp file and fsync.
fn write_hook_payload(file: &File, tmp_path: &Path, config: &HookConfig) -> anyhow::Result<()> {
    let mut file = file;
    file.write_all(config.hook_script.as_bytes())
        .with_context(|| format!("failed to write temp hook {}", tmp_path.display()))?;
    file.sync_all().with_context(|| format!("failed to fsync temp hook {}", tmp_path.display()))?;
    Ok(())
}

fn set_hook_executable(path: &Path) -> anyhow::Result<()> {
    #[cfg(not(unix))]
    let _ = path;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .with_context(|| format!("failed to make hook {} executable", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{commit_config, push_config, truncated_hook_script};

    #[test]
    fn install_hook_creates_executable_file_commit() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();

        let mut buf = Vec::new();
        let path = install_hook(&cfg, &git_dir, &mut buf).expect("install_hook");

        assert!(path.exists());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("ops run-before-commit"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert!(mode & 0o111 != 0, "hook should be executable");
        }

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Installed hook"));
    }

    #[test]
    fn install_hook_creates_executable_file_push() {
        let cfg = push_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();

        let mut buf = Vec::new();
        let path = install_hook(&cfg, &git_dir, &mut buf).expect("install_hook");

        assert!(path.exists());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("ops run-before-push"));

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Installed hook"));
    }

    /// An install failure names the offending hooks path (canonicalized, since macOS
    /// tempdirs sit behind a `/private` symlink).
    #[test]
    fn install_failure_names_offending_path() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        // A file where the hooks directory should be: create_dir_all fails.
        std::fs::write(git_dir.join("hooks"), "not a directory").unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &git_dir, &mut buf).expect_err("install must fail");
        let expected = git_dir.canonicalize().unwrap().join("hooks");
        assert!(
            err.to_string().contains(&expected.display().to_string()),
            "error should name the offending hooks path {}, got: {err}",
            expected.display()
        );
    }

    /// A failed create leaves nothing at the hook path; an empty hook would exit 0.
    #[cfg(unix)]
    #[test]
    fn install_hook_create_failure_leaves_no_hook_file() {
        use std::os::unix::fs::PermissionsExt;

        // Root bypasses DAC, so the chmod below would deny nothing and the test pass vacuously.
        if ops_core::test_utils::is_root_euid() {
            return;
        }

        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        let hooks = git_dir.join("hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        // Read+execute only: the stage cannot be created.
        std::fs::set_permissions(&hooks, std::fs::Permissions::from_mode(0o555)).unwrap();

        let mut buf = Vec::new();
        let result = install_hook(&cfg, &git_dir, &mut buf);

        let hook_path = hooks.join("pre-commit");
        let leftover = hook_path.exists();
        // Restore permissions so tempdir cleanup succeeds.
        std::fs::set_permissions(&hooks, std::fs::Permissions::from_mode(0o755)).unwrap();

        assert!(result.is_err(), "install must fail on an unwritable hooks dir");
        assert!(!leftover, "no file — in particular no empty file — may remain at the hook path");
    }

    /// An orphaned stage from a killed install is ignored by the next install.
    #[test]
    fn install_hook_after_interrupted_stage_installs_cleanly() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        let hooks = git_dir.join("hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let orphan = hooks.join(".pre-commit.ops-tmp.AbCxYz");
        std::fs::write(&orphan, truncated_hook_script(&cfg)).unwrap();
        assert!(!hooks.join("pre-commit").exists());

        let mut buf = Vec::new();
        let path = install_hook(&cfg, &git_dir, &mut buf).expect("install_hook");

        assert_eq!(std::fs::read_to_string(&path).unwrap(), cfg.hook_script);
        assert!(orphan.exists(), "orphan stage is not ours to remove");
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Installed hook"), "unexpected: {output}");
    }

    /// A truncated hook is ops's own artefact and is replaced, not refused as foreign.
    #[test]
    fn install_hook_replaces_truncated_hook_rather_than_calling_it_foreign() {
        let cfg = commit_config();
        for partial in ["", "   \n", truncated_hook_script(&cfg)] {
            let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
            let git_dir = dir.path().join(".git");
            std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
            std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            std::fs::write(git_dir.join("hooks/pre-commit"), partial).unwrap();

            let mut buf = Vec::new();
            let path = install_hook(&cfg, &git_dir, &mut buf)
                .unwrap_or_else(|e| panic!("partial hook {partial:?} must be replaced: {e:#}"));

            assert_eq!(std::fs::read_to_string(&path).unwrap(), cfg.hook_script);
            let output = String::from_utf8(buf).unwrap();
            assert!(
                !output.contains("not installed by ops"),
                "partial hook {partial:?} must not be reported as foreign: {output}"
            );
        }
    }

    #[test]
    fn classify_existing_hook_separates_partial_from_foreign() {
        let cfg = commit_config();
        assert_eq!(classify_existing_hook(cfg.hook_script, &cfg), ExistingHook::Current);
        assert_eq!(classify_existing_hook("", &cfg), ExistingHook::Partial);
        assert_eq!(
            classify_existing_hook(truncated_hook_script(&cfg), &cfg),
            ExistingHook::Partial
        );
        assert_eq!(
            classify_existing_hook("#!/bin/sh\nexec ops before-commit\n", &cfg),
            ExistingHook::Legacy
        );
        assert_eq!(classify_existing_hook("#!/bin/sh\necho mine\n", &cfg), ExistingHook::Foreign);
    }

    /// A non-UTF-8 hook is refused as foreign, with the path, and left intact.
    #[test]
    fn install_hook_refuses_non_utf8_hook_as_foreign_and_leaves_it_intact() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let hook_path = git_dir.join("hooks").join(cfg.hook_filename);
        let content: &[u8] = b"#!/bin/sh\n\xff\xfe echo not utf8\n";
        std::fs::write(&hook_path, content).unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &git_dir, &mut buf)
            .expect_err("a non-UTF-8 hook must be refused as foreign");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("was not installed by ops"),
            "must refuse with the foreign-hook message, got: {msg}"
        );
        assert!(
            msg.contains("not valid UTF-8"),
            "must say why it could not be classified, got: {msg}"
        );
        assert!(
            msg.contains(hook_path.display().to_string().as_str()),
            "must name the hook path, got: {msg}"
        );
        assert_eq!(
            std::fs::read(&hook_path).unwrap(),
            content,
            "the refused hook must be left byte-for-byte intact"
        );
    }

    /// An over-cap hook is refused as foreign rather than read whole, and left intact.
    #[test]
    fn install_hook_refuses_over_cap_hook_as_foreign_and_leaves_it_intact() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let hook_path = git_dir.join("hooks").join(cfg.hook_filename);
        let cap = existing_hook_read_cap(&cfg);
        let content = format!("# {}\n", "A".repeat(usize::try_from(cap).unwrap_or(0) + 1));
        std::fs::write(&hook_path, &content).unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &git_dir, &mut buf)
            .expect_err("an over-cap hook must be refused as foreign");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("was not installed by ops"),
            "must refuse with the foreign-hook message, got: {msg}"
        );
        assert!(msg.contains("read cap"), "must say why it could not be classified, got: {msg}");
        assert_eq!(
            std::fs::read_to_string(&hook_path).unwrap(),
            content,
            "the refused hook must be left intact"
        );
    }

    #[test]
    fn install_hook_idempotent_when_ops_hook_exists() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(git_dir.join("hooks/pre-commit"), cfg.hook_script).unwrap();

        let mut buf = Vec::new();
        let path = install_hook(&cfg, &git_dir, &mut buf).expect("install_hook");

        assert!(path.exists());
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("already installed"));
    }

    #[test]
    fn install_hook_updates_outdated_ops_hook() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(
            git_dir.join("hooks/pre-commit"),
            "#!/bin/sh\necho old\nops run-before-commit\n",
        )
        .unwrap();

        let mut buf = Vec::new();
        let path = install_hook(&cfg, &git_dir, &mut buf).expect("install_hook");

        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, cfg.hook_script);

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Updating outdated"));
    }

    #[test]
    fn install_hook_updates_legacy_hook() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(git_dir.join("hooks/pre-commit"), "#!/bin/sh\nexec ops before-commit\n")
            .unwrap();

        let mut buf = Vec::new();
        let path = install_hook(&cfg, &git_dir, &mut buf).expect("install_hook");

        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, cfg.hook_script);

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Updating outdated"));
    }

    /// A marker only inside a shell comment does not make a hook legacy.
    #[test]
    fn install_hook_refuses_foreign_hook_with_marker_in_comment() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let user_hook =
            "#!/bin/sh\n# ops legacy marker: do not actually run `ops run-before-commit`\n\
             echo my own checks\n";
        std::fs::write(git_dir.join("hooks/pre-commit"), user_hook).unwrap();

        let mut buf = Vec::new();
        let result = install_hook(&cfg, &git_dir, &mut buf);
        assert!(
            result.is_err(),
            "installer must refuse user hook whose marker is only in a comment"
        );
        assert!(result.unwrap_err().to_string().contains("not installed by ops"));

        assert_eq!(std::fs::read_to_string(git_dir.join("hooks/pre-commit")).unwrap(), user_hook);
    }

    /// A marker inside an `echo`/`printf` argument or here-doc body does not match.
    #[test]
    fn has_legacy_marker_ignores_marker_inside_echo_printf_and_heredoc() {
        let cfg = commit_config();

        let echo_arg = "#!/bin/sh\necho \"Tip: run 'ops run-before-commit' manually\"\n";
        assert!(!has_legacy_marker(echo_arg, &cfg), "marker inside echo argument must not match");

        let printf_arg =
            "#!/bin/sh\nprintf 'see: ops run-before-commit\\n'\nexec /usr/local/bin/my-checks\n";
        assert!(
            !has_legacy_marker(printf_arg, &cfg),
            "marker inside printf argument must not match"
        );

        let heredoc = "#!/bin/sh\ncat <<'NOTE'\nrun ops run-before-commit when ready\nNOTE\n";
        assert!(!has_legacy_marker(heredoc, &cfg), "marker inside here-doc body must not match");

        // A marker followed by an identifier continuation is not a hit.
        let extended_word = "#!/bin/sh\nops run-before-commit-extra\n";
        assert!(
            !has_legacy_marker(extended_word, &cfg),
            "marker followed by identifier continuation must not match"
        );

        // Sanity: real legacy lines still match.
        let bare = "#!/bin/sh\nops run-before-commit\n";
        assert!(has_legacy_marker(bare, &cfg));
        let exec_prefixed = "#!/bin/sh\nexec ops run-before-commit\n";
        assert!(has_legacy_marker(exec_prefixed, &cfg));
        let with_args = "#!/bin/sh\nops run-before-commit --quiet\n";
        assert!(has_legacy_marker(with_args, &cfg));
    }

    /// A user hook mentioning the marker only in an `echo` argument is refused.
    #[test]
    fn install_hook_refuses_user_hook_with_marker_in_echo_argument() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let user_hook = "#!/bin/sh\necho \"Tip: run 'ops run-before-commit' manually\"\n";
        std::fs::write(git_dir.join("hooks/pre-commit"), user_hook).unwrap();

        let mut buf = Vec::new();
        let result = install_hook(&cfg, &git_dir, &mut buf);
        assert!(result.is_err(), "marker inside echo arg must not trigger upgrade");
        assert!(result.unwrap_err().to_string().contains("not installed by ops"));

        assert_eq!(std::fs::read_to_string(git_dir.join("hooks/pre-commit")).unwrap(), user_hook);
    }

    #[test]
    fn has_legacy_marker_skips_commented_lines() {
        let cfg = commit_config();
        let only_in_comment = "#!/bin/sh\n# ops run-before-commit (legacy note)\necho hi\n";
        assert!(!has_legacy_marker(only_in_comment, &cfg));

        let indented_comment = "#!/bin/sh\n    # ops run-before-commit\necho hi\n";
        assert!(!has_legacy_marker(indented_comment, &cfg));

        let real_hook = "#!/bin/sh\nexec ops run-before-commit\n";
        assert!(has_legacy_marker(real_hook, &cfg));
    }

    #[test]
    fn install_hook_refuses_foreign_hook() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(git_dir.join("hooks/pre-commit"), "#!/bin/sh\necho foreign\n").unwrap();

        let mut buf = Vec::new();
        let result = install_hook(&cfg, &git_dir, &mut buf);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not installed by ops"));
    }

    #[cfg(unix)]
    #[test]
    fn install_hook_rejects_symlinked_hooks_dir() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let target = dir.path().join("evil_hooks");
        std::fs::create_dir(&target).unwrap();
        std::os::unix::fs::symlink(&target, git_dir.join("hooks")).unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &git_dir, &mut buf).unwrap_err();
        assert!(
            err.to_string().contains("symlink") || err.to_string().contains("outside"),
            "unexpected: {err}"
        );
    }

    /// A FIFO at the hook path is refused at the open instead of blocking.
    #[cfg(unix)]
    #[test]
    fn install_hook_refuses_fifo_hook_without_blocking() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let hook_path = git_dir.join("hooks/pre-commit");
        let status = ops_core::subprocess::status_locked(
            std::process::Command::new("mkfifo").arg(&hook_path),
        )
        .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed");

        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = tx.send(install_hook(&cfg, &git_dir, &mut buf).map_err(|e| format!("{e:#}")));
        });
        let outcome = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("install_hook blocked on a FIFO hook instead of refusing it");
        handle.join().unwrap();

        let err = outcome.expect_err("a FIFO hook must be refused");
        assert!(err.contains("non-regular"), "unexpected: {err}");
        {
            use std::os::unix::fs::FileTypeExt as _;
            assert!(std::fs::symlink_metadata(&hook_path).unwrap().file_type().is_fifo());
        }
    }

    /// A symlinked hook whose target matches the ops script is not reported as installed.
    #[cfg(unix)]
    #[test]
    fn install_hook_rejects_symlinked_hook_matching_ops_script() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let outside = dir.path().join("shared-hook");
        std::fs::write(&outside, cfg.hook_script).unwrap();
        let hook_path = git_dir.join("hooks/pre-commit");
        std::os::unix::fs::symlink(&outside, &hook_path).unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &git_dir, &mut buf).unwrap_err();

        assert!(err.to_string().contains("is a symlink"), "unexpected: {err}");
        let output = String::from_utf8(buf).unwrap();
        assert!(
            !output.contains("already installed"),
            "must not claim the hook is installed: {output}"
        );
        assert!(std::fs::symlink_metadata(&hook_path).unwrap().file_type().is_symlink());
    }

    /// A symlinked legacy hook is refused rather than replaced by `rename(2)`.
    #[cfg(unix)]
    #[test]
    fn install_hook_does_not_replace_symlinked_legacy_hook() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let outside = dir.path().join("shared-hook");
        let legacy = "#!/bin/sh\nexec ops before-commit\n";
        std::fs::write(&outside, legacy).unwrap();
        let hook_path = git_dir.join("hooks/pre-commit");
        std::os::unix::fs::symlink(&outside, &hook_path).unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &git_dir, &mut buf).unwrap_err();

        assert!(err.to_string().contains("is a symlink"), "unexpected: {err}");
        assert!(
            std::fs::symlink_metadata(&hook_path).unwrap().file_type().is_symlink(),
            "the symlink must not be replaced by a regular file"
        );
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), legacy);
    }

    /// A symlinked HEAD is rejected outright.
    #[cfg(unix)]
    #[test]
    fn install_hook_rejects_symlinked_head() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        let real_head = dir.path().join("real_head");
        std::fs::write(&real_head, "ref: refs/heads/main\n").unwrap();
        std::os::unix::fs::symlink(&real_head, git_dir.join("HEAD")).unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &git_dir, &mut buf).unwrap_err();
        assert!(err.to_string().contains("not a .git directory"), "unexpected: {err}");
    }

    /// A `.git` directory without `HEAD` is refused: the name alone is not enough.
    #[test]
    fn a_linked_worktree_installs_into_the_hooks_dir_git_reads() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git = dir.path().join(".git");
        let linked = git.join("worktrees/feature");
        std::fs::create_dir_all(&linked).unwrap();
        for gitdir in [&git, &linked] {
            std::fs::write(gitdir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        }
        std::fs::write(linked.join("commondir"), "../..\n").unwrap();
        let path = install_hook(&commit_config(), &linked, &mut Vec::new()).expect("install");
        assert_eq!(path, git.join("hooks/pre-commit"));
        assert!(!linked.join("hooks").exists());
    }

    #[test]
    fn a_repository_in_a_directory_called_worktrees_keeps_its_hooks() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git = dir.path().join("worktrees/.git");
        std::fs::create_dir_all(&git).unwrap();
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let path = install_hook(&commit_config(), &git, &mut Vec::new()).expect("install");
        assert_eq!(path, git.join("hooks/pre-commit"));
    }

    #[test]
    fn install_hook_rejects_bogus_dot_git_without_head() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &git_dir, &mut buf).unwrap_err();
        assert!(err.to_string().contains("not a .git directory"), "unexpected: {err}");
    }

    #[test]
    fn install_hook_rejects_non_git_directory() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let bogus = dir.path().join("not_dot_git");
        std::fs::create_dir(&bogus).unwrap();

        let mut buf = Vec::new();
        let err = install_hook(&cfg, &bogus, &mut buf).unwrap_err();
        assert!(err.to_string().contains("not a .git directory"), "unexpected: {err}");
    }

    /// Content replaced with non-ops text before the rename makes the upgrade bail.
    #[test]
    fn upgrade_legacy_hook_bails_if_file_replaced_after_initial_check() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let hooks = dir.path().join("hooks");
        std::fs::create_dir(&hooks).unwrap();
        let hook_path = hooks.join("pre-commit");

        let foreign = "#!/bin/sh\necho user-authored hook, not ops\n";
        std::fs::write(&hook_path, foreign).unwrap();

        let mut buf = Vec::new();
        let err = upgrade_legacy_hook(&hook_path, &cfg, &mut buf).unwrap_err();
        assert!(err.to_string().contains("file changed during install"), "unexpected: {err}");

        assert_eq!(std::fs::read_to_string(&hook_path).unwrap(), foreign);
        // Staging never creates the bare `.pre-commit.ops-tmp` name, so count by prefix.
        let stray = std::fs::read_dir(&hooks)
            .unwrap()
            .filter_map(std::result::Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with(".pre-commit.ops-tmp."))
            .count();
        assert_eq!(stray, 0, "staged temp file must be removed on bail");
    }

    /// A bare `.pre-commit.ops-tmp` orphan from an older release is left alone and
    /// does not block the upgrade.
    #[test]
    fn upgrade_legacy_hook_ignores_legacy_fixed_name_orphan() {
        let cfg = commit_config();
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let hooks = dir.path().join("hooks");
        std::fs::create_dir(&hooks).unwrap();
        let hook_path = hooks.join("pre-commit");

        std::fs::write(&hook_path, "#!/bin/sh\nexec ops before-commit\n").unwrap();

        let legacy_orphan = hooks.join(".pre-commit.ops-tmp");
        std::fs::write(&legacy_orphan, "garbage from a crashed install of an older release")
            .unwrap();

        let mut buf = Vec::new();
        let path = upgrade_legacy_hook(&hook_path, &cfg, &mut buf)
            .expect("randomised stage must not collide with the legacy fixed name");

        assert_eq!(path, hook_path);
        let content = std::fs::read_to_string(&hook_path).unwrap();
        assert_eq!(content, cfg.hook_script);
        assert!(legacy_orphan.exists(), "the fixed-name orphan must not be touched");
        let stray_random_stages = std::fs::read_dir(&hooks)
            .unwrap()
            .filter_map(std::result::Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with(".pre-commit.ops-tmp."))
            .count();
        assert_eq!(stray_random_stages, 0, "randomised stage from this install must not leak");

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Updating outdated"), "unexpected output: {output}");
    }

    /// Concurrent upgrades all succeed (a late recheck sees `Current`) and leak no stage.
    #[test]
    fn upgrade_legacy_hook_concurrent_callers_do_not_corrupt_install() {
        use std::sync::Arc;
        use std::thread;

        let cfg = Arc::new(commit_config());
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        let hooks = dir.path().join("hooks");
        std::fs::create_dir(&hooks).unwrap();
        let hook_path = hooks.join("pre-commit");
        std::fs::write(&hook_path, "#!/bin/sh\nexec ops before-commit\n").unwrap();
        let hook_path = Arc::new(hook_path);

        let n = 8usize;
        let mut handles = Vec::with_capacity(n);
        for _ in 0..n {
            let cfg = Arc::clone(&cfg);
            let hook_path = Arc::clone(&hook_path);
            handles.push(thread::spawn(move || {
                let mut buf = Vec::new();
                upgrade_legacy_hook(&hook_path, &cfg, &mut buf).map(|_| ())
            }));
        }

        for h in handles {
            if let Err(e) = h.join().expect("thread panicked") {
                panic!("every concurrent caller must succeed, got: {e:#}");
            }
        }

        assert_eq!(std::fs::read_to_string(&*hook_path).unwrap(), cfg.hook_script);

        let stray = std::fs::read_dir(&hooks)
            .unwrap()
            .filter_map(std::result::Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with(".pre-commit.ops-tmp."))
            .count();
        assert_eq!(stray, 0, "no randomised stage may leak after concurrent upgrade");
    }
}
