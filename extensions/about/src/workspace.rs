//! Shared `[workspace].members` glob expansion for stack `project_units` providers.
//!
//! Each manifest is opened exactly once, so no symlink swap can redirect a read
//! between an `exists()` probe and the open. Only whole-segment `prefix/*` globs
//! are supported, and a member never resolves outside the workspace root,
//! lexically or through a symlink.

use std::path::{Component, Path};

/// Resolve workspace member globs against `root`, looking for `marker` in each candidate.
///
/// An exclude pattern with more than one `*` fails closed: the candidate is dropped.
pub fn resolve_member_globs(
    members: &[String],
    excludes: &[String],
    root: &Path,
    marker: &str,
) -> Vec<(String, String)> {
    let mut resolver = Resolver::new(root, marker);
    let mut resolved: Vec<(String, String)> = Vec::new();
    for member in members {
        if let Some(escape) = member_escape(member) {
            tracing::warn!(
                member,
                escape = escape.reason(),
                "workspace member escapes the workspace root; skipping"
            );
            continue;
        }
        match classify_member_pattern(member) {
            MemberPattern::Unsupported => tracing::warn!(
                member,
                "workspace member glob shape unsupported (only a whole-segment trailing `*`, e.g. `packages/*`); skipping"
            ),
            MemberPattern::SegmentGlob(prefix) => {
                resolved.extend(resolver.expand_segment_glob(member, prefix));
            }
            MemberPattern::Literal(literal) => {
                if let Some(manifest) = resolver.read_member_manifest(&root.join(literal)) {
                    resolved.push((literal.to_string(), manifest));
                }
            }
        }
    }
    if !excludes.is_empty() {
        resolved.retain(|(m, _)| !excludes.iter().any(|pat| matches_exclude(pat, m)));
    }
    resolved.sort_by(|a, b| a.0.cmp(&b.0));
    resolved.dedup_by(|a, b| a.0 == b.0);
    resolved
}

/// How a `[workspace].members` value escapes the workspace root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemberEscape {
    /// A `..` component walks out of the root.
    ParentTraversal,
    /// An absolute or drive-prefixed path; `Path::join` discards the root entirely.
    Absolute,
}

impl MemberEscape {
    const fn reason(self) -> &'static str {
        match self {
            Self::ParentTraversal => "parent-traversal",
            Self::Absolute => "absolute-path",
        }
    }
}

/// Whether `member` lexically escapes the root: it must be relative and `..`-free.
///
/// `root.join("/etc/foo")` discards `root`, so an absolute member would let a checked-in
/// manifest direct reads anywhere. Symlink escapes are caught in `read_member_manifest`.
fn member_escape(member: &str) -> Option<MemberEscape> {
    Path::new(member).components().find_map(|c| match c {
        Component::ParentDir => Some(MemberEscape::ParentTraversal),
        Component::RootDir | Component::Prefix(_) => Some(MemberEscape::Absolute),
        Component::CurDir | Component::Normal(_) => None,
    })
}

/// The glob shape of a member value, once [`member_escape`] has cleared it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemberPattern<'a> {
    Literal(&'a str),
    /// Directory prefix to enumerate: `""` for `*`, `"packages/"` for `packages/*`.
    SegmentGlob(&'a str),
    Unsupported,
}

/// Classify the glob shape of `member`.
///
/// Only a whole trailing-segment `*` is supported: partial-segment or recursive shapes
/// expanded as a directory listing would match every sibling.
fn classify_member_pattern(member: &str) -> MemberPattern<'_> {
    let Some((prefix, suffix)) = member.split_once('*') else {
        return MemberPattern::Literal(member);
    };
    let is_recursive = member.contains("**");
    let is_full_segment = suffix.is_empty() && (prefix.is_empty() || prefix.ends_with('/'));
    if is_recursive || !is_full_segment {
        return MemberPattern::Unsupported;
    }
    MemberPattern::SegmentGlob(prefix)
}

