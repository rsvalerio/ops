//! Secret-pattern heuristics used to warn when sensitive values appear in
//! command env definitions, and to redact values in dry-run output.
//!
//! Conservative by design: false positives on build-config identifiers like
//! `version_1_2_3` would train operators to ignore the warning.

/// Patterns that both warn and redact in dry-run output.
const SENSITIVE_REDACTION_PATTERNS: &[&str] =
    &["password", "secret", "token", "api_key", "apikey", "private", "credential", "auth"];

/// Warn-only patterns, common in non-secret contexts (`AWS_ACCESS_KEY_ID`, UI `SESSION_*`).
const WARN_ONLY_PATTERNS: &[&str] = &["access_key", "session"];

fn warn_patterns() -> impl Iterator<Item = &'static &'static str> {
    SENSITIVE_REDACTION_PATTERNS.iter().chain(WARN_ONLY_PATTERNS.iter())
}

/// Warn if environment variable key or value looks sensitive.
pub fn warn_if_sensitive_env(key: &str, value: &str) {
    let key_bytes = key.as_bytes();
    for pattern in warn_patterns() {
        if ascii_contains_ignore_case(key_bytes, pattern.as_bytes()) {
            // Debug-format the config-supplied key so embedded newlines or ANSI
            // escapes cannot forge log records or repaint the terminal.
            tracing::warn!(
                key = ?key,
                "SEC-002: env variable name suggests sensitive data; use OS environment instead of config"
            );
            return;
        }
    }

    if looks_like_secret_value(value) {
        // Only the value's length is logged, never its content.
        tracing::warn!(
            key = ?key,
            value_len = value.len(),
            "SEC-002: env variable value looks like a secret (long random-looking string); use OS environment instead of config"
        );
    }
}

/// Check if an env key looks sensitive; dry-run redacts such values.
#[must_use]
pub fn is_sensitive_env_key(key: &str) -> bool {
    let key_bytes = key.as_bytes();
    SENSITIVE_REDACTION_PATTERNS.iter().any(|p| ascii_contains_ignore_case(key_bytes, p.as_bytes()))
}

/// Allocation-free ASCII case-insensitive substring search.
///
/// Patterns are ASCII; non-ASCII haystack bytes simply fail to match.
fn ascii_contains_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window.iter().zip(needle).all(|(h, n)| h.eq_ignore_ascii_case(n)))
}

/// Upper bound on bytes scanned by [`looks_like_secret_value`].
///
/// Every spawn scans every env value, so a multi-MB value must not cost O(n);
/// 4 KiB covers every credential format of interest.
const SECRET_SCAN_LIMIT: usize = 4096;

/// Check if a value looks like it might be a secret.
///
/// Scans at most `SECRET_SCAN_LIMIT` bytes so a huge env value stays cheap per spawn.
#[must_use]
pub fn looks_like_secret_value(value: &str) -> bool {
    if value.len() < 20 {
        return false;
    }

    let scan = bounded_prefix(value, SECRET_SCAN_LIMIT);

    // Length-pinned detectors check the full value, since truncation would change
    // their answer; the others are prefix-friendly.
    has_high_entropy(scan)
        || looks_like_jwt(scan)
        || looks_like_aws_key(value)
        || looks_like_uuid(value)
}

/// Longest prefix of `value` within `limit` bytes, rounded down to a char boundary.
fn bounded_prefix(value: &str, limit: usize) -> &str {
    if value.len() <= limit {
        return value;
    }
    let mut end = limit;
    while end > 0 && !value.is_char_boundary(end) {
        // Guarded by `end > 0`, so this is exactly `-= 1`.
        end = end.saturating_sub(1);
    }
    // Always `Some` (0 is a boundary); degrade to empty rather than panic.
    value.get(..end).unwrap_or("")
}

/// High-entropy thresholds: real words rarely clear all four, which keeps false
/// positives low on identifiers like `version_1_2_3`.
const HIGH_ENTROPY_MIN_ALPHANUMERIC: usize = 15;
const HIGH_ENTROPY_MIN_DIGITS: usize = 3;
const HIGH_ENTROPY_MIN_LOWERCASE: usize = 3;
const HIGH_ENTROPY_MIN_UPPERCASE: usize = 3;

