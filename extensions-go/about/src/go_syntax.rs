//! Shared lexical helpers for the `go.mod` and `go.work` parsers.

use std::borrow::Cow;

/// Strip a trailing `// ...` line comment.
///
/// `//` delimits a comment only at start-of-line or after whitespace, as in
/// cmd/go; a `//` embedded in a token is preserved.
pub fn strip_line_comment(line: &str) -> &str {
    for (i, _) in line.match_indices("//") {
        // `i` is a char boundary from `match_indices`; skip rather than panic.
        let Some(head) = line.get(..i) else {
            continue;
        };
        if head.as_bytes().last().is_none_or(u8::is_ascii_whitespace) {
            return head;
        }
    }
    line
}

/// Match the Go-mod-style `<keyword> (` block opener.
///
/// cmd/go accepts any whitespace (or none) before `(` and a trailing comment.
pub fn is_block_opener(line: &str, keyword: &str) -> bool {
    let Some(rest) = line.strip_prefix(keyword) else {
        return false;
    };
    let rest = rest.trim_start();
    let Some(after_paren) = rest.strip_prefix('(') else {
        return false;
    };
    // `strip_line_comment` needs whitespace before `//`, so the `use(//x` form
    // is matched here first.
    let trimmed_after = after_paren.trim();
    if trimmed_after.is_empty() {
        return true;
    }
    if trimmed_after.starts_with("//") {
        return true;
    }
    strip_line_comment(after_paren).trim().is_empty()
}

/// Match the `)` terminator of a `go.mod` / `go.work` block, tolerating a
/// trailing line comment in either spacing (`) // members`, `)//members`).
pub fn is_block_terminator(line: &str) -> bool {
    let Some(rest) = line.strip_prefix(')') else {
        return false;
    };
    let trimmed = rest.trim();
    if trimmed.is_empty() || trimmed.starts_with("//") {
        return true;
    }
    strip_line_comment(rest).trim().is_empty()
}

/// Split a modfile line into its leading `verb` and the remaining arguments,
/// separated by **arbitrary** whitespace.
pub fn strip_verb<'a>(line: &'a str, verb: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(verb)?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some(rest.trim())
}

/// Unquote a Go string literal token, returning it borrowed when there is
/// nothing to unquote.
///
/// Interpreted and raw forms are recognised; a bare or unbalanced quote is
/// returned verbatim.
pub fn unquote_token(token: &str) -> Cow<'_, str> {
    if let Some(inner) = token.strip_prefix('`').and_then(|t| t.strip_suffix('`')) {
        return Cow::Borrowed(inner);
    }
    let Some(inner) = token.strip_prefix('"').and_then(|t| t.strip_suffix('"')) else {
        return Cow::Borrowed(token);
    };
    if !inner.contains('\\') {
        return Cow::Borrowed(inner);
    }
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            // Unknown escapes pass through rather than failing the parse.
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    Cow::Owned(out)
}

/// True when `target` (split on `/` and `\\`) contains a `..` segment that
/// appears *after* a non-dot, non-empty segment.
///
/// A leading `.`/`..` run is legal cmd/go input; a later `..` would escape
/// the root because `Path::join` does not normalise it.
pub fn has_embedded_parent_dir_segment(target: &str) -> bool {
    let mut seen_normal = false;
    for seg in target.split(['/', '\\']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if seen_normal {
                return true;
            }
            continue;
        }
        seen_normal = true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_line_comment_only_fires_on_whitespace_or_sol() {
        assert_eq!(strip_line_comment("// just a comment"), "");
        assert_eq!(strip_line_comment("module example.com/m // trailing"), "module example.com/m ",);
        assert_eq!(
            strip_line_comment("module example.com/foo//bar"),
            "module example.com/foo//bar",
        );
        assert_eq!(
            strip_line_comment("replace ex.com/m => ./has//double-slash"),
            "replace ex.com/m => ./has//double-slash",
        );
        assert_eq!(
            strip_line_comment("module example.com/foo//bar // note"),
            "module example.com/foo//bar ",
        );
        assert_eq!(strip_line_comment("go 1.22"), "go 1.22");
    }

    #[test]
    fn is_block_opener_accepts_both_spacings_and_trailing_comment() {
        assert!(is_block_opener("use (", "use"));
        assert!(is_block_opener("use(", "use"));
        assert!(is_block_opener("use ( // members", "use"));
        assert!(is_block_opener("replace (", "replace"));
        assert!(!is_block_opener("use ./mod", "use"));
        assert!(!is_block_opener("require (", "use"));
    }

    #[test]
    fn is_block_opener_accepts_inline_comment_after_paren_no_whitespace() {
        assert!(is_block_opener("use(//note", "use"));
        assert!(is_block_opener("replace(//note", "replace"));
        assert!(is_block_opener("use(// note", "use"));
        assert!(is_block_opener("use ( //note", "use"));
        assert!(!is_block_opener("use ./mod//x", "use"));
    }

    #[test]
    fn is_block_terminator_accepts_trailing_comments() {
        assert!(is_block_terminator(")"));
        assert!(is_block_terminator(") // workspace members"));
        assert!(is_block_terminator(")//members"));
        assert!(is_block_terminator(")\t// members"));
        assert!(!is_block_terminator("./api"));
        assert!(!is_block_terminator(") ./api"));
        assert!(!is_block_terminator("use ("));
    }

    #[test]
    fn strip_verb_splits_on_arbitrary_whitespace() {
        assert_eq!(strip_verb("module example.com/m", "module"), Some("example.com/m"));
        assert_eq!(strip_verb("module\texample.com/m", "module"), Some("example.com/m"));
        assert_eq!(strip_verb("go\t1.22", "go"), Some("1.22"));
        assert_eq!(strip_verb("use\t./api", "use"), Some("./api"));
        assert_eq!(strip_verb("module   example.com/ws  ", "module"), Some("example.com/ws"));
        assert_eq!(strip_verb("gopls x", "go"), None);
        assert_eq!(strip_verb("module(", "module"), None);
        assert_eq!(strip_verb("replace ex => ./a", "module"), None);
    }

    #[test]
    fn unquote_token_handles_go_string_literals() {
        assert_eq!(unquote_token("example.com/m"), "example.com/m");
        assert_eq!(unquote_token("\"example.com/m\""), "example.com/m");
        assert_eq!(unquote_token("\"./has space/sub\""), "./has space/sub");
        assert_eq!(unquote_token("`./raw path`"), "./raw path");
        assert_eq!(unquote_token("\"a\\\"b\""), "a\"b");
        assert_eq!(unquote_token("\"a\\\\b\""), "a\\b");
        assert_eq!(unquote_token("\""), "\"");
        assert_eq!(unquote_token("\"unterminated"), "\"unterminated");
    }

    #[test]
    fn has_embedded_parent_dir_segment_only_fires_past_leading_prefix() {
        assert!(has_embedded_parent_dir_segment("./foo/../../etc/passwd"));
        assert!(has_embedded_parent_dir_segment("api/../../../etc"));
        assert!(has_embedded_parent_dir_segment(".\\api\\..\\..\\etc"));
        assert!(!has_embedded_parent_dir_segment("../../shared/lib"));
        assert!(!has_embedded_parent_dir_segment("./api"));
        assert!(!has_embedded_parent_dir_segment("..staging/api"));
    }
}