struct Resolver<'a> {
    root: &'a Path,
    marker: &'a str,
    /// Canonicalized lazily once, so a large monorepo pays one syscall, not one per member.
    root_canonical: RootCanonical,
}

/// Memo state for the canonicalised workspace root.
enum RootCanonical {
    Unattempted,
    Resolved(std::path::PathBuf),
    /// Cached so the failing syscall is not repeated per entry.
    Failed,
}

impl<'a> Resolver<'a> {
    const fn new(root: &'a Path, marker: &'a str) -> Self {
        Self { root, marker, root_canonical: RootCanonical::Unattempted }
    }

    fn expand_segment_glob(&mut self, member: &str, prefix: &str) -> Vec<(String, String)> {
        let parent = self.root.join(prefix);
        let Some(entries) = open_glob_parent(member, &parent) else {
            return Vec::new();
        };
        let mut resolved = Vec::new();
        for entry in entries {
            let Some(path) = glob_child_dir(member, &parent, entry) else {
                continue;
            };
            let Some(manifest) = self.read_member_manifest(&path) else {
                continue;
            };
            resolved.push((self.relative_path(&path), manifest));
        }
        resolved
    }

    fn canonical_root(&mut self) -> Option<&Path> {
        if matches!(self.root_canonical, RootCanonical::Unattempted) {
            self.root_canonical = std::fs::canonicalize(self.root)
                .map_or(RootCanonical::Failed, RootCanonical::Resolved);
        }
        match &self.root_canonical {
            RootCanonical::Resolved(canonical) => Some(canonical.as_path()),
            RootCanonical::Unattempted | RootCanonical::Failed => None,
        }
    }

    /// Read `<dir>/<marker>` via [`crate::manifest_io::read_contained`], so a member symlinked
    /// out of the root is skipped and a FIFO cannot block the read. A missing manifest is
    /// silent; other failures warn and yield `None`.
    fn read_member_manifest(&mut self, dir: &Path) -> Option<String> {
        let marker = self.marker;
        let manifest = dir.join(marker);
        crate::manifest_io::read_contained(&manifest, self.canonical_root(), marker)
    }

    /// Render `path` relative to the root, tolerating `/var` vs `/private/var` mismatches.
    fn relative_path(&mut self, path: &Path) -> String {
        let root = self.root;
        if let Ok(rel) = path.strip_prefix(root) {
            return rel.to_string_lossy().to_string();
        }
        let root_canon = self.canonical_root();
        recover_relative_path(path, root, root_canon)
    }
}

/// Open the directory a segment glob expands over. A `read_dir` error warns so a
/// permissions problem is visible; a missing prefix is routine and stays at debug.
fn open_glob_parent(member: &str, parent: &Path) -> Option<std::fs::ReadDir> {
    match std::fs::read_dir(parent) {
        Ok(entries) => Some(entries),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Debug-format so embedded newlines / ANSI escapes cannot forge log lines.
            tracing::debug!(
                member,
                parent = ?parent.display(),
                "workspace glob prefix does not exist; skipping"
            );
            None
        }
        Err(e) => {
            tracing::warn!(
                member,
                parent = ?parent.display(),
                error = ?e,
                "workspace glob prefix unreadable; member skipped"
            );
            None
        }
    }
}

/// Accept one `read_dir` item as a candidate member directory.
///
/// Per-entry IO errors warn rather than vanish via `flatten()`. A symlinked directory is
/// accepted here; containment is checked later on the resolved manifest path.
fn glob_child_dir(
    member: &str,
    parent: &Path,
    entry: std::io::Result<std::fs::DirEntry>,
) -> Option<std::path::PathBuf> {
    let entry = match entry {
        Ok(e) => e,
        Err(e) => {
            tracing::warn!(
                member,
                parent = ?parent.display(),
                error = ?e,
                "workspace glob entry unreadable; skipping"
            );
            return None;
        }
    };
    let path = entry.path();
    path.is_dir().then_some(path)
}

