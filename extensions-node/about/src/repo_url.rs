//! Repository URL normalisation for `package.json::repository` values.
//!
//! The value is untrusted and rendered as a link: every rejection drops the whole
//! field, since a partially rewritten URL is still a link someone will follow.
//! `.`/`..` path segments are stripped while the host is kept verbatim.

// Shared with the Python provider so the sanitisation boundary has one definition.
use ops_about::text_util::{contains_control_chars, has_allowed_url_scheme};

/// Normalise a `repository` value (npm shorthand, SSH, `git+`, `.git` suffix) into a
/// plain `https://host/path`.
///
/// Returns an empty string when a rejection rule fires (control byte, non-`http(s)`
/// scheme, userinfo); the caller treats that as a missing field.
pub fn normalize_repo_url(raw: &str) -> std::borrow::Cow<'_, str> {
    let normalized = normalize_repo_url_shape(raw);
    // The scheme allowlist reads only the leading bytes, so `https://github.com@evil.com`
    // would pass. This gate runs after every rewrite branch, covering those that keep the
    // authority verbatim.
    if has_allowed_url_scheme(&normalized) && !authority_has_userinfo(&normalized) {
        normalized
    } else {
        std::borrow::Cow::Borrowed("")
    }
}

/// Whether the authority (up to the first `/`, `?` or `#`) carries RFC 3986 userinfo;
/// an `@` after it is legitimate.
fn authority_has_userinfo(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    authority.contains('@')
}

/// The rewrite branches, without the scheme allowlist [`normalize_repo_url`] applies once.
fn normalize_repo_url_shape(raw: &str) -> std::borrow::Cow<'_, str> {
    /// (shorthand prefix, host) for npm hostname shortcuts.
    const HOST_PREFIXES: &[(&str, &str)] =
        &[("github:", "github.com"), ("gitlab:", "gitlab.com"), ("bitbucket:", "bitbucket.org")];

    use std::borrow::Cow;
    if contains_control_chars(raw) {
        return Cow::Borrowed("");
    }
    let s = raw.trim();
    for (prefix, host) in HOST_PREFIXES {
        if let Some(rest) = s.strip_prefix(prefix) {
            let cleaned = scrub_path_segments(rest.trim_end_matches(".git"));
            if cleaned.is_empty() {
                return Cow::Owned(format!("https://{host}"));
            }
            return Cow::Owned(format!("https://{host}/{cleaned}"));
        }
    }
    if let Some(rest) = s.strip_prefix("git+ssh://").or_else(|| s.strip_prefix("ssh://")) {
        return Cow::Owned(ssh_to_https(rest));
    }
    if let Some(rest) = s.strip_prefix("git+") {
        let trimmed = rest.trim_end_matches(".git");
        if let Some(after) = trimmed.strip_prefix("git://") {
            return Cow::Owned(format!("https://{}", scrub_authority_and_path(after)));
        }
        return Cow::Owned(scrub_full_url_path(trimmed));
    }
    if let Some(rest) = s.strip_prefix("git://") {
        return Cow::Owned(format!(
            "https://{}",
            scrub_authority_and_path(rest.trim_end_matches(".git"))
        ));
    }
    if is_bare_github_shorthand(s) {
        let cleaned = scrub_path_segments(s);
        if cleaned.is_empty() {
            return Cow::Borrowed("https://github.com");
        }
        return Cow::Owned(format!("https://github.com/{cleaned}"));
    }
    // Borrow the trimmed slice so a clean URL needs no allocation.
    let trimmed = s.trim_end_matches(".git");
    if has_dot_segment(trimmed) {
        return Cow::Owned(scrub_full_url_path(trimmed));
    }
    Cow::Borrowed(trimmed)
}

/// Whether the path of a `[<scheme>://]<authority>/<path>` value carries a
fn has_dot_segment(url: &str) -> bool {
    let (url, _) = split_query_fragment(url);
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split_once('/')
        .is_some_and(|(_, path)| path.split(['/', '\\']).any(|seg| seg == "." || seg == ".."))
}

