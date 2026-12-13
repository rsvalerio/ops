//! Git directory discovery: walks up to a repo's `.git`, resolving worktree
//! pointer files and refusing symlinked `.git` entries callers would write into.

use std::path::{Component, Path, PathBuf};

use ops_core::text::{read_capped_bytes, read_capped_bytes_following, CappedReadError};

/// Bounds the upward `.git` walk.
const FIND_GIT_DIR_MAX_DEPTH: usize = 64;

/// Maximum `..` traversal allowed in a relative `gitdir:` pointer.
///
/// Real pointers step up at most one or two directories; deeper traversal is
/// a redirection attack on the hook installer, which writes into the result.
const MAX_GITDIR_PARENT_TRAVERSAL: usize = 2;

/// Back-reference file git writes inside a worktree gitdir, naming its `.git` file.
const GITDIR_BACKREFERENCE: &str = "gitdir";

/// Byte cap for the back-reference read; git writes a single path.
const MAX_GITDIR_BACKREFERENCE_BYTES: u64 = 64 * 1024;

/// Byte cap for the `.git` pointer read; git writes a single `gitdir:` line.
const MAX_GITDIR_POINTER_BYTES: u64 = 64 * 1024;

/// Find the `.git` directory by walking up from `from`.
///
/// A `.git` directory is returned canonicalised; a `.git` file is resolved as
/// a `gitdir:` pointer. The walk stops at the first `.git` entry, like git: a
/// refused entry (symlink, bad pointer, other file type) returns `None` rather
/// than ascending, since the enclosing repo does not own a nested checkout and
/// the hook installer would write into the wrong repository.
#[must_use]
pub fn find_git_dir(from: &Path) -> Option<PathBuf> {
    // `pop` returns false once a relative path has no parent, so without
    // this normalisation a relative input would truncate the walk to one
    // probe and answer "not a git repository" inside a real repo.
    let mut dir = if from.is_absolute() {
        from.to_path_buf()
    } else {
        std::path::absolute(from).unwrap_or_else(|_| from.to_path_buf())
    };
    for _ in 0..FIND_GIT_DIR_MAX_DEPTH {
        match probe_git_entry(&dir.join(".git")) {
            GitEntry::Found(found) => return Some(found),
            GitEntry::Refused => return None,
            GitEntry::Absent => {}
        }
        if !dir.pop() {
            return None;
        }
    }
    None
}

/// What one level of the [`find_git_dir`] walk found at `<dir>/.git`.
#[derive(Debug, PartialEq, Eq)]
enum GitEntry {
    Absent,
    Found(PathBuf),
    /// A `.git` entry exists here but was refused: the walk stops.
    Refused,
}

fn probe_git_entry(candidate: &Path) -> GitEntry {
    let meta = match std::fs::symlink_metadata(candidate) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return GitEntry::Absent,
        Err(err) => {
            // Something is there but cannot even be stat'ed: refuse rather
            // than guess, and never fall through to an enclosing repository.
            tracing::debug!(
                path = ?candidate.display(),
                error = ?err,
                "failed to stat .git entry; stopping the walk",
            );
            return GitEntry::Refused;
        }
    };
    let ft = meta.file_type();
    if ft.is_dir() {
        GitEntry::Found(
            std::fs::canonicalize(candidate).unwrap_or_else(|_| candidate.to_path_buf()),
        )
    } else if ft.is_file() {
        read_gitdir_pointer(candidate).map_or(GitEntry::Refused, |resolved| {
            GitEntry::Found(std::fs::canonicalize(&resolved).unwrap_or(resolved))
        })
    } else {
        // A symlinked `.git` (or a FIFO, socket, device) is never trusted for
        // writes, and it still marks this level as the repository root.
        tracing::debug!(
            path = ?candidate.display(),
            "`.git` entry is neither a directory nor a regular file; stopping the walk",
        );
        GitEntry::Refused
    }
}