/// Recover a workspace-relative path when `strip_prefix` misses on symlink resolution,
/// falling back to the absolute path so a read manifest is never dropped.
fn recover_relative_path(path: &Path, root: &Path, root_canon: Option<&Path>) -> String {
    let canonical_rel = root_canon.and_then(|root_canon| {
        std::fs::canonicalize(path).ok().and_then(|p_canon| {
            p_canon.strip_prefix(root_canon).ok().map(|r| r.to_string_lossy().to_string())
        })
    });
    canonical_rel.map_or_else(
        || {
            tracing::warn!(
                root = ?root.display(),
                path = ?path.display(),
                "workspace strip_prefix failed and canonicalize did not recover; falling back to absolute path so manifest is not silently dropped"
            );
            path.to_string_lossy().to_string()
        },
        |rel| {
            tracing::debug!(
                root = ?root.display(),
                path = ?path.display(),
                "workspace strip_prefix failed; recovered via canonicalize"
            );
            rel
        },
    )
}

/// Whether the exclude `pattern` (a single `*` within the last segment) matches `candidate`.
///
/// Multi-`*` patterns fail closed (treated as matching) so a typo cannot leak a private
/// unit into published output.
fn matches_exclude(pattern: &str, candidate: &str) -> bool {
    let star_count = pattern.bytes().filter(|b| *b == b'*').count();
    if star_count == 0 {
        return pattern == candidate;
    }
    if star_count > 1 {
        tracing::warn!(
            pattern,
            "workspace exclude pattern has more than one `*`; not supported, treating as match (fail-closed)"
        );
        return true;
    }
    let Some((prefix, suffix)) = pattern.split_once('*') else {
        // Unreachable (`star_count == 0` returned above); stays total instead of panicking.
        return pattern == candidate;
    };
    let Some(rest) = candidate.strip_prefix(prefix) else {
        return false;
    };
    let Some(middle) = rest.strip_suffix(suffix) else {
        return false;
    };
    !middle.is_empty() && !middle.contains('/')
}

/// Manifest-level identity fields surfaced by the units providers.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PackageMetadata {
    /// Package name declared by the manifest.
    pub name: Option<String>,
    /// Package version declared by the manifest.
    pub version: Option<String>,
    /// Package description; trimmed, and `None` when blank.
    pub description: Option<String>,
}

