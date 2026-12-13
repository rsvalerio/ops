//! Workspace-member glob resolution and member-path safety.
//!
//! Parses `Cargo.toml` directly rather than via `cargo metadata`, which is slow,
//! may touch the network, and needs a resolvable lockfile.

use ops_cargo_toml::CargoToml;
use std::path::Path;

/// Resolve `[workspace].members` globs to concrete member paths, honoring
/// `[workspace].exclude`.
///
/// Members come back in one canonical spelling, the root as [`ROOT_MEMBER`]. Only
/// `prefix/*` globs are expanded; other shapes pass through verbatim with a warn.
/// `workspace_root` must be the resolved workspace root, not the process cwd.
pub fn resolved_workspace_members(manifest: &CargoToml, workspace_root: &Path) -> Vec<String> {
    let Some(ws) = manifest.workspace.as_ref() else {
        return Vec::new();
    };

    let exclude = ExcludeSet::from_entries(&ws.exclude);
    let containment = LiteralContainment::new(workspace_root);

    let mut resolved = Vec::new();
    for member in &ws.members {
        // Reject absolute and `..`-traversal entries before any join.
        if !member_path_is_workspace_safe_or_warn(member, "resolved_workspace_members") {
            continue;
        }
        match classify_member(member) {
            // Literals need canonicalising so the `dedup` below sees one spelling;
            // glob expansion already emits the canonical form.
            MemberShape::Literal => {
                if containment.admits(member) {
                    resolved.push(normalize_member(member));
                }
            }
            MemberShape::Unsupported => {
                // Debug-format the manifest-controlled pattern so embedded
                // newlines / ANSI escapes cannot forge log records.
                tracing::warn!(
                    pattern = ?member,
                    "workspace member glob shape not supported by ops about; passing through unchanged"
                );
                resolved.push(member.clone());
            }
            MemberShape::Glob { prefix } => {
                let parent = workspace_root.join(prefix);
                resolved.extend(expand_member_glob(member, &parent, workspace_root));
            }
        }
    }

    resolved.retain(|m| !exclude.excludes(m));
    resolved.sort();
    // Cargo treats members with set semantics; overlapping entries must not
    // double-count.
    resolved.dedup();
    resolved
}

/// Containment check for literal `[workspace].members` entries: an existing
/// member must resolve inside the canonical root, a `NotFound` one is kept, and
/// any other resolution failure is rejected.
struct LiteralContainment<'a> {
    workspace_root: &'a Path,
    /// The canonical workspace root, resolved on the first literal that
    /// exists so a manifest of globs only pays no extra syscall.
    canonical_root: std::cell::OnceCell<Option<std::path::PathBuf>>,
}

impl<'a> LiteralContainment<'a> {
    const fn new(workspace_root: &'a Path) -> Self {
        Self { workspace_root, canonical_root: std::cell::OnceCell::new() }
    }

    fn admits(&self, member: &str) -> bool {
        let joined = self.workspace_root.join(member);
        let canonical = match std::fs::canonicalize(&joined) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
            Err(e) => {
                tracing::warn!(
                    member = ?member,
                    path = ?joined.display(),
                    error = ?e,
                    "workspace member could not be resolved; skipped"
                );
                return false;
            }
        };
        let canonical_root = self
            .canonical_root
            .get_or_init(|| match std::fs::canonicalize(self.workspace_root) {
                Ok(root) => Some(root),
                Err(e) => {
                    tracing::warn!(
                        workspace_root = ?self.workspace_root.display(),
                        error = ?e,
                        "workspace root could not be resolved; literal members skipped"
                    );
                    None
                }
            })
            .as_deref();
        let Some(canonical_root) = canonical_root else {
            return false;
        };
        if canonical.starts_with(canonical_root) {
            return true;
        }
        tracing::warn!(
            member = ?member,
            resolved = ?canonical.display(),
            "workspace member resolves outside the workspace root; skipped"
        );
        false
    }
}

/// `[workspace].exclude` entries, matched with the same single-`*` semantics as
/// `members`. Patterns match the resolved member strings rather than being
/// expanded on disk; literals match by path segment, so an entry also drops
/// members nested under it.
struct ExcludeSet<'a> {
    /// Entries with no `*`: matched as a path prefix, segment by segment.
    literals: Vec<&'a str>,
    /// The text before the `*`; a member matches when it extends the prefix by
    /// exactly one segment. Canonicalised (see [`normalize_member`]) because this
    /// arm matches by raw string prefix.
    prefixes: Vec<String>,
}

