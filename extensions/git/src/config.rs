//! Read local `.git` directory metadata without shelling out to `git`.

use std::path::Path;

use ops_core::text::CappedReadError;

// Crate-private so the foreign item gains no second public path.
pub(crate) use ops_hook_common::find_git_dir;

/// A URL that has been scrubbed of `user[:password]@` userinfo.
///
/// Only [`RedactedUrl::redact`] constructs one, so a raw URL cannot reach
/// output without a visible redact call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedUrl(String);

impl RedactedUrl {
    /// Construct from a raw URL by stripping `user[:password]@` userinfo.
    ///
    /// Returns `None` when `raw` contains a character unsafe to display (see
    /// `ops_core::text::is_unsafe_display_char`), since it could repaint a
    /// terminal or spoof the host in output.
    ///
    /// ```
    /// use ops_git::config::RedactedUrl;
    /// let r = RedactedUrl::redact("https://alice:secret@github.com/o/r.git").unwrap();
    /// assert_eq!(r.as_str(), "https://github.com/o/r.git");
    /// // Idempotent: re-redacting an already-clean value is a no-op.
    /// let r2 = RedactedUrl::redact(r.as_str()).unwrap();
    /// assert_eq!(r2.as_str(), r.as_str());
    /// // Control bytes (ANSI escape, raw newline) cause the value to be
    /// // dropped entirely.
    /// assert!(RedactedUrl::redact("https://host/repo\u{1b}[31m\nfake").is_none());
    /// // Unicode RTL override / zero-width / BOM are also rejected.
    /// assert!(RedactedUrl::redact("https://host/\u{202e}fake/repo").is_none());
    /// assert!(RedactedUrl::redact("https://host/\u{200b}repo").is_none());
    /// ```
    #[must_use]
    pub fn redact(raw: &str) -> Option<Self> {
        if ops_core::text::contains_unsafe_display_chars(raw) {
            return None;
        }
        Some(Self(redact_userinfo(raw)))
    }

    /// Returns the redacted URL.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes the newtype, returning the redacted URL as an owned string.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl std::fmt::Display for RedactedUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Hard cap on the `.git/config` read size.
///
/// Bounds memory against a multi-GB file or a symlink to `/dev/zero`.
pub const MAX_GIT_CONFIG_BYTES: u64 = 4 * 1024 * 1024;

/// Hard cap on the `.git/HEAD` read size (a real `HEAD` is ~30 bytes).
pub const MAX_HEAD_BYTES: u64 = 4 * 1024;

/// Read at most `cap` bytes of the git metadata file at `path`.
///
/// `None` when absent (silently), unreadable or oversized (logged). Paths are
/// Debug-formatted so a hostile path cannot forge log records.
/// [`ops_core::text::read_capped_bytes`] refuses symlinks and FIFOs, so a
/// planted pipe cannot hang `open(2)`; `git_dir` must be canonical.
fn read_capped(path: &Path, cap: u64, label: &str) -> Option<Vec<u8>> {
    match ops_core::text::read_capped_bytes(path, cap) {
        Ok(bytes) => Some(bytes),
        Err(CappedReadError::NotFound(_)) => None,
        Err(CappedReadError::Open(e)) => {
            tracing::warn!(
                file = label,
                path = ?path.display(),
                error = %e,
                "failed to open git metadata file; treating it as absent"
            );
            None
        }
        Err(CappedReadError::Read(e)) => {
            tracing::warn!(
                file = label,
                path = ?path.display(),
                error = %e,
                "failed to read git metadata file (within byte cap); treating it as absent"
            );
            None
        }
        // The cap applies to raw bytes: lossy decoding can expand them.
        Err(CappedReadError::TooLarge { cap }) => {
            tracing::warn!(
                file = label,
                path = ?path.display(),
                cap,
                "git metadata file exceeds byte cap; refusing to parse and treating it as absent"
            );
            None
        }
        Err(e) => {
            tracing::warn!(
                file = label,
                path = ?path.display(),
                error = %e,
                "failed to read git metadata file; treating it as absent"
            );
            None
        }
    }
}

/// Read the URL of the `origin` remote from `<git_dir>/config`.
///
/// Capped at [`MAX_GIT_CONFIG_BYTES`] and decoded lossily, so a stray non-UTF-8
/// byte does not prevent remote detection.
#[must_use]
pub fn read_origin_url(git_dir: &Path) -> Option<RedactedUrl> {
    let path = git_dir.join("config");
    let bytes = read_capped(&path, MAX_GIT_CONFIG_BYTES, ".git/config")?;
    let content = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(err) => {
            tracing::debug!(
                path = ?path.display(),
                "git-config: non-UTF-8 bytes detected; decoding lossily so remote detection survives"
            );
            String::from_utf8_lossy(err.as_bytes()).into_owned()
        }
    };
    parse_origin_url_inner(&content, Some(&path))
}

