//! Quote-aware lexer helpers for the Gradle DSL parser.
//!
//! Every scanner is line-local; [`MultilineStripper`] first removes the constructs that span lines.

use std::borrow::Cow;

/// Triple-quote delimiters, each paired with the empty literal that replaces the string.
const TRIPLE_QUOTES: &[(&str, &str)] = &[("\"\"\"", "\"\""), ("'''", "''")];

/// What the previous line left open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Open {
    /// Ordinary code: nothing spans into this line.
    #[default]
    Code,
    /// Inside a `/* … */` block comment.
    BlockComment,
    /// Inside a triple-quoted string closed by `delimiter`.
    TripleQuoted { delimiter: &'static str },
}

/// Removes block comments and triple-quoted string bodies, which span lines, so
/// the line-local scanners only see live single-line code.
///
/// Comments become a space and string bodies an empty literal; `//` comments and
/// single-line strings pass through verbatim. Slashy strings and escaped
/// triple-quote delimiters are not recognised.
#[derive(Debug, Default)]
pub(super) struct MultilineStripper {
    open: Open,
}

impl MultilineStripper {
    /// Strip block comments and triple-quoted bodies from `line`, carrying state to the next line.
    pub(super) fn strip<'a>(&mut self, line: &'a str) -> Cow<'a, str> {
        let opens_nothing = !line.contains("/*")
            && TRIPLE_QUOTES.iter().all(|(delimiter, _)| !line.contains(delimiter));
        if self.open == Open::Code && opens_nothing {
            return Cow::Borrowed(line);
        }
        let mut out = String::with_capacity(line.len());
        let mut rest = line;
        while !rest.is_empty() {
            rest = match self.open {
                Open::Code => self.strip_code(rest, &mut out),
                Open::BlockComment => self.skip_past(rest, "*/"),
                Open::TripleQuoted { delimiter } => self.skip_past(rest, delimiter),
            };
        }
        Cow::Owned(out)
    }

    /// Construct still open after the last line, if any.
    pub(super) const fn unterminated(&self) -> Option<&'static str> {
        match self.open {
            Open::Code => None,
            Open::BlockComment => Some("block comment"),
            Open::TripleQuoted { .. } => Some("triple-quoted string"),
        }
    }

    /// Drop through `close`; without it on this line the construct stays open.
    fn skip_past<'a>(&mut self, rest: &'a str, close: &str) -> &'a str {
        let Some((_, after)) = rest.split_once(close) else {
            return "";
        };
        self.open = Open::Code;
        after
    }

    fn strip_code<'a>(&mut self, rest: &'a str, out: &mut String) -> &'a str {
        if rest.starts_with("//") {
            out.push_str(rest);
            return "";
        }
        if let Some(after) = rest.strip_prefix("/*") {
            self.open = Open::BlockComment;
            out.push(' ');
            return after;
        }
        for &(delimiter, empty_literal) in TRIPLE_QUOTES {
            if let Some(after) = rest.strip_prefix(delimiter) {
                self.open = Open::TripleQuoted { delimiter };
                out.push_str(empty_literal);
                return after;
            }
        }
        let mut chars = rest.chars();
        let Some(c) = chars.next() else {
            return "";
        };
        let after = chars.as_str();
        if c != '"' && c != '\'' {
            out.push(c);
            return after;
        }
        // A single-line literal is copied whole so markers inside it open nothing; an
        // unterminated one runs to the end of the line.
        let literal = find_unescaped(after, c)
            .map(|end| c.len_utf8().saturating_mul(2).saturating_add(end))
            .and_then(|len| rest.split_at_checked(len));
        let Some((literal, tail)) = literal else {
            out.push_str(rest);
            return "";
        };
        out.push_str(literal);
        tail
    }
}

/// Extract a quoted string value: `"foo"` or `'foo'`.
///
/// The closing-quote scan is backslash-aware; escapes are kept verbatim, as callers treat the value as opaque.
pub(super) fn extract_quoted(s: &str) -> Option<&str> {
    let s = s.trim();
    let (open, rest) = if let Some(r) = s.strip_prefix('"') {
        ('"', r)
    } else {
        let r = s.strip_prefix('\'')?;
        ('\'', r)
    };
    let end = find_unescaped(rest, open)?;
    rest.get(..end)
}

/// Byte offset of the first `quote` in `s` not preceded by an odd number of backslashes.
fn find_unescaped(s: &str, quote: char) -> Option<usize> {
    let mut prev_was_backslash = false;
    for (i, c) in s.char_indices() {
        if c == quote && !prev_was_backslash {
            return Some(i);
        }
        // Toggle so `\\` resets escaping and a following quote terminates.
        prev_was_backslash = c == '\\' && !prev_was_backslash;
    }
    None
}

