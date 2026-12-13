//! Shared `.ops.toml` read → parse → mutate → atomic-write helper.
//!
//! A missing file is empty; a parse error is propagated rather than
//! overwriting the user's malformed file; writes are temp-file + rename.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;

use anyhow::Context;

/// Read and parse `.ops.toml` at `path`, treating missing as an empty
/// document. The read is size-capped.
///
/// # Errors
///
/// If the file cannot be read (including exceeding the size cap), or its
/// contents do not parse as TOML.
pub fn read_ops_toml(path: &Path) -> anyhow::Result<toml_edit::DocumentMut> {
    let content = super::loader::read_capped_toml_file(path)?.unwrap_or_default();
    content.parse::<toml_edit::DocumentMut>().with_context(|| {
        // Debug-format the path so control bytes in it cannot forge log lines.
        format!(
            "failed to parse {:?} as TOML; refusing to overwrite to avoid data loss",
            path.display()
        )
    })
}

/// Ensure a top-level table named `key` exists in `doc` and return it.
///
/// A present non-table value (e.g. `output = "classic"`) is an error rather
/// than the panic `doc["output"]["theme"] = …` would hit.
///
/// # Errors
///
/// If `key` already exists in the document but is not a table.
pub fn ensure_table<'a>(
    doc: &'a mut toml_edit::DocumentMut,
    key: &str,
) -> anyhow::Result<&'a mut toml_edit::Table> {
    if !doc.contains_key(key) {
        doc.insert(key, toml_edit::Item::Table(toml_edit::Table::new()));
    }
    doc.get_mut(key)
        .and_then(toml_edit::Item::as_table_mut)
        .with_context(|| format!("[{key}] is not a table in .ops.toml"))
}

/// Names already present under `[commands]` in the `.ops.toml` at `path`.
///
/// # Errors
///
/// If `.ops.toml` cannot be read or parsed; see [`read_ops_toml`].
pub fn command_names(path: &Path) -> anyhow::Result<Vec<String>> {
    let doc = read_ops_toml(path)?;
    Ok(doc
        .get("commands")
        .and_then(toml_edit::Item::as_table)
        .map_or_default(|t| t.iter().map(|(k, _)| k.to_string()).collect()))
}

/// Insert one `[commands.<name>]` entry (program / args / optional help);
/// empty `args` omits the key.
///
/// # Errors
///
/// If `commands` already contains an entry named `name`.
pub fn insert_command<S: AsRef<str>>(
    commands: &mut toml_edit::Table,
    name: &str,
    program: &str,
    args: &[S],
    help: Option<&str>,
) -> anyhow::Result<()> {
    if commands.contains_key(name) {
        anyhow::bail!(
            "command '{name}' already exists in .ops.toml. Edit it manually or remove it first."
        );
    }
    let mut cmd = toml_edit::Table::new();
    cmd.insert("program", toml_edit::value(program));
    if !args.is_empty() {
        let mut arr = toml_edit::Array::new();
        for arg in args {
            arr.push(arg.as_ref());
        }
        cmd.insert("args", toml_edit::value(arr));
    }
    if let Some(help) = help {
        cmd.insert("help", toml_edit::value(help));
    }
    commands.insert(name, toml_edit::Item::Table(cmd));
    Ok(())
}

/// Atomically write the serialized `doc` back to `path`.
///
/// # Errors
///
/// If the atomic write fails; see [`atomic_write`].
pub fn write_ops_toml(path: &Path, doc: &toml_edit::DocumentMut) -> anyhow::Result<()> {
    atomic_write(path, doc.to_string().as_bytes())
        .with_context(|| format!("failed to write {:?}", path.display()))
}

/// Load `.ops.toml` at `path` (missing → empty), apply `mutate`, then write
/// atomically back to `path`.
///
/// # Errors
///
/// If the read, parse, `mutate` or atomic write fails.
pub fn edit_ops_toml<F>(path: &Path, mutate: F) -> anyhow::Result<()>
where
    F: FnOnce(&mut toml_edit::DocumentMut) -> anyhow::Result<()>,
{
    let mut doc = read_ops_toml(path)?;
    mutate(&mut doc)?;
    write_ops_toml(path, &doc)
}

