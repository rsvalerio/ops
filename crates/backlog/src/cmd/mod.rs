//! Command handlers: plain option structs (no clap), writer-injectable
//! cores. Errors are `anyhow` with the file path attached.

pub mod about;
pub mod cleanup;
pub mod commit;
pub mod create;
pub mod edit;
pub mod git;
pub mod list;
pub mod search;
pub mod view;
pub mod wave;
pub mod wave_claim;
pub mod wave_create;

pub use about::run_about_backlog;
pub use cleanup::{run_cleanup, CleanupOptions};
pub use commit::{run_commit, CommitOptions};
pub use create::{create_task, run_create, CreateOptions, Created};
pub use edit::{run_edit, EditOptions};
pub use list::{run_list, ListOptions};
pub use search::{run_search, SearchOptions};
pub use view::{run_view, ViewOptions};
pub use wave::{
    run_wave_list, run_wave_members, run_wave_migrate, run_wave_overlap, WaveListOptions,
    WaveMembersOptions, WaveMigrateOptions, WaveOverlapOptions, DEFAULT_WAVE_MARKER,
};
pub use wave_claim::{run_wave_claim, run_wave_park, WaveClaimOptions, WaveParkOptions};
pub use wave_create::{run_wave_create, WaveCreateOptions, DEFAULT_WAVE_STATUS};

use std::io::Write;

/// Output mode for `task view` / `task list`: exactly one renderer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputFormat {
    /// Human-readable rendering; the default.
    #[default]
    Plain,
    /// The machine-readable JSON envelope.
    Json,
}

impl OutputFormat {
    /// The format the CLI's flag pair selects; `--plain` renders identically
    /// to the default.
    #[must_use]
    pub const fn from_json_flag(json: bool) -> Self {
        if json {
            Self::Json
        } else {
            Self::Plain
        }
    }
}

/// The host wall clock as a UTC instant, read once at the command edge so
/// handlers stay testable.
pub(crate) fn wall_clock() -> anyhow::Result<jiff::Timestamp> {
    use anyhow::Context as _;
    jiff::Timestamp::try_from(std::time::SystemTime::now())
        .context("system clock reads outside the representable date range")
}

/// `days` UTC calendar days as a duration (a UTC day is exactly 24 hours).
pub(crate) const fn utc_days(days: i64) -> jiff::SignedDuration {
    jiff::SignedDuration::from_hours(days.saturating_mul(24))
}

/// Ask `<prompt> [y/N] ` and read one answer line; only `y`/`yes`
/// (case-insensitive) proceeds, so EOF cancels.
pub(crate) fn confirm<W: Write>(
    prompt: &str,
    input: &mut dyn std::io::BufRead,
    out: &mut W,
) -> anyhow::Result<bool> {
    use anyhow::Context as _;
    write!(out, "{prompt} [y/N] ").context("printing the confirmation prompt")?;
    out.flush().context("flushing the confirmation prompt")?;
    let mut answer = String::new();
    input.read_line(&mut answer).context("reading the confirmation answer")?;
    Ok(matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes"))
}

/// Write `contents` to `path` so the destination is never observable
/// half-written: stage next to it, then `rename` over it.
///
/// The staging file is created exclusively, so it can't follow a planted
/// symlink or be truncated by another writer; its dot-prefixed name keeps a
/// crash leftover invisible to task scans.
pub(crate) fn atomic_write(path: &std::path::Path, contents: &str) -> anyhow::Result<()> {
    use anyhow::Context as _;
    let staging = stage_contents(path, contents)?;
    if let Err(err) = std::fs::rename(&staging, path) {
        std::fs::remove_file(&staging).ok();
        return Err(err).with_context(|| format!("replacing {}", path.display()));
    }
    Ok(())
}

/// Write `contents` to a synced, exclusively created staging file next to
/// `path` (see [`staging_name`]) and return its path; a failed write
/// removes it.
fn stage_contents(path: &std::path::Path, contents: &str) -> anyhow::Result<std::path::PathBuf> {
    use anyhow::Context as _;
    use std::io::Write as _;

    let Some(name) = path.file_name() else {
        anyhow::bail!("{} has no file name to stage a write under", path.display());
    };
    let staging = path.with_file_name(staging_name(&name.to_string_lossy(), std::process::id()));
    let mut handle = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staging)
        .with_context(|| format!("staging {}", path.display()))?;
    if let Err(err) = handle.write_all(contents.as_bytes()).and_then(|()| handle.sync_all()) {
        std::fs::remove_file(&staging).ok();
        return Err(err).with_context(|| format!("staging {}", path.display()));
    }
    Ok(staging)
}

