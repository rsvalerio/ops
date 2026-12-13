//! Workspace-root discovery by ancestor walk.

use ops_core::text::read_capped_to_string;
use std::fs;
use std::path::{Path, PathBuf};

/// Typed errors for [`find_workspace_root`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FindWorkspaceRootError {
    /// No `Cargo.toml` in the start directory or any ancestor within the depth bound.
    #[error(
        "no Cargo.toml found in {start} or any parent directory (walked up to {depth} ancestors)"
    )]
    NotFound {
        /// Directory the ancestor walk started from.
        start: PathBuf,
        /// Number of ancestors walked before giving up.
        depth: usize,
    },
    /// The start directory could not be canonicalized.
    #[error("failed to canonicalize {path}")]
    CanonicalizeFailed {
        /// Directory whose canonicalization failed.
        path: PathBuf,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
}

impl FindWorkspaceRootError {
    /// True when the walk reached its bound without finding any `Cargo.toml`.
    #[must_use]
    pub const fn is_not_found(&self) -> bool {
        matches!(self, Self::NotFound { .. })
    }
}

/// Maximum ancestor depth walked when searching for `Cargo.toml`; bounds a symlink
/// loop. Use [`find_workspace_root_with_depth`] for a deeper walk.
pub const MAX_ANCESTOR_DEPTH: usize = 64;

/// Find the workspace root by walking up from `start` looking for Cargo.toml.
///
/// Returns the nearest ancestor whose manifest declares `[workspace]`, else the first
/// `Cargo.toml` seen. Ancestors of the canonicalized `start` are not re-canonicalized,
/// so a planted ancestor manifest can be picked up; see [`find_workspace_root_strict`].
///
/// # Errors
///
/// [`FindWorkspaceRootError`] if no `Cargo.toml` is found within the
/// ancestor-depth bound, or if an ancestor cannot be read or canonicalized.
pub fn find_workspace_root(start: &Path) -> Result<PathBuf, FindWorkspaceRootError> {
    find_workspace_root_with_depth(start, MAX_ANCESTOR_DEPTH)
}

/// Variant of [`find_workspace_root`] with an explicit ancestor-depth bound.
///
/// # Errors
///
/// [`FindWorkspaceRootError`] if no `Cargo.toml` is found within the
/// ancestor-depth bound, or if an ancestor cannot be read or canonicalized.
pub fn find_workspace_root_with_depth(
    start: &Path,
    max_depth: usize,
) -> Result<PathBuf, FindWorkspaceRootError> {
    walk_ancestors(start, max_depth, |current, cargo_toml, _start_canonical| {
        if manifest_declares_workspace(&cargo_toml) {
            return CandidateAction::AcceptWorkspace(current.to_path_buf());
        }
        CandidateAction::RecordFirst(current.to_path_buf())
    })
}

/// Strict variant of [`find_workspace_root`] that rejects attacker-plantable candidates.
///
/// Skips (with a warning) any candidate whose canonical directory is off the canonical
/// start's ancestor chain (a mid-walk symlink swap) or whose `Cargo.toml` is a symlink
/// out of that directory (a planted manifest). Symlinks within `start` are resolved first.
///
/// # Errors
///
/// [`FindWorkspaceRootError`] if no `Cargo.toml` is found within the
/// ancestor-depth bound, or if an ancestor cannot be read or canonicalized.
pub fn find_workspace_root_strict(start: &Path) -> Result<PathBuf, FindWorkspaceRootError> {
    find_workspace_root_strict_with_depth(start, MAX_ANCESTOR_DEPTH)
}

/// Variant of [`find_workspace_root_strict`] with an explicit ancestor-depth bound.
///
/// # Errors
///
/// As for [`find_workspace_root_strict`].
pub fn find_workspace_root_strict_with_depth(
    start: &Path,
    max_depth: usize,
) -> Result<PathBuf, FindWorkspaceRootError> {
    walk_ancestors(start, max_depth, |current, cargo_toml, start_canonical| {
        strict_candidate_action(current, &cargo_toml, start_canonical, &|p| fs::canonicalize(p))
    })
}