/// Parse a git-config body and return the `[remote "origin"]` url.
///
/// A minimal line scanner, not a conformant parser: no `insteadOf` rewrites,
/// continuation lines, `include.path`, or key on a header line
/// (`[remote "origin"] url = …`). Like `git config --get`, the last `url`
/// wins, keys match case-insensitively, and inline comments are stripped
/// from unquoted values.
#[must_use]
pub fn read_origin_url_from(content: &str) -> Option<RedactedUrl> {
    parse_origin_url_inner(content, None)
}

fn parse_origin_url_inner(content: &str, path: Option<&Path>) -> Option<RedactedUrl> {
    let mut in_origin = false;
    let mut origin_seen = false;
    let mut last: Option<RedactedUrl> = None;
    let mut rejected_count: usize = 0;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') {
            // `[remote "origin"] # primary` is a valid header; strip the comment
            // before `parse_section_header` demands a trailing `]`.
            in_origin = is_origin_header(strip_header_comment(trimmed));
            if in_origin {
                origin_seen = true;
            }
            continue;
        }
        if in_origin && let Some(value) = strip_url_key(trimmed) {
            match RedactedUrl::redact(value.as_ref()) {
                Some(r) => last = Some(r),
                None => {
                    // Unsafe codepoint: dropped. One increment per line of `content`;
                    // cannot saturate a `usize`.
                    rejected_count = rejected_count.saturating_add(1);
                }
            }
        }
    }
    // Last-wins can mask a rejected trailing line behind an earlier valid
    // value, so report the count.
    if rejected_count > 0 {
        tracing::warn!(
            path = ?path,
            rejected = rejected_count,
            "dropped origin url= line(s) containing a control or Unicode formatting codepoint"
        );
    }
    // Section present but no usable url= line: leave a breadcrumb.
    if origin_seen && last.is_none() {
        tracing::debug!(
            section = "remote \"origin\"",
            "git-config: origin section present but no extractable url= line"
        );
    }
    last
}

/// Strip a `user[:password]@` segment from a URL-like value.
///
/// Handles scheme-form and scp-form (`@` before the first `/`).
pub(crate) fn redact_userinfo(value: &str) -> String {
    if let Some((scheme, after)) = value.split_once("://") {
        let (authority, rest) = match after.split_once('/') {
            Some((a, r)) => (a, Some(r)),
            None => (after, None),
        };
        let host = authority.rsplit('@').next().unwrap_or(authority);
        return rest
            .map_or_else(|| format!("{scheme}://{host}"), |r| format!("{scheme}://{host}/{r}"));
    }
    // scp-style: past the first `/` an `@` belongs to the path, not userinfo.
    let (head, rest) = match value.split_once('/') {
        Some((h, r)) => (h, Some(r)),
        None => (value, None),
    };
    if let Some((_userinfo, host)) = head.rsplit_once('@') {
        return rest.map_or_else(|| host.to_string(), |r| format!("{host}/{r}"));
    }
    value.to_string()
}

fn strip_url_key(line: &str) -> Option<std::borrow::Cow<'_, str>> {
    let (key, value) = line.split_once('=')?;
    if !key.trim().eq_ignore_ascii_case("url") {
        return None;
    }
    let value = value.trim_start();
    // Quoted form; any malformed quoted value collapses to None.
    if let Some(body) = value.strip_prefix('"') {
        let (decoded, _rest) = decode_quoted_body(body).ok()?;
        return Some(std::borrow::Cow::Owned(decoded));
    }
    // Unquoted form: drop trailing inline comments, as `git config --get` does.
    let uncommented = value.split_once(['#', ';']).map_or(value, |(before, _comment)| before);
    Some(std::borrow::Cow::Borrowed(uncommented.trim()))
}

/// Drop a trailing `#` / `;` comment from a section header line, leaving
/// quoted subsections such as `[remote "a;b"]` intact.
fn strip_header_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, b) in line.bytes().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        match b {
            b'\\' if in_quotes => escaped = true,
            b'"' => in_quotes = !in_quotes,
            b'#' | b';' if !in_quotes => {
                // ASCII `i` is a char boundary; `get` avoids clippy::string_slice.
                return line.get(..i).unwrap_or(line).trim_end();
            }
            _ => {}
        }
    }
    line
}

fn is_origin_header(line: &str) -> bool {
    match parse_section_header(line) {
        Ok((section, subsection)) => {
            // Section names are case-insensitive in git; subsection names are not.
            section.eq_ignore_ascii_case("remote") && subsection.as_deref() == Some("origin")
        }
        Err(reason) => {
            // Log why a `remote.*`-looking header was dropped.
            if line.trim_start_matches('[').starts_with(|c: char| c.eq_ignore_ascii_case(&'r')) {
                // Debug-format: the raw header never went through redaction, so ANSI
                // escapes would otherwise reach the terminal.
                tracing::debug!(
                    line = ?line,
                    reason = ?reason,
                    "git-config: rejected section header that looks like remote.*"
                );
            }
            false
        }
    }
}

