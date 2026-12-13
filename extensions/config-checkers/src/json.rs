//! Parse-only JSON validation: `serde_json` strict, `json5` lenient.
//!
//! Both deserialize [`serde::de::IgnoredAny`] (no tree allocated) and reject
//! input nested deeper than [`MAX_NESTING_DEPTH`] up front: `json5` has no
//! depth bound (deep `[[[…]]]` overflows the stack), and `serde_json`'s
//! recursion limit does not cover `IgnoredAny`. UTF-8 is checked explicitly
//! because `IgnoredAny` skips string bodies without decoding them.

use serde::de::IgnoredAny;

use crate::MAX_NESTING_DEPTH;
use crate::error::{CheckError, LimitExceeded};

/// Validate that `bytes` parses as JSON (or JSON5 when `allow_json5`).
///
/// # Errors
/// Returns [`CheckError::InvalidUtf8`] when the input is not UTF-8, or
/// [`CheckError::Parse`] when the parser rejects the input or it nests
/// deeper than [`MAX_NESTING_DEPTH`].
pub fn check_json(bytes: &[u8], allow_json5: bool) -> Result<(), CheckError> {
    let text = std::str::from_utf8(bytes).map_err(CheckError::InvalidUtf8)?;
    if exceeds_depth_limit(bytes, MAX_NESTING_DEPTH) {
        return Err(CheckError::parse(LimitExceeded {
            what: "nesting depth",
            limit: MAX_NESTING_DEPTH,
        }));
    }
    if allow_json5 {
        json5::from_str::<IgnoredAny>(text).map(|_| ()).map_err(CheckError::parse)
    } else {
        serde_json::from_str::<IgnoredAny>(text).map(|_| ()).map_err(CheckError::parse)
    }
}

/// Lexer state for the depth pre-scan.
enum Scan {
    Structure,
    /// Inside a string literal opened by the held quote byte.
    Str(u8),
    LineComment,
    BlockComment,
}

/// Length of the JSON5 line terminator at `i`, if one starts there.
///
/// JSON5 ends a `//` comment at LF, CR, U+2028 or U+2029; knowing only LF
/// would leave the scan inside the comment and wave deep nesting through.
fn line_terminator_len(bytes: &[u8], i: usize) -> Option<usize> {
    match bytes.get(i) {
        Some(b'\n' | b'\r') => Some(1),
        Some(0xE2)
            if bytes.get(i.saturating_add(1)) == Some(&0x80)
                && matches!(bytes.get(i.saturating_add(2)), Some(0xA8 | 0xA9)) =>
        {
            Some(3)
        }
        _ => None,
    }
}