/// Walk `s` outside string literals, calling `f` per unquoted char until it returns `Some`.
///
/// Every structural scanner here builds on this so all agree on where a string
/// ends; an unterminated literal ends the scan.
fn scan_unquoted<T>(s: &str, mut f: impl FnMut(usize, char) -> Option<T>) -> Option<T> {
    let mut idx = 0_usize;
    loop {
        let rest = s.get(idx..)?;
        let c = rest.chars().next()?;
        if c == '"' || c == '\'' {
            // The quote is ASCII, so `after` is a char boundary.
            let after = idx.saturating_add(c.len_utf8());
            let end = find_unescaped(s.get(after..)?, c)?;
            idx = after.saturating_add(end).saturating_add(c.len_utf8());
            continue;
        }
        if let Some(found) = f(idx, c) {
            return Some(found);
        }
        idx = idx.saturating_add(c.len_utf8());
    }
}

/// Net brace balance of `line`, ignoring braces in string literals and a trailing `//` comment.
pub(super) fn brace_delta(line: &str) -> i32 {
    let mut delta = 0_i32;
    let stopped = scan_unquoted(strip_trailing_comment(line), |_, c| {
        match c {
            '{' => delta = delta.saturating_add(1),
            '}' => delta = delta.saturating_sub(1),
            _ => {}
        }
        None::<()>
    });
    debug_assert!(stopped.is_none(), "brace_delta closure never stops early");
    delta
}

/// Push every quoted token of a comma-separated list (`'a', 'b', "c"`) into `out`.
///
/// A malformed remainder is logged at debug and earlier tokens are kept. Does not
/// strip trailing comments: a second cut would truncate `include('a//b')`.
pub(super) fn extract_quoted_list(s: &str, out: &mut Vec<String>) {
    let original = s;
    let mut rest = s.trim();
    while !rest.is_empty() {
        let (quote, after) = if let Some(after) = rest.strip_prefix('"') {
            ('"', after)
        } else if let Some(after) = rest.strip_prefix('\'') {
            ('\'', after)
        } else {
            tracing::debug!(
                line = original,
                remainder = rest,
                "extract_quoted_list: bailed on bare (unquoted) token"
            );
            return;
        };
        let Some(end) = find_unescaped(after, quote) else {
            tracing::debug!(
                line = original,
                remainder = rest,
                "extract_quoted_list: bailed on unbalanced quote"
            );
            return;
        };
        // `end` points at an ASCII quote, so both slices exist; the bail-out is unreachable
        // and degrades like a malformed remainder instead of panicking.
        let (Some(token), Some(tail)) = (after.get(..end), after.get(end.saturating_add(1)..))
        else {
            tracing::debug!(
                line = original,
                remainder = rest,
                "extract_quoted_list: bailed on unsliceable remainder"
            );
            return;
        };
        out.push(token.to_string());
        rest = tail.trim_start();
        if let Some(next) = rest.strip_prefix(',') {
            rest = next.trim_start();
        } else {
            break;
        }
    }
}

/// Split a Kotlin `include(...)` tail at the matching `)` outside quotes, returning
/// `(args, remainder)`; the quote scan is backslash-aware.
pub(super) fn split_at_unquoted_close_paren(s: &str) -> Option<(&str, &str)> {
    let close = scan_unquoted(s, |i, c| (c == ')').then_some(i))?;
    // `)` is ASCII, so the slices are char boundaries; `?` only bails on an impossible state.
    Some((s.get(..close)?, s.get(close.saturating_add(1)..)?))
}

/// Strip a trailing `// ...` comment that sits outside string literals, so quoted
/// values containing `//` (URLs, `include('a//b')`) survive.
pub(super) fn strip_trailing_comment(s: &str) -> &str {
    let cut = scan_unquoted(s, |i, c| {
        let opens_comment =
            c == '/' && s.get(i.saturating_add(1)..).is_some_and(|rest| rest.starts_with('/'));
        opens_comment.then_some(i)
    });
    cut.map_or(s, |i| s.get(..i).unwrap_or(s))
}

/// Strip a trailing `#` / `!` java.util.Properties comment.
///
/// The marker counts only at the start or after whitespace, so `1.0!beta` and `pwd=foo#bar` round-trip.
pub(super) fn strip_properties_comment(s: &str) -> &str {
    let mut prev_ws = true;
    for (i, b) in s.bytes().enumerate() {
        if (b == b'#' || b == b'!') && prev_ws {
            return s.get(..i).unwrap_or(s);
        }
        prev_ws = char::from(b).is_whitespace();
    }
    s
}