/// Resolve a `.git` pointer file (worktrees / submodules) to the real gitdir.
///
/// Only the exact single-line `gitdir: <path>` shape git writes is accepted
/// (no indentation, no second `gitdir:` line): the result feeds a write of an
/// executable hook. A relative target must pass the
/// [`MAX_GITDIR_PARENT_TRAVERSAL`] cap and then sit under [`canonical_anchor`];
/// an absolute one goes through [`resolve_absolute_gitdir`].
fn read_gitdir_pointer(file: &Path) -> Option<PathBuf> {
    // A symlinked ancestor (`/tmp` on macOS) is ordinary, so follow symlinks;
    // the probe already lstat'ed the final component and the open refuses a FIFO.
    let content = match capped_utf8(read_capped_bytes_following(file, MAX_GITDIR_POINTER_BYTES)) {
        Ok(c) => c,
        Err(err) => {
            // Debug-format: an attacker-controlled path must not inject
            // newlines/ANSI escapes into logs.
            tracing::debug!(
                path = ?file.display(),
                error = %err,
                "failed to read .git pointer file; refusing it",
            );
            return None;
        }
    };
    // Strict shape: trim only trailing whitespace (CRLF), reject indentation.
    let mut hits = content.lines().filter_map(|l| {
        let trimmed_end = l.trim_end();
        let rest = trimmed_end.strip_prefix("gitdir:")?;
        Some(rest)
    });
    let rest = hits.next()?;
    if hits.next().is_some() {
        tracing::debug!(
            path = ?file.display(),
            "gitdir pointer has multiple `gitdir:` lines; refusing to disambiguate"
        );
        return None;
    }
    let target = Path::new(rest.trim());
    let parent = file.parent()?;
    if target.is_absolute() {
        return resolve_absolute_gitdir(file, parent, target);
    }
    if max_parent_escape(target) > MAX_GITDIR_PARENT_TRAVERSAL {
        return None;
    }
    let joined = parent.join(target);
    let anchor = canonical_anchor(parent)?;
    let canonical_target = canonicalize_gitdir_target(&joined)?;
    if !canonical_target.starts_with(&anchor) {
        tracing::debug!(
            anchor = ?anchor.display(),
            target = ?canonical_target.display(),
            "gitdir pointer escapes worktree-root anchor; rejecting",
        );
        return None;
    }
    Some(canonical_target)
}

/// Canonical containment anchor for a resolved gitdir.
///
/// The textual `..` cap is symlink-blind (`link/../../etc`), so the canonical
/// result must also stay under this anchor. A rootlike anchor is refused:
/// `starts_with("/")` would admit everything.
fn canonical_anchor(parent: &Path) -> Option<PathBuf> {
    let Some(anchor_raw) = anchor_ancestor(parent) else {
        tracing::debug!(
            parent = ?parent.display(),
            "gitdir pointer: canonical anchor would be the filesystem root; refusing to resolve"
        );
        return None;
    };
    // Breadcrumb tells a canonicalize error apart from no `.git` and from an
    // escape rejection.
    match std::fs::canonicalize(anchor_raw) {
        Ok(p) if p.parent().is_none() => {
            tracing::debug!(
                anchor_raw = ?anchor_raw.display(),
                anchor = ?p.display(),
                "gitdir pointer: anchor canonicalizes to the filesystem root; refusing to resolve"
            );
            None
        }
        Ok(p) => Some(p),
        Err(e) => {
            tracing::debug!(
                anchor_raw = ?anchor_raw.display(),
                error = ?e,
                "gitdir pointer: failed to canonicalize anchor; treating as no gitdir"
            );
            None
        }
    }
}

/// The lexical ancestor at most [`MAX_GITDIR_PARENT_TRAVERSAL`] levels above
/// `parent`, floored below the filesystem root so `/srv/checkout/.git` anchors
/// at `/srv`, not `/`. `None` when only the root is available.
fn anchor_ancestor(parent: &Path) -> Option<&Path> {
    let mut anchor = None;
    for candidate in parent.ancestors().take(MAX_GITDIR_PARENT_TRAVERSAL + 1) {
        // `parent() == None` identifies a root (`/`, or a Windows prefix root)
        // and, for relative inputs, the empty path that terminates the walk.
        if candidate.parent().is_none() {
            break;
        }
        anchor = Some(candidate);
    }
    anchor
}