impl<'a> ExcludeSet<'a> {
    fn from_entries(entries: &'a [String]) -> Self {
        let mut literals = Vec::new();
        let mut prefixes = Vec::new();
        for entry in entries {
            match entry.split_once('*') {
                Some((prefix, after_star)) if !is_unsupported_glob(entry, after_star) => {
                    prefixes.push(normalize_exclude_prefix(prefix));
                }
                // An unexpandable shape is kept as a literal and announced; Debug-format the
                // manifest-controlled pattern so it cannot forge log records.
                Some(_) => {
                    tracing::warn!(
                        pattern = ?entry,
                        "workspace exclude glob shape not supported by ops about; matching it literally"
                    );
                    literals.push(entry.as_str());
                }
                None => {
                    if contains_unsupported_glob_meta(entry) {
                        tracing::warn!(
                            pattern = ?entry,
                            "workspace exclude glob shape not supported by ops about; matching it literally"
                        );
                    }
                    literals.push(entry.as_str());
                }
            }
        }
        Self { literals, prefixes }
    }

    fn excludes(&self, member: &str) -> bool {
        let member = strip_dot_prefix(member);
        if self.literals.iter().any(|entry| path_is_at_or_under(entry, member)) {
            return true;
        }
        self.prefixes.iter().any(|prefix| {
            member
                .strip_prefix(prefix.as_str())
                .is_some_and(|rest| !rest.is_empty() && !rest.contains(std::path::is_separator))
        })
    }
}

/// Drop leading `./` segments so `./crates/foo` and `crates/foo` compare equal.
fn strip_dot_prefix(path: &str) -> &str {
    let mut rest = path;
    while let Some(after_dot) = rest.strip_prefix('.') {
        let Some(after_separator) = after_dot.strip_prefix(std::path::is_separator) else {
            // `.hidden` or a bare `.` — not a `./` segment, leave it alone.
            break;
        };
        rest = after_separator.trim_start_matches(std::path::is_separator);
    }
    rest
}

/// The [`normalize_member`] spelling for an exclude glob's prefix. The text
/// after the last separator is a partial segment and survives verbatim, so `.*`
/// never collapses to the empty prefix that means bare `*`; a trailing separator
/// survives too.
fn normalize_exclude_prefix(prefix: &str) -> String {
    let (directories, partial_segment) =
        prefix.rsplit_once(std::path::is_separator).unwrap_or(("", prefix));
    let mut normalized =
        path_segments(directories).collect::<Vec<_>>().join(std::path::MAIN_SEPARATOR_STR);
    if !normalized.is_empty() {
        normalized.push(std::path::MAIN_SEPARATOR);
    }
    normalized.push_str(partial_segment);
    normalized
}

/// The spelling [`resolved_workspace_members`] uses for a member naming the
/// workspace root itself (`.`, `./`, `""`, ...).
pub const ROOT_MEMBER: &str = ".";

/// One canonical spelling for a resolved member path, matching what the glob
/// expander emits, so `sort` + `dedup` compares paths rather than spellings.
/// A member with no meaningful segments is emitted as [`ROOT_MEMBER`].
fn normalize_member(member: &str) -> String {
    let normalized = path_segments(member).collect::<Vec<_>>().join(std::path::MAIN_SEPARATOR_STR);
    if normalized.is_empty() {
        ROOT_MEMBER.to_string()
    } else {
        normalized
    }
}

/// Meaningful segments of a path: no empty or `.` segments.
fn path_segments(path: &str) -> impl Iterator<Item = &str> {
    path.split(std::path::is_separator).filter(|segment| !segment.is_empty() && *segment != ".")
}

/// Whether `path` is `ancestor` or nested beneath it, compared by whole segment.
/// An `ancestor` with no segments matches nothing, so it cannot exclude the root.
fn path_is_at_or_under(ancestor: &str, path: &str) -> bool {
    let mut ancestor_segments = path_segments(ancestor).peekable();
    if ancestor_segments.peek().is_none() {
        return false;
    }
    let mut candidate = path_segments(path);
    ancestor_segments.all(|segment| candidate.next() == Some(segment))
}