/// The strict variant's per-candidate decision, with the canonicalizer injected so
/// tests can drive the directory rejection arms without racing a symlink swap.
pub fn strict_candidate_action(
    current: &Path,
    cargo_toml: &Path,
    start_canonical: &Path,
    canonicalize: &dyn Fn(&Path) -> std::io::Result<PathBuf>,
) -> CandidateAction {
    match canonicalize(current) {
        Ok(canonical_parent) => {
            if start_canonical.starts_with(&canonical_parent) {
                if !manifest_is_contained(cargo_toml, &canonical_parent, canonicalize) {
                    return CandidateAction::Skip;
                }
                if manifest_declares_workspace(cargo_toml) {
                    return CandidateAction::AcceptWorkspace(canonical_parent);
                }
                CandidateAction::RecordFirst(canonical_parent)
            } else {
                tracing::warn!(
                    cargo_toml = ?cargo_toml.display(),
                    lexical_parent = ?current.display(),
                    canonical_parent = ?canonical_parent.display(),
                    canonical_start = ?start_canonical.display(),
                    "candidate Cargo.toml's canonical parent escapes the canonical start's ancestor chain; rejecting"
                );
                CandidateAction::Skip
            }
        }
        Err(e) => {
            tracing::warn!(
                path = ?current.display(),
                error = ?e,
                "failed to canonicalize candidate manifest's parent; skipping ancestor"
            );
            CandidateAction::Skip
        }
    }
}

/// True iff the candidate `Cargo.toml` canonically lives directly inside
/// `canonical_parent`, rejecting a manifest symlinked into another tree. A canonicalize
/// failure counts as not contained.
fn manifest_is_contained(
    cargo_toml: &Path,
    canonical_parent: &Path,
    canonicalize: &dyn Fn(&Path) -> std::io::Result<PathBuf>,
) -> bool {
    let canonical_manifest = match canonicalize(cargo_toml) {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!(
                path = ?cargo_toml.display(),
                error = ?e,
                "failed to canonicalize candidate Cargo.toml; skipping ancestor"
            );
            return false;
        }
    };
    if canonical_manifest.parent() == Some(canonical_parent) {
        return true;
    }
    tracing::warn!(
        cargo_toml = ?cargo_toml.display(),
        canonical_manifest = ?canonical_manifest.display(),
        canonical_parent = ?canonical_parent.display(),
        "candidate Cargo.toml resolves outside its own directory (planted symlink); rejecting"
    );
    false
}

/// Action returned by the per-candidate check closure in [`walk_ancestors`].
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub enum CandidateAction {
    /// The candidate is the workspace root — return it immediately.
    AcceptWorkspace(PathBuf),
    /// A valid Cargo.toml but not a workspace root; the first one seen is the fallback.
    RecordFirst(PathBuf),
    /// Skip this candidate entirely (e.g. symlink escapes the ancestor chain).
    Skip,
}

/// Shared ancestor walk of lenient and strict discovery; `check` decides each candidate.
fn walk_ancestors(
    start: &Path,
    max_depth: usize,
    check: impl Fn(&Path, PathBuf, &Path) -> CandidateAction,
) -> Result<PathBuf, FindWorkspaceRootError> {
    let start_canonical = canonicalize_start(start, max_depth)?;
    let mut current = start_canonical.as_path();
    let mut first_cargo_toml: Option<PathBuf> = None;
    for _ in 0..max_depth {
        let cargo_toml = current.join("Cargo.toml");
        let exists = match cargo_toml.try_exists() {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!(
                    path = ?cargo_toml.display(),
                    error = ?e,
                    "Cargo.toml stat failed (non-NotFound IO error); skipping ancestor"
                );
                false
            }
        };
        if exists {
            match check(current, cargo_toml, &start_canonical) {
                CandidateAction::AcceptWorkspace(root) => return Ok(root),
                CandidateAction::RecordFirst(path) => {
                    if first_cargo_toml.is_none() {
                        first_cargo_toml = Some(path);
                    }
                }
                CandidateAction::Skip => {}
            }
        }
        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }
    if let Some(root) = first_cargo_toml {
        return Ok(root);
    }
    Err(FindWorkspaceRootError::NotFound { start: start.to_path_buf(), depth: max_depth })
}