/// Typed reason for a [`parse_section_header`] reject.
#[derive(Debug)]
enum SectionHeaderError {
    NotASectionHeader,
    UnbalancedQuotes,
    UnknownEscape,
    UnterminatedEscape,
}

/// Typed reason for [`decode_quoted_body`] failures.
#[derive(Debug)]
enum QuotedBodyError {
    Unterminated,
    UnknownEscape,
    UnterminatedEscape,
}

/// Shared decoder for git-config quoted-string bodies (`\\` and `\"` escapes).
///
/// Input starts after the opening `"`; returns the decoded body and the
/// remainder after the closing quote.
fn decode_quoted_body(body: &str) -> Result<(String, &str), QuotedBodyError> {
    let mut decoded = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let rest = chars.as_str();
                return Ok((decoded, rest));
            }
            '\\' => match chars.next() {
                Some('\\') => decoded.push('\\'),
                Some('"') => decoded.push('"'),
                Some(_) => return Err(QuotedBodyError::UnknownEscape),
                None => return Err(QuotedBodyError::UnterminatedEscape),
            },
            other => decoded.push(other),
        }
    }
    Err(QuotedBodyError::Unterminated)
}

/// Parse a git-config section header `[section "subsection"]` into its parts,
/// rejecting the bare-word form git does not honour.
fn parse_section_header(line: &str) -> Result<(&str, Option<String>), SectionHeaderError> {
    let inner = line
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or(SectionHeaderError::NotASectionHeader)?
        .trim();
    let (section, rest) = match inner.split_once(char::is_whitespace) {
        Some((s, r)) => (s, r.trim()),
        None => return Ok((inner, None)),
    };
    let body = rest.strip_prefix('"').ok_or(SectionHeaderError::UnbalancedQuotes)?;
    // Trailing content after the closing `"` is malformed.
    let (decoded, rest) = decode_quoted_body(body).map_err(|e| match e {
        QuotedBodyError::Unterminated => SectionHeaderError::UnbalancedQuotes,
        QuotedBodyError::UnknownEscape => SectionHeaderError::UnknownEscape,
        QuotedBodyError::UnterminatedEscape => SectionHeaderError::UnterminatedEscape,
    })?;
    if !rest.is_empty() {
        return Err(SectionHeaderError::UnbalancedQuotes);
    }
    Ok((section, Some(decoded)))
}