fn canonicalize_gitdir_target(target: &Path) -> Option<PathBuf> {
    match std::fs::canonicalize(target) {
        Ok(p) => Some(p),
        Err(e) => {
            tracing::debug!(
                target = ?target.display(),
                error = ?e,
                "gitdir pointer: failed to canonicalize gitdir target; treating as no gitdir"
            );
            None
        }
    }
}

/// Validate an **absolute** `gitdir:` target.
///
/// A planted `.git` file anywhere in the walk could otherwise redirect the
/// hook install. The canonical target is accepted when it:
///
/// 1. sits under the same anchor a relative pointer would ([`canonical_anchor`]);
/// 2. has a `<target>/gitdir` back-reference naming this pointer, as
///    `git worktree add` writes for distant worktrees; or
/// 3. is a substantive git dir, as `git init --separate-git-dir` makes, which
///    writes no reverse link at all.
///
/// Rule 3 is a substance check, not containment; `paths::canonical_git_dir`
/// still requires the `.git` / `.git/worktrees/<name>` shape downstream.
fn resolve_absolute_gitdir(pointer: &Path, parent: &Path, target: &Path) -> Option<PathBuf> {
    let canonical_target = canonicalize_gitdir_target(target)?;
    if canonical_anchor(parent).is_some_and(|anchor| canonical_target.starts_with(&anchor)) {
        return Some(canonical_target);
    }
    if has_gitdir_backreference(&canonical_target, pointer) {
        return Some(canonical_target);
    }
    if is_separate_git_dir(&canonical_target) {
        return Some(canonical_target);
    }
    tracing::debug!(
        pointer = ?pointer.display(),
        target = ?canonical_target.display(),
        "absolute gitdir pointer is not anchored, back-referenced, or a separate git dir; rejecting",
    );
    None
}

/// True when `dir` has `HEAD` plus `objects/` and `refs/`: the only signal a
/// `--separate-git-dir` layout offers.
fn is_separate_git_dir(dir: &Path) -> bool {
    dir.join("HEAD").is_file() && dir.join("objects").is_dir() && dir.join("refs").is_dir()
}

/// Decode a capped read as strict UTF-8, keeping every failure typed so each
/// caller can log its own file.
fn capped_utf8(read: Result<Vec<u8>, CappedReadError>) -> Result<String, CappedReadError> {
    String::from_utf8(read?).map_err(|e| CappedReadError::InvalidUtf8(e.utf8_error()))
}

/// True when `gitdir/gitdir` names `pointer`: git worktree's reverse link.
fn has_gitdir_backreference(gitdir: &Path, pointer: &Path) -> bool {
    let backreference = gitdir.join(GITDIR_BACKREFERENCE);
    // `gitdir` is canonical, so its prefix holds no symlink, and git writes the
    // back-reference as a plain file: the strict no-symlink read applies.
    let recorded =
        match capped_utf8(read_capped_bytes(&backreference, MAX_GITDIR_BACKREFERENCE_BYTES)) {
            Ok(recorded) => recorded,
            Err(err) => {
                tracing::debug!(
                    path = ?backreference.display(),
                    error = %err,
                    "no usable gitdir back-reference",
                );
                return false;
            }
        };
    let Some(canonical_pointer) = canonicalize_gitdir_target(pointer) else {
        return false;
    };
    canonicalize_gitdir_target(Path::new(recorded.trim()))
        .is_some_and(|recorded| recorded == canonical_pointer)
}

