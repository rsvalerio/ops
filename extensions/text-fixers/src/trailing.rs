//! Strip trailing spaces and tabs from every line.
//!
//! Preserves the line terminator (LF or CRLF) and returns `None` when already
//! clean, so callers skip the rewrite. A bare `\r` is content, not a
//! terminator: converting line endings is out of scope, and the invariant
//! (tested as a property) is that the output has exactly as many `0x0A` bytes
//! as the input.

/// One line's scan result, produced by [`scan_line`].
///
/// Shared by the check pass and the rebuild pass so they cannot drift.
struct LineSpan {
    /// Exclusive end of the bytes the line keeps after trimming.
    trim_to: usize,
    /// The line ended in a `\r\n`.
    has_crlf: bool,
    /// The line ended in a bare `\n`.
    has_lf: bool,
    /// Offset of the next line's start.
    next_start: usize,
    trimmed: bool,
}

/// Scan the line starting at `start` and report what a rebuild would keep.
fn scan_line(input: &[u8], start: usize) -> LineSpan {
    let nl = input.iter().skip(start).position(|&b| b == b'\n');
    let (line_end, next_start) = nl.map_or((input.len(), input.len()), |off| {
        let end = start.saturating_add(off);
        (end, end.saturating_add(1))
    });

    // `nl.is_some()` is load-bearing: a final `\r` without a found `\n` must
    // not become a `\r\n` that invents an `0x0A`.
    let has_crlf =
        nl.is_some() && line_end > start && input.get(line_end.saturating_sub(1)) == Some(&b'\r');
    let content_end = if has_crlf { line_end.saturating_sub(1) } else { line_end };

    let mut trim_to = content_end;
    while trim_to > start {
        let Some(&b) = input.get(trim_to.saturating_sub(1)) else {
            break;
        };
        if b == b' ' || b == b'\t' {
            trim_to = trim_to.saturating_sub(1);
        } else {
            break;
        }
    }

    LineSpan {
        trim_to,
        has_crlf,
        has_lf: nl.is_some(),
        next_start,
        trimmed: trim_to != content_end,
    }
}

/// Strip trailing spaces and tabs: scan first, allocate second.
///
/// A clean file (every file on a passing run) returns `None` without
/// allocating.
#[must_use]
pub fn fix_trailing(input: &[u8]) -> Option<Vec<u8>> {
    let mut changed = false;
    let mut start = 0usize;
    while start < input.len() {
        let line = scan_line(input, start);
        changed |= line.trimmed;
        start = line.next_start;
    }
    if !changed {
        return None;
    }

    let mut out = Vec::with_capacity(input.len());
    let mut start = 0usize;
    while start < input.len() {
        let line = scan_line(input, start);
        // Unreachable `None` is the safe fallback: leave the file untouched.
        out.extend_from_slice(input.get(start..line.trim_to)?);
        if line.has_crlf {
            out.extend_from_slice(b"\r\n");
        } else if line.has_lf {
            out.push(b'\n');
        }
        start = line.next_start;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(s: &str) -> Option<String> {
        fix_trailing(s.as_bytes()).map(|v| String::from_utf8(v).unwrap())
    }

    #[test]
    fn empty_unchanged() {
        assert!(fix("").is_none());
    }

    #[test]
    fn clean_unchanged() {
        assert!(fix("hello\nworld\n").is_none());
    }

    #[test]
    fn strips_spaces() {
        assert_eq!(fix("a   \nb\n").unwrap(), "a\nb\n");
    }

    #[test]
    fn strips_tabs() {
        assert_eq!(fix("a\t\t\nb\n").unwrap(), "a\nb\n");
    }

    #[test]
    fn strips_mixed_trailing() {
        assert_eq!(fix("a \t \t\nb\n").unwrap(), "a\nb\n");
    }

    #[test]
    fn preserves_crlf() {
        assert_eq!(fix("a   \r\nb\r\n").unwrap(), "a\r\nb\r\n");
    }

    #[test]
    fn preserves_no_trailing_newline() {
        assert_eq!(fix("a   ").unwrap(), "a");
    }

    #[test]
    fn does_not_touch_leading_whitespace() {
        assert!(fix("    indented\n").is_none());
    }

    #[test]
    fn idempotent() {
        let first = fix("a   \nb\t\n").unwrap();
        assert!(fix(&first).is_none(), "second pass must be a no-op");
    }

    #[test]
    fn blank_line_of_spaces_becomes_empty() {
        assert_eq!(fix("a\n   \nb\n").unwrap(), "a\n\nb\n");
    }

    #[test]
    fn trailing_bare_cr_does_not_grow_the_file() {
        // Reading the `\r` as half a CRLF would invent an LF.
        let out = fix_trailing(b"abc \r");
        assert_eq!(out.as_deref(), None, "a bare CR is content, not a newline");
    }

    #[test]
    fn cr_only_file_is_left_alone() {
        assert!(fix("a \rb \r").is_none());
        assert!(fix("abc\r").is_none());
    }

    #[test]
    fn trailing_whitespace_before_a_final_bare_cr_is_still_reachable_via_lf() {
        assert_eq!(fix("a  \nb \r").unwrap(), "a\nb \r");
    }

    #[test]
    fn newline_count_is_invariant() {
        // Never adds or removes an `0x0A`.
        let atoms: [&[u8]; 7] = [b"a", b" ", b"\t", b"\n", b"\r", b"\r\n", b""];
        let mut inputs: Vec<Vec<u8>> = Vec::new();
        for a in atoms {
            for b in atoms {
                for c in atoms {
                    let mut v = Vec::new();
                    v.extend_from_slice(a);
                    v.extend_from_slice(b);
                    v.extend_from_slice(c);
                    inputs.push(v);
                }
            }
        }
        for input in inputs {
            let Some(out) = fix_trailing(&input) else {
                continue;
            };
            assert_eq!(
                bytecount(&out, b'\n'),
                bytecount(&input, b'\n'),
                "newline count changed for {input:?} -> {out:?}"
            );
            assert!(out.len() <= input.len(), "output grew for {input:?} -> {out:?}");
        }
    }

    #[expect(clippy::naive_bytecount, reason = "tiny test-only inputs")]
    fn bytecount(bytes: &[u8], needle: u8) -> usize {
        bytes.iter().filter(|&&b| b == needle).count()
    }
}