/// Classified shape of one `[workspace].members` entry.
enum MemberShape<'a> {
    /// Pass through verbatim (no glob characters).
    Literal,
    /// Not a supported glob shape: pass through verbatim with a warn.
    Unsupported,
    /// Expand via `read_dir(workspace_root.join(prefix))`.
    Glob { prefix: &'a str },
}

/// Classify a `[workspace].members` entry into a [`MemberShape`].
fn classify_member(member: &str) -> MemberShape<'_> {
    let Some((prefix, after_star)) = member.split_once('*') else {
        // Glob shapes without `*` (`crates/{core,cli}`, `crates/[abc]`).
        return if contains_unsupported_glob_meta(member) {
            MemberShape::Unsupported
        } else {
            MemberShape::Literal
        };
    };
    if is_unsupported_glob(member, after_star) {
        return MemberShape::Unsupported;
    }
    // The `*` must stand for a whole path segment: `crates/f*` would `read_dir` the
    // missing `crates/f` and be misreported as an unreadable prefix.
    if prefix.is_empty() || prefix.ends_with(std::path::is_separator) {
        MemberShape::Glob { prefix }
    } else {
        MemberShape::Unsupported
    }
}

/// Expand a `prefix/*` glob by walking `parent` and returning UTF-8
/// workspace-relative paths to each subdirectory containing a `Cargo.toml`.
pub fn expand_member_glob(member: &str, parent: &Path, workspace_root: &Path) -> Vec<String> {
    // Resolve the root once so each entry is checked for containment against it.
    let canonical_root = match std::fs::canonicalize(workspace_root) {
        Ok(root) => root,
        Err(e) => {
            tracing::warn!(
                pattern = ?member,
                workspace_root = ?workspace_root.display(),
                error = ?e,
                "workspace root could not be resolved; glob member skipped"
            );
            return Vec::new();
        }
    };
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(e) => {
            // Debug-format so manifest-controlled text cannot forge log records.
            tracing::warn!(
                pattern = ?member,
                parent = ?parent.display(),
                error = ?e,
                "workspace glob prefix unreadable; member skipped"
            );
            return Vec::new();
        }
    };
    entries
        .filter_map(|entry| match entry {
            Ok(entry) => resolve_glob_entry(&entry.path(), parent, &canonical_root),
            Err(e) => {
                tracing::warn!(
                    parent = ?parent.display(),
                    error = ?e,
                    "workspace glob entry unreadable; skipped"
                );
                None
            }
        })
        .collect()
}

/// The member path one `read_dir(parent)` entry stands for, if it is a crate
/// directory inside the workspace. Probes and the returned string use the
/// resolved path, so every downstream read follows the validated path.
fn resolve_glob_entry(path: &Path, parent: &Path, canonical_root: &Path) -> Option<String> {
    let canonical = match std::fs::canonicalize(path) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(
                parent = ?parent.display(),
                entry = ?path.display(),
                error = ?e,
                "workspace glob entry could not be resolved; skipped"
            );
            return None;
        }
    };
    if !canonical.starts_with(canonical_root) {
        tracing::warn!(
            parent = ?parent.display(),
            entry = ?path.display(),
            resolved = ?canonical.display(),
            "workspace glob entry resolves outside the workspace root; skipped"
        );
        return None;
    }
    if !(canonical.is_dir() && canonical.join("Cargo.toml").exists()) {
        return None;
    }
    let rel = canonical.strip_prefix(canonical_root).ok()?;
    // A non-UTF-8 member path must not be lossily collapsed to U+FFFD.
    let Some(relpath) = rel.to_str() else {
        tracing::warn!(
            parent = ?parent.display(),
            relpath = ?rel,
            "workspace glob member relpath is not valid UTF-8; skipping"
        );
        return None;
    };
    Some(relpath.to_string())
}

/// Whether the glob shape goes beyond a single trailing `*` after the prefix.
/// Also flags `]`, `{`, `}`: `crates/{core,cli}` would otherwise read as a
/// literal directory and yield an empty member list.
fn is_unsupported_glob(member: &str, after_star: &str) -> bool {
    if !after_star.is_empty() {
        return true;
    }
    contains_unsupported_glob_meta(member)
}