/// Recognise the bare `owner/repo` npm shorthand (not a scoped `@scope/name`).
fn is_bare_github_shorthand(s: &str) -> bool {
    if s.is_empty() || s.starts_with('@') || s.contains(':') {
        return false;
    }
    let Some((owner, repo)) = s.split_once('/') else {
        return false;
    };
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return false;
    }
    let ident_ok = |seg: &str| {
        seg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
    };
    ident_ok(owner) && ident_ok(repo)
}

/// Convert an `ssh://` body to `https://`, keeping a numeric port verbatim.
///
/// A port needs every char before the next `/` to be a digit (`host:42-archive/x` is a
/// path). A hostless input returns empty so the caller drops the field.
pub fn ssh_to_https(rest: &str) -> String {
    let no_user = rest.strip_prefix("git@").unwrap_or(rest);
    let trimmed = no_user.trim_end_matches(".git");
    if trimmed.is_empty() || trimmed.starts_with('/') {
        return String::new();
    }
    let body = match trimmed.split_once(':') {
        Some(("", _)) => return String::new(),
        Some((host, path)) if !is_numeric_port_prefix(path) => {
            format!("{host}/{path}")
        }
        _ => trimmed.to_string(),
    };
    format!("https://{}", scrub_authority_and_path(&body))
}

/// Append `/tree/HEAD/<directory>` to a base repository URL for monorepo members.
///
/// `..`, `.`, empty segments and a leading `/` are dropped so a hostile `directory`
/// cannot render a traversal-shaped URL; if nothing survives, `base` is returned.
pub fn append_tree_directory(base: &str, directory: &str) -> String {
    let normalized = directory.trim().trim_start_matches("./");
    let cleaned = scrub_path_segments(normalized);
    if cleaned.is_empty() {
        return base.to_string();
    }
    let trimmed_base = base.trim_end_matches('/');
    format!("{trimmed_base}/tree/HEAD/{cleaned}")
}

/// Drop empty, `.`, and `..` segments from a `/`-separated path.
fn scrub_path_segments(path: &str) -> String {
    path.replace('\\', "/")
        .split('/')
        .filter(|seg| !seg.is_empty() && *seg != "." && *seg != "..")
        .collect::<Vec<_>>()
        .join("/")
}

/// Scrub traversal from a `host[/path]` body, keeping the authority verbatim.
fn scrub_authority_and_path(authority_and_path: &str) -> String {
    match authority_and_path.split_once('/') {
        Some((authority, path)) => {
            let cleaned = scrub_path_segments(path);
            if cleaned.is_empty() {
                authority.to_string()
            } else {
                format!("{authority}/{cleaned}")
            }
        }
        None => authority_and_path.to_string(),
    }
}

/// Scrub path traversal from a full URL of the form `<scheme>://<host>/<path>`.
///
/// Only the path is scrubbed: scrubbing `scheme://` too would collapse `https://` to `https:/`.
fn scrub_full_url_path(url: &str) -> String {
    let (url, query_fragment) = split_query_fragment(url);
    if let Some((scheme, rest)) = url.split_once("://") {
        format!("{scheme}://{}{query_fragment}", scrub_authority_and_path(rest))
    } else {
        format!("{}{query_fragment}", scrub_authority_and_path(url))
    }
}

fn split_query_fragment(url: &str) -> (&str, &str) {
    url.find(['?', '#']).and_then(|i| url.split_at_checked(i)).unwrap_or((url, ""))
}