/// Whether `bytes` nests brackets or braces deeper than `limit`.
///
/// Iterative so it cannot itself recurse. Strings and comments are skipped in
/// both modes: skipping can only lower the measured depth, and strict JSON
/// containing JSON5 syntax is rejected by `serde_json` anyway.
fn exceeds_depth_limit(bytes: &[u8], limit: u64) -> bool {
    let mut state = Scan::Structure;
    let mut depth: u64 = 0;
    let mut i: usize = 0;
    while let Some(&b) = bytes.get(i) {
        let mut step: usize = 1;
        match state {
            Scan::Structure => match b {
                b'[' | b'{' => {
                    depth = depth.saturating_add(1);
                    if depth > limit {
                        return true;
                    }
                }
                b']' | b'}' => depth = depth.saturating_sub(1),
                b'"' | b'\'' => state = Scan::Str(b),
                b'/' => match bytes.get(i.saturating_add(1)) {
                    Some(b'/') => {
                        step = 2;
                        state = Scan::LineComment;
                    }
                    Some(b'*') => {
                        step = 2;
                        state = Scan::BlockComment;
                    }
                    _ => {}
                },
                _ => {}
            },
            Scan::Str(quote) => {
                if b == b'\\' {
                    // Step over the escaped byte so `"\""` does not close early.
                    step = 2;
                } else if b == quote {
                    state = Scan::Structure;
                }
            }
            Scan::LineComment => {
                if let Some(width) = line_terminator_len(bytes, i) {
                    step = width;
                    state = Scan::Structure;
                }
            }
            Scan::BlockComment => {
                if b == b'*' && bytes.get(i.saturating_add(1)) == Some(&b'/') {
                    step = 2;
                    state = Scan::Structure;
                }
            }
        }
        i = i.saturating_add(step);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_json_passes_strict() {
        assert!(check_json(br#"{"a": 1, "b": [true, null]}"#, false).is_ok());
    }

    #[test]
    fn invalid_json_fails_strict() {
        let err = check_json(br#"{"a": }"#, false).unwrap_err();
        assert_eq!(err.to_string(), "expected value at line 1 column 7");
    }

    #[test]
    fn json5_extensions_fail_strict_pass_with_flag() {
        let bytes = br#"{ /* note */ "a": 1, }"#;
        assert!(check_json(bytes, false).is_err());
        assert!(check_json(bytes, true).is_ok());

        // Unquoted key: the flag is JSON5, not just JSONC.
        let json5_only = br"{ a: 1 }";
        assert!(check_json(json5_only, false).is_err());
        assert!(check_json(json5_only, true).is_ok());
    }

    #[test]
    fn trailing_characters_after_a_complete_document_are_rejected() {
        // `IgnoredAny` must not turn the strict branch into a prefix parser.
        let err = check_json(br#"{"a": 1} junk"#, false).unwrap_err();
        assert_eq!(err.to_string(), "trailing characters at line 1 column 10");
    }

    #[test]
    fn deeply_nested_input_is_rejected_instead_of_overflowing_the_stack() {
        let depth = 20_000;
        let mut bomb = Vec::with_capacity(depth * 2);
        bomb.extend(std::iter::repeat_n(b'[', depth));
        bomb.extend(std::iter::repeat_n(b']', depth));

        let err = check_json(&bomb, true).unwrap_err();
        assert_eq!(err.to_string(), "input exceeds the nesting depth limit of 128");
        let err = check_json(&bomb, false).unwrap_err();
        assert_eq!(err.to_string(), "input exceeds the nesting depth limit of 128");
    }

    #[test]
    fn nesting_at_the_limit_is_accepted() {
        let depth = usize::try_from(MAX_NESTING_DEPTH).unwrap();
        let mut doc = Vec::new();
        doc.extend(std::iter::repeat_n(b'[', depth));
        doc.extend(std::iter::repeat_n(b']', depth));
        assert!(check_json(&doc, false).is_ok(), "depth {depth} must pass");
    }

    #[test]
    fn brackets_inside_strings_and_comments_do_not_count_towards_depth() {
        let inner = "[[[[[[[[[[".repeat(20); // 200 brackets, never structural
        let quoted = format!("{{\"a\": \"{inner}\"}}");
        assert!(check_json(quoted.as_bytes(), false).is_ok());

        let commented = format!("{{ /* {inner} */ a: 1 }}");
        assert!(check_json(commented.as_bytes(), true).is_ok());
    }

    #[test]
    fn every_json5_line_terminator_closes_a_line_comment() {
        let deep = "[".repeat(usize::try_from(MAX_NESTING_DEPTH).unwrap() + 1);
        for (name, terminator) in
            [("LF", "\n"), ("CR", "\r"), ("U+2028", "\u{2028}"), ("U+2029", "\u{2029}")]
        {
            let source = format!("// comment{terminator}{deep}");
            let err = check_json(source.as_bytes(), true).unwrap_err();
            assert_eq!(
                err.to_string(),
                "input exceeds the nesting depth limit of 128",
                "{name} must close the comment so the guard sees the nesting"
            );
        }
    }

    #[test]
    fn non_utf8_input_reports_invalid_utf8_in_both_modes() {
        // `from_str::<IgnoredAny>` alone would accept this.
        let bytes = b"[\"\xff\"]";
        for allow_json5 in [false, true] {
            let err = check_json(bytes, allow_json5).unwrap_err();
            assert!(
                matches!(err, CheckError::InvalidUtf8(_)),
                "allow_json5={allow_json5}: expected InvalidUtf8, got {err:?}"
            );
            assert!(err.to_string().starts_with("invalid UTF-8: "));
        }
    }

    #[test]
    fn parse_errors_keep_the_underlying_parser_error_as_their_source() {
        use std::error::Error as _;

        let err = check_json(br#"{"a": }"#, false).unwrap_err();
        let source = err.source().expect("Parse must keep its cause");
        assert_eq!(source.to_string(), err.to_string());
        assert!(source.downcast_ref::<serde_json::Error>().is_some());
    }
}