pub fn has_high_entropy(value: &str) -> bool {
    // Typed `usize` so the `saturating_add` calls resolve.
    let (mut alphanumeric, mut digits, mut lowercase, mut uppercase) =
        (0usize, 0usize, 0usize, 0usize);
    // Counts are bounded by `value.len()`, so `saturating_add` is exactly `+= 1`.
    for c in value.chars() {
        if c.is_ascii_digit() {
            digits = digits.saturating_add(1);
            alphanumeric = alphanumeric.saturating_add(1);
        } else if c.is_ascii_lowercase() {
            lowercase = lowercase.saturating_add(1);
            alphanumeric = alphanumeric.saturating_add(1);
        } else if c.is_ascii_uppercase() {
            uppercase = uppercase.saturating_add(1);
            alphanumeric = alphanumeric.saturating_add(1);
        } else if c.is_alphanumeric() {
            alphanumeric = alphanumeric.saturating_add(1);
        }
    }
    alphanumeric > HIGH_ENTROPY_MIN_ALPHANUMERIC
        && digits > HIGH_ENTROPY_MIN_DIGITS
        && lowercase > HIGH_ENTROPY_MIN_LOWERCASE
        && uppercase > HIGH_ENTROPY_MIN_UPPERCASE
}

pub fn looks_like_jwt(value: &str) -> bool {
    value.starts_with("eyJ") && value.contains('.')
}

pub fn looks_like_aws_key(value: &str) -> bool {
    if value.len() != 40 {
        return false;
    }
    // Require a non-hex character so 40-char hex strings (git SHAs, CI tokens)
    // do not false-positive and train operators to ignore the warning.
    let mut has_non_hex = false;
    for c in value.chars() {
        if !(c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=') {
            return false;
        }
        if !c.is_ascii_hexdigit() {
            has_non_hex = true;
        }
    }
    has_non_hex
}

