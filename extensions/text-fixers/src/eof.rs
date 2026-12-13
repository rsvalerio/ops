//! Ensure the file ends with exactly one newline. Empty files are left alone.
//! CRLF-dominant files keep CRLF; otherwise LF is appended.
//!
//! The terminator is chosen from the input as received, never the stripped
//! body: a single-line CRLF file's body has no `\n`, so asking it would
//! convert the line ending. A trailing run of only `\r` is a lone-CR
//! terminator and is preserved (repeats collapse to one).

/// Returns `input` ending in exactly one line terminator, or `None` if it
/// already does.
///
///
/// Picks `\r` for a CR-only trailing run, `\r\n` when CRLF outnumbers LF,
/// else `\n`.
#[must_use]
pub fn fix_eof(input: &[u8]) -> Option<Vec<u8>> {
    if input.is_empty() {
        return None;
    }

    let mut end = input.len();
    while end > 0 {
        let Some(&b) = input.get(end.saturating_sub(1)) else {
            break;
        };
        if b == b'\n' || b == b'\r' {
            end = end.saturating_sub(1);
        } else {
            break;
        }
    }

    let body = input.get(..end)?;
    // Detected from the whole input, not `body`; see the module docs.
    let run_is_cr_only =
        input.get(end..).is_some_and(|run| !run.is_empty() && !run.contains(&b'\n'));
    let uses_crlf = detect_crlf(input);
    let terminator: &[u8] = if run_is_cr_only {
        b"\r"
    } else if uses_crlf {
        b"\r\n"
    } else {
        b"\n"
    };

    let mut out = Vec::with_capacity(end.saturating_add(terminator.len()));
    out.extend_from_slice(body);
    out.extend_from_slice(terminator);

    if out == input { None } else { Some(out) }
}

fn detect_crlf(input: &[u8]) -> bool {
    let mut lf = 0usize;
    let mut crlf = 0usize;
    for (i, &b) in input.iter().enumerate() {
        if b == b'\n' {
            if i > 0 && input.get(i.saturating_sub(1)) == Some(&b'\r') {
                crlf = crlf.saturating_add(1);
            } else {
                lf = lf.saturating_add(1);
            }
        }
    }
    crlf > lf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(s: &str) -> Option<String> {
        fix_eof(s.as_bytes()).map(|v| String::from_utf8(v).unwrap())
    }

    #[test]
    fn empty_unchanged() {
        assert!(fix("").is_none());
    }

    #[test]
    fn missing_newline_added() {
        assert_eq!(fix("hello").unwrap(), "hello\n");
    }

    #[test]
    fn single_newline_unchanged() {
        assert!(fix("hello\n").is_none());
    }

    #[test]
    fn multiple_newlines_collapsed() {
        assert_eq!(fix("hello\n\n\n").unwrap(), "hello\n");
    }

    #[test]
    fn crlf_preserved_when_dominant() {
        assert_eq!(fix("a\r\nb\r\n\r\n").unwrap(), "a\r\nb\r\n");
    }

    /// A terminator choice made from the stripped body would pick LF here.
    #[test]
    fn single_line_crlf_file_already_correct_is_not_a_change() {
        assert_eq!(fix_eof(b"abc\r\n"), None);
    }

    #[test]
    fn single_line_crlf_file_with_extra_terminators_keeps_crlf() {
        assert_eq!(fix_eof(b"abc\r\n\r\n").unwrap(), b"abc\r\n");
    }

    #[test]
    fn only_crlf_terminators_keeps_crlf() {
        assert_eq!(fix_eof(b"\r\n\r\n").unwrap(), b"\r\n");
    }

    #[test]
    fn terminatorless_crlf_history_still_gets_lf() {
        assert_eq!(fix_eof(b"abc").unwrap(), b"abc\n");
    }

    #[test]
    fn lone_trailing_cr_is_preserved_unchanged() {
        assert_eq!(fix_eof(b"abc\r"), None);
    }

    #[test]
    fn lone_cr_only_file_is_preserved_unchanged() {
        assert_eq!(fix_eof(b"\r"), None);
    }

    #[test]
    fn repeated_lone_crs_collapse_to_one_cr() {
        assert_eq!(fix_eof(b"abc\r\r\r").unwrap(), b"abc\r");
    }

    #[test]
    fn lf_body_with_trailing_lone_cr_left_alone() {
        assert_eq!(fix_eof(b"a\nb\r"), None);
    }

    #[test]
    fn crlf_added_when_missing_and_dominant() {
        assert_eq!(fix("a\r\nb").unwrap(), "a\r\nb\r\n");
    }

    #[test]
    fn lf_preferred_when_mixed_lf_majority() {
        assert_eq!(fix("a\nb\nc\r\n").unwrap(), "a\nb\nc\n");
    }

    #[test]
    fn idempotent() {
        let first = fix("hello").unwrap();
        assert!(fix(&first).is_none());
    }

    #[test]
    fn only_newlines_collapsed_to_one() {
        assert_eq!(fix("\n\n\n").unwrap(), "\n");
    }
}