/// `(name, version, description)` projection shared by the Node and Python units providers.
///
/// A parser error warns with the manifest path and yields the default.
pub fn parse_package_metadata<E, F>(path: &Path, content: &str, parse: F) -> PackageMetadata
where
    E: std::fmt::Display + std::fmt::Debug,
    F: FnOnce(&str) -> Result<PackageMetadata, E>,
{
    match parse(content) {
        Ok(meta) => PackageMetadata {
            name: meta.name,
            version: meta.version,
            description: meta.description.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        },
        Err(e) => {
            tracing::warn!(
                path = ?path.display(),
                error = ?e,
                "failed to parse package manifest",
            );
            PackageMetadata::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &std::path::Path, content: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn expands_simple_glob_with_marker() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("packages/a/package.json"), r#"{"name":"a"}"#);
        write(&dir.path().join("packages/b/package.json"), r#"{"name":"b"}"#);
        write(&dir.path().join("packages/no-pkg/README.md"), "");

        let resolved =
            resolve_member_globs(&["packages/*".to_string()], &[], dir.path(), "package.json");
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, vec!["packages/a", "packages/b"]);
    }

    /// `packages/*-internal` must not expand to every sibling under `packages/`.
    #[test]
    fn rejects_partial_segment_glob_instead_of_matching_every_sibling() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("packages/foo-internal/package.json"), r#"{"name":"foo-internal"}"#);
        write(&dir.path().join("packages/other/package.json"), r#"{"name":"other"}"#);

        let resolved = resolve_member_globs(
            &["packages/*-internal".to_string()],
            &[],
            dir.path(),
            "package.json",
        );
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert!(
            !names.contains(&"packages/other"),
            "non-matching sibling must not leak in: {names:?}"
        );
        assert!(names.is_empty(), "unsupported glob shape must resolve to nothing: {names:?}");
    }

    /// `packages/foo*` must not be read as the children of `packages/foo`.
    #[test]
    fn rejects_prefix_glob_inside_a_segment() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("packages/foobar/package.json"), r#"{"name":"foobar"}"#);

        write(&dir.path().join("packages/foo/nested/package.json"), r#"{"name":"nested"}"#);

        let resolved =
            resolve_member_globs(&["packages/foo*".to_string()], &[], dir.path(), "package.json");
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert!(
            !names.contains(&"packages/foo/nested"),
            "must not enumerate children of the literal prefix: {names:?}"
        );
        assert!(names.is_empty(), "partial-segment glob must be rejected");
    }

    #[test]
    fn passthrough_non_glob_member_with_manifest() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("services/api/pyproject.toml"), "[project]\nname=\"api\"\n");

        let resolved =
            resolve_member_globs(&["services/api".to_string()], &[], dir.path(), "pyproject.toml");
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].0, "services/api");
    }

    #[test]
    fn excludes_filter_resolved_members() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["keep", "internal-tools"] {
            write(&dir.path().join(format!("packages/{name}/package.json")), r#"{"name":"x"}"#);
        }

        let resolved = resolve_member_globs(
            &["packages/*".to_string()],
            &["packages/internal-*".to_string()],
            dir.path(),
            "package.json",
        );
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, vec!["packages/keep"]);
    }

    /// An unreadable glob prefix yields nothing for that member; other globs still resolve.
    #[cfg(unix)]
    #[test]
    fn unreadable_glob_prefix_yields_no_panic_and_empty() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().join("packages");
        std::fs::create_dir(&parent).unwrap();
        // Drop read permissions so read_dir fails with PermissionDenied.
        let mut perms = std::fs::metadata(&parent).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&parent, perms).unwrap();

        let resolved =
            resolve_member_globs(&["packages/*".to_string()], &[], dir.path(), "package.json");

        // Restore so tempdir cleanup works.
        let mut restore = std::fs::metadata(&parent).unwrap().permissions();
        restore.set_mode(0o755);
        std::fs::set_permissions(&parent, restore).unwrap();

        assert!(resolved.is_empty(), "expected empty: {resolved:?}");
    }

    /// An unreadable manifest (permission denied) must drop the unit out of
    /// the resolved listing rather than include it.
    #[cfg(unix)]
    #[test]
    fn unreadable_manifest_is_skipped_not_silent() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let manifest = dir.path().join("services/api/pyproject.toml");
        write(&manifest, "[project]\nname=\"api\"\n");
        // Drop read permissions so the read fails with PermissionDenied, not NotFound.
        let mut perms = std::fs::metadata(&manifest).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&manifest, perms).unwrap();

        let resolved =
            resolve_member_globs(&["services/api".to_string()], &[], dir.path(), "pyproject.toml");

        // Restore so tempdir cleanup works.
        let mut restore = std::fs::metadata(&manifest).unwrap().permissions();
        restore.set_mode(0o644);
        std::fs::set_permissions(&manifest, restore).unwrap();

        assert!(resolved.is_empty(), "unreadable manifest must be skipped (not falsely included)");
    }

    /// A 200-entry symlinked root resolves every member through the memoised canonical root.
    #[cfg(unix)]
    #[test]
    fn symlinked_root_with_many_entries_resolves_via_cached_canonicalize() {
        let dir = tempfile::tempdir().unwrap();
        let real_root = dir.path().join("real");
        std::fs::create_dir(&real_root).unwrap();
        for i in 0..200 {
            write(&real_root.join(format!("packages/m{i:03}/package.json")), r#"{"name":"x"}"#);
        }
        let link_root = dir.path().join("link");
        std::os::unix::fs::symlink(&real_root, &link_root).unwrap();

        let resolved = resolve_member_globs(
            &["packages/*".to_string()],
            &[],
            // The symlinked root makes strip_prefix miss, exercising the recovery path.
            &link_root,
            "package.json",
        );
        assert_eq!(resolved.len(), 200, "all 200 symlinked-root entries should resolve");
    }

    /// `prefix*suffix` excludes match within a single segment.
    #[test]
    fn prefix_star_suffix_exclude_matches_single_segment() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["internal-x-tool", "internal-y-tool", "keep"] {
            write(&dir.path().join(format!("packages/{name}/package.json")), r#"{"name":"x"}"#);
        }

        let resolved = resolve_member_globs(
            &["packages/*".to_string()],
            &["packages/internal-*-tool".to_string()],
            dir.path(),
            "package.json",
        );
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, vec!["packages/keep"]);
    }

    /// Bare `*` matches only a single path segment.
    #[test]
    fn bare_star_exclude_only_matches_single_segment() {
        assert!(matches_exclude("*", "foo"));
        assert!(!matches_exclude("*", "packages/foo"));
        assert!(!matches_exclude("*", ""));
    }

    /// Multi-`*` patterns fail closed: `matches_exclude` returns true.
    #[test]
    fn multi_star_exclude_fails_closed() {
        assert!(matches_exclude("a/*/b/*", "a/x/b/y"));
        assert!(matches_exclude("packages/*-internal-*", "packages/foo"));
    }

    /// A multi-`*` exclude drops the candidate end to end rather than failing open.
    #[test]
    fn multi_star_exclude_drops_candidate_in_resolve() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["keep", "x-internal-y"] {
            write(&dir.path().join(format!("packages/{name}/package.json")), r#"{"name":"x"}"#);
        }

        let resolved = resolve_member_globs(
            &["packages/*".to_string()],
            &["packages/*-internal-*".to_string()],
            dir.path(),
            "package.json",
        );
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        // Fail-closed: the multi-`*` pattern matches everything, so even `keep` is dropped.
        assert!(
            names.is_empty(),
            "multi-`*` exclude must fail closed (drop candidates), got {names:?}"
        );
    }

    /// A `..` member is rejected before any I/O; a valid sibling still resolves.
    #[test]
    fn parent_dir_member_is_rejected_sibling_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        // A sibling manifest above `root` that `..` traversal would reach.
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        write(&dir.path().join("sibling/package.json"), r#"{"name":"escape"}"#);
        write(&root.join("packages/foo/package.json"), r#"{"name":"foo"}"#);

        let resolved = resolve_member_globs(
            &["../sibling".to_string(), "packages/foo".to_string()],
            &[],
            &root,
            "package.json",
        );
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            names,
            vec!["packages/foo"],
            "`..` traversal must be rejected; sibling member must still load"
        );
    }

    /// An absolute member resolves to nothing; a valid relative sibling still loads.
    #[test]
    fn absolute_member_is_rejected_sibling_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();

        let outside = dir.path().join("outside");
        write(&outside.join("package.json"), r#"{"name":"escape"}"#);
        assert!(outside.is_absolute(), "the escape target must be absolute");

        write(&root.join("packages/foo/package.json"), r#"{"name":"foo"}"#);

        let resolved = resolve_member_globs(
            &[outside.to_string_lossy().into_owned(), "packages/foo".to_string()],
            &[],
            &root,
            "package.json",
        );
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            names,
            vec!["packages/foo"],
            "an absolute member must be rejected; the relative sibling must still load"
        );
    }

    /// An absolute glob must not enumerate the directory it names.
    #[test]
    fn absolute_glob_member_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();

        let outside = dir.path().join("outside");
        write(&outside.join("secret/package.json"), r#"{"name":"escape"}"#);

        let pattern = format!("{}/*", outside.to_string_lossy());
        let resolved = resolve_member_globs(&[pattern], &[], &root, "package.json");
        assert!(
            resolved.is_empty(),
            "an absolute glob must not enumerate outside the root, got {resolved:?}"
        );
    }

    #[test]
    fn member_escape_classifies_both_escapes() {
        assert_eq!(member_escape("packages/foo"), None);
        assert_eq!(member_escape("packages/*"), None);
        assert_eq!(member_escape("./packages/foo"), None);
        assert_eq!(member_escape(""), None);

        // `..` anywhere in the value walks out of the root.
        assert_eq!(member_escape(".."), Some(MemberEscape::ParentTraversal));
        assert_eq!(member_escape("../sibling"), Some(MemberEscape::ParentTraversal));
        assert_eq!(member_escape("packages/../../etc"), Some(MemberEscape::ParentTraversal));

        // Absolute: `Path::join` would discard the root outright.
        assert_eq!(member_escape("/etc"), Some(MemberEscape::Absolute));
        assert_eq!(member_escape("/etc/foo"), Some(MemberEscape::Absolute));
        assert_eq!(member_escape("/"), Some(MemberEscape::Absolute));
    }

    #[test]
    fn classify_member_pattern_covers_every_shape() {
        assert_eq!(classify_member_pattern("packages/foo"), MemberPattern::Literal("packages/foo"));
        assert_eq!(classify_member_pattern("packages/*"), MemberPattern::SegmentGlob("packages/"));
        // A bare `*` enumerates the root itself.
        assert_eq!(classify_member_pattern("*"), MemberPattern::SegmentGlob(""));

        // Partial-segment globs would silently drop the text around the `*`.
        assert_eq!(classify_member_pattern("packages/foo*"), MemberPattern::Unsupported);
        assert_eq!(classify_member_pattern("packages/*-internal"), MemberPattern::Unsupported);
        assert_eq!(classify_member_pattern("packages/*/sub"), MemberPattern::Unsupported);
        assert_eq!(classify_member_pattern("**/foo"), MemberPattern::Unsupported);
        assert_eq!(classify_member_pattern("**"), MemberPattern::Unsupported);
    }

    /// A `prefix/*/suffix` member is skipped per pattern; the valid sibling still loads.
    #[test]
    fn suffix_after_star_is_skipped_with_warning() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("packages/a/package.json"), r"{}");
        write(&dir.path().join("apps/web/package.json"), r"{}");

        let resolved = resolve_member_globs(
            &["packages/*/sub".to_string(), "apps/*".to_string()],
            &[],
            dir.path(),
            "package.json",
        );
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            names,
            vec!["apps/web"],
            "non-trivial suffix glob must be skipped, sibling must still load"
        );
    }

    /// A recursive `**` member is skipped, not scanned over the whole root.
    #[test]
    fn double_star_member_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("a/package.json"), r"{}");
        write(&dir.path().join("b/package.json"), r"{}");

        let resolved =
            resolve_member_globs(&["**/foo".to_string()], &[], dir.path(), "package.json");
        assert!(
            resolved.is_empty(),
            "`**/foo` must be skipped (not brute-force-enumerated), got {resolved:?}"
        );
    }

    /// A symlinked root (macOS `/var` -> `/private/var`) must not drop the manifest.
    #[cfg(unix)]
    #[test]
    fn symlinked_root_does_not_drop_manifest() {
        let dir = tempfile::tempdir().unwrap();
        // `read_dir` follows the symlink, so `strip_prefix(link)` would miss on its entries.
        let real_root = dir.path().join("real");
        let symlink_root = dir.path().join("link");
        std::fs::create_dir_all(&real_root).unwrap();
        write(&real_root.join("packages/a/package.json"), r#"{"name":"a"}"#);
        std::os::unix::fs::symlink(&real_root, &symlink_root).unwrap();

        let resolved =
            resolve_member_globs(&["packages/*".to_string()], &[], &symlink_root, "package.json");

        // Whether strip_prefix succeeded or the fallback ran, the manifest must survive.
        assert_eq!(
            resolved.len(),
            1,
            "symlinked root must not silently drop the resolved manifest, got {resolved:?}"
        );
        assert!(
            resolved[0].0.ends_with("packages/a"),
            "expected resolved name to end with `packages/a`, got {:?}",
            resolved[0].0
        );
    }

    /// One real member (`packages/real`) plus an `outside` dir holding its own manifest.
    #[cfg(unix)]
    fn root_with_outside_manifest() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        let outside = dir.path().join("outside");
        write(&root.join("packages/real/package.json"), r#"{"name":"real"}"#);
        write(&outside.join("package.json"), r#"{"name":"escape"}"#);
        (dir, root, outside)
    }

    /// A globbed member dir symlinked out of the root is not read; the real sibling resolves.
    #[cfg(unix)]
    #[test]
    fn symlinked_glob_member_outside_root_is_skipped() {
        let (_dir, root, outside) = root_with_outside_manifest();
        std::os::unix::fs::symlink(&outside, root.join("packages/x")).unwrap();

        let resolved =
            resolve_member_globs(&["packages/*".to_string()], &[], &root, "package.json");
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            names,
            vec!["packages/real"],
            "a member symlinked out of the root must be skipped"
        );
        assert!(
            resolved.iter().all(|(_, manifest)| !manifest.contains("escape")),
            "the outside manifest must not be read: {resolved:?}"
        );
    }

    /// The literal member arm gets the same containment check as the glob arm.
    #[cfg(unix)]
    #[test]
    fn symlinked_literal_member_outside_root_is_skipped() {
        let (_dir, root, outside) = root_with_outside_manifest();
        std::os::unix::fs::symlink(&outside, root.join("packages/x")).unwrap();

        let resolved = resolve_member_globs(
            &["packages/x".to_string(), "packages/real".to_string()],
            &[],
            &root,
            "package.json",
        );
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, vec!["packages/real"]);
    }

    /// A symlinked glob *prefix* escapes the root one level up: every child
    /// of `packages -> <outside>` lies outside the workspace.
    #[cfg(unix)]
    #[test]
    fn symlinked_glob_prefix_outside_root_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let outside = dir.path().join("outside");
        write(&outside.join("secret/package.json"), r#"{"name":"escape"}"#);
        std::os::unix::fs::symlink(&outside, root.join("packages")).unwrap();

        let resolved =
            resolve_member_globs(&["packages/*".to_string()], &[], &root, "package.json");
        assert!(
            resolved.is_empty(),
            "a glob prefix symlinked out of the root must resolve to nothing, got {resolved:?}"
        );
    }

    /// A real member whose manifest file symlinks out of the root is skipped too.
    #[cfg(unix)]
    #[test]
    fn symlinked_manifest_outside_root_is_skipped() {
        let (_dir, root, outside) = root_with_outside_manifest();
        std::fs::create_dir_all(root.join("packages/x")).unwrap();
        std::os::unix::fs::symlink(
            outside.join("package.json"),
            root.join("packages/x/package.json"),
        )
        .unwrap();

        let resolved =
            resolve_member_globs(&["packages/*".to_string()], &[], &root, "package.json");
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, vec!["packages/real"]);
    }

    /// A symlinked member that stays inside the workspace root is still a
    /// member: containment, not symlink-ness, is what is enforced.
    #[cfg(unix)]
    #[test]
    fn symlinked_member_inside_root_still_resolves() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        write(&root.join("vendor/lib/package.json"), r#"{"name":"lib"}"#);
        std::fs::create_dir_all(root.join("packages")).unwrap();
        std::os::unix::fs::symlink(root.join("vendor/lib"), root.join("packages/lib")).unwrap();

        let resolved =
            resolve_member_globs(&["packages/*".to_string()], &[], &root, "package.json");
        let names: Vec<&str> = resolved.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, vec!["packages/lib"]);
    }
}