fn contains_unsupported_glob_meta(member: &str) -> bool {
    member.contains(['?', '[', ']', '{', '}'])
}

/// Whether a `[workspace].members` entry is safe to join onto the root.
///
/// It must be relative with no `..` segments: `Path::join` discards the root on
/// an absolute operand and walks parents on `..`.
#[must_use]
pub fn member_path_is_workspace_safe(member: &str) -> bool {
    use std::path::Component;
    let p = Path::new(member);
    if p.is_absolute() {
        return false;
    }
    // `.` segments are inert under `Path::join`, and Cargo emits them.
    !p.components().any(|c| matches!(c, Component::ParentDir))
}

/// [`member_path_is_workspace_safe`] that also warns on rejection, naming the
/// caller `site` and Debug-formatting the attacker-controlled `member`.
pub fn member_path_is_workspace_safe_or_warn(member: &str, site: &'static str) -> bool {
    if member_path_is_workspace_safe(member) {
        return true;
    }
    tracing::warn!(
        member = ?member,
        site = site,
        "rejecting absolute or `..` workspace member"
    );
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The unreadable-prefix warn must Debug-format the pattern so newlines / ANSI
    /// escapes cannot forge log records.
    #[test]
    fn glob_prefix_warn_debug_escapes_control_characters() {
        let dir = tempfile::tempdir().expect("tempdir");
        let member = "a\nb\u{1b}[31mc/*";
        // The parent does not exist, so `read_dir` fails and the warn fires.
        let (logs, expanded) = ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
            expand_member_glob(member, &dir.path().join("a\nb\u{1b}[31mc"), dir.path())
        });
        assert!(expanded.is_empty(), "unreadable prefix expands to nothing");

        assert!(
            logs.contains("workspace glob prefix unreadable"),
            "expected the unreadable-prefix warn, got: {logs}"
        );
        assert!(!logs.contains('\u{1b}'), "raw ESC must not reach the log line: {logs:?}");
        assert!(
            logs.contains("\\n") && logs.contains("\\u{1b}"),
            "pattern must be Debug-escaped in the log line, got: {logs}"
        );
    }

    fn manifest_with_members(members: &[&str]) -> CargoToml {
        let toml_str = format!(
            "[workspace]\nmembers = [{}]\n",
            members.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(", ")
        );
        toml::from_str(&toml_str).expect("parse manifest")
    }

    fn manifest_with_members_and_exclude(members: &[&str], exclude: &[&str]) -> CargoToml {
        let toml_str = format!(
            "[workspace]\nmembers = [{}]\nexclude = [{}]\n",
            members.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(", "),
            exclude.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(", ")
        );
        toml::from_str(&toml_str).expect("parse manifest")
    }

    #[test]
    fn resolves_simple_glob() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();

        std::fs::create_dir_all(root.join("crates/foo")).unwrap();
        std::fs::write(root.join("crates/foo/Cargo.toml"), "[package]\nname=\"foo\"\n").unwrap();
        std::fs::create_dir_all(root.join("crates/bar")).unwrap();
        std::fs::write(root.join("crates/bar/Cargo.toml"), "[package]\nname=\"bar\"\n").unwrap();
        std::fs::create_dir_all(root.join("crates/not-a-crate")).unwrap();

        let manifest = manifest_with_members(&["crates/*"]);
        let resolved = resolved_workspace_members(&manifest, root);

        assert_eq!(resolved, vec!["crates/bar".to_string(), "crates/foo".to_string()]);
    }

    /// Unsupported shapes pass through unchanged rather than yielding an empty list.
    #[test]
    fn unsupported_glob_shapes_pass_through() {
        let root = std::path::Path::new("/nonexistent");
        for pattern in ["crates/{core,cli}", "crates/[a-z]*", "crates/foo?", "crates/foo]"] {
            let manifest = manifest_with_members(&[pattern]);
            let resolved = resolved_workspace_members(&manifest, root);
            assert_eq!(
                resolved,
                vec![pattern.to_string()],
                "expected `{pattern}` to pass through unchanged"
            );
        }
    }

    /// A partial-segment `*` (`crates/f*`) is unsupported, not a glob that would
    /// `read_dir` the missing `crates/f`.
    #[test]
    fn partial_segment_glob_is_unsupported_and_passes_through() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("crates/foo")).unwrap();
        std::fs::write(root.join("crates/foo/Cargo.toml"), "[package]\nname=\"foo\"\n").unwrap();

        for pattern in ["crates/f*", "crates*"] {
            assert!(
                matches!(classify_member(pattern), MemberShape::Unsupported),
                "`{pattern}` must classify as unsupported"
            );
            let manifest = manifest_with_members(&[pattern]);
            assert_eq!(
                resolved_workspace_members(&manifest, root),
                vec![pattern.to_string()],
                "expected `{pattern}` to pass through unchanged"
            );
        }

        for pattern in ["crates/*", "*"] {
            assert!(
                matches!(classify_member(pattern), MemberShape::Glob { .. }),
                "`{pattern}` must still classify as a glob"
            );
        }
        assert_eq!(
            resolved_workspace_members(&manifest_with_members(&["crates/*"]), root),
            vec!["crates/foo".to_string()]
        );
    }

    #[test]
    fn passthrough_non_glob_members() {
        let manifest = manifest_with_members(&["crates/core", "crates/cli"]);
        let resolved = resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent"));
        assert_eq!(resolved, vec!["crates/cli".to_string(), "crates/core".to_string()]);
    }

    #[test]
    fn empty_when_no_workspace() {
        let manifest: CargoToml =
            toml::from_str("[package]\nname=\"x\"\nversion=\"0.1.0\"\n").expect("parse");
        let resolved = resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent"));
        assert!(resolved.is_empty(), "expected empty: {resolved:?}");
    }

    #[test]
    fn nonexistent_glob_parent_yields_empty() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manifest = manifest_with_members(&["crates/*"]);
        let resolved = resolved_workspace_members(&manifest, dir.path());
        assert!(resolved.is_empty(), "expected empty: {resolved:?}");
    }

    #[test]
    fn exclude_filters_explicit_members() {
        let manifest = manifest_with_members_and_exclude(
            &["crates/core", "crates/experimental"],
            &["crates/experimental"],
        );
        let resolved = resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent"));
        assert_eq!(resolved, vec!["crates/core".to_string()]);
    }

    #[test]
    fn exclude_filters_glob_results() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        for name in ["foo", "bar", "experimental"] {
            std::fs::create_dir_all(root.join(format!("crates/{name}"))).unwrap();
            std::fs::write(
                root.join(format!("crates/{name}/Cargo.toml")),
                "[package]\nname=\"x\"\n",
            )
            .unwrap();
        }

        let manifest = manifest_with_members_and_exclude(&["crates/*"], &["crates/experimental"]);
        let resolved = resolved_workspace_members(&manifest, root);
        assert_eq!(resolved, vec!["crates/bar".to_string(), "crates/foo".to_string()]);
    }

    /// Glob excludes drop exactly the members they name, whole- and partial-segment.
    #[test]
    fn exclude_globs_drop_the_members_they_match() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        for path in
            ["crates/core", "crates/generated-a", "crates/generated-b", "vendor/one", "vendor/two"]
        {
            std::fs::create_dir_all(root.join(path)).unwrap();
            std::fs::write(root.join(path).join("Cargo.toml"), "[package]\nname=\"x\"\n").unwrap();
        }

        let manifest = manifest_with_members_and_exclude(
            &["crates/*", "vendor/*"],
            &["crates/generated-*", "vendor/*"],
        );

        assert_eq!(
            resolved_workspace_members(&manifest, root),
            vec!["crates/core".to_string()],
            "glob excludes must drop the members they match"
        );
    }

    /// `crates/*` excludes `crates/foo` but not `crates/foo/nested` or `crates-extra/foo`.
    #[test]
    fn exclude_glob_matches_one_segment_only() {
        let exclude = vec!["crates/*".to_string()];
        let set = ExcludeSet::from_entries(&exclude);

        assert!(set.excludes("crates/foo"));
        assert!(!set.excludes("crates/foo/nested"));
        assert!(!set.excludes("crates-extra/foo"));
        assert!(!set.excludes("crates/"), "an empty segment is not a member");
        assert!(!set.excludes("crates"));
    }

    /// A literal exclude drops nested members but not `crates/foobar`.
    #[test]
    fn literal_exclude_drops_nested_members() {
        let exclude = vec!["crates/foo".to_string()];
        let set = ExcludeSet::from_entries(&exclude);

        assert!(set.excludes("crates/foo"), "the entry itself");
        assert!(set.excludes("crates/foo/bar"), "a member nested one level");
        assert!(set.excludes("crates/foo/bar/baz"), "and deeper");
        assert!(!set.excludes("crates/foobar"), "a partial segment is a different crate");
        assert!(!set.excludes("crates"), "an ancestor is not excluded");
        assert!(!set.excludes("other/foo"));
    }

    /// End to end through the resolved list, not just `ExcludeSet::excludes`.
    #[test]
    fn nested_member_under_literal_exclude_is_resolved_away() {
        let manifest = manifest_with_members_and_exclude(
            &["crates/core", "crates/foo", "crates/foo/bar"],
            &["crates/foo"],
        );
        assert_eq!(
            resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent")),
            vec!["crates/core".to_string()],
        );
    }

    #[test]
    fn dot_slash_and_plain_spellings_of_one_member_resolve_once() {
        let manifest = manifest_with_members(&["./crates/foo", "crates/foo"]);
        assert_eq!(
            resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent")),
            vec!["crates/foo".to_string()],
        );
    }

    #[test]
    fn dot_slash_literal_and_the_glob_that_expands_to_it_resolve_once() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("crates/foo")).unwrap();
        std::fs::write(root.join("crates/foo/Cargo.toml"), "[package]\nname=\"foo\"\n").unwrap();

        let manifest = manifest_with_members(&["./crates/foo", "crates/*"]);
        assert_eq!(resolved_workspace_members(&manifest, root), vec!["crates/foo".to_string()],);
    }

    #[test]
    fn resolved_members_are_emitted_in_one_canonical_spelling() {
        let sep = std::path::MAIN_SEPARATOR_STR;
        let manifest = manifest_with_members(&["./crates//foo", "crates/./bar"]);
        let resolved = resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent"));
        assert_eq!(resolved, vec![format!("crates{sep}bar"), format!("crates{sep}foo")]);
        let root = std::path::Path::new("/ws");
        assert_eq!(root.join(&resolved[1]), std::path::Path::new("/ws/crates/foo"));
    }

    /// `.*`'s prefix is a partial segment; collapsing it to empty would make it the
    /// bare-`*` wildcard and exclude every single-segment member.
    #[test]
    fn a_dot_exclude_glob_does_not_become_the_bare_wildcard() {
        let exclude = vec![".*".to_string()];
        let set = ExcludeSet::from_entries(&exclude);
        assert!(set.excludes(".hidden"), "`.*` excludes a hidden directory");
        assert!(!set.excludes("crates"), "`.*` must not swallow every top-level member");
        assert!(!set.excludes("crates/core"));

        let manifest = manifest_with_members_and_exclude(&[".hidden", "crates/core"], &[".*"]);
        assert_eq!(
            resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent")),
            vec![format!("crates{}core", std::path::MAIN_SEPARATOR)],
        );

        // The bare `*` keeps the wildcard meaning that shape does earn.
        let star = vec!["*".to_string()];
        let star_set = ExcludeSet::from_entries(&star);
        assert!(star_set.excludes("crates"), "`*` still excludes every member");
        assert!(star_set.excludes(".hidden"));
    }

    /// Unsupported glob shapes are not normalised: the warn shows the manifest's own text.
    #[test]
    fn an_unsupported_shape_is_not_canonicalised() {
        let manifest = manifest_with_members(&["./crates//{core,cli}"]);
        assert_eq!(
            resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent")),
            vec!["./crates//{core,cli}".to_string()],
            "an unsupported pattern must reach downstream rendering verbatim"
        );
    }

    #[test]
    fn a_repeated_separator_exclude_glob_still_matches_the_member_it_names() {
        let exclude = vec!["crates//*".to_string()];
        let set = ExcludeSet::from_entries(&exclude);
        assert!(set.excludes("crates/foo"), "plain member, doubled exclude");

        let manifest =
            manifest_with_members_and_exclude(&["crates//foo", "tools/cli"], &["crates//*"]);
        assert_eq!(
            resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent")),
            vec![format!("tools{}cli", std::path::MAIN_SEPARATOR)],
            "a doubled separator on either side must not defeat the exclude"
        );
    }

    #[test]
    fn normalising_an_exclude_prefix_preserves_its_matching_shape() {
        let sep = std::path::MAIN_SEPARATOR_STR;
        assert_eq!(normalize_exclude_prefix("crates/"), format!("crates{sep}"));
        assert_eq!(normalize_exclude_prefix("./crates//"), format!("crates{sep}"));
        assert_eq!(normalize_exclude_prefix("crates/gen-"), format!("crates{sep}gen-"));
        // A bare `*` has no prefix to canonicalise and must stay empty, or it
        // would gain a separator and match nothing.
        assert_eq!(normalize_exclude_prefix(""), "");
        assert_eq!(normalize_exclude_prefix("."), ".");
        assert_eq!(normalize_exclude_prefix("./."), ".");

        let exclude = vec!["crates//gen-*".to_string()];
        let set = ExcludeSet::from_entries(&exclude);
        assert!(set.excludes("crates/gen-a"), "partial segment still matches");
        assert!(!set.excludes("crates/core"), "and does not over-match");
    }

    #[test]
    fn every_spelling_of_the_root_member_normalises_to_root_member() {
        for spelling in [".", "./", ".//", "././", ""] {
            assert_eq!(normalize_member(spelling), ROOT_MEMBER, "spelling {spelling:?}");
        }
        let manifest = manifest_with_members(&["./", ".//", "."]);
        assert_eq!(
            resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent")),
            vec![ROOT_MEMBER.to_string()],
        );
    }

    /// A literal member symlinked outside the workspace is dropped like a glob expansion.
    #[cfg(unix)]
    #[test]
    fn literal_member_symlinked_outside_the_workspace_is_dropped() {
        let root = tempfile::tempdir().expect("root");
        let outside = tempfile::tempdir().expect("outside");

        let crates = root.path().join("crates");
        std::fs::create_dir_all(crates.join("inside")).expect("inside");
        std::fs::write(crates.join("inside/Cargo.toml"), "[package]\nname=\"inside\"\n")
            .expect("inside manifest");
        let evil = outside.path().join("evil");
        std::fs::create_dir_all(&evil).expect("evil");
        std::fs::write(evil.join("Cargo.toml"), "[package]\nname=\"evil\"\n")
            .expect("evil manifest");
        std::os::unix::fs::symlink(&evil, crates.join("escapee")).expect("symlink");

        let manifest = manifest_with_members(&["crates/inside", "crates/escapee"]);
        let (logs, resolved) = ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
            resolved_workspace_members(&manifest, root.path())
        });
        assert_eq!(
            resolved,
            vec![format!("crates{}inside", std::path::MAIN_SEPARATOR)],
            "the symlinked-out literal member must be dropped"
        );
        assert!(
            logs.contains("resolves outside the workspace root")
                && logs.contains("member=\"crates/escapee\""),
            "the drop must be announced with the Debug-formatted member, got: {logs}"
        );
    }

    #[test]
    fn unsupported_glob_warn_debug_escapes_control_characters() {
        let member = "crates/{a,b}\nforged\u{1b}[31m";
        let manifest: CargoToml = toml::from_str(&format!(
            "[workspace]\nmembers = [{}]\n",
            toml::Value::String(member.to_string())
        ))
        .expect("parse manifest");
        let (logs, resolved) = ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
            resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent"))
        });
        assert_eq!(resolved, vec![member.to_string()], "the pattern still passes through");
        assert!(logs.contains("glob shape not supported"), "expected the warn, got: {logs}");
        assert!(!logs.contains('\u{1b}'), "raw ESC must not reach the log line: {logs:?}");
        assert!(!logs.contains("\nforged"), "raw newline must not reach the log line: {logs:?}");
        assert!(
            logs.contains("\\n") && logs.contains("\\u{1b}"),
            "pattern must be Debug-escaped in the log line, got: {logs}"
        );
    }

    #[test]
    fn leading_dot_slash_does_not_prevent_a_match() {
        let literal = vec!["./crates/foo".to_string()];
        let set = ExcludeSet::from_entries(&literal);
        assert!(set.excludes("crates/foo"), "dotted entry, plain member");
        assert!(set.excludes("./crates/foo"), "dotted on both sides");
        assert!(set.excludes("./crates/foo/bar"), "and nested");

        let plain = vec!["crates/foo".to_string()];
        let set = ExcludeSet::from_entries(&plain);
        assert!(set.excludes("./crates/foo"), "plain entry, dotted member");

        let glob = vec!["./crates/*".to_string()];
        let set = ExcludeSet::from_entries(&glob);
        assert!(set.excludes("crates/foo"), "dotted glob entry");
        assert!(set.excludes("./crates/foo"), "dotted on both sides");
        assert!(!set.excludes("./crates/foo/nested"), "still one segment");
    }

    #[test]
    fn an_empty_exclude_entry_excludes_nothing() {
        for entry in ["", ".", "./", "/"] {
            let exclude = vec![entry.to_string()];
            let set = ExcludeSet::from_entries(&exclude);
            assert!(
                !set.excludes("crates/foo"),
                "exclude entry {entry:?} must not drop every member"
            );
        }
    }

    #[test]
    fn unsupported_exclude_shapes_stay_literal_and_warn() {
        let exclude = vec![
            "crates/**".to_string(),
            "crates/{core,cli}".to_string(),
            "crates/foo?".to_string(),
        ];
        let (logs, excluded_literally) =
            ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
                let set = ExcludeSet::from_entries(&exclude);
                (set.excludes("crates/**"), set.excludes("crates/core"), set.excludes("crates/foo"))
            });

        assert_eq!(
            excluded_literally,
            (true, false, false),
            "unsupported shapes must match literally, never as a prefix"
        );
        assert_eq!(
            logs.matches("workspace exclude glob shape not supported").count(),
            3,
            "every unsupported exclude shape must be announced, got: {logs}"
        );
    }

    #[test]
    fn unsupported_suffix_after_star_passes_through() {
        let manifest = manifest_with_members(&["crates/*/sub"]);
        let resolved = resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent"));
        assert_eq!(resolved, vec!["crates/*/sub".to_string()]);
    }

    #[test]
    fn duplicate_member_from_literal_and_glob_is_deduped() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();

        std::fs::create_dir_all(root.join("crates/foo")).unwrap();
        std::fs::write(root.join("crates/foo/Cargo.toml"), "[package]\nname=\"foo\"\n").unwrap();

        let manifest = manifest_with_members(&["crates/foo", "crates/*"]);
        let resolved = resolved_workspace_members(&manifest, root);

        assert_eq!(resolved, vec!["crates/foo".to_string()]);
    }

    #[test]
    fn unsupported_globstar_passes_through() {
        let manifest = manifest_with_members(&["crates/**"]);
        let resolved = resolved_workspace_members(&manifest, std::path::Path::new("/nonexistent"));
        assert_eq!(resolved, vec!["crates/**".to_string()]);
    }

    /// `..`-rejection only covers textual entries, so a glob expansion needs
    /// containment enforced on the resolved directory.
    #[cfg(unix)]
    #[test]
    fn glob_member_symlinked_outside_the_workspace_is_skipped() {
        let root = tempfile::tempdir().expect("root");
        let outside = tempfile::tempdir().expect("outside");

        let crates = root.path().join("crates");
        std::fs::create_dir_all(crates.join("inside")).expect("inside");
        std::fs::write(
            crates.join("inside/Cargo.toml"),
            "[package]\nname=\"inside\"\nversion=\"0.1.0\"\n",
        )
        .expect("inside manifest");

        let evil = outside.path().join("evil");
        std::fs::create_dir_all(&evil).expect("evil");
        std::fs::write(evil.join("Cargo.toml"), "[package]\nname=\"evil\"\nversion=\"0.1.0\"\n")
            .expect("evil manifest");
        std::os::unix::fs::symlink(&evil, crates.join("escapee")).expect("symlink");

        let expanded = expand_member_glob("crates/*", &crates, root.path());
        assert_eq!(
            expanded,
            vec!["crates/inside".to_string()],
            "the symlinked-out member must not be expanded"
        );
    }

    #[test]
    fn member_path_safety_rejects_absolute_and_traversal() {
        assert!(member_path_is_workspace_safe("crates/foo"));
        assert!(member_path_is_workspace_safe("./crates/foo"));
        assert!(!member_path_is_workspace_safe("/abs"));
        assert!(!member_path_is_workspace_safe("../escape"));
        assert!(!member_path_is_workspace_safe("crates/../../escape"));
    }
}