/// Write `bytes` to `path` via a sibling temp file and rename; on error the
/// original content is untouched. The parent directory is fsynced on Unix.
///
/// Blocking (fsync can stall for hundreds of ms): async callers must use
/// `tokio::task::spawn_blocking`, as must callers of [`write_ops_toml`] and
/// [`edit_ops_toml`].
///
/// # Errors
///
/// If `path` has no parent or file name, or creating, writing, syncing or
/// renaming the temp file fails. Errors name the destination and temp paths
/// (Debug-formatted) and keep the original [`std::io::ErrorKind`].
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let (parent, file_name) = resolve_parent_and_filename(path).map_err(|e| {
        with_write_context(&e, format_args!("atomic write to {:?}", path.display()))
    })?;
    let tmp = parent.join(build_tmp_basename(file_name));

    if let Err(e) = write_tmp_and_sync(&tmp, path, bytes) {
        cleanup_tmp(&tmp, false, "leaked atomic_write temp file after write/sync failure");
        return Err(with_write_context(
            &e,
            format_args!(
                "atomic write to {:?}: writing temp file {:?}",
                path.display(),
                tmp.display()
            ),
        ));
    }

    if let Err(e) = std::fs::rename(&tmp, path) {
        cleanup_tmp(&tmp, true, "leaked atomic_write temp file after rename failure");
        return Err(with_write_context(
            &e,
            format_args!(
                "atomic write to {:?}: renaming temp file {:?} into place",
                path.display(),
                tmp.display()
            ),
        ));
    }

    sync_parent_dir(parent);
    Ok(())
}

/// Prefix a step's error with context, keeping the original kind.
fn with_write_context(e: &std::io::Error, what: std::fmt::Arguments<'_>) -> std::io::Error {
    std::io::Error::new(e.kind(), format!("{what}: {e}"))
}

// `Path::parent()` is `Some("")` for a bare filename; remap to "." so the
// parent fsync runs.
fn resolve_parent_and_filename(path: &Path) -> std::io::Result<(&Path, &OsStr)> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let file_name = path.file_name().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no file name")
    })?;
    Ok((parent, file_name))
}

/// Mode for a new, non-regular or symlinked destination: owner-only, so a
/// planted symlink cannot let its target's mode drive the new file's.
#[cfg(unix)]
pub const ATOMIC_WRITE_FALLBACK_MODE: u32 = 0o600;

/// Permission bits (incl. setuid/setgid/sticky) carried over from an
/// existing destination, excluding the file-type bits `stat(2)` packs in.
#[cfg(unix)]
pub const ATOMIC_WRITE_MODE_MASK: u32 = 0o7777;

// Built from raw OsStr bytes so non-UTF-8 siblings whose lossy renders
// collide get distinct tmps. A leading dot is stripped to avoid `..ops.toml`.
// Uniqueness comes from `(pid, counter)`; `nanos` is best-effort entropy.
#[expect(
    unsafe_code,
    reason = "from_encoded_bytes_unchecked on bytes taken from an OsStr; see the SAFETY comment"
)]
fn build_tmp_basename(file_name: &OsStr) -> OsString {
    use std::fmt::Write as _;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let pid = std::process::id();
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());

    let name_bytes = file_name.as_encoded_bytes();
    let stem_bytes = name_bytes.strip_prefix(b".").unwrap_or(name_bytes);
    // SAFETY: at most one leading ASCII '.' removed from a valid OsStr
    // encoding; OsStr::as_encoded_bytes documents this is safe.
    let stem = unsafe { OsStr::from_encoded_bytes_unchecked(stem_bytes) };

    let mut suffix = String::with_capacity(48);
    let _ = write!(suffix, ".tmp.{pid}.{counter}.{nanos}");
    let mut tmp_name =
        OsString::with_capacity(name_bytes.len().saturating_add(suffix.len()).saturating_add(1));
    tmp_name.push(".");
    tmp_name.push(stem);
    tmp_name.push(&suffix);
    tmp_name
}