/// Read the current branch from `<git_dir>/HEAD`. Returns `None` on detached HEAD.
///
/// Capped at [`MAX_HEAD_BYTES`]. The ref is held to the same display-safety
/// policy as [`RedactedUrl::redact`] and rejects dot-only path segments; a
/// rejected ref yields `None` and one warning.
#[must_use]
pub fn read_head_branch(git_dir: &Path) -> Option<String> {
    let head_path = git_dir.join("HEAD");
    let bytes = read_capped(&head_path, MAX_HEAD_BYTES, ".git/HEAD")?;
    let Ok(content) = String::from_utf8(bytes) else {
        // No lossy form of a non-UTF-8 refname is worth surfacing.
        tracing::warn!(
            path = ?head_path.display(),
            ".git/HEAD is not valid UTF-8; reporting branch as None"
        );
        return None;
    };
    let trimmed = content.trim();
    let rest = trimmed.strip_prefix("ref:")?.trim();
    let branch = rest.strip_prefix("refs/heads/")?;
    if branch.is_empty() {
        return None;
    }
    if ops_core::text::contains_unsafe_display_chars(branch) {
        tracing::warn!(
            path = ?head_path.display(),
            ".git/HEAD ref contains a control or Unicode formatting codepoint; reporting branch as None"
        );
        return None;
    }
    if branch.split('/').any(|seg| !seg.is_empty() && seg.bytes().all(|b| b == b'.')) {
        tracing::warn!(
            path = ?head_path.display(),
            ".git/HEAD ref contains a dot-only path segment; reporting branch as None"
        );
        return None;
    }
    Some(branch.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `MAX_GIT_CONFIG_BYTES` as a `usize`, for sizing test payloads.
    fn cap_bytes_as_usize() -> usize {
        usize::try_from(MAX_GIT_CONFIG_BYTES).unwrap_or(usize::MAX)
    }

    #[test]
    fn origin_url_https() {
        let cfg = "\
[core]
\trepositoryformatversion = 0
[remote \"origin\"]
\turl = https://github.com/openbao/openbao.git
\tfetch = +refs/heads/*:refs/remotes/origin/*
";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/openbao/openbao.git".to_string())
        );
    }

    #[test]
    fn origin_url_ssh() {
        let cfg = "\
[remote \"origin\"]
\turl = git@github.com:openbao/openbao.git
";
        // The conventional `git@` is redacted as userinfo too.
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("github.com:openbao/openbao.git".to_string())
        );
    }

    #[test]
    fn scp_style_credentials_are_redacted() {
        let cfg = "[remote \"origin\"]\n\turl = user:tok@host:weird/garbage\n";
        let url = read_origin_url_from(cfg).map(RedactedUrl::into_string).expect("origin url");
        assert!(!url.contains("user:tok"), "leaked credentials: {url}");
        assert!(!url.contains('@'), "retained userinfo: {url}");
        assert_eq!(url, "host:weird/garbage");
    }

    #[test]
    fn parse_section_header_unknown_escape_returns_typed_error() {
        let line = r#"[remote "ori\nin"]"#;
        let err = parse_section_header(line).unwrap_err();
        assert!(
            matches!(err, SectionHeaderError::UnknownEscape),
            "expected UnknownEscape, got: {err:?}"
        );
    }

    #[test]
    fn parse_section_header_unbalanced_quotes_returns_typed_error() {
        let line = r#"[remote "origin]"#;
        let err = parse_section_header(line).unwrap_err();
        assert!(
            matches!(err, SectionHeaderError::UnbalancedQuotes),
            "expected UnbalancedQuotes, got: {err:?}"
        );
    }

    #[test]
    fn parse_section_header_well_formed_round_trips() {
        let (section, sub) = parse_section_header(r#"[remote "origin"]"#).unwrap();
        assert_eq!(section, "remote");
        assert_eq!(sub.as_deref(), Some("origin"));
    }

    /// A genuinely missing origin section stays silent; this one leaves a breadcrumb.
    #[test]
    fn origin_section_present_but_no_url_returns_none() {
        let cfg = "[remote \"origin\"]\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n";
        assert!(read_origin_url_from(cfg).is_none());
    }

    #[test]
    fn origin_section_skipped_when_other_remote() {
        let cfg = "\
[remote \"upstream\"]
\turl = https://example.com/other/repo.git
[remote \"origin\"]
\turl = https://github.com/real/repo.git
";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/real/repo.git".to_string())
        );
    }

    #[test]
    fn origin_section_header_is_case_insensitive() {
        let cfg = "\
[REMOTE \"origin\"]
\turl = https://github.com/upper/repo.git
";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/upper/repo.git".to_string())
        );

        let cfg_mixed = "\
[Remote \"origin\"]
\turl = https://github.com/mixed/repo.git
";
        assert_eq!(
            read_origin_url_from(cfg_mixed).map(RedactedUrl::into_string),
            Some("https://github.com/mixed/repo.git".to_string())
        );
    }

    #[test]
    fn unquoted_origin_subsection_is_not_treated_as_origin() {
        // Malformed per git-config(1); git itself ignores it.
        let cfg = "[remote origin]\n\turl = https://github.com/bare/repo.git\n";
        assert!(read_origin_url_from(cfg).map(RedactedUrl::into_string).is_none());
    }

    #[test]
    fn escaped_subsection_is_not_treated_as_origin() {
        // `[remote "or\"igin"]` decodes to subsection `or"igin`, not `origin`.
        let cfg = "[remote \"or\\\"igin\"]\n\turl = https://github.com/escaped/repo.git\n";
        assert!(read_origin_url_from(cfg).map(RedactedUrl::into_string).is_none());
    }

    #[test]
    fn whitespace_inside_origin_quotes_is_not_origin() {
        let cfg = "[remote \" origin \"]\n\turl = https://github.com/spaced/repo.git\n";
        assert!(read_origin_url_from(cfg).map(RedactedUrl::into_string).is_none());
    }

    #[test]
    fn read_origin_url_warns_on_control_byte_drop_keeping_prior_valid() {
        let cfg = "\
[remote \"origin\"]
\turl = https://github.com/real/repo.git
\turl = https://example.com/\u{001b}[31mrogue\u{001b}[0m
";
        // The shared harness pins a global dispatcher; capturing without
        // that pin is flaky under parallel test load.
        let (logged, url) = ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
            read_origin_url_from(cfg).map(RedactedUrl::into_string)
        });
        assert_eq!(
            url,
            Some("https://github.com/real/repo.git".to_string()),
            "must fall back to the earlier valid url= line"
        );

        assert!(
            logged.contains("WARN") && logged.contains("dropped origin url= line"),
            "expected one warn-level rejected-url event; got: {logged}"
        );
        assert!(
            logged.contains("rejected=1"),
            "warn must include rejected-line count; got: {logged}"
        );
    }

    /// A quoted value keeps its `;`.
    #[test]
    fn origin_url_quoted_value_with_semicolon_round_trips() {
        let cfg = "\
[remote \"origin\"]
\turl = \"https://example.com/path;tag=v1\"
";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://example.com/path;tag=v1".to_string())
        );
    }

    #[test]
    fn origin_url_quoted_value_with_escapes() {
        let cfg = "\
[remote \"origin\"]
\turl = \"https://example.com/q\\\"path\"
";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://example.com/q\"path".to_string())
        );

        let cfg_unbalanced = "\
[remote \"origin\"]
\turl = \"https://example.com/path
";
        assert!(read_origin_url_from(cfg_unbalanced).is_none());
    }

    #[test]
    fn no_origin_section_returns_none() {
        let cfg = "\
[remote \"upstream\"]
\turl = https://example.com/other/repo.git
";
        assert!(read_origin_url_from(cfg).map(RedactedUrl::into_string).is_none());
    }

    #[test]
    fn read_origin_url_reads_file() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(
            git_dir.join("config"),
            "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
        )
        .unwrap();
        assert_eq!(
            read_origin_url(&git_dir).map(RedactedUrl::into_string),
            Some("https://github.com/o/r.git".to_string())
        );
    }

    #[test]
    fn read_origin_url_survives_non_utf8_byte_in_unrelated_section() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend_from_slice(b"[user]\n\temail = bad-\xff-byte@example.com\n");
        bytes.extend_from_slice(b"[remote \"origin\"]\n\turl = https://github.com/o/r.git\n");
        std::fs::write(git_dir.join("config"), &bytes).unwrap();

        assert_eq!(
            read_origin_url(&git_dir).map(RedactedUrl::into_string),
            Some("https://github.com/o/r.git".to_string()),
            "the well-formed url= line must survive a non-UTF-8 byte elsewhere"
        );
    }

    /// The cap is checked on raw bytes, before lossy decoding inflates them.
    #[test]
    fn read_origin_url_survives_in_cap_non_utf8_near_boundary() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        // Within the cap raw, but past it once each `\xff` expands to U+FFFD.
        let header = b"[remote \"origin\"]\n\turl = https://github.com/o/r.git\n[user]\n\temail = ";
        let trailer = b"@example.com\n";
        let raw_target = cap_bytes_as_usize() - header.len() - trailer.len() - 16;
        let invalid_block = vec![0xffu8; raw_target / 2];
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend_from_slice(header);
        bytes.extend_from_slice(&invalid_block);
        bytes.extend_from_slice(trailer);
        assert!(
            u64::try_from(bytes.len()).unwrap_or(u64::MAX) <= MAX_GIT_CONFIG_BYTES,
            "test payload must be within the byte cap"
        );
        std::fs::write(git_dir.join("config"), &bytes).unwrap();

        assert_eq!(
            read_origin_url(&git_dir).map(RedactedUrl::into_string),
            Some("https://github.com/o/r.git".to_string()),
            "in-cap config with non-UTF-8 bytes must still surface the origin URL"
        );
    }

    #[test]
    fn read_origin_url_bails_on_oversized_config() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        let header = "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n";
        let pad_size = cap_bytes_as_usize().saturating_sub(header.len()).saturating_add(64);
        let mut body = String::with_capacity(header.len() + pad_size);
        body.push_str(header);
        // Comment padding, so the URL would still match if the cap were not enforced.
        body.push_str(&"# pad\n".repeat(pad_size / 6));
        std::fs::write(git_dir.join("config"), body.as_bytes()).unwrap();
        assert!(
            read_origin_url(&git_dir).is_none(),
            "oversized .git/config must not yield an origin URL"
        );
    }

    #[test]
    fn redact_rejects_control_bytes() {
        assert!(RedactedUrl::redact("https://host/repo\u{1b}[31m\nfake").is_none());
        assert!(RedactedUrl::redact("https://host/repo\nfake").is_none());
        assert!(RedactedUrl::redact("https://host/repo\u{0}fake").is_none());
        assert!(RedactedUrl::redact("https://host/repo\u{7f}fake").is_none());
        assert_eq!(
            RedactedUrl::redact("https://host/repo.git").map(RedactedUrl::into_string).as_deref(),
            Some("https://host/repo.git")
        );
    }

    #[test]
    fn redact_rejects_unicode_format_and_separator_codepoints() {
        for raw in [
            "https://host/\u{202e}fake/repo",
            "https://host\u{202d}/repo",
            "https://github.com/\u{2066}attacker\u{2069}/repo",
            "https://host/\u{200b}repo",
            "https://host/\u{200c}repo",
            "https://host/\u{200d}repo",
            "https://host/\u{2060}repo",
            "https://host/\u{feff}repo",
            "https://host/\u{2028}fake",
            "https://host/\u{2029}fake",
        ] {
            assert!(RedactedUrl::redact(raw).is_none(), "expected rejection for {raw:?}");
        }
        // Unrelated multibyte text still round-trips.
        assert_eq!(
            RedactedUrl::redact("https://例子.test/repo").map(RedactedUrl::into_string).as_deref(),
            Some("https://例子.test/repo")
        );
    }

    #[test]
    fn origin_url_with_control_bytes_is_dropped() {
        let cfg = "[remote \"origin\"]\n\turl = https://host/repo\u{1b}[31m fake\n";
        assert!(read_origin_url_from(cfg).is_none());
    }

    #[test]
    fn embedded_credentials_are_redacted() {
        let cfg = "[remote \"origin\"]\n\turl = https://user:token@github.com/o/r.git\n";
        let url = read_origin_url_from(cfg).map(RedactedUrl::into_string).expect("origin url");
        assert!(!url.contains("user:token"), "leaked credentials: {url}");
        assert!(!url.contains('@'), "retained userinfo: {url}");
        assert_eq!(url, "https://github.com/o/r.git");
    }

    #[test]
    fn url_key_is_case_insensitive() {
        let cfg = "[remote \"origin\"]\n\tURL = https://github.com/o/r.git\n";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/o/r.git".to_string())
        );
    }

    #[test]
    fn origin_url_returns_last_value_when_set_twice() {
        let cfg = "\
[remote \"origin\"]
\turl = https://github.com/old/repo.git
\turl = https://github.com/new/repo.git
";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/new/repo.git".to_string())
        );
    }

    /// Last-wins holds across sections too, as in git-config(1).
    #[test]
    fn origin_url_returns_last_value_across_sections() {
        let cfg = "\
[remote \"origin\"]
\turl = https://github.com/first/repo.git
[core]
\trepositoryformatversion = 0
[remote \"origin\"]
\turl = https://github.com/second/repo.git
";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/second/repo.git".to_string())
        );
    }

    #[test]
    fn inline_trailing_comment_is_stripped() {
        let cfg = "[remote \"origin\"]\n\turl = https://x.example/r.git ; comment\n";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://x.example/r.git".to_string())
        );

        let hash_cfg = "[remote \"origin\"]\n\turl = https://x.example/r.git # other comment\n";
        assert_eq!(
            read_origin_url_from(hash_cfg).map(RedactedUrl::into_string),
            Some("https://x.example/r.git".to_string())
        );
    }

    #[test]
    fn comment_lines_are_skipped() {
        let cfg = "[remote \"origin\"]\n# url = https://commented.example/x.git\n\turl = https://real.example/y.git\n";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://real.example/y.git".to_string())
        );
    }

    #[test]
    fn head_branch_from_ref() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(read_head_branch(&git_dir), Some("main".to_string()));
    }

    #[test]
    fn head_branch_with_slashes() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/feature/foo\n").unwrap();
        assert_eq!(read_head_branch(&git_dir), Some("feature/foo".to_string()));
    }

    #[test]
    fn head_detached_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        assert!(read_head_branch(&git_dir).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn read_origin_url_unreadable_config_returns_none() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        let config = git_dir.join("config");
        std::fs::write(&config, "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n")
            .unwrap();
        let mut perms = std::fs::metadata(&config).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&config, perms).unwrap();

        let result = read_origin_url(&git_dir).map(RedactedUrl::into_string);
        assert!(result.is_none(), "unreadable config should return None");

        // Restore so tempdir cleanup works.
        let mut restore = std::fs::metadata(&config).unwrap().permissions();
        restore.set_mode(0o644);
        std::fs::set_permissions(&config, restore).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn read_head_branch_returns_none_on_unreadable_head() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        let head = git_dir.join("HEAD");
        std::fs::write(&head, "ref: refs/heads/main\n").unwrap();
        let mut perms = std::fs::metadata(&head).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&head, perms).unwrap();

        let result = read_head_branch(&git_dir);
        assert!(result.is_none(), "unreadable HEAD should return None");

        // Restore so tempdir cleanup works.
        let mut restore = std::fs::metadata(&head).unwrap().permissions();
        restore.set_mode(0o644);
        std::fs::set_permissions(&head, restore).unwrap();
    }

    #[test]
    fn read_origin_url_path_debug_escapes_control_characters() {
        let p = std::path::Path::new("/tmp/dir\n\u{1b}[31m/.git/config");
        let rendered = format!("{:?}", p.display());
        assert!(!rendered.contains('\n'));
        assert!(!rendered.contains('\u{1b}'));
        assert!(rendered.contains("\\n"));
    }

    /// The raw section-header line never passes through `RedactedUrl::redact`.
    #[test]
    fn rejected_section_header_line_debug_escapes_control_characters() {
        let line = "[remote \u{1b}[31m\rorigin\"]";
        let rendered = format!("{line:?}");
        assert!(!rendered.contains('\u{1b}'));
        assert!(!rendered.contains('\r'));
        assert!(rendered.contains("\\r"));
        assert!(rendered.contains("\\u{1b}"));
    }

    #[test]
    fn read_head_branch_path_debug_escapes_control_characters() {
        let p = std::path::Path::new("/tmp/dir\n\u{1b}[31m/.git/HEAD");
        let rendered = format!("{:?}", p.display());
        assert!(!rendered.contains('\n'));
        assert!(!rendered.contains('\u{1b}'));
        assert!(rendered.contains("\\n"));
    }

    /// No `tracing` call in this crate may Display-format a path or a raw config line.
    #[test]
    fn no_tracing_call_display_formats_a_path_or_config_line() {
        for name in ["config.rs", "provider.rs", "remote.rs", "lib.rs"] {
            let src = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name),
            )
            .expect("read source");
            for (n, line) in src.lines().enumerate() {
                let trimmed = line.trim();
                assert!(
                    !(trimmed.starts_with("path = %")
                        || trimmed.starts_with("line = %")
                        || trimmed == "line,"),
                    "{name}:{}: Display-formatted path / raw config line in a tracing call",
                    n + 1
                );
            }
        }
    }

    fn write_head(contents: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().canonicalize().unwrap().join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        std::fs::write(git_dir.join("HEAD"), contents).unwrap();
        (dir, git_dir)
    }

    #[test]
    fn head_branch_with_ansi_escape_is_rejected() {
        let (_d, git_dir) = write_head("ref: refs/heads/main\u{1b}[2J\u{1b}[31mFAKE\n");
        assert_eq!(read_head_branch(&git_dir), None);
    }

    #[test]
    fn head_branch_with_bidi_override_is_rejected() {
        let (_d, git_dir) = write_head("ref: refs/heads/ma\u{202e}in\n");
        assert_eq!(read_head_branch(&git_dir), None);
    }

    /// `trim` leaves an interior CR in place.
    #[test]
    fn head_branch_with_interior_carriage_return_is_rejected() {
        let (_d, git_dir) = write_head("ref: refs/heads/main\rfake\n");
        assert_eq!(read_head_branch(&git_dir), None);
    }

    #[test]
    fn head_branch_with_dot_only_segment_is_rejected() {
        let (_d, git_dir) = write_head("ref: refs/heads/../../../etc\n");
        assert_eq!(read_head_branch(&git_dir), None);
        let (_d2, git_dir2) = write_head("ref: refs/heads/feature/./foo\n");
        assert_eq!(read_head_branch(&git_dir2), None);
    }

    #[test]
    fn head_branch_normal_names_still_round_trip() {
        let (_d, git_dir) = write_head("ref: refs/heads/feature/foo\n");
        assert_eq!(read_head_branch(&git_dir), Some("feature/foo".to_string()));
        let (_d2, git_dir2) = write_head("ref: refs/heads/release-1.2.3\n");
        assert_eq!(read_head_branch(&git_dir2), Some("release-1.2.3".to_string()));
    }

    #[test]
    fn head_branch_over_byte_cap_is_rejected() {
        let cap = usize::try_from(MAX_HEAD_BYTES).unwrap_or(usize::MAX);
        let prefix = "ref: refs/heads/";
        let oversized = format!("{prefix}{}", "a".repeat(cap + 1 - prefix.len()));
        assert_eq!(oversized.len(), cap + 1);
        let (_d, git_dir) = write_head(&oversized);
        assert_eq!(read_head_branch(&git_dir), None);
    }

    #[test]
    fn head_branch_exactly_at_byte_cap_is_accepted() {
        let cap = usize::try_from(MAX_HEAD_BYTES).unwrap_or(usize::MAX);
        let prefix = "ref: refs/heads/";
        let name = "a".repeat(cap - prefix.len());
        let at_cap = format!("{prefix}{name}");
        assert_eq!(at_cap.len(), cap);
        let (_d, git_dir) = write_head(&at_cap);
        assert_eq!(read_head_branch(&git_dir), Some(name));
    }

    /// Git starts a comment at an unquoted `#` / `;` anywhere on the line.
    #[test]
    fn section_header_with_trailing_hash_comment_is_recognised() {
        let cfg = "[remote \"origin\"] # primary\n\turl = https://github.com/o/r.git\n";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/o/r.git".to_string())
        );
    }

    #[test]
    fn section_header_with_trailing_semicolon_comment_is_recognised() {
        let cfg = "[remote \"origin\"] ; upstream mirror\n\turl = https://github.com/o/r.git\n";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/o/r.git".to_string())
        );
    }

    #[test]
    fn quoted_subsection_containing_comment_chars_survives() {
        let cfg = "[remote \"a;b\"]\n\turl = https://github.com/o/wrong.git\n\
                   [remote \"origin\"]\n\turl = https://github.com/o/r.git\n";
        assert_eq!(
            read_origin_url_from(cfg).map(RedactedUrl::into_string),
            Some("https://github.com/o/r.git".to_string())
        );
        assert_eq!(strip_header_comment("[remote \"a;b\"]"), "[remote \"a;b\"]");
        assert_eq!(strip_header_comment("[remote \"a#b\"]"), "[remote \"a#b\"]");
        assert!(!is_origin_header("[remote \"a;b\"]"));
    }

    #[test]
    fn quoted_origin_subsection_with_trailing_comment() {
        assert_eq!(strip_header_comment("[remote \"origin\"] ; note"), "[remote \"origin\"]");
        assert!(is_origin_header(strip_header_comment("[remote \"origin\"] ; note")));
    }

    /// Pins the documented header-line key limitation.
    #[test]
    fn header_line_key_form_remains_unsupported() {
        let cfg = "[remote \"origin\"] url = https://github.com/o/r.git\n";
        assert_eq!(read_origin_url_from(cfg), None);
    }

    /// What a hostile checkout can plant at a git metadata path.
    #[cfg(unix)]
    #[derive(Clone, Copy, Debug)]
    enum Planted {
        Fifo,
        Symlink,
    }

    /// Build a repository whose `.git/<name>` is a planted FIFO or a symlink,
    /// with the other metadata file well formed.
    #[cfg(unix)]
    fn plant_git_metadata(name: &str, planted: Planted) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let git_dir = root.join(".git");
        std::fs::create_dir(&git_dir).unwrap();
        let good_head = "ref: refs/heads/main\n";
        let good_config = "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n";
        for (file, body) in [("HEAD", good_head), ("config", good_config)] {
            let path = git_dir.join(file);
            if file != name {
                std::fs::write(&path, body).unwrap();
                continue;
            }
            match planted {
                Planted::Fifo => {
                    let status = ops_core::subprocess::status_locked(
                        std::process::Command::new("mkfifo").arg(&path),
                    )
                    .expect("run mkfifo");
                    assert!(status.success(), "mkfifo failed");
                }
                Planted::Symlink => {
                    let target = root.join(format!("outside-{file}"));
                    std::fs::write(&target, body).unwrap();
                    std::os::unix::fs::symlink(&target, &path).unwrap();
                }
            }
        }
        (dir, root)
    }

    /// Fails instead of hanging if the open blocks.
    #[cfg(unix)]
    fn collect_with_timeout(root: std::path::PathBuf) -> (String, crate::provider::GitInfo) {
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::spawn(move || {
            let captured = ops_core::test_utils::capture_tracing(tracing::Level::WARN, || {
                crate::provider::GitInfo::collect(&root)
            });
            let _ = tx.send(captured);
        });
        let captured = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("GitInfo::collect blocked on planted git metadata instead of refusing it");
        handle.join().unwrap();
        captured
    }

    #[cfg(unix)]
    #[test]
    fn planted_head_is_refused_promptly() {
        for planted in [Planted::Fifo, Planted::Symlink] {
            let (_guard, root) = plant_git_metadata("HEAD", planted);
            let (logged, info) = collect_with_timeout(root);
            assert_eq!(info.branch, None, "{planted:?} HEAD must not yield a branch");
            assert_eq!(info.repo.as_deref(), Some("r"), "{planted:?} HEAD must not affect config");
            assert_eq!(
                logged.matches("failed to open git metadata file").count(),
                1,
                "{planted:?} HEAD must log exactly one open warn; got: {logged}"
            );
            assert!(logged.contains(".git/HEAD"), "warn must name the file; got: {logged}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn planted_config_is_refused_promptly() {
        for planted in [Planted::Fifo, Planted::Symlink] {
            let (_guard, root) = plant_git_metadata("config", planted);
            let (logged, info) = collect_with_timeout(root);
            assert_eq!(info.remote_url, None, "{planted:?} config must not yield a remote");
            assert_eq!(info.host, None);
            assert_eq!(info.owner, None);
            assert_eq!(info.repo, None);
            assert_eq!(
                info.branch.as_deref(),
                Some("main"),
                "{planted:?} config must not affect HEAD"
            );
            assert_eq!(
                logged.matches("failed to open git metadata file").count(),
                1,
                "{planted:?} config must log exactly one open warn; got: {logged}"
            );
            assert!(logged.contains(".git/config"), "warn must name the file; got: {logged}");
        }
    }
}