pub fn is_numeric_port_prefix(path: &str) -> bool {
    let port = path.split('/').next().unwrap_or("");
    !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_clean_https_url_returns_borrowed() {
        let raw = "https://github.com/owner/repo";
        let out = normalize_repo_url(raw);
        assert!(matches!(out, std::borrow::Cow::Borrowed(_)));
        assert_eq!(out, raw);
        let with_git = "https://github.com/owner/repo.git";
        let out2 = normalize_repo_url(with_git);
        assert!(matches!(out2, std::borrow::Cow::Borrowed(_)));
        assert_eq!(out2, "https://github.com/owner/repo");
    }

    #[test]
    fn normalize_https_traversal_is_scrubbed() {
        assert_eq!(normalize_repo_url("https://host/o/../../x"), "https://host/o/x");
        assert_eq!(
            normalize_repo_url("https://host/o/../../x"),
            normalize_repo_url("git+https://host/o/../../x")
        );
    }

    #[test]
    fn normalize_keeps_query_and_fragment_verbatim() {
        let raw = "https://host/repo?path=../../src";
        let out = normalize_repo_url(raw);
        assert!(matches!(out, std::borrow::Cow::Borrowed(_)));
        assert_eq!(out, raw);
        assert_eq!(normalize_repo_url("https://host/repo#../../x"), "https://host/repo#../../x");
        assert_eq!(
            normalize_repo_url("https://host/o/../r?path=../../src#../a"),
            "https://host/o/r?path=../../src#../a"
        );
        assert_eq!(
            normalize_repo_url("git+https://host/o/./r?path=../src"),
            "https://host/o/r?path=../src"
        );
    }

    #[test]
    fn normalize_ssh_traversal_is_scrubbed() {
        assert_eq!(normalize_repo_url("ssh://git@host/o/../../x"), "https://host/o/x");
        assert_eq!(normalize_repo_url("ssh://git@host:../../x"), "https://host/x");
    }

    #[test]
    fn normalize_git_ssh_to_https() {
        assert_eq!(
            normalize_repo_url("git+ssh://git@github.com/o/r.git"),
            "https://github.com/o/r"
        );
    }

    #[test]
    fn normalize_ssh_scp_form_url() {
        assert_eq!(
            normalize_repo_url("ssh://git@gitlab.com:owner/r.git"),
            "https://gitlab.com/owner/r"
        );
    }

    #[test]
    fn normalize_git_https_unchanged_path() {
        assert_eq!(normalize_repo_url("git+https://github.com/o/r.git"), "https://github.com/o/r");
    }

    #[test]
    fn normalize_ssh_scp_form_with_digit_prefixed_owner() {
        assert_eq!(
            normalize_repo_url("ssh://git@github.com:42-archive/x.git"),
            "https://github.com/42-archive/x"
        );
    }

    #[test]
    fn ssh_to_https_drops_hostless_inputs() {
        assert_eq!(ssh_to_https("/path"), "");
        assert_eq!(ssh_to_https("git@/path"), "");
        assert_eq!(ssh_to_https(""), "");
        assert_eq!(ssh_to_https("git@:foo"), "");
        assert_eq!(ssh_to_https(":foo"), "");
    }

    #[test]
    fn normalize_ssh_hostless_input_drops_field() {
        assert_eq!(normalize_repo_url("ssh:///path"), "");
        assert_eq!(normalize_repo_url("ssh://git@/path"), "");
        assert_eq!(normalize_repo_url("git+ssh:///path"), "");
        assert_eq!(normalize_repo_url("ssh://git@:foo"), "");
    }

    #[test]
    fn normalize_ssh_with_numeric_port_keeps_port() {
        assert_eq!(normalize_repo_url("ssh://git@host:22/path.git"), "https://host:22/path");
    }

    #[test]
    fn append_tree_directory_strips_leading_parent_segments() {
        assert_eq!(
            append_tree_directory("https://github.com/o/r", "../foo"),
            "https://github.com/o/r/tree/HEAD/foo"
        );
    }

    #[test]
    fn append_tree_directory_strips_internal_parent_segments() {
        assert_eq!(
            append_tree_directory("https://github.com/o/r", "a/../b"),
            "https://github.com/o/r/tree/HEAD/a/b"
        );
    }

    #[test]
    fn append_tree_directory_strips_absolute_leading_slash() {
        assert_eq!(
            append_tree_directory("https://github.com/o/r", "/absolute"),
            "https://github.com/o/r/tree/HEAD/absolute"
        );
    }

    #[test]
    fn append_tree_directory_drops_when_only_parent_components() {
        assert_eq!(
            append_tree_directory("https://github.com/o/r", "../../.."),
            "https://github.com/o/r"
        );
    }

    #[test]
    fn append_tree_directory_pure_traversal_etc_passwd_is_neutralised() {
        let url = append_tree_directory("https://github.com/o/r", "../../../../etc/passwd");
        assert!(!url.contains(".."), "url still contains ..: {url}");
        assert_eq!(url, "https://github.com/o/r/tree/HEAD/etc/passwd");
    }

    #[test]
    fn normalize_git_plus_git_scheme_to_https() {
        assert_eq!(normalize_repo_url("git+git://github.com/o/r.git"), "https://github.com/o/r");
    }

    #[test]
    fn normalize_github_shorthand() {
        assert_eq!(normalize_repo_url("github:owner/repo"), "https://github.com/owner/repo");
    }

    #[test]
    fn normalize_bare_owner_repo_shorthand() {
        assert_eq!(normalize_repo_url("expressjs/express"), "https://github.com/expressjs/express");
    }

    #[test]
    fn normalize_bare_shorthand_strips_traversal() {
        let out = normalize_repo_url("../etc");
        assert!(!out.contains(".."), "url still contains ..: {out}");
        assert_eq!(out, "https://github.com/etc");
    }

    #[test]
    fn normalize_bare_shorthand_pure_traversal_collapses_to_host() {
        assert_eq!(normalize_repo_url("../.."), "https://github.com");
    }

    #[test]
    fn normalize_scoped_npm_name_is_dropped() {
        assert_eq!(normalize_repo_url("@scope/name"), "");
    }

    #[test]
    fn normalize_drops_field_on_embedded_lf_in_shorthand() {
        let out = normalize_repo_url("github:owner/repo\nINJECT");
        assert!(!out.contains('\n'), "url still contains LF: {out:?}");
        assert!(out.is_empty(), "field must be dropped on control byte: {out:?}");
    }

    #[test]
    fn normalize_drops_field_on_embedded_cr_in_git_https() {
        let out = normalize_repo_url("git+https://github.com/o/r\r.git");
        assert!(!out.contains('\r'), "url still contains CR: {out:?}");
        assert!(out.is_empty(), "field must be dropped on control byte: {out:?}");
    }

    #[test]
    fn normalize_drops_field_on_embedded_ansi_escape() {
        let out = normalize_repo_url("https://github.com/o/\u{1b}[31mr");
        assert!(!out.contains('\u{1b}'), "url still contains ESC: {out:?}");
        assert!(out.is_empty(), "field must be dropped on control byte: {out:?}");
    }

    #[test]
    fn normalize_drops_field_on_control_chars_in_text_shape() {
        let out = normalize_repo_url("github:owner/repo\rINJECT\nMORE");
        assert!(
            !out.contains('\r') && !out.contains('\n'),
            "url still contains control chars: {out:?}"
        );
        assert!(out.is_empty(), "field must be dropped on control byte: {out:?}");
    }

    #[test]
    fn normalize_drops_field_yields_no_attacker_chosen_url() {
        for raw in [
            "github:owner/repo\nINJECT",
            "github:legit\rINJECT",
            "https://example.com/o/r\u{1b}[31mfake",
            "git+https://example.com/o\u{0c}/passwd",
        ] {
            let out = normalize_repo_url(raw);
            assert!(out.is_empty(), "expected dropped URL for {raw:?}, got {out:?}");
        }
    }

    #[test]
    fn normalize_github_shorthand_strips_traversal() {
        let out = normalize_repo_url("github:../../etc/passwd");
        assert!(!out.contains(".."), "url still contains ..: {out}");
        assert_eq!(out, "https://github.com/etc/passwd");
    }

    #[test]
    fn normalize_gitlab_shorthand_strips_traversal() {
        let out = normalize_repo_url("gitlab:owner/../../../etc/passwd");
        assert!(!out.contains(".."), "url still contains ..: {out}");
        assert_eq!(out, "https://gitlab.com/owner/etc/passwd");
    }

    #[test]
    fn normalize_bitbucket_shorthand_strips_traversal() {
        let out = normalize_repo_url("bitbucket:../foo/bar");
        assert!(!out.contains(".."), "url still contains ..: {out}");
        assert_eq!(out, "https://bitbucket.org/foo/bar");
    }

    #[test]
    fn normalize_github_shorthand_pure_traversal_collapses_to_host() {
        assert_eq!(normalize_repo_url("github:../../.."), "https://github.com");
    }

    #[test]
    fn normalize_git_scheme_strips_traversal() {
        let out = normalize_repo_url("git://github.com/../../etc/passwd");
        assert!(!out.contains(".."), "url still contains ..: {out}");
        assert_eq!(out, "https://github.com/etc/passwd");
    }

    #[test]
    fn normalize_git_plus_git_scheme_strips_traversal() {
        let out = normalize_repo_url("git+git://github.com/../../etc/passwd");
        assert!(!out.contains(".."), "url still contains ..: {out}");
        assert_eq!(out, "https://github.com/etc/passwd");
    }

    #[test]
    fn normalize_git_plus_https_strips_traversal() {
        let out = normalize_repo_url("git+https://github.com/o/../../etc/passwd.git");
        assert!(!out.contains(".."), "url still contains ..: {out}");
        assert_eq!(out, "https://github.com/o/etc/passwd");
    }

    #[test]
    fn append_tree_directory_and_shorthand_share_segment_filter() {
        let tree = append_tree_directory("https://github.com/o/r", "a/../b/./c");
        assert_eq!(tree, "https://github.com/o/r/tree/HEAD/a/b/c");
        let shorthand = normalize_repo_url("github:a/../b/./c");
        assert_eq!(shorthand, "https://github.com/a/b/c");
    }

    #[test]
    fn normalize_debug_log_stays_single_line() {
        let out = normalize_repo_url("github:owner/repo\nINJECT\rMORE");
        let debug = format!("{out:?}");
        let display = out.to_string();
        assert!(!debug.contains('\n') && !debug.contains('\r'));
        assert!(!display.contains('\n') && !display.contains('\r'));
        assert!(out.is_empty(), "field must be dropped on control byte");
    }

    #[test]
    fn normalize_drops_non_http_schemes() {
        for raw in [
            "javascript:alert(1)",
            "data:text/html;base64,AAA",
            "vbscript:x",
            "file:///etc/passwd",
            "JavaScript:alert(1)",
        ] {
            assert_eq!(normalize_repo_url(raw), "", "scheme survived: {raw:?}");
        }
    }

    #[test]
    fn normalize_drops_git_plus_non_http_schemes() {
        for raw in ["git+javascript:alert(1)", "git+file:///etc/passwd"] {
            assert_eq!(normalize_repo_url(raw), "", "scheme survived: {raw:?}");
        }
    }

    #[test]
    fn normalize_accepted_shapes_still_round_trip() {
        for (raw, want) in [
            ("github:owner/repo", "https://github.com/owner/repo"),
            ("expressjs/express", "https://github.com/expressjs/express"),
            ("git+ssh://git@github.com/o/r.git", "https://github.com/o/r"),
            ("git://github.com/o/r", "https://github.com/o/r"),
            ("https://github.com/o/r", "https://github.com/o/r"),
            ("http://example.com/o/r", "http://example.com/o/r"),
        ] {
            assert_eq!(normalize_repo_url(raw), want, "input: {raw:?}");
        }
    }

    #[test]
    fn normalize_drops_userinfo_authority_in_clean_url() {
        assert_eq!(normalize_repo_url("https://github.com@evil.com/o/r"), "");
        assert_eq!(normalize_repo_url("https://github.com:secret@evil.com/o/r"), "");
    }

    #[test]
    fn normalize_drops_userinfo_authority_in_git_scheme_branches() {
        assert_eq!(normalize_repo_url("git://github.com@evil.com/o/r"), "");
        assert_eq!(normalize_repo_url("git+git://github.com@evil.com/o/r.git"), "");
    }

    #[test]
    fn normalize_keeps_port_and_path_ats() {
        assert_eq!(normalize_repo_url("https://host:22/owner/repo"), "https://host:22/owner/repo");
        assert_eq!(
            normalize_repo_url("https://github.com/o/r/tree/HEAD/user@example.com"),
            "https://github.com/o/r/tree/HEAD/user@example.com"
        );
    }

    #[test]
    fn normalize_keeps_query_and_fragment_ats() {
        assert_eq!(
            normalize_repo_url("https://github.com?assignee=a@b"),
            "https://github.com?assignee=a@b"
        );
        assert_eq!(
            normalize_repo_url("https://github.com#user@example.com"),
            "https://github.com#user@example.com"
        );
    }
}
