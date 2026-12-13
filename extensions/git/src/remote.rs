//! Parse git remote URLs into a structured form.

use serde::Serialize;

/// Parsed remote-URL fields.
///
/// The scheme is never rewritten to `https`, so audit code can tell cleartext
/// from TLS remotes. Construct only via [`parse_remote_url`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct RemoteInfo {
    /// Bare hostname, ASCII-lowercased, without port or userinfo.
    pub host: String,
    /// Owner path, case-preserved; nested groups keep every segment.
    pub owner: String,
    /// Repository name, case-preserved, without the `.git` suffix.
    pub repo: String,
    /// Normalized URL preserving the input scheme (scp-style becomes `ssh://`)
    /// and any explicit port; no `.git` suffix, no credentials.
    pub url: String,
}

/// Parse a raw git remote URL into a [`RemoteInfo`].
#[must_use]
pub fn parse_remote_url(raw: &str) -> Option<RemoteInfo> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }

    let (scheme, host, port, path) = split_scheme_host_and_path(raw)?;
    if !is_valid_host(host) {
        return None;
    }
    let (owner, repo) = split_owner_repo(path)?;

    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if owner.is_empty() || repo.is_empty() {
        return None;
    }

    // DNS names are case-insensitive and consumers compare on `host`; owner and
    // repo keep their case because forge paths are case-sensitive.
    let host = host.to_ascii_lowercase();

    // Dropping the port would re-point `ssh://host:2222/o/r` at port 22.
    let port_suffix = port.map_or_else(String::new, |p| format!(":{p}"));
    let url = format!("{scheme}://{host}{port_suffix}/{owner}/{repo}");

    Some(RemoteInfo { host, owner: owner.to_string(), repo: repo.to_string(), url })
}

/// Schemes accepted on the `scheme://…` branch; `file://` and the like are rejected.
/// Single-colon forms never reach this branch; see [`SCHEME_LIKE_HOSTS`].
const ALLOWED_SCHEMES: &[&str] = &["https", "http", "ssh", "git"];

/// Pre-colon tokens that must never be accepted as an scp-style host.
///
/// Without this, `file:/srv/o/r.git` would parse as a host named `file`. A deny-list
/// rather than a hostname heuristic, since `intranet:owner/repo` is a valid remote.
const SCHEME_LIKE_HOSTS: &[&str] = &[
    // ALLOWED_SCHEMES in scp position — a mistyped `scheme://`.
    "https",
    "http",
    "ssh",
    "git",
    // Never-a-git-remote schemes.
    "file",
    "javascript",
    "vbscript",
    "data",
    "blob",
    "mailto",
    "ftp",
    "ftps",
    "about",
    "view-source",
];

/// Split into (scheme, host, port, path); scp form reports `ssh`. A malformed
/// port fails closed to `None`.
fn split_scheme_host_and_path(raw: &str) -> Option<(&'static str, &str, Option<u16>, &str)> {
    // scp-style: [user@]host:owner/repo. The user prefix is optional because
    // `redact_userinfo` may already have stripped it.
    if !raw.contains("://") {
        let after_user = raw.split_once('@').map_or(raw, |(_user, after)| after);
        let (host, path) = after_user.split_once(':')?;
        // A `/` before the `:` means a relative filesystem path, not a remote.
        if host.contains('/') {
            return None;
        }
        // `ALLOWED_SCHEMES` gates only the `://` branch.
        if SCHEME_LIKE_HOSTS.iter().any(|s| s.eq_ignore_ascii_case(host)) {
            return None;
        }
        return Some(("ssh", host, None, path));
    }

    // URL form: scheme://[user@]host[:port]/path
    let (scheme, after_scheme) = raw.split_once("://")?;
    let canonical_scheme =
        ALLOWED_SCHEMES.iter().find(|s| s.eq_ignore_ascii_case(scheme)).copied()?;
    let (authority, path) = after_scheme.split_once('/')?;
    let host_part = authority.rsplit('@').next()?;
    // A `:port` that is not 1–65535 fails closed.
    let (host, port) = match host_part.split_once(':') {
        Some((host, port)) => (host, Some(port.parse::<u16>().ok().filter(|p| *p != 0)?)),
        None => (host_part, None),
    };
    Some((canonical_scheme, host, port, path))
}