/// Canonicalise `start`; an unreachable start reports `NotFound`.
fn canonicalize_start(start: &Path, max_depth: usize) -> Result<PathBuf, FindWorkspaceRootError> {
    match fs::canonicalize(start) {
        Ok(p) => Ok(p),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
            tracing::debug!(
                start = ?start.display(),
                "find_workspace_root: start path is unreachable (canonicalize NotFound); reporting NotFound"
            );
            Err(FindWorkspaceRootError::NotFound { start: start.to_path_buf(), depth: max_depth })
        }
        Err(source) => {
            Err(FindWorkspaceRootError::CanonicalizeFailed { path: start.to_path_buf(), source })
        }
    }
}

/// True iff the manifest at `path` declares a `[workspace]` table.
///
/// Read failures other than `NotFound` (permissions, byte cap, non-UTF-8) log at `warn`
/// so a skipped root is visible rather than looking like no workspace.
fn manifest_declares_workspace(path: &Path) -> bool {
    let content = match read_capped_to_string(path) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return false,
        Err(e) => {
            tracing::warn!(
                path = ?path.display(),
                error = ?e,
                "Cargo.toml unreadable during workspace walk (not NotFound); treating as 'no workspace declared' and continuing to climb"
            );
            return false;
        }
    };
    content_declares_workspace(&content)
}

/// Line-level scan for a top-level `[workspace]` / `[workspace.*]` header, or a root-table
/// `workspace = { ... }` / `workspace.<key> = ...` before the first header.
///
/// Lines inside multi-line strings, arrays and inline tables are skipped. A false negative
/// is security-relevant: the walk climbs past the real root into plantable ancestors.
pub fn content_declares_workspace(content: &str) -> bool {
    // What is still open at the start of the current line: a multi-line
    // string and any arrays or inline tables of a multi-line value.
    let mut open = OpenValue::default();
    // Key lines belong to the root table only until the first table header.
    let mut in_root_table = true;

    for line in content.lines() {
        let trimmed = line.trim();
        let at_top_level = open.string.is_none() && open.depth == 0;

        if !at_top_level || !trimmed.starts_with('[') {
            if at_top_level && in_root_table && root_key_declares_workspace(trimmed) {
                return true;
            }
            open = open_value_after(trimmed, open);
            continue;
        }

        if let Some(inside) = table_header_body(trimmed) {
            // Only a line with nothing but a comment after the closing
            // bracket ends the root table.
            if header_tail_is_blank(trimmed, inside) {
                in_root_table = false;
            }
            // `[[array.of.tables]]` — not a plain table header.
            if inside.starts_with('[') {
                continue;
            }
            if first_key_is_workspace(inside) {
                return true;
            }
        }
    }
    false
}

/// What a value line leaves open for the lines after it.
#[derive(Debug, Clone, Copy, Default)]
struct OpenValue {
    /// The delimiter (`"""` or `'''`) of the multi-line string still open.
    string: Option<&'static str>,
    /// How many `[` and `{` outside strings and comments are still unclosed.
    depth: usize,
}

/// Scan one line and report what is still open at its end.
///
/// Outside a string, `#` starts a comment, so quotes or brackets in comment text open
/// nothing; counting delimiters instead would let a comment hide a real header.
fn open_value_after(line: &str, open: OpenValue) -> OpenValue {
    const BASIC: &str = "\"\"\"";
    const LITERAL: &str = "'''";

    let mut open = open;
    let mut rest = line;
    loop {
        if let Some(delim) = open.string {
            // Only a basic string has escapes: `\"""` does not close it.
            let Some(after) = text_after_string_end(rest, delim, delim == BASIC) else {
                return open;
            };
            rest = after;
            open.string = None;
        }
        let Some(tail) =
            rest.find(['#', '"', '\'', '[', ']', '{', '}']).and_then(|i| rest.get(i..))
        else {
            return open;
        };
        if tail.starts_with('#') {
            return open;
        }
        if let Some(after) = tail.strip_prefix(['[', '{']) {
            open.depth = open.depth.saturating_add(1);
            rest = after;
        } else if let Some(after) = tail.strip_prefix([']', '}']) {
            open.depth = open.depth.saturating_sub(1);
            rest = after;
        } else if let Some(after) = tail.strip_prefix(BASIC) {
            open.string = Some(BASIC);
            rest = after;
        } else if let Some(after) = tail.strip_prefix(LITERAL) {
            open.string = Some(LITERAL);
            rest = after;
        } else {
            // A single-line string. One left unterminated is invalid TOML and
            // cannot span lines, so the scan ends with no string open.
            let quote = if tail.starts_with('"') { "\"" } else { "'" };
            let Some(after) =
                tail.get(1..).and_then(|t| text_after_string_end(t, quote, quote == "\""))
            else {
                return open;
            };
            rest = after;
        }
    }
}