/// Peak number of directories `path` ascends above its start: `a/../../b`
/// peaks at 1, `../../etc` at 2.
///
/// `peak` stays `usize` so no fallible conversion can report "no escape".
fn max_parent_escape(path: &Path) -> usize {
    let mut depth: i64 = 0;
    let mut peak: usize = 0;
    for c in path.components() {
        match c {
            Component::ParentDir => {
                // One step per path component, so the `i64` cannot saturate.
                depth = depth.saturating_sub(1);
                if depth < 0 {
                    let escape = usize::try_from(depth.unsigned_abs()).unwrap_or(usize::MAX);
                    if escape > peak {
                        peak = escape;
                    }
                }
            }
            Component::Normal(_) => depth = depth.saturating_add(1),
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    peak
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pins `?`-formatting of pointer paths against log-line injection.
    #[test]
    fn git_pointer_path_debug_escapes_control_characters() {
        let p = Path::new("a\nb\u{1b}[31mc/.git");
        let rendered = format!("{:?}", p.display());
        assert!(!rendered.contains('\n'));
        assert!(!rendered.contains('\u{1b}'));
        assert!(rendered.contains("\\n"));
    }

    #[test]
    fn find_git_dir_in_current() {
        let dir = tempfile::tempdir().expect("tempdir");
        let git = dir.path().join(".git");
        std::fs::create_dir(&git).unwrap();
        let expected = std::fs::canonicalize(&git).unwrap();
        assert_eq!(find_git_dir(dir.path()), Some(expected));
    }

    #[test]
    fn find_git_dir_in_parent() {
        let dir = tempfile::tempdir().expect("tempdir");
        let git = dir.path().join(".git");
        std::fs::create_dir(&git).unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let expected = std::fs::canonicalize(&git).unwrap();
        assert_eq!(find_git_dir(&sub), Some(expected));
    }

    #[test]
    fn find_git_dir_not_found() {
        let dir = tempfile::tempdir().expect("tempdir");
        let result = find_git_dir(dir.path());
        assert!(result.is_none());
    }

    /// A relative input is made absolute first, or `pop` would end the walk early.
    #[test]
    #[serial_test::serial]
    fn find_git_dir_walks_up_from_a_relative_starting_path() {
        use crate::test_helpers::CwdGuard;

        let dir = tempfile::tempdir().expect("tempdir");
        let git = dir.path().join(".git");
        std::fs::create_dir(&git).unwrap();
        let deep = dir.path().join("a/b/c");
        std::fs::create_dir_all(&deep).unwrap();
        let expected = std::fs::canonicalize(&git).unwrap();

        let _cwd = CwdGuard::new(&deep).expect("CwdGuard");
        assert_eq!(find_git_dir(Path::new(".")), Some(expected.clone()));
        std::fs::create_dir_all("a/b/c").unwrap();
        assert_eq!(
            find_git_dir(Path::new("a/b/c")),
            Some(expected.clone()),
            "a relative subdir must walk up to the repo root"
        );
        assert_eq!(
            find_git_dir(Path::new("..")),
            Some(expected),
            "a relative parent hop must walk up to the repo root"
        );
    }

    #[test]
    fn find_git_dir_resolves_worktree_pointer_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let real_gitdir = dir.path().join("worktrees/feature");
        std::fs::create_dir_all(&real_gitdir).unwrap();
        let worktree = dir.path().join("checkout");
        std::fs::create_dir(&worktree).unwrap();
        let pointer = worktree.join(".git");
        std::fs::write(&pointer, format!("gitdir: {}\n", real_gitdir.display())).unwrap();
        let expected = std::fs::canonicalize(&real_gitdir).unwrap();
        assert_eq!(find_git_dir(&worktree), Some(expected));
    }

    #[cfg(unix)]
    #[test]
    fn find_git_dir_skips_symlinked_dot_git() {
        let dir = tempfile::tempdir().expect("tempdir");
        let outside = dir.path().join("attacker_repo");
        std::fs::create_dir(&outside).unwrap();
        let workspace = dir.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        std::os::unix::fs::symlink(&outside, workspace.join(".git")).unwrap();
        // A symlinked .git is refused, and the walk stops there.
        assert_eq!(find_git_dir(&workspace), None);
    }

    /// A refused nested `.git` stops the walk rather than using the enclosing repo.
    #[test]
    fn find_git_dir_stops_at_a_refused_entry_instead_of_using_the_enclosing_repo() {
        let dir = tempfile::tempdir().expect("tempdir");
        let outer_git = dir.path().join(".git");
        std::fs::create_dir(&outer_git).unwrap();
        let outer_git = std::fs::canonicalize(&outer_git).unwrap();

        // A malformed pointer and an over-cap traversal: both refused.
        let malformed = dir.path().join("malformed");
        std::fs::create_dir(&malformed).unwrap();
        std::fs::write(malformed.join(".git"), "not a pointer\n").unwrap();
        let escaping = dir.path().join("x/y/escaping");
        std::fs::create_dir_all(&escaping).unwrap();
        std::fs::write(escaping.join(".git"), "gitdir: ../../../../elsewhere\n").unwrap();

        for nested in [&malformed, &escaping] {
            let sub = nested.join("src");
            std::fs::create_dir(&sub).unwrap();
            assert_eq!(find_git_dir(nested), None, "{}", nested.display());
            assert_eq!(find_git_dir(&sub), None, "{}", sub.display());
        }

        #[cfg(unix)]
        {
            let symlinked = dir.path().join("symlinked");
            std::fs::create_dir(&symlinked).unwrap();
            std::os::unix::fs::symlink(&outer_git, symlinked.join(".git")).unwrap();
            assert_eq!(find_git_dir(&symlinked), None);
        }

        // Control: with no `.git` entry in between, the outer repo is found.
        let plain = dir.path().join("plain/src");
        std::fs::create_dir_all(&plain).unwrap();
        assert_eq!(find_git_dir(&plain), Some(outer_git));
    }

    /// An oversize pointer file is refused with a breadcrumb.
    #[test]
    fn oversize_gitdir_pointer_is_refused_with_a_breadcrumb() {
        let dir = tempfile::tempdir().expect("tempdir");
        let real = dir.path().join("real_gitdir");
        std::fs::create_dir(&real).unwrap();
        let pointer = dir.path().join(".git");
        // A well-formed pointer line followed by padding past the cap, so
        // only the size check can refuse it.
        let mut body = format!("gitdir: {}\n", real.display());
        body.push_str(&"\n".repeat(usize::try_from(MAX_GITDIR_POINTER_BYTES).unwrap()));
        std::fs::write(&pointer, body).unwrap();

        let (logged, ()) = ops_core::test_utils::capture_tracing(tracing::Level::DEBUG, || {
            assert_eq!(read_gitdir_pointer(&pointer), None);
        });
        assert!(logged.contains("failed to read .git pointer file"), "got: {logged}");
        assert!(logged.contains("byte cap"), "got: {logged}");
    }

    #[test]
    fn find_git_dir_rejects_excessive_parent_traversal_in_pointer() {
        let dir = tempfile::tempdir().expect("tempdir");
        let chain = dir.path().join("a/b/c");
        std::fs::create_dir_all(&chain).unwrap();
        let target = dir.path().join("etc_passwd");
        std::fs::create_dir(&target).unwrap();
        // HEAD so a downstream `looks_like_git_dir` would accept the target.
        std::fs::write(target.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let pointer = chain.join(".git");
        std::fs::write(&pointer, "gitdir: ../../../etc_passwd\n").unwrap();

        assert_eq!(find_git_dir(&chain), None);
    }

    #[test]
    fn max_parent_escape_counts_peak_traversal() {
        assert_eq!(max_parent_escape(Path::new("../actual")), 1);
        assert_eq!(max_parent_escape(Path::new("../../../etc")), 3);
        // Net 1 step up but peak is 2.
        assert_eq!(max_parent_escape(Path::new("../../foo/bar")), 2);
        // No escape — `a/..` cancels out.
        assert_eq!(max_parent_escape(Path::new("a/../b")), 0);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_gitdir_pointer_is_logged_at_debug() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("tempdir");
        let pointer = dir.path().join(".git");
        std::fs::write(&pointer, "gitdir: /tmp/whatever\n").unwrap();
        std::fs::set_permissions(&pointer, std::fs::Permissions::from_mode(0o000)).unwrap();

        let (logged, ()) = ops_core::test_utils::capture_tracing(tracing::Level::DEBUG, || {
            // Walking from the workspace root finds *its* .git, not ours, so
            // probe the entry directly to exercise the read-error path.
            assert_eq!(probe_git_entry(&pointer), GitEntry::Refused);
        });

        // Restore permissions so tempdir cleanup succeeds.
        let _ = std::fs::set_permissions(&pointer, std::fs::Permissions::from_mode(0o644));

        assert!(
            logged.contains("failed to read .git pointer file"),
            "expected debug log, got: {logged}",
        );
    }

    /// `link/../../target` passes the textual cap; if `link` is a symlink, only
    /// the post-canonicalize containment check catches the redirect.
    #[cfg(unix)]
    #[test]
    fn find_git_dir_rejects_symlink_redirect_through_cancellation_pattern() {
        let dir = tempfile::tempdir().expect("tempdir");
        // Deep enough that the anchor (`<tempdir>/w/a/b`) is inside the tempdir.
        let pointer_parent = dir.path().join("w/a/b/c/d");
        std::fs::create_dir_all(&pointer_parent).unwrap();
        let escape_target = dir.path().join("escape_target");
        std::fs::create_dir(&escape_target).unwrap();
        std::fs::write(escape_target.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let symlink = pointer_parent.join("sym");
        std::os::unix::fs::symlink(dir.path(), &symlink).unwrap();

        let pointer = pointer_parent.join(".git");
        // Peak textual escape is 0: only the containment check can refuse it.
        std::fs::write(&pointer, "gitdir: sym/../escape_target\n").unwrap();

        assert_eq!(find_git_dir(&pointer_parent), None);
    }

    /// The anchor never degenerates to `/`; pinned lexically because those
    /// layouts cannot be created in a test.
    #[test]
    fn anchor_ancestor_is_floored_below_the_filesystem_root() {
        assert_eq!(anchor_ancestor(Path::new("/a/b/c/d")), Some(Path::new("/a/b")));
        // Shallow: floor at the deepest non-root ancestor, not `/`.
        assert_eq!(anchor_ancestor(Path::new("/srv/checkout")), Some(Path::new("/srv")));
        assert_eq!(anchor_ancestor(Path::new("/repo")), Some(Path::new("/repo")));
        assert_eq!(anchor_ancestor(Path::new("/")), None);
    }

    /// A shallow pointer (`/tmp/.tmpXXXX/.git`) must not get a vacuous `/` anchor.
    #[cfg(unix)]
    #[test]
    fn find_git_dir_rejects_out_of_tree_redirect_from_a_shallow_pointer() {
        let dir = tempfile::tempdir().expect("tempdir");

        let unfloored =
            dir.path().ancestors().nth(MAX_GITDIR_PARENT_TRAVERSAL).unwrap_or_else(|| dir.path());
        if unfloored.parent().is_some() {
            // TMPDIR is too deep here to reproduce the degenerate case.
            return;
        }

        // Any real directory outside the temp tree will do.
        let out_of_tree = Path::new(env!("CARGO_MANIFEST_DIR"));
        let symlink = dir.path().join("sym");
        std::os::unix::fs::symlink(out_of_tree, &symlink).unwrap();

        let pointer = dir.path().join(".git");
        // Textual escape is 0, so only the anchor check can refuse this.
        std::fs::write(&pointer, "gitdir: sym\n").unwrap();

        assert_eq!(
            read_gitdir_pointer(&pointer),
            None,
            "a shallow pointer must not get a vacuous containment anchor"
        );
    }

    /// A leading tab or space is refused, not trimmed.
    #[test]
    fn read_gitdir_pointer_rejects_indented_line() {
        let dir = tempfile::tempdir().expect("tempdir");
        let pointer = dir.path().join(".git");
        std::fs::write(&pointer, "\tgitdir: /tmp/real\n").unwrap();
        assert!(read_gitdir_pointer(&pointer).is_none());

        let pointer2 = dir.path().join(".git2");
        std::fs::write(&pointer2, "  gitdir: /tmp/real\n").unwrap();
        assert!(read_gitdir_pointer(&pointer2).is_none());
    }

    #[test]
    fn read_gitdir_pointer_rejects_multiple_gitdir_lines() {
        let dir = tempfile::tempdir().expect("tempdir");
        let pointer = dir.path().join(".git");
        std::fs::write(&pointer, "gitdir: /attacker\ngitdir: /real\n").unwrap();
        assert!(read_gitdir_pointer(&pointer).is_none());
    }

    #[test]
    fn read_gitdir_pointer_accepts_single_well_formed_line() {
        let dir = tempfile::tempdir().expect("tempdir");
        let real = dir.path().join("real_gitdir");
        std::fs::create_dir(&real).unwrap();
        let pointer = dir.path().join(".git");
        std::fs::write(&pointer, format!("gitdir: {}\n", real.display())).unwrap();
        let resolved = read_gitdir_pointer(&pointer).expect("resolved");
        assert!(resolved.ends_with("real_gitdir"));
    }

    /// An unanchored, un-back-referenced absolute target is refused even when it
    /// looks like a repository.
    #[test]
    fn find_git_dir_rejects_unanchored_absolute_pointer() {
        let dir = tempfile::tempdir().expect("tempdir");
        // Anchor is `<tmp>/work/a/b`, which does not contain the planted target.
        let worktree = dir.path().join("work/a/b/c/checkout");
        std::fs::create_dir_all(&worktree).unwrap();
        let planted = dir.path().join("elsewhere/.git");
        std::fs::create_dir_all(&planted).unwrap();
        std::fs::write(planted.join("HEAD"), "ref: refs/heads/main\n").unwrap();

        let pointer = worktree.join(".git");
        let absolute = std::fs::canonicalize(&planted).unwrap();
        std::fs::write(&pointer, format!("gitdir: {}\n", absolute.display())).unwrap();

        assert_eq!(find_git_dir(&worktree), None);
    }

    /// `--separate-git-dir` writes no reverse link (git 2.53); `HEAD` plus
    /// `objects/` and `refs/` is enough.
    #[test]
    fn find_git_dir_accepts_external_separate_git_dir() {
        let dir = tempfile::tempdir().expect("tempdir");
        let worktree = dir.path().join("work/a/b/c/checkout");
        std::fs::create_dir_all(&worktree).unwrap();
        let external = dir.path().join("elsewhere/repo.git");
        std::fs::create_dir_all(external.join("objects")).unwrap();
        std::fs::create_dir_all(external.join("refs")).unwrap();
        std::fs::write(external.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        // No `<gitdir>/gitdir` back-reference: that is the point of the case.
        assert!(!external.join("gitdir").exists());

        let canonical_external = std::fs::canonicalize(&external).unwrap();
        std::fs::write(
            worktree.join(".git"),
            format!("gitdir: {}\n", canonical_external.display()),
        )
        .unwrap();

        assert_eq!(find_git_dir(&worktree), Some(canonical_external));
    }

    /// A directory with only `HEAD` fails all three rules.
    #[test]
    fn find_git_dir_rejects_out_of_scope_absolute_target_without_git_substance() {
        let dir = tempfile::tempdir().expect("tempdir");
        let worktree = dir.path().join("work/a/b/c/checkout");
        std::fs::create_dir_all(&worktree).unwrap();
        let planted = dir.path().join("elsewhere/.git");
        std::fs::create_dir_all(&planted).unwrap();
        // A convincing name and a HEAD, but no `objects/` and no `refs/`.
        std::fs::write(planted.join("HEAD"), "ref: refs/heads/main\n").unwrap();

        let canonical = std::fs::canonicalize(&planted).unwrap();
        std::fs::write(worktree.join(".git"), format!("gitdir: {}\n", canonical.display()))
            .unwrap();

        assert_eq!(find_git_dir(&worktree), None);
    }

    /// What `git worktree add` writes for a distant worktree: an absolute pointer
    /// plus the back-reference.
    #[test]
    fn find_git_dir_accepts_absolute_pointer_with_git_backreference() {
        let dir = tempfile::tempdir().expect("tempdir");
        let gitdir = dir.path().join("repo/.git/worktrees/feature");
        std::fs::create_dir_all(&gitdir).unwrap();
        std::fs::write(gitdir.join("HEAD"), "ref: refs/heads/feature\n").unwrap();
        // Deep enough that the anchor rule alone cannot accept it.
        let worktree = dir.path().join("far/away/from/the/repo/feature");
        std::fs::create_dir_all(&worktree).unwrap();
        let pointer = worktree.join(".git");

        let canonical_gitdir = std::fs::canonicalize(&gitdir).unwrap();
        std::fs::write(&pointer, format!("gitdir: {}\n", canonical_gitdir.display())).unwrap();
        std::fs::write(
            gitdir.join("gitdir"),
            format!("{}\n", std::fs::canonicalize(&pointer).unwrap().display()),
        )
        .unwrap();

        assert_eq!(find_git_dir(&worktree), Some(canonical_gitdir));
    }

    /// A FIFO back-reference is refused at the open instead of blocking.
    #[cfg(unix)]
    #[test]
    fn find_git_dir_refuses_fifo_backreference_without_blocking() {
        let dir = tempfile::tempdir().expect("tempdir");
        let gitdir = dir.path().join("repo/.git/worktrees/feature");
        std::fs::create_dir_all(&gitdir).unwrap();
        std::fs::write(gitdir.join("HEAD"), "ref: refs/heads/feature\n").unwrap();
        let worktree = dir.path().join("far/away/from/the/repo/feature");
        std::fs::create_dir_all(&worktree).unwrap();
        let canonical_gitdir = std::fs::canonicalize(&gitdir).unwrap();
        std::fs::write(worktree.join(".git"), format!("gitdir: {}\n", canonical_gitdir.display()))
            .unwrap();
        let status = ops_core::subprocess::status_locked(
            std::process::Command::new("mkfifo").arg(gitdir.join("gitdir")),
        )
        .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed");

        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::spawn(move || {
            let _ = tx.send(find_git_dir(&worktree));
        });
        let outcome = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("find_git_dir blocked on a FIFO back-reference instead of refusing it");
        handle.join().unwrap();
        assert_eq!(outcome, None);
    }

    /// The pointer read follows symlinks but still refuses a FIFO without blocking.
    #[cfg(unix)]
    #[test]
    fn read_gitdir_pointer_refuses_fifo_without_blocking() {
        let dir = tempfile::tempdir().expect("tempdir");
        let pointer = dir.path().join(".git");
        let status =
            ops_core::subprocess::status_locked(std::process::Command::new("mkfifo").arg(&pointer))
                .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed");

        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::spawn(move || {
            let _ = tx.send(read_gitdir_pointer(&pointer));
        });
        let outcome = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("read_gitdir_pointer blocked on a FIFO instead of refusing it");
        handle.join().unwrap();
        assert_eq!(outcome, None);
    }

    /// A back-reference naming another worktree's pointer proves nothing.
    #[test]
    fn find_git_dir_rejects_absolute_pointer_with_foreign_backreference() {
        let dir = tempfile::tempdir().expect("tempdir");
        let gitdir = dir.path().join("repo/.git/worktrees/feature");
        std::fs::create_dir_all(&gitdir).unwrap();
        std::fs::write(gitdir.join("HEAD"), "ref: refs/heads/feature\n").unwrap();
        let honest = dir.path().join("far/away/honest");
        std::fs::create_dir_all(&honest).unwrap();
        let honest_pointer = honest.join(".git");
        std::fs::write(&honest_pointer, "gitdir: whatever\n").unwrap();
        std::fs::write(
            gitdir.join("gitdir"),
            format!("{}\n", std::fs::canonicalize(&honest_pointer).unwrap().display()),
        )
        .unwrap();

        // The attacker's pointer, elsewhere, aiming at the same gitdir.
        let attacker = dir.path().join("far/away/attacker");
        std::fs::create_dir_all(&attacker).unwrap();
        let pointer = attacker.join(".git");
        std::fs::write(
            &pointer,
            format!("gitdir: {}\n", std::fs::canonicalize(&gitdir).unwrap().display()),
        )
        .unwrap();

        assert_eq!(find_git_dir(&attacker), None);
    }

    #[test]
    fn find_git_dir_relative_pointer() {
        let dir = tempfile::tempdir().expect("tempdir");
        let worktree = dir.path().join("checkout");
        std::fs::create_dir_all(worktree.join("../actual_gitdir")).unwrap();
        let pointer = worktree.join(".git");
        std::fs::write(&pointer, "gitdir: ../actual_gitdir\n").unwrap();
        let result = find_git_dir(&worktree).expect("should resolve");
        assert!(result.ends_with("actual_gitdir"));
    }
}