/// Permissive RFC 3986 reg-name check: ASCII alphanumeric plus `.` and `-`,
/// no leading/trailing `-`/`.`, no empty labels, within DNS size limits (the
/// config-file cap does not bound a single value).
fn is_valid_host(host: &str) -> bool {
    if host.is_empty() || host.len() > MAX_HOST_BYTES {
        return false;
    }
    let bytes = host.as_bytes();
    if matches!(bytes.first(), Some(b'-' | b'.')) || matches!(bytes.last(), Some(b'-' | b'.')) {
        return false;
    }
    if host.split('.').any(|label| label.is_empty() || label.len() > MAX_HOST_LABEL_BYTES) {
        return false;
    }
    bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'.' || *b == b'-')
}

/// RFC 1035 caps a DNS name at 253 presentation bytes.
const MAX_HOST_BYTES: usize = 253;

/// RFC 1035 caps a single DNS label at 63 bytes.
const MAX_HOST_LABEL_BYTES: usize = 63;

/// Cap on one owner / repo path segment (GitLab allows 255, GitHub 100).
const MAX_PATH_SEGMENT_BYTES: usize = 255;

/// Cap on owner-path depth; GitLab allows 20 levels of subgroup nesting.
const MAX_OWNER_SEGMENTS: usize = 32;

/// Cap on the total owner-path length.
const MAX_OWNER_BYTES: usize = 1024;

fn split_owner_repo(path: &str) -> Option<(&str, &str)> {
    let path = path.trim_start_matches('/');
    // Keep the full owner path so nested GitLab subgroups round-trip.
    let trimmed = path.trim_end_matches('/');
    let (owner, repo) = trimmed.rsplit_once('/')?;
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    if !is_valid_path_segment(repo) {
        return None;
    }
    if owner.len() > MAX_OWNER_BYTES {
        return None;
    }
    let mut segments = 0usize;
    for seg in owner.split('/') {
        if !is_valid_path_segment(seg) {
            return None;
        }
        segments = segments.saturating_add(1);
        if segments > MAX_OWNER_SEGMENTS {
            return None;
        }
    }
    Some((owner, repo))
}