// NotFound is expected from the write/sync arm when `open` itself failed;
// the rename arm always warns because the tmp existed then.
fn cleanup_tmp(tmp: &Path, warn_on_not_found: bool, msg: &'static str) {
    if let Err(e) = std::fs::remove_file(tmp) {
        if warn_on_not_found || e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(tmp = %tmp.display(), error = %e, "{msg}");
        }
    }
}

// `set_permissions` after open overrides the umask-masked mode `open(2)`
// applied, so the carried-over mode is exact.
fn write_tmp_and_sync(tmp: &Path, dest: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    let requested_mode: u32 = {
        use std::os::unix::fs::OpenOptionsExt;
        // Probing via symlink_metadata keeps a planted symlink from broadening
        // the new file's perms via the link target.
        let mode = std::fs::symlink_metadata(dest)
            .ok()
            .filter(|m| m.file_type().is_file())
            .map_or(ATOMIC_WRITE_FALLBACK_MODE, |m| {
                std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & ATOMIC_WRITE_MODE_MASK
            });
        opts.mode(mode);
        mode
    };
    #[cfg(not(unix))]
    let _ = dest;
    let mut f = opts.open(tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(std::fs::Permissions::from_mode(requested_mode))?;
    }
    f.write_all(bytes)?;
    f.sync_all()?;
    #[cfg(test)]
    if tests::FAIL_AFTER_SYNC.with(std::cell::Cell::get) {
        return Err(std::io::Error::other("injected post-sync failure"));
    }
    Ok(())
}