/// `NAME_MAX` on every filesystem a backlog tree plausibly lives on; a
/// longer staging name fails with `ENAMETOOLONG`.
const NAME_MAX: usize = 255;

/// `.{name}.{pid}.tmp`, truncated and suffixed with a hash of the full name
/// when it would exceed [`NAME_MAX`], so long names stay distinct.
fn staging_name(name: &str, pid: u32) -> String {
    let plain = format!(".{name}.{pid}.tmp");
    if plain.len() <= NAME_MAX {
        return plain;
    }
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    name.hash(&mut hasher);
    let digest = hasher.finish();
    let tail = format!(".{digest:016x}.{pid}.tmp");
    // Truncate on a char boundary so a character is never split.
    let budget = NAME_MAX.saturating_sub(tail.len()).saturating_sub(1);
    let mut end = budget.min(name.len());
    while end > 0 && !name.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    let prefix = name.get(..end).unwrap_or_default();
    format!(".{prefix}{tail}")
}

/// A no-clobber claim found its destination already taken. A typed source
/// so a recovering caller can `downcast_ref` instead of parsing messages.
#[derive(Debug)]
pub struct DestinationTaken {
    pub path: std::path::PathBuf,
}

impl std::fmt::Display for DestinationTaken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} already exists; refusing to overwrite it", self.path.display())
    }
}

impl std::error::Error for DestinationTaken {}

/// Claim the name `to` for the file at `from` without ever replacing an
/// existing `to`.
///
/// `rename` would replace a file appearing after a check; `link(2)` fails
/// with `EEXIST` atomically. The source name stays for the caller to drop.
pub(crate) fn link_noclobber(from: &std::path::Path, to: &std::path::Path) -> anyhow::Result<()> {
    match std::fs::hard_link(from, to) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            Err(anyhow::Error::new(DestinationTaken { path: to.to_path_buf() }))
        }
        Err(err) => Err(anyhow::Error::new(err).context(format!(
            "linking {} to {}",
            from.display(),
            to.display()
        ))),
    }
}

/// `atomic_write` for a destination that must not already exist.
///
/// Stages and syncs first, then claims the name with `link_noclobber`, so
/// the destination is absent or complete and never replaced.
///
/// # Errors
///
/// The destination already exists ([`DestinationTaken`]), or staging or
/// linking failed.
pub fn atomic_write_noclobber(path: &std::path::Path, contents: &str) -> anyhow::Result<()> {
    let staging = stage_contents(path, contents)?;
    let claimed = link_noclobber(&staging, path);
    // Best-effort: the staging name is redundant either way, and a leftover
    // is invisible to task scans.
    std::fs::remove_file(&staging).ok();
    claimed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noclobber_publish_refuses_a_taken_name_with_a_typed_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("task-0001 - t.md");
        atomic_write_noclobber(&path, "first").expect("first publish");
        let err = atomic_write_noclobber(&path, "second").expect_err("name is taken");
        let taken = err.downcast_ref::<DestinationTaken>().expect("typed refusal");
        assert_eq!(taken.path, path);
        assert!(err.to_string().contains("refusing to overwrite"));
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "first");
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .expect("list")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with('.'))
            .collect();
        assert!(leftovers.is_empty(), "no staging file left: {leftovers:?}");
    }

    #[test]
    fn short_names_keep_the_plain_staging_scheme() {
        assert_eq!(
            staging_name("task-0001 - original.md", 1234),
            ".task-0001 - original.md.1234.tmp"
        );
    }

    #[test]
    fn long_names_truncate_to_fit_and_stay_distinct() {
        let base = "task-0002 - ";
        let filler = |n: usize| "x".repeat(n);
        let a = format!("{base}{}a.md", filler(239));
        let b = format!("{base}{}b.md", filler(239));
        let staged = staging_name(&a, 1234);
        assert_eq!(a.len(), NAME_MAX, "destination itself sits at NAME_MAX");
        assert!(staged.len() <= NAME_MAX, "staging name must fit: {} bytes", staged.len());
        assert!(staged.starts_with(&format!(".{base}")), "prefix survives for diagnostics");
        assert_ne!(staged, staging_name(&b, 1234), "shared prefix must not collide");
    }

    #[test]
    fn truncation_respects_char_boundaries() {
        // 'é' is two bytes, so most budgets cut mid-character.
        let name = "é".repeat(130);
        let staged = staging_name(&name, 1234);
        assert!(staged.len() <= NAME_MAX);
        assert!(staged.is_char_boundary(staged.len()));
    }
}