/// The text after the first `delim` in `s`, or `None` when `s` ends before
/// the string closes. With `escapes`, a backslash consumes the character
/// after it.
fn text_after_string_end<'a>(s: &'a str, delim: &str, escapes: bool) -> Option<&'a str> {
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        if escapes && c == '\\' {
            chars.next();
        } else if let Some(after) = s.get(i..).and_then(|t| t.strip_prefix(delim)) {
            return Some(after);
        }
    }
    None
}

/// Text between a header's leading `[` and the first `]` outside a quoted key, so a
/// trailing `# comment` does not defeat the match; `None` when there is no `]`.
fn table_header_body(trimmed: &str) -> Option<&str> {
    let rest = trimmed.strip_prefix('[')?;
    let mut in_basic = false;
    let mut in_literal = false;
    let mut escaped = false;
    for (i, c) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            // Inside a basic string, `\` escapes the next character (notably `\"`).
            '\\' if in_basic => escaped = true,
            '"' if !in_literal => in_basic = !in_basic,
            '\'' if !in_basic => in_literal = !in_literal,
            ']' if !in_basic && !in_literal => return rest.get(..i),
            _ => {}
        }
    }
    None
}

/// True iff the first dotted key of a table header is `workspace`, ignoring
/// surrounding whitespace and basic/literal quoting.
fn first_key_is_workspace(inside: &str) -> bool {
    let Some((key, rest)) = split_first_key(inside) else {
        return false;
    };
    let rest = rest.trim_start();
    key == "workspace" && (rest.is_empty() || rest.starts_with('.'))
}

/// True iff a key/value line in the root table declares the workspace table:
/// a dotted `workspace.<key> = ...` or an inline `workspace = { ... }`.
fn root_key_declares_workspace(trimmed: &str) -> bool {
    let Some((key, rest)) = split_first_key(trimmed) else {
        return false;
    };
    if key != "workspace" {
        return false;
    }
    let rest = rest.trim_start();
    rest.starts_with('.')
        || rest.strip_prefix('=').is_some_and(|value| value.trim_start().starts_with('{'))
}

/// True iff the text after a table header's closing bracket (and the second
/// bracket of a `[[array]]` header) is empty or a comment, so the line is a
/// real header rather than an array element inside a multi-line value.
fn header_tail_is_blank(trimmed: &str, inside: &str) -> bool {
    let Some(tail) = trimmed
        .strip_prefix('[')
        .and_then(|rest| rest.strip_prefix(inside))
        .and_then(|rest| rest.strip_prefix(']'))
    else {
        return false;
    };
    let tail = if inside.starts_with('[') { tail.strip_prefix(']').unwrap_or(tail) } else { tail };
    let tail = tail.trim_start();
    tail.is_empty() || tail.starts_with('#')
}

/// Split the first bare or quoted key segment off `s`, returning the unquoted key and
/// the rest, or `None` when `s` does not start with a well-formed key.
fn split_first_key(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start();
    let Some(quote) = s.chars().next().filter(|c| *c == '"' || *c == '\'') else {
        let end = s
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(s.len());
        if end == 0 {
            return None;
        }
        return Some((s.get(..end)?.to_owned(), s.get(end..)?));
    };
    // Skip the opening quote (one byte: both quote characters are ASCII).
    let mut chars = s.char_indices().skip(1);
    let mut key = String::new();
    while let Some((i, c)) = chars.next() {
        if c == '\\' && quote == '"' {
            key.push(chars.next()?.1);
        } else if c == quote {
            return Some((key, s.get(i..)?.strip_prefix(quote)?));
        } else {
            key.push(c);
        }
    }
    None
}