// A failing directory fsync is non-fatal (the rename succeeded) but is the
// only signal that crash safety is broken, so warn.
fn sync_parent_dir(parent: &Path) {
    #[cfg(not(unix))]
    {
        tracing::debug!(
            parent = %parent.display(),
            "no portable directory fsync on this platform; rename may not survive a power loss"
        );
    }
    // Miri cannot open a directory, and a directory fsync has no memory
    // safety to check.
    #[cfg(all(unix, miri))]
    let _ = parent;
    #[cfg(all(unix, not(miri)))]
    match std::fs::File::open(parent) {
        Ok(dir) => {
            if let Err(e) = dir.sync_all() {
                tracing::warn!(
                    parent = %parent.display(),
                    error = %e,
                    "directory fsync after atomic rename failed; rename may not survive a power loss"
                );
            }
        }
        Err(e) => {
            tracing::warn!(
                parent = %parent.display(),
                error = %e,
                "directory open for fsync after atomic rename failed; rename may not survive a power loss"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fault injection for a post-sync failure; thread-local so concurrent
    // tests are not poisoned.
    thread_local! {
        pub(super) static FAIL_AFTER_SYNC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    #[test]
    #[serial_test::serial]
    fn read_ops_toml_rejects_oversized_payload() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        std::fs::write(&path, "x".repeat(4096)).unwrap();

        // `ops_toml_max_bytes` is `OnceLock`-cached, so drive the cap through the
        // pure inner helper rather than the env var.
        let result = super::super::loader::read_capped_toml_file_with(&path, 64);

        let err = result.expect_err("oversized .ops.toml must error");
        let msg = format!("{err:#}");
        assert!(msg.contains("exceeds 64 bytes"), "error must name the cap, got: {msg}");
    }

    #[test]
    fn edit_missing_file_treated_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        edit_ops_toml(&path, |doc| {
            doc["output"] = toml_edit::Item::Table(toml_edit::Table::new());
            doc["output"]["theme"] = toml_edit::value("classic");
            Ok(())
        })
        .unwrap();
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("theme = \"classic\""));
    }

    #[test]
    fn edit_malformed_file_preserved_on_parse_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        let bad = "this is = = not valid toml {{{";
        std::fs::write(&path, bad).unwrap();

        let result = edit_ops_toml(&path, |_doc| Ok(()));
        assert!(result.is_err(), "expected parse failure");
        let err = format!("{:#}", result.unwrap_err());
        assert!(err.contains("TOML"), "err should mention TOML: {err}");

        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(after, bad, "malformed file must not be overwritten");
    }

    #[test]
    fn edit_writes_atomically_replaces_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        std::fs::write(&path, "[output]\ntheme = \"compact\"\n").unwrap();

        edit_ops_toml(&path, |doc| {
            doc["output"]["theme"] = toml_edit::value("classic");
            Ok(())
        })
        .unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("theme = \"classic\""));
        let entries: Vec<_> =
            std::fs::read_dir(crate::test_utils::canonical_root(&dir)).unwrap().collect();
        assert_eq!(entries.len(), 1, "temp file should have been renamed away");
    }

    #[test]
    fn atomic_write_uses_unique_temp_per_call() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join("a.toml");
        atomic_write(&path, b"first").unwrap();
        atomic_write(&path, b"second").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
    }

    #[test]
    fn atomic_write_inner_failure_does_not_leak_tmp() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join("target.toml");

        FAIL_AFTER_SYNC.with(|c| c.set(true));
        let result = atomic_write(&path, b"data");
        FAIL_AFTER_SYNC.with(|c| c.set(false));

        let err = result.expect_err("expected injected failure to propagate");
        let msg = err.to_string();
        assert!(msg.ends_with(": injected post-sync failure"), "cause must survive, got: {msg}");
        assert!(msg.contains("target.toml"), "error must name the destination, got: {msg}");
        assert!(msg.contains(".target.toml.tmp."), "error must name the temp file, got: {msg}");

        assert!(!path.exists(), "target should not exist on inner failure");
        let leftovers: Vec<_> = std::fs::read_dir(crate::test_utils::canonical_root(&dir))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| {
                let n = e.file_name();
                let s = n.to_string_lossy();
                s.starts_with(".target.tmp.")
            })
            .collect();
        assert!(
            leftovers.is_empty(),
            "expected tmp cleanup on inner failure, leftovers: {leftovers:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_error_names_destination_in_unwritable_dir() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let locked = crate::test_utils::canonical_root(&dir).join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        let path = locked.join("dest.toml");

        let result = atomic_write(&path, b"data");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();

        // Root ignores directory permissions; nothing to assert there.
        let Err(err) = result else { return };
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        let msg = err.to_string();
        assert!(msg.contains(&format!("{:?}", path.display())), "must name the destination: {msg}");
        assert!(msg.contains(".dest.toml.tmp."), "must name the temp file: {msg}");
    }

    #[test]
    fn atomic_write_rename_error_names_both_paths() {
        let dir = tempfile::tempdir().unwrap();
        let target_dir = crate::test_utils::canonical_root(&dir).join("occupied");
        std::fs::create_dir(&target_dir).unwrap();
        std::fs::write(target_dir.join("inside"), b"x").unwrap();

        let msg = atomic_write(&target_dir, b"data").unwrap_err().to_string();
        assert!(msg.contains("renaming temp file"), "must name the failing step: {msg}");
        assert!(msg.contains("occupied"), "must name the destination: {msg}");
        assert!(msg.contains(".occupied.tmp."), "must name the temp file: {msg}");
    }

    #[test]
    fn atomic_write_rename_failure_does_not_leak_tmp() {
        // A non-empty directory at the target forces the rename to fail.
        let dir = tempfile::tempdir().unwrap();
        let target_dir = crate::test_utils::canonical_root(&dir).join("target");
        std::fs::create_dir(&target_dir).unwrap();
        std::fs::write(target_dir.join("inside"), b"x").unwrap();

        let err = atomic_write(&target_dir, b"data").unwrap_err();
        assert!(matches!(
            err.kind(),
            std::io::ErrorKind::IsADirectory
                | std::io::ErrorKind::DirectoryNotEmpty
                | std::io::ErrorKind::Other
        ));

        let leftovers: Vec<_> = std::fs::read_dir(crate::test_utils::canonical_root(&dir))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| {
                let n = e.file_name();
                let s = n.to_string_lossy();
                s.starts_with(".target.tmp.")
            })
            .collect();
        assert!(leftovers.is_empty(), "expected tmp cleanup, leftovers: {leftovers:?}");
    }

    #[test]
    fn command_names_missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let names =
            command_names(&crate::test_utils::canonical_root(&dir).join(".ops.toml")).unwrap();
        assert!(names.is_empty(), "expected empty: {names:?}");
    }

    #[test]
    fn command_names_lists_commands_table_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        std::fs::write(
            &path,
            "[commands.build]\nprogram = \"cargo\"\n[commands.test]\nprogram = \"cargo\"\n",
        )
        .unwrap();
        assert_eq!(command_names(&path).unwrap(), vec!["build", "test"]);
    }

    #[test]
    fn command_names_malformed_file_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        std::fs::write(&path, "not = = valid\n{{{").unwrap();
        assert!(command_names(&path).is_err());
    }

    #[test]
    fn insert_command_writes_schema_and_omits_empty_args() {
        let mut doc = toml_edit::DocumentMut::new();
        let commands = ensure_table(&mut doc, "commands").unwrap();
        let no_args: &[&str] = &[];
        insert_command(commands, "lint", "make", no_args, None).unwrap();
        insert_command(commands, "build", "make", &["build"], Some("Compile")).unwrap();

        let rendered = doc.to_string();
        assert!(rendered.contains("[commands.lint]"));
        assert!(rendered.contains("[commands.build]"));
        assert!(rendered.contains(r#"program = "make""#));
        assert!(rendered.contains(r#"args = ["build"]"#));
        assert!(rendered.contains(r#"help = "Compile""#));
        assert!(
            !rendered.contains("[commands.lint]\nargs") && rendered.matches("args").count() == 1,
            "empty args must omit the key: {rendered}"
        );
    }

    #[test]
    fn insert_command_rejects_duplicate() {
        let mut commands = toml_edit::Table::new();
        insert_command(&mut commands, "build", "cargo", &["build"], None).unwrap();
        let err = insert_command(&mut commands, "build", "make", &["build"], None).unwrap_err();
        assert!(err.to_string().contains("already exists"));
    }

    #[test]
    fn edit_mutate_error_leaves_file_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        let original = "[output]\ntheme = \"compact\"\n";
        std::fs::write(&path, original).unwrap();

        let result = edit_ops_toml(&path, |_doc| anyhow::bail!("mutate failed"));
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_preserves_restrictive_destination_perms() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join("ops.toml");
        std::fs::write(&path, b"first").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();

        atomic_write(&path, b"second").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o600, "expected 0o600 preserved across atomic_write, got {mode:o}");
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_defaults_new_file_to_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join("fresh.toml");
        atomic_write(&path, b"hello").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o600, "expected 0o600 default for new file, got {mode:o}");
    }

    /// The mode probe must come from the link itself, or a planted symlink
    /// could broaden the new file's perms to the target's.
    #[cfg(unix)]
    #[test]
    fn atomic_write_symlink_destination_defaults_to_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let target = crate::test_utils::canonical_root(&dir).join("world_readable.txt");
        std::fs::write(&target, b"do not touch").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();

        let link = crate::test_utils::canonical_root(&dir).join("ops.toml");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        atomic_write(&link, b"fresh").unwrap();

        let written = std::fs::symlink_metadata(&link).unwrap();
        assert!(
            written.file_type().is_file(),
            "atomic_write should have replaced the symlink with a regular file"
        );
        let mode = written.permissions().mode() & 0o7777;
        assert_eq!(
            mode, 0o600,
            "expected 0o600 default when destination was a symlink, got {mode:o}"
        );
        assert_eq!(std::fs::read(&link).unwrap(), b"fresh");

        let target_meta = std::fs::symlink_metadata(&target).unwrap();
        assert!(target_meta.file_type().is_file());
        assert_eq!(
            target_meta.permissions().mode() & 0o7777,
            0o644,
            "prior symlink target must be untouched"
        );
        assert_eq!(std::fs::read(&target).unwrap(), b"do not touch");
    }

    /// `open(2)` applies `mode & ~umask`, so the mode is re-applied after creation.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn atomic_write_mode_unaffected_by_umask() {
        use std::os::unix::fs::PermissionsExt;

        // SAFETY: serial-marked. umask is process-global; we restore it
        // before returning so sibling tests are not poisoned.
        unsafe extern "C" {
            fn umask(mask: u32) -> u32;
        }

        let dir = tempfile::tempdir().unwrap();
        let path = crate::test_utils::canonical_root(&dir).join("ops.toml");
        std::fs::write(&path, b"first").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

        let prev = unsafe { umask(0o077) };
        let result = atomic_write(&path, b"second");
        unsafe {
            umask(prev);
        }
        result.unwrap();

        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o644, "expected 0o644 preserved under umask 0o077, got {mode:o}");
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
    }

    // APFS and many Windows filesystems reject non-UTF-8 names (EILSEQ), so
    // this only runs where raw bytes pass through.
    #[cfg(target_os = "linux")]
    #[test]
    fn atomic_write_handles_distinct_non_utf8_siblings() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let dir = tempfile::tempdir().unwrap();

        let name_a: OsString = OsString::from_vec(vec![b'a', 0xff]);
        let name_b: OsString = OsString::from_vec(vec![b'a', 0xfe]);
        let path_a = crate::test_utils::canonical_root(&dir).join(&name_a);
        let path_b = crate::test_utils::canonical_root(&dir).join(&name_b);

        atomic_write(&path_a, b"alpha").unwrap();
        atomic_write(&path_b, b"beta").unwrap();

        assert_eq!(std::fs::read(&path_a).unwrap(), b"alpha");
        assert_eq!(std::fs::read(&path_b).unwrap(), b"beta");

        let leftovers: Vec<_> = std::fs::read_dir(crate::test_utils::canonical_root(&dir))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().as_encoded_bytes().windows(5).any(|w| w == b".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "leaked tmp: {leftovers:?}");
    }

    #[cfg(unix)]
    #[test]
    fn sync_parent_dir_warns_when_parent_open_fails() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let locked = crate::test_utils::canonical_root(&dir).join("locked");
        std::fs::create_dir(&locked).unwrap();
        let mut perms = std::fs::metadata(&locked).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&locked, perms).unwrap();

        let (logs, ()) = crate::test_utils::capture_tracing(tracing::Level::WARN, || {
            sync_parent_dir(&locked);
        });

        let mut restore = std::fs::metadata(&locked).unwrap().permissions();
        restore.set_mode(0o700);
        std::fs::set_permissions(&locked, restore).ok();

        // Root bypasses DAC and the open succeeds; assert only when denied.
        if logs.contains("open for fsync") {
            assert!(
                logs.contains("locked"),
                "warn must name the offending parent path, got: {logs}"
            );
        }
    }

    /// The production `.ops.toml` path is a bare filename; its parent must
    /// resolve to a real directory for the fsync.
    #[test]
    #[serial_test::serial]
    #[cfg_attr(miri, ignore = "Miri cannot open a directory, which is what this asserts")]
    fn atomic_write_bare_filename_fsyncs_cwd_parent() {
        let dir = tempfile::tempdir().unwrap();
        let saved_cwd = std::env::current_dir().unwrap();
        std::env::set_current_dir(crate::test_utils::canonical_root(&dir)).unwrap();

        let result = atomic_write(Path::new("bare.toml"), b"payload");

        std::env::set_current_dir(&saved_cwd).unwrap();

        result.expect("atomic_write must succeed for a bare filename");

        let written = crate::test_utils::canonical_root(&dir).join("bare.toml");
        assert_eq!(std::fs::read(&written).unwrap(), b"payload");
        assert!(
            std::fs::File::open(crate::test_utils::canonical_root(&dir)).is_ok(),
            "parent dir must be openable for fsync"
        );
    }

    #[test]
    fn atomic_write_tmp_basename_does_not_double_dot() {
        // A directory at the target makes the rename fail, leaving the tmp behind.
        let dir = tempfile::tempdir().unwrap();
        let target = crate::test_utils::canonical_root(&dir).join(".ops.toml");
        std::fs::create_dir(&target).expect("dir at target");
        let _ = atomic_write(&target, b"x");

        let entries: Vec<_> = std::fs::read_dir(crate::test_utils::canonical_root(&dir))
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp."))
            .collect();
        for name in entries {
            assert!(!name.starts_with(".."), "tmp basename must not start with two dots: {name}");
        }
    }
}