/// Allowlist for owner/repo path segments: ASCII alphanumerics, `.`, `-`, `_`,
/// plus one leading `~` (sourcehut users), bounded at [`MAX_PATH_SEGMENT_BYTES`].
fn is_valid_path_segment(segment: &str) -> bool {
    if segment.is_empty() || segment.len() > MAX_PATH_SEGMENT_BYTES {
        return false;
    }
    let rest = segment.strip_prefix('~').unwrap_or(segment).as_bytes();
    if rest.is_empty() {
        return false;
    }
    // Dot-only segments would carry `../` traversal into `remote_url` verbatim.
    if rest.iter().all(|b| *b == b'.') {
        return false;
    }
    rest.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(host: &str, owner: &str, repo: &str) -> RemoteInfo {
        info_scheme("https", host, owner, repo)
    }

    fn info_scheme(scheme: &str, host: &str, owner: &str, repo: &str) -> RemoteInfo {
        RemoteInfo {
            host: host.into(),
            owner: owner.into(),
            repo: repo.into(),
            url: format!("{scheme}://{host}/{owner}/{repo}"),
        }
    }

    #[test]
    fn dot_only_owner_segment_rejected() {
        assert_eq!(parse_remote_url("https://github.com/../etc.git"), None);
        assert_eq!(parse_remote_url("https://gitlab.com/group/../repo.git"), None);
        assert_eq!(parse_remote_url("https://github.com/owner/.."), None);
        assert_eq!(parse_remote_url("https://github.com/./repo.git"), None);
        assert_eq!(parse_remote_url("https://github.com/.../repo.git"), None);
    }

    #[test]
    fn dot_containing_names_still_accepted() {
        assert_eq!(
            parse_remote_url("https://github.com/my.lib/lib.rs.git"),
            Some(info("github.com", "my.lib", "lib.rs")),
        );
    }

    #[test]
    fn https_with_dot_git() {
        assert_eq!(
            parse_remote_url("https://github.com/openbao/openbao.git"),
            Some(info("github.com", "openbao", "openbao")),
        );
    }

    #[test]
    fn https_without_dot_git() {
        assert_eq!(
            parse_remote_url("https://github.com/openbao/openbao"),
            Some(info("github.com", "openbao", "openbao")),
        );
    }

    #[test]
    fn https_with_credentials_is_normalized() {
        assert_eq!(
            parse_remote_url("https://user:token@github.com/o/r.git"),
            Some(info("github.com", "o", "r")),
        );
    }

    #[test]
    fn scp_style() {
        assert_eq!(
            parse_remote_url("git@github.com:openbao/openbao.git"),
            Some(info_scheme("ssh", "github.com", "openbao", "openbao")),
        );
    }

    #[test]
    fn ssh_scheme() {
        assert_eq!(
            parse_remote_url("ssh://git@github.com/o/r.git"),
            Some(info_scheme("ssh", "github.com", "o", "r")),
        );
    }

    #[test]
    fn ssh_scheme_with_port() {
        assert_eq!(
            parse_remote_url("ssh://git@git.example.com:2222/o/r.git"),
            Some(RemoteInfo {
                host: "git.example.com".into(),
                owner: "o".into(),
                repo: "r".into(),
                url: "ssh://git.example.com:2222/o/r".into(),
            }),
        );
    }

    #[test]
    fn https_scheme_with_port() {
        assert_eq!(
            parse_remote_url("https://gitea.internal:8443/o/r.git"),
            Some(RemoteInfo {
                host: "gitea.internal".into(),
                owner: "o".into(),
                repo: "r".into(),
                url: "https://gitea.internal:8443/o/r".into(),
            }),
        );
    }

    #[test]
    fn invalid_port_fails_closed() {
        assert_eq!(parse_remote_url("ssh://git@git.example.com:22x/o/r.git"), None);
        assert_eq!(parse_remote_url("https://gitea.internal:99999/o/r.git"), None);
        assert_eq!(parse_remote_url("https://gitea.internal:0/o/r.git"), None);
    }

    #[test]
    fn http_scheme_round_trips() {
        assert_eq!(
            parse_remote_url("http://internal.example.com/o/r.git"),
            Some(info_scheme("http", "internal.example.com", "o", "r")),
        );
    }

    #[test]
    fn git_scheme_round_trips() {
        assert_eq!(
            parse_remote_url("git://anon.example.com/o/r.git"),
            Some(info_scheme("git", "anon.example.com", "o", "r")),
        );
    }

    #[test]
    fn scheme_normalises_to_lowercase() {
        let parsed = parse_remote_url("HTTPS://github.com/o/r").expect("parsed");
        assert_eq!(parsed.url, "https://github.com/o/r");
    }

    #[test]
    fn gitlab_nested_group_preserves_full_owner_path() {
        assert_eq!(
            parse_remote_url("https://gitlab.com/group/subgroup/repo.git"),
            Some(info("gitlab.com", "group/subgroup", "repo")),
        );
    }

    #[test]
    fn gitlab_deeply_nested_group_round_trips() {
        let parsed = parse_remote_url("https://gitlab.com/a/b/c/d/repo.git").expect("parsed");
        assert_eq!(parsed.owner, "a/b/c/d");
        assert_eq!(parsed.url, "https://gitlab.com/a/b/c/d/repo");
    }

    #[test]
    fn self_hosted_host() {
        assert_eq!(
            parse_remote_url("git@git.sr.ht:~user/repo"),
            Some(info_scheme("ssh", "git.sr.ht", "~user", "repo")),
        );
    }

    #[test]
    fn empty_and_garbage() {
        assert!(parse_remote_url("").is_none());
        assert!(parse_remote_url("not a url").is_none());
        assert!(parse_remote_url("https://github.com/only-one-segment").is_none());
    }

    #[test]
    fn ssh_scheme_strips_credentials_and_keeps_host_only() {
        let info = parse_remote_url("ssh://user:secret@git.example/o/r.git").expect("parsed");
        assert_eq!(info.host, "git.example");
        assert_eq!(info.owner, "o");
        assert_eq!(info.repo, "r");
        assert!(!info.url.contains("user:secret"));
        assert!(!info.url.contains('@'));
    }

    #[test]
    fn ipv6_host_form_is_rejected() {
        assert!(parse_remote_url("ssh://git@[::1]:22/o/r.git").is_none());
    }

    #[test]
    fn empty_host_authority_is_rejected() {
        assert!(parse_remote_url("https:///o/r").is_none());
    }

    #[test]
    fn file_scheme_is_rejected() {
        assert!(parse_remote_url("file:///srv/git/o/r.git").is_none());
    }

    #[test]
    fn malformed_scheme_is_rejected() {
        assert!(parse_remote_url("ht!tp://host.example/o/r").is_none());
        assert!(parse_remote_url("://host.example/o/r").is_none());
    }

    #[test]
    fn rejects_unknown_scheme() {
        assert!(parse_remote_url("file:///etc/passwd/x/y").is_none());
        assert!(parse_remote_url("javascript://evil/o/r").is_none());
        assert!(parse_remote_url("ftp://host.example/o/r").is_none());
    }

    #[test]
    fn rejects_owner_or_repo_with_smuggled_chars() {
        assert!(parse_remote_url("https://github.com/own'er/repo").is_none());
        assert!(parse_remote_url("https://github.com/owner/<script>").is_none());
        assert!(parse_remote_url("https://github.com/foo\u{0007}/bar").is_none());
        assert!(parse_remote_url("https://github.com/foo bar/baz").is_none());
        assert!(parse_remote_url("https://github.com/foo/bar?evil").is_none());
    }

    #[test]
    fn rejects_host_with_leading_dash() {
        assert!(parse_remote_url("https://-evil.com/o/r").is_none());
    }

    #[test]
    fn rejects_host_with_trailing_dash() {
        assert!(parse_remote_url("https://host-/o/r").is_none());
    }

    #[test]
    fn rejects_host_with_leading_dot() {
        assert!(parse_remote_url("https://.com/o/r").is_none());
    }

    #[test]
    fn rejects_host_with_trailing_dot() {
        assert!(parse_remote_url("https://host./o/r").is_none());
    }

    #[test]
    fn rejects_host_with_empty_label() {
        assert!(parse_remote_url("https://foo..bar/o/r").is_none());
        assert!(parse_remote_url("https://../o/r").is_none());
    }

    /// Single-colon values never reach `ALLOWED_SCHEMES`.
    #[test]
    fn rejects_single_colon_scheme_forms() {
        assert_eq!(parse_remote_url("file:/srv/git/o/repo.git"), None);
        assert_eq!(parse_remote_url("javascript:evil/repo"), None);
        assert_eq!(parse_remote_url("ftp:host/o/r"), None);
        assert_eq!(parse_remote_url("mailto:o/r"), None);
        // Single-slash `https:/` typo.
        assert_eq!(parse_remote_url("https:/github.com/o/r"), None);
        // Case-insensitive, and unaffected by a `user@` prefix.
        assert_eq!(parse_remote_url("FILE:/srv/git/o/repo.git"), None);
        assert_eq!(parse_remote_url("git@javascript:evil/repo"), None);
    }

    #[test]
    fn genuine_scp_forms_still_parse_after_scheme_gate() {
        assert_eq!(
            parse_remote_url("git@github.com:o/r.git"),
            Some(info_scheme("ssh", "github.com", "o", "r")),
        );
        assert_eq!(
            parse_remote_url("github.com:o/r.git"),
            Some(info_scheme("ssh", "github.com", "o", "r")),
        );
        // A dotless intranet host is ambiguous with `scheme:path` but real.
        assert_eq!(
            parse_remote_url("git@intranet:o/r.git"),
            Some(info_scheme("ssh", "intranet", "o", "r")),
        );
    }

    #[test]
    fn rejects_host_over_dns_length_limit() {
        // DNS-legal labels, so this pins the total bound, not the per-label one.
        let host_of_len = |total: usize| -> String {
            let label = "a".repeat(MAX_HOST_LABEL_BYTES);
            let tail = total - (MAX_HOST_LABEL_BYTES + 1) * 3;
            format!("{label}.{label}.{label}.{}", "b".repeat(tail))
        };

        let just_under = host_of_len(MAX_HOST_BYTES);
        assert_eq!(just_under.len(), MAX_HOST_BYTES);
        assert!(parse_remote_url(&format!("https://{just_under}/o/r")).is_some());

        let just_over = host_of_len(MAX_HOST_BYTES + 1);
        assert_eq!(just_over.len(), MAX_HOST_BYTES + 1);
        assert!(parse_remote_url(&format!("https://{just_over}/o/r")).is_none());
    }

    #[test]
    fn rejects_host_label_over_dns_limit() {
        let ok = "a".repeat(MAX_HOST_LABEL_BYTES);
        assert!(parse_remote_url(&format!("https://{ok}.com/o/r")).is_some());

        let too_long = "a".repeat(MAX_HOST_LABEL_BYTES + 1);
        assert!(parse_remote_url(&format!("https://{too_long}.com/o/r")).is_none());
    }

    #[test]
    fn rejects_path_segment_over_limit() {
        let ok = "a".repeat(MAX_PATH_SEGMENT_BYTES);
        assert!(parse_remote_url(&format!("https://github.com/{ok}/r")).is_some());
        assert!(parse_remote_url(&format!("https://github.com/o/{ok}")).is_some());

        let too_long = "a".repeat(MAX_PATH_SEGMENT_BYTES + 1);
        assert!(parse_remote_url(&format!("https://github.com/{too_long}/r")).is_none());
        assert!(parse_remote_url(&format!("https://github.com/o/{too_long}")).is_none());
    }

    #[test]
    fn rejects_owner_path_over_segment_and_byte_limits() {
        let ok_depth = vec!["a"; MAX_OWNER_SEGMENTS].join("/");
        assert!(parse_remote_url(&format!("https://gitlab.com/{ok_depth}/repo")).is_some());

        let too_deep = vec!["a"; MAX_OWNER_SEGMENTS + 1].join("/");
        assert!(parse_remote_url(&format!("https://gitlab.com/{too_deep}/repo")).is_none());

        // Few segments, but a total owner path past the byte cap.
        let wide = vec!["a".repeat(200); 6].join("/");
        assert!(wide.len() > MAX_OWNER_BYTES);
        assert!(parse_remote_url(&format!("https://gitlab.com/{wide}/repo")).is_none());
    }

    #[test]
    fn realistic_nested_subgroup_unaffected_by_length_bounds() {
        assert_eq!(
            parse_remote_url("https://gitlab.com/a/b/c/d/repo.git"),
            Some(info("gitlab.com", "a/b/c/d", "repo")),
        );
    }

    #[test]
    fn host_normalises_to_lowercase() {
        let parsed = parse_remote_url("HTTPS://GitHub.COM/o/r").expect("parsed");
        assert_eq!(parsed.host, "github.com");
        assert_eq!(parsed.url, "https://github.com/o/r");
    }

    #[test]
    fn owner_and_repo_case_is_preserved() {
        let parsed = parse_remote_url("https://GitHub.com/OpenBao/OpenBao.git").expect("parsed");
        assert_eq!(parsed.host, "github.com");
        assert_eq!(parsed.owner, "OpenBao");
        assert_eq!(parsed.repo, "OpenBao");
        assert_eq!(parsed.url, "https://github.com/OpenBao/OpenBao");
    }

    #[test]
    fn rejects_invalid_host_charset() {
        // Spaces, slashes, and control chars in the host slot must not slip through.
        assert!(parse_remote_url("https://bad host/o/r").is_none());
        assert!(parse_remote_url("https://bad/host/o/r/extra").is_some()); // sanity: well-formed
        assert!(parse_remote_url("https://b\u{0007}d/o/r").is_none());
    }
}