pub fn looks_like_uuid(value: &str) -> bool {
    if value.len() != 36 {
        return false;
    }
    let parts: Vec<&str> = value.split('-').collect();
    // The slice pattern doubles as the five-group guard.
    let [group1, group2, group3, group4, group5] = parts.as_slice() else {
        return false;
    };
    group1.len() == 8
        && group2.len() == 4
        && group3.len() == 4
        && group4.len() == 4
        && group5.len() == 12
        && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redaction_patterns_is_subset_of_warn_patterns() {
        let warn: Vec<&&str> = warn_patterns().collect();
        for pattern in SENSITIVE_REDACTION_PATTERNS {
            assert!(warn.iter().any(|p| **p == *pattern));
        }
    }

    /// Behavioural proxy for the cap (a wall-clock bound would be flaky): the
    /// high-entropy tail lies past the cap, so reading it would flip the result.
    #[test]
    fn looks_like_secret_value_does_not_scan_past_cap() {
        let prefix = "a".repeat(SECRET_SCAN_LIMIT);
        let tail_unit = "Aa1Bb2Cc3Dd4Ee5Ff6Gg7Hh8Ii9Jj0";
        let tail = tail_unit.repeat((2 * 1024 * 1024) / tail_unit.len() + 1);
        let huge = format!("{prefix}{tail}");
        assert!(huge.len() > 2 * 1024 * 1024);

        // Sanity: the high-entropy tail in isolation would flag.
        assert!(
            looks_like_secret_value(&tail),
            "test fixture is wrong: tail must trip has_high_entropy"
        );

        // The capped scan must agree with what it sees on the truncated
        // prefix alone — proving bytes past SECRET_SCAN_LIMIT were not read.
        assert_eq!(
            looks_like_secret_value(&huge),
            looks_like_secret_value(&prefix),
            "scan consulted bytes past SECRET_SCAN_LIMIT ({SECRET_SCAN_LIMIT})"
        );
        assert!(
            !looks_like_secret_value(&huge),
            "uniform-prefix value within cap should not look like a secret"
        );
    }

    /// CI env is full of commit SHAs; flagging them would be noise.
    #[test]
    fn git_sha_does_not_look_like_secret() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(sha.len(), 40);
        assert!(!looks_like_aws_key(sha));
        assert!(!looks_like_secret_value(sha));
    }

    #[test]
    fn aws_shaped_secret_still_flagged() {
        let key = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";
        assert_eq!(key.len(), 40);
        assert!(looks_like_aws_key(key));
    }

    #[test]
    fn sensitive_key_detection_parity_across_case() {
        // Reference oracle: the original allocating implementation.
        fn warn_oracle(key: &str) -> bool {
            let lower = key.to_lowercase();
            SENSITIVE_REDACTION_PATTERNS
                .iter()
                .chain(WARN_ONLY_PATTERNS.iter())
                .any(|p| lower.contains(p))
        }
        fn redact_oracle(key: &str) -> bool {
            let lower = key.to_lowercase();
            SENSITIVE_REDACTION_PATTERNS.iter().any(|p| lower.contains(p))
        }

        let cases = [
            "aws_secret_access_key",
            "AWS_SECRET_ACCESS_KEY",
            "Aws_Secret_Access_Key",
            "MY_API_KEY",
            "github_token",
            "DB_PASSWORD",
            "X_PRIVATE_VALUE",
            "auth_header",
            "AWS_ACCESS_KEY_ID", // warn-only (access_key)
            "session_id",        // warn-only
            "PATH",
            "HOME",
            "CARGO_HOME",
            "RUST_LOG",
            "version_1_2_3",
            "",
            "tok", // shorter than any pattern
        ];

        for key in cases {
            assert_eq!(
                is_sensitive_env_key(key),
                redact_oracle(key),
                "redaction mismatch for {key:?}"
            );

            // Warn-decision parity: replicate the warn-key branch in isolation.
            let key_bytes = key.as_bytes();
            let warn_decision =
                warn_patterns().any(|p| ascii_contains_ignore_case(key_bytes, p.as_bytes()));
            assert_eq!(warn_decision, warn_oracle(key), "warn mismatch for {key:?}");
        }

        assert!(is_sensitive_env_key("aws_secret_access_key"));
        assert!(!is_sensitive_env_key("PATH"));
    }

    #[test]
    fn ascii_contains_ignore_case_basics() {
        assert!(ascii_contains_ignore_case(b"AWS_SECRET", b"secret"));
        assert!(ascii_contains_ignore_case(b"hello_TOKEN_x", b"token"));
        assert!(ascii_contains_ignore_case(b"abc", b""));
        assert!(!ascii_contains_ignore_case(b"PATH", b"secret"));
        assert!(!ascii_contains_ignore_case(b"ab", b"abc"));
        // A non-ASCII byte cannot equal an ASCII pattern byte.
        let non_ascii = "héllo_secret".as_bytes();
        assert!(ascii_contains_ignore_case(non_ascii, b"secret"));
    }

    /// Mirrors `program_field_debug_escapes_control_characters` in `exec.rs`.
    #[test]
    fn env_key_field_debug_escapes_control_characters() {
        let key = "TOKEN\nWARN forged log line\u{1b}[31mred\u{1b}[0m";
        // The key really does reach the warn site.
        assert!(warn_patterns().any(|p| ascii_contains_ignore_case(key.as_bytes(), p.as_bytes())));
        // What the `key = ?key` field renders.
        let rendered = format!("{key:?}");
        assert!(!rendered.contains('\n'), "raw newline survived: {rendered}");
        assert!(!rendered.contains('\u{1b}'), "raw ANSI survived: {rendered}");
        assert!(rendered.contains("\\n"));
        assert!(rendered.contains("\\u{1b}"));
        // Display would not escape the raw newline.
        assert!(key.contains('\n'));
    }

    #[test]
    fn bounded_prefix_respects_char_boundaries() {
        let s = "ééééé"; // each é is 2 bytes
        let p = bounded_prefix(s, 5);
        assert!(s.starts_with(p));
        assert_eq!(p.len(), 4);
    }
}
