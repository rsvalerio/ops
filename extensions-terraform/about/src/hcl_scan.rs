//! Hand-written HCL lexer that finds the `required_version` of a `terraform { … }` block in
//! one `.tf` file, or refuses the file. Two stages must agree on string, heredoc and comment
//! boundaries: [`strip_comments`] blanks comments, then [`scan_line`] tracks block structure.

use std::borrow::Cow;

/// Cap on the rendered `required_version`. Longer values are dropped, never truncated: a
/// mid-token prefix would render a constraint the manifest never stated.
const REQUIRED_VERSION_MAX_LEN: usize = 64;

/// Extract the `required_version` value from one `.tf` file's content; `source` names the
/// file in warnings.
pub fn extract_required_version(content: &str, source: &str) -> Option<String> {
    match scan_required_version(content) {
        Ok(found) => found.as_deref().and_then(|v| sanitize_required_version(v, source)),
        Err(refusal) => {
            // Name the file: the fallback walk feeds every root `.tf` through here.
            tracing::warn!(
                source = ?source,
                construct = refusal.construct(),
                "{}; skipping file",
                refusal.describe()
            );
            None
        }
    }
}

/// A structural reason to refuse a `.tf` file: input terraform's own parser rejects, so a
/// constraint read from it is untrustworthy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    UnterminatedBlockComment,
    UnterminatedString,
    UnbalancedClosingBrace,
    UnterminatedHeredoc,
    UnclosedBlock,
}

impl Refusal {
    const fn construct(self) -> &'static str {
        match self {
            Self::UnterminatedBlockComment => "block-comment",
            Self::UnterminatedString => "string",
            Self::UnbalancedClosingBrace => "closing-brace",
            Self::UnterminatedHeredoc => "heredoc",
            Self::UnclosedBlock => "block",
        }
    }

    const fn describe(self) -> &'static str {
        match self {
            Self::UnterminatedBlockComment => {
                ".tf content ends inside an unterminated /* ... */ comment"
            }
            Self::UnterminatedString => {
                ".tf content has a line ending inside an unterminated string"
            }
            Self::UnbalancedClosingBrace => "unbalanced closing brace in .tf content",
            Self::UnterminatedHeredoc => ".tf content ends inside an unterminated heredoc",
            Self::UnclosedBlock => ".tf content ends with an unclosed block",
        }
    }
}

/// Locate `required_version` at the top level of a `terraform { … }` block, or refuse the file.
/// The first value found is only trusted once the end-of-file check passes.
fn scan_required_version(content: &str) -> Result<Option<String>, Refusal> {
    let (stripped, strip_eof) = strip_comments(content);
    if let Some(refusal) = strip_eof.refusal() {
        return Err(refusal);
    }
    let mut state = ScanState::new();
    let mut found: Option<String> = None;
    for line in stripped.lines() {
        match scan_line(line, &mut state) {
            LineScan::Continue => {}
            LineScan::Found(value) => {
                if found.is_none() {
                    found = Some(value);
                }
            }
            LineScan::Malformed => return Err(Refusal::UnbalancedClosingBrace),
            // `strip_comments` does not inspect strings on its no-comment
            // fast path, so for those files this arm is the only reporter.
            LineScan::UnterminatedString => return Err(Refusal::UnterminatedString),
        }
    }
    state.end_of_file_refusal().map_or(Ok(found), Err)
}

/// Block nesting: `Some(ident)` for a named block opener, `None` for any other brace
/// (`aws = {`), so pushes and pops stay balanced whatever the brace was.
type BlockStack = Vec<Option<String>>;

/// State [`scan_line`] carries across lines. Heredoc bodies are not HCL, so the pending
/// terminator is tracked beside the stack to skip them.
struct ScanState {
    stack: BlockStack,
    heredoc: HeredocTracker,
}

/// An open heredoc. Only a `<<-` (`indented`) terminator may be indented; a plain `<<`
/// terminator must start the line.
#[derive(Debug, Clone)]
struct Heredoc {
    terminator: String,
    indented: bool,
}

impl Heredoc {
    /// Trailing whitespace is ignored (CRLF); leading whitespace only for `<<-`.
    fn closes(&self, line: &str) -> bool {
        let candidate = if self.indented { line.trim() } else { line.trim_end() };
        candidate == self.terminator
    }
}

/// The heredoc body state machine shared by [`scan_line`] and [`strip_comments`], so both
/// stages agree on where a body begins: the opener's own line is never body.
#[derive(Default)]
struct HeredocTracker {
    /// Opener seen on the current line; becomes `body` on the next line.
    pending: Option<Heredoc>,
    body: Option<Heredoc>,
}

impl HeredocTracker {
    fn open(&mut self, open: Heredoc) {
        self.pending = Some(open);
    }

    /// Does `line` belong to a heredoc body (terminator included)? Advances the state machine.
    fn consumes_line(&mut self, line: &str) -> bool {
        if let Some(open) = self.pending.take() {
            self.body = Some(open);
        }
        let Some(open) = self.body.as_ref() else {
            return false;
        };
        if open.closes(line) {
            self.body = None;
        }
        true
    }

    const fn is_open(&self) -> bool {
        self.pending.is_some() || self.body.is_some()
    }
}

impl ScanState {
    const fn new() -> Self {
        Self { stack: BlockStack::new(), heredoc: HeredocTracker { pending: None, body: None } }
    }

    const fn end_of_file_refusal(&self) -> Option<Refusal> {
        if self.heredoc.is_open() {
            Some(Refusal::UnterminatedHeredoc)
        } else if self.stack.is_empty() {
            None
        } else {
            Some(Refusal::UnclosedBlock)
        }
    }
}

/// Outcome of scanning one already-comment-stripped line.
enum LineScan {
    Continue,
    Found(String),
    Malformed,
    /// HCL quoted strings are line-local, so a line ending inside one is malformed.
    UnterminatedString,
}

/// Walk one line, updating the block stack per brace token and reporting a top-level
/// `terraform` `required_version`. Heredoc bodies are skipped whole: a `}` in a shell
/// snippet must not pop a level the file never opened.
fn scan_line(line: &str, state: &mut ScanState) -> LineScan {
    if state.heredoc.consumes_line(line) {
        return LineScan::Continue;
    }
    let mut walk = LineWalk::default();
    if let Some(early) = scan_code_chars(line, state, &mut walk) {
        return early;
    }
    // Line-local: still open here means the closing `"` never arrived.
    if walk.string.is_open() {
        return LineScan::UnterminatedString;
    }
    if walk.found.is_none() {
        walk.found = required_version_here(line, walk.segment_start, line.len(), &state.stack);
    }
    walk.found.map_or(LineScan::Continue, LineScan::Found)
}

#[derive(Default)]
struct LineWalk {
    segment_start: usize,
    string: QuotedString,
    found: Option<String>,
}

/// One frame of an open quoted string: the literal or an interpolation inside it, which ends
/// at the `}` matching its opener once `open_braces` inner `{` have closed.
#[derive(Debug, Clone, Copy)]
enum StringFrame {
    Literal,
    Interpolation { open_braces: usize },
    BlockComment,
    LineComment,
}

/// The quoted-string state machine shared by both stages so they agree on where a string ends.
/// HCL strings are templates: interpolations may nest strings and comments, none of whose
/// braces, quotes or comment introducers are structural. `$${` / `%%{` is a literal escape.
/// All of it is line-local: a string still open at a newline is unterminated.
#[derive(Debug, Default)]
struct QuotedString {
    frames: Vec<StringFrame>,
    escaped: bool,
}

impl QuotedString {
    const fn is_open(&self) -> bool {
        !self.frames.is_empty()
    }

    fn open(&mut self) {
        self.frames.push(StringFrame::Literal);
    }

    fn reset(&mut self) {
        self.frames.clear();
        self.escaped = false;
    }

    /// Step over `ch` inside the open string. Returns `true` when the next (always ASCII)
    /// character belongs to the same token and the caller must consume it.
    fn step(&mut self, ch: char, rest: &str) -> bool {
        match self.frames.last().copied() {
            None | Some(StringFrame::LineComment) => false,
            Some(StringFrame::Literal) => {
                if self.escaped {
                    self.escaped = false;
                    return false;
                }
                match ch {
                    '\\' => {
                        self.escaped = true;
                        false
                    }
                    '"' => {
                        self.frames.pop();
                        false
                    }
                    '$' | '%' if rest.starts_with('{') => {
                        self.frames.push(StringFrame::Interpolation { open_braces: 0 });
                        true
                    }
                    // In a marker run like `$$${` only the trailing pair escapes.
                    '$' | '%' => {
                        let mut after = rest.chars();
                        after.next() == Some(ch) && after.next() == Some('{')
                    }
                    _ => false,
                }
            }
            Some(StringFrame::Interpolation { open_braces }) => {
                match ch {
                    '"' => self.frames.push(StringFrame::Literal),
                    '/' if rest.starts_with('*') => {
                        self.frames.push(StringFrame::BlockComment);
                        return true;
                    }
                    '#' => self.frames.push(StringFrame::LineComment),
                    '/' if rest.starts_with('/') => self.frames.push(StringFrame::LineComment),
                    '{' => self.set_open_braces(open_braces.saturating_add(1)),
                    '}' if open_braces == 0 => {
                        self.frames.pop();
                    }
                    '}' => self.set_open_braces(open_braces.saturating_sub(1)),
                    _ => {}
                }
                false
            }
            Some(StringFrame::BlockComment) => {
                if ch == '*' && rest.starts_with('/') {
                    self.frames.pop();
                    return true;
                }
                false
            }
        }
    }

    fn set_open_braces(&mut self, count: usize) {
        if let Some(StringFrame::Interpolation { open_braces }) = self.frames.last_mut() {
            *open_braces = count;
        }
    }
}

/// The char-level stage of [`scan_line`]. Returns `Some` when the line ends early (heredoc
/// opener or a `}` with an empty stack), `None` when it ran to its end.
fn scan_code_chars(line: &str, state: &mut ScanState, walk: &mut LineWalk) -> Option<LineScan> {
    let mut chars = line.char_indices();
    while let Some((idx, ch)) = chars.next() {
        if walk.string.is_open() {
            let rest = line.get(idx.saturating_add(ch.len_utf8())..).unwrap_or_default();
            if walk.string.step(ch, rest) {
                chars.next();
            }
            continue;
        }
        // `{` and `}` are single-byte ASCII, so `idx + 1` is a char boundary.
        let after_brace = idx.saturating_add(1);
        match ch {
            '"' => walk.string.open(),
            '<' => {
                // HCL allows nothing after a heredoc opener on its line.
                if open_heredoc_at(line, idx, &mut state.heredoc) {
                    return Some(LineScan::Continue);
                }
            }
            '{' => {
                let prefix = line.get(walk.segment_start..idx).unwrap_or_default();
                state.stack.push(block_open_ident(prefix).map(ToOwned::to_owned));
                walk.segment_start = after_brace;
            }
            '}' => {
                // Record rather than return: the brace must still pop so the EOF
                // balance check sees a consistent stack.
                if walk.found.is_none() {
                    walk.found = required_version_here(line, walk.segment_start, idx, &state.stack);
                }
                if state.stack.pop().is_none() {
                    return Some(LineScan::Malformed);
                }
                walk.segment_start = after_brace;
            }
            _ => {}
        }
    }
    None
}

/// Recognise a `<<EOT` / `<<-EOT` opener at the `<` at `idx` and hand it to the tracker.
fn open_heredoc_at(line: &str, idx: usize, heredoc: &mut HeredocTracker) -> bool {
    let Some((terminator, indented)) = line
        .get(idx.saturating_add(1)..)
        .and_then(|rest| rest.strip_prefix('<'))
        .and_then(heredoc_terminator)
    else {
        return false;
    };
    heredoc.open(Heredoc { terminator: terminator.to_owned(), indented });
    true
}

/// HCL identifiers are UAX #31, so terminators use `XID_Start` (plus `_`): `<<終端` is legal.
fn is_heredoc_ident_start(c: char) -> bool {
    unicode_ident::is_xid_start(c) || c == '_'
}

/// `XID_Continue` already covers `_`; HCL adds `-`.
fn is_heredoc_ident_char(c: char) -> bool {
    unicode_ident::is_xid_continue(c) || c == '-'
}

/// The terminator of a heredoc opener given the text after `<<`, and whether `<<-` was used;
/// `None` when no identifier follows. Both stages recognise openers with it.
fn heredoc_terminator(after_marker: &str) -> Option<(&str, bool)> {
    let indented = after_marker.starts_with('-');
    let rest = after_marker.strip_prefix('-').unwrap_or(after_marker);
    let mut end = 0usize;
    for (idx, ch) in rest.char_indices() {
        let ok = if idx == 0 { is_heredoc_ident_start(ch) } else { is_heredoc_ident_char(ch) };
        if !ok {
            break;
        }
        // Advance by the character's own width so a multi-byte identifier
        // char leaves `end` on a char boundary.
        end = idx.saturating_add(ch.len_utf8());
    }
    if end == 0 {
        None
    } else {
        rest.get(..end).map(|term| (term, indented))
    }
}

/// The `required_version` in `line[start..end]`, only at the top level of a `terraform` block.
fn required_version_here(
    line: &str,
    start: usize,
    end: usize,
    stack: &BlockStack,
) -> Option<String> {
    if !matches!(stack.as_slice(), [Some(name)] if name == "terraform") {
        return None;
    }
    let fragment = line.get(start..end)?;
    parse_required_version_assignment(fragment).map(ToOwned::to_owned)
}

/// Parse `required_version = "…"` from a brace-free fragment. Only double-quoted values count,
/// and any trailing content disqualifies (comments are already blanked).
fn parse_required_version_assignment(fragment: &str) -> Option<&str> {
    let rest = fragment.trim().strip_prefix("required_version")?;
    let rest = rest.trim_start().strip_prefix('=')?;
    let rest = rest.trim_start().strip_prefix('"')?;
    let (value, after_close) = rest.split_once('"')?;
    if !after_close.trim().is_empty() {
        return None;
    }
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// Makes an extracted value safe to render, or drops it.
///
/// Control characters and over-long values are dropped, never stripped or truncated: the value
/// reaches the terminal unescaped, and a spliced or cut value would render something the
/// manifest never stated.
fn sanitize_required_version(value: &str, source: &str) -> Option<String> {
    if ops_about::text_util::contains_control_chars(value) {
        tracing::warn!(
            source = ?source,
            len = value.len(),
            "required_version contains control or Unicode formatting codepoints; dropping the value"
        );
        return None;
    }
    let char_len = value.chars().count();
    if char_len > REQUIRED_VERSION_MAX_LEN {
        tracing::warn!(
            source = ?source,
            original_len = char_len,
            cap = REQUIRED_VERSION_MAX_LEN,
            "required_version value exceeds cap; dropping the value"
        );
        return None;
    }
    Some(value.to_string())
}

/// Leading identifier of a block opener from the text before its `{`; `None` when the brace
/// is not a named block opener.
fn block_open_ident(prefix: &str) -> Option<&str> {
    let prefix = prefix.trim();
    // `aws = {` is an object-valued attribute, not a block opener.
    if prefix.contains('=') {
        return None;
    }
    let bytes = prefix.as_bytes();
    let mut end = 0usize;
    while let Some(&b) = bytes.get(end) {
        let ok = if end == 0 {
            b.is_ascii_alphabetic() || b == b'_'
        } else {
            b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
        };
        if !ok {
            break;
        }
        // The loop guard keeps `end < bytes.len()`, so this is exactly `+ 1`.
        end = end.saturating_add(1);
    }
    if end == 0 {
        return None;
    }
    // ASCII bytes from the start, so `end` is always a char boundary.
    prefix.get(..end)
}

/// Blank every HCL comment (`#`, `//`, `/* … */`) with spaces, preserving offsets and newlines.
///
/// All forms resolve in one pass outside strings because they interact (`# see https://x/*y`
/// must not open a block comment), as in terraform's lexer. Strings step through the shared
/// [`QuotedString`] and heredoc bodies pass through verbatim via the shared [`HeredocTracker`];
/// an unterminated heredoc is left to the structural scan so it has one reporter.
/// Returns [`Cow::Borrowed`] when no comment introducer appears at all.
fn strip_comments(content: &str) -> (Cow<'_, str>, StripEof) {
    if !content.contains("/*") && !content.contains('#') && !content.contains("//") {
        return (Cow::Borrowed(content), StripEof::Clean);
    }
    let mut out = String::with_capacity(content.len());
    let mut state = StripState::default();
    for line in content.split_inclusive('\n') {
        strip_one_line(line, &mut state, &mut out);
    }
    // A file ending mid-string with no final newline never trips the line-local reset.
    if state.string.is_open() {
        state.eof = StripEof::UnterminatedString;
    }
    // An open `/*` blanked the rest of the file as comment.
    if state.in_block_comment {
        state.eof = StripEof::UnterminatedBlockComment;
    }
    (Cow::Owned(out), state.eof)
}

#[derive(Default)]
struct StripState {
    heredoc: HeredocTracker,
    string: QuotedString,
    in_block_comment: bool,
    eof: StripEof,
}

/// Strip one line (with its newline, if any). A `/*` continued from an earlier line is
/// blanked before heredoc classification, so a comment straddling the handoff swallows it.
fn strip_one_line(line: &str, state: &mut StripState, out: &mut String) {
    let text = line.strip_suffix('\n').unwrap_or(line);
    let newline = line.get(text.len()..).unwrap_or_default();
    let started_in_block_comment = state.in_block_comment;
    let mut chars = text.chars();
    if state.in_block_comment {
        if !blank_block_comment_line(&mut chars, out) {
            out.push_str(newline);
            return;
        }
        state.in_block_comment = false;
    }
    // Classification is a line-start question: a line that began inside a block comment is
    // never body.
    if !started_in_block_comment && state.heredoc.consumes_line(text) {
        // A heredoc body is a string literal: its `#` lines are not HCL comments.
        out.push_str(text);
        out.push_str(newline);
        return;
    }
    strip_code_chars(&mut chars, state, out);
    // Strings are line-local: report and reset one still open at the newline. A final line
    // without one is left for [`strip_comments`]' end-of-input check.
    if state.string.is_open() && !newline.is_empty() {
        state.string.reset();
        state.eof = StripEof::UnterminatedString;
    }
    out.push_str(newline);
}

/// The char-level stage of [`strip_one_line`]: blank comments outside strings.
fn strip_code_chars(chars: &mut std::str::Chars<'_>, state: &mut StripState, out: &mut String) {
    while let Some(c) = chars.next() {
        if state.string.is_open() {
            out.push(c);
            if state.string.step(c, chars.as_str()) {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            continue;
        }
        match c {
            '"' => {
                state.string.open();
                out.push('"');
            }
            '#' => blank_line_comment(chars, out, 1),
            '/' if chars.as_str().starts_with('/') => {
                chars.next();
                blank_line_comment(chars, out, 2);
            }
            '/' if chars.as_str().starts_with('*') => {
                chars.next();
                out.push(' ');
                out.push(' ');
                if !blank_block_comment_line(chars, out) {
                    state.in_block_comment = true;
                }
            }
            '<' if chars.as_str().starts_with('<') => {
                push_heredoc_opener(chars, out, &mut state.heredoc);
            }
            _ => out.push(c),
        }
    }
}

/// Recognise and re-emit a heredoc opener verbatim, handing it to the shared tracker.
fn push_heredoc_opener(
    chars: &mut std::str::Chars<'_>,
    out: &mut String,
    heredoc: &mut HeredocTracker,
) {
    out.push('<');
    let _ = chars.next();
    out.push('<');
    // `Chars::as_str` borrows the line, not the iterator, so the matched
    // terminator outlives the reassignment below.
    let after_marker = chars.as_str();
    if let Some((terminator, indented)) = heredoc_terminator(after_marker) {
        // The match is a char-boundary prefix of `after_marker`, so both `get`s succeed.
        let consumed = usize::from(indented).saturating_add(terminator.len());
        if let (Some(opener), Some(rest)) =
            (after_marker.get(..consumed), after_marker.get(consumed..))
        {
            out.push_str(opener);
            heredoc.open(Heredoc { terminator: terminator.to_owned(), indented });
            *chars = rest.chars();
        }
    }
}

/// End-of-input state of [`strip_comments`] for the constructs only it owns.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum StripEof {
    #[default]
    Clean,
    UnterminatedBlockComment,
    UnterminatedString,
}

impl StripEof {
    const fn refusal(self) -> Option<Refusal> {
        match self {
            Self::Clean => None,
            Self::UnterminatedBlockComment => Some(Refusal::UnterminatedBlockComment),
            Self::UnterminatedString => Some(Refusal::UnterminatedString),
        }
    }
}

/// Blank a `#` / `//` comment to end of line; `marker_len` spaces replace the consumed
/// introducer so byte offsets do not shift.
fn blank_line_comment(chars: &mut std::str::Chars<'_>, out: &mut String, marker_len: usize) {
    for _ in 0..marker_len {
        out.push(' ');
    }
    for _ in chars.by_ref() {
        out.push(' ');
    }
}

/// Blank the rest of a block comment on this line; `false` means it continues past it.
fn blank_block_comment_line(chars: &mut std::str::Chars<'_>, out: &mut String) -> bool {
    while let Some(inner) = chars.next() {
        if inner == '*' && chars.as_str().starts_with('/') {
            chars.next();
            out.push(' ');
            out.push(' ');
            return true;
        }
        out.push(' ');
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_core::test_utils::capture_warn;

    #[test]
    fn extract_required_version_from_content() {
        let content = r#"terraform {
  required_version = "~> 1.0"
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.0".to_string()));
    }

    #[test]
    fn extract_required_version_skips_comments() {
        let content = r#"terraform {
# required_version = "skip"
// required_version = "also skip"
required_version = ">= 1.5"
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_none_when_absent() {
        assert_eq!(extract_required_version("resource \"test\" \"x\" {}\n", "test.tf"), None);
    }

    #[test]
    fn extract_required_version_ignores_non_terraform_blocks() {
        let content = r#"
module "spurious" {
  required_version = ">= 99.0"
  source = "./modules/x"
}

terraform {
  required_version = "~> 1.5"
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_returns_none_when_only_inside_non_terraform_block() {
        let content = r#"
provider "aws" {
  required_version = ">= 1.0"
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), None);
    }

    #[test]
    fn extract_required_version_rejects_nested_inside_terraform() {
        let content = r#"
terraform {
  required_providers {
    required_version = "5.0"
  }
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), None);
    }

    #[test]
    fn extract_required_version_strips_trailing_hash_comment() {
        assert_eq!(
            extract_required_version(
                "terraform {\nrequired_version = \">= 1.5\" # patch needed\n}\n",
                "test.tf"
            ),
            Some(">= 1.5".to_string())
        );
    }

    #[test]
    fn extract_required_version_strips_trailing_slash_comment() {
        assert_eq!(
            extract_required_version(
                "terraform {\nrequired_version = \">= 1.5\" // note\n}\n",
                "test.tf"
            ),
            Some(">= 1.5".to_string())
        );
    }

    #[test]
    fn extract_required_version_keeps_hash_inside_quotes() {
        assert_eq!(
            extract_required_version(
                "terraform {\nrequired_version = \">= 1.5 # marker\"\n}\n",
                "test.tf"
            ),
            Some(">= 1.5 # marker".to_string())
        );
    }

    #[test]
    fn extract_required_version_rejects_bare_value() {
        assert_eq!(
            extract_required_version(
                "terraform {\nrequired_version = >= 1.5 # comment\n}\n",
                "test.tf"
            ),
            None
        );
    }

    #[test]
    fn extract_required_version_rejects_single_quoted() {
        assert_eq!(
            extract_required_version("terraform {\nrequired_version = '>= 1.5'\n}\n", "test.tf"),
            None
        );
    }

    #[test]
    fn extract_required_version_caps_overlong_value() {
        let long = format!("{}!= 1.5.3", ">= 1.0, ".repeat(10));
        assert!(long.chars().count() > REQUIRED_VERSION_MAX_LEN);
        let content = format!("terraform {{\nrequired_version = \"{long}\"\n}}\n");
        let logs = capture_warn(|| {
            assert_eq!(extract_required_version(&content, "test.tf"), None);
        });
        assert!(logs.contains("exceeds cap"), "expected the cap breadcrumb, got: {logs}");
        assert!(logs.contains("test.tf"), "the warn must name the file, got: {logs}");
    }

    #[test]
    fn extract_required_version_keeps_value_at_cap() {
        let at_cap = "v".repeat(REQUIRED_VERSION_MAX_LEN);
        let content = format!("terraform {{\nrequired_version = \"{at_cap}\"\n}}\n");
        assert_eq!(extract_required_version(&content, "test.tf"), Some(at_cap));
    }

    #[test]
    fn extract_required_version_skips_block_comment() {
        let content = r#"terraform {
  /* required_version = ">= 99.0" */
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), None);
    }

    #[test]
    fn extract_required_version_uses_live_value_after_block_comment() {
        let content = "terraform {\n  /* TODO bump\n     required_version = \">= 99\" */ required_version = \"~> 1.5\"\n}\n";
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_keeps_block_comment_marker_inside_quotes() {
        let content = "terraform {\nrequired_version = \"~> 1.5 /* not a comment */\"\n}\n";
        assert_eq!(
            extract_required_version(content, "test.tf"),
            Some("~> 1.5 /* not a comment */".to_string())
        );
    }

    #[test]
    fn extract_required_version_after_object_valued_required_providers() {
        let content = r#"terraform {
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
    random = {
      source = "hashicorp/random"
    }
  }
  required_version = ">= 1.5"
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_before_object_valued_required_providers() {
        let content = r#"terraform {
  required_version = ">= 1.5"
  required_providers {
    aws = {
      source = "hashicorp/aws"
    }
  }
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_after_nested_object_attributes() {
        let content = r#"terraform {
  cloud {
    organization = "acme"
    workspaces = { name = "prod" }
  }
  required_version = "~> 1.6"
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.6".to_string()));
    }

    #[test]
    fn extract_required_version_rejects_unbalanced_closing_brace() {
        let content = "}\nterraform {\n  required_version = \">= 1.5\"\n}\n";
        assert_eq!(extract_required_version(content, "test.tf"), None);
    }

    #[test]
    fn extract_required_version_after_heredoc_with_a_bare_closing_brace() {
        let content = concat!(
            "locals {\n",
            "  script = <<-EOT\n",
            "    if [ -f x ]; then\n",
            "      echo hi\n",
            "    }\n",
            "  EOT\n",
            "}\n",
            "terraform {\n",
            "  required_version = \">= 1.5\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_after_heredoc_with_a_hash_line() {
        let content = concat!(
            "locals {\n",
            "  script = <<EOT\n",
            "# not an HCL comment - a shell comment inside a string value\n",
            "EOT\n",
            "}\n",
            "terraform {\n",
            "  required_version = \"~> 1.6\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.6".to_string()));
    }

    /// The shared recogniser is the oracle; `scan_line`'s heredoc state and the survival of a
    /// `#` line under `strip_comments` are the two observations.
    #[test]
    fn both_stages_recognise_the_same_heredoc_openers() {
        for after_marker in [
            "EOT",          // the ordinary spelling
            "-EOT",         // indent-stripping
            "_x",           // `_` is a legal start
            "a-b",          // HCL adds `-` to XID_Continue
            "終端",         // identifiers are Unicode
            "e\u{301}nd",   // …including decomposed forms
            "EOT trailing", // the terminator stops at the first non-ident
            "\"EOT\"",      // quoted openers are not supported by either side
            " EOT",         // no space is allowed before the terminator
            "-",            // `<<-` with nothing after it opens nothing
            "",             // a bare `<<`
            "1BAD",         // XID_Start excludes digits
            "#x",           // `<<#` is a comment introducer, not an opener
        ] {
            let expected = heredoc_terminator(after_marker);

            let mut state = ScanState::new();
            let _ = scan_line(&format!("x = <<{after_marker}"), &mut state);
            assert_eq!(
                state.heredoc.is_open(),
                expected.is_some(),
                "scan_line disagrees with heredoc_terminator on `<<{after_marker}`"
            );

            // A `#` line is blanked unless it sits inside a heredoc body, so
            // its survival is the observable proof `strip_comments` opened one.
            let content = format!("x = <<{after_marker}\n# body\n");
            let (stripped, _) = strip_comments(&content);
            assert_eq!(
                stripped.contains("# body"),
                expected.is_some(),
                "strip_comments disagrees with heredoc_terminator on `<<{after_marker}`"
            );
        }
    }

    #[test]
    fn strip_comments_emits_the_heredoc_opener_verbatim() {
        let content = "x = <<-終端\n# body\n終端\n# real\n";
        let (stripped, _) = strip_comments(content);
        assert!(
            stripped.starts_with("x = <<-終端\n# body\n終端\n"),
            "opener and body must round-trip unchanged; got: {stripped}"
        );
        assert!(
            !stripped.contains("real"),
            "a comment after the heredoc must still be blanked; got: {stripped}"
        );
    }

    #[test]
    fn strip_comments_leaves_heredoc_bodies_verbatim() {
        let content = concat!(
            "locals {\n",
            "  script = <<-EOT\n",
            "    # shell comment\n",
            "    glob=/*   // not a comment either\n",
            "  EOT\n",
            "}\n",
            "# a real comment\n",
        );
        let (stripped, _) = strip_comments(content);
        assert!(
            stripped.contains("    # shell comment\n")
                && stripped.contains("    glob=/*   // not a comment either\n"),
            "heredoc body must survive intact; got: {stripped}"
        );
        assert!(
            !stripped.contains("a real comment"),
            "an HCL comment outside the heredoc must still be blanked; got: {stripped}"
        );
    }

    #[test]
    fn strip_comments_block_comment_straddling_the_heredoc_handoff() {
        let content = "x = <<EOT /* c\nc */ t\nbody\nEOT\n# real\n";
        let (stripped, eof) = strip_comments(content);
        assert_eq!(eof, StripEof::Clean);
        assert_eq!(
            stripped, "x = <<EOT     \n     t\nbody\nEOT\n      \n",
            "comment continuation blanked, body verbatim from the next line; got: {stripped:?}"
        );
    }

    #[test]
    fn strip_comments_passes_crlf_heredoc_bodies_through() {
        let content = "x = <<EOT\r\nbody\r\nEOT\r\n# real\r\n";
        let (stripped, eof) = strip_comments(content);
        assert_eq!(eof, StripEof::Clean);
        assert!(
            stripped.contains("body\r\nEOT\r\n"),
            "CRLF body and terminator must survive verbatim; got: {stripped:?}"
        );
        assert!(
            !stripped.contains("real"),
            "a CRLF comment after the heredoc must still be blanked; got: {stripped:?}"
        );
    }

    #[test]
    fn extract_required_version_after_heredoc_with_a_bare_opening_brace() {
        let content = concat!(
            "locals {\n",
            "  policy = <<EOT\n",
            "{ \"Statement\": [] \n",
            "EOT\n",
            "}\n",
            "terraform {\n",
            "  required_version = \">= 1.9\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.9".to_string()));
    }

    #[test]
    fn extract_required_version_after_a_unicode_heredoc_terminator() {
        let content = concat!(
            "locals {\n",
            "  script = <<終端\n",
            "# not an HCL comment\n",
            "if [ -f x ]; then }\n",
            "終端\n",
            "}\n",
            "terraform {\n",
            "  required_version = \">= 1.7\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.7".to_string()));
    }

    #[test]
    fn extract_required_version_after_a_decomposed_unicode_heredoc_terminator() {
        let content = concat!(
            "locals {\n",
            "  script = <<e\u{301}\n",
            "# not an HCL comment\n",
            "if [ -f x ]; then }\n",
            "e\u{301}\n",
            "}\n",
            "terraform {\n",
            "  required_version = \">= 1.10\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.10".to_string()));
    }

    #[test]
    fn a_precomposed_terminator_is_not_closed_by_its_decomposed_spelling() {
        let content = concat!(
            "locals {\n",
            "  script = <<\u{e9}\n",
            "e\u{301}\n",
            "}\n",
            "\u{e9}\n",
            "}\n",
            "terraform {\n",
            "  required_version = \">= 1.11\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.11".to_string()));
    }

    #[test]
    fn a_plain_heredoc_is_not_closed_by_an_indented_terminator() {
        let content = concat!(
            "locals {\n",
            "  script = <<EOT\n",
            "  EOT\n",
            "if [ -f x ]; then }\n",
            "EOT\n",
            "}\n",
            "terraform {\n",
            "  required_version = \">= 1.8\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.8".to_string()));
    }

    #[test]
    fn an_indented_heredoc_is_closed_by_an_indented_terminator() {
        let content = concat!(
            "locals {\n",
            "  script = <<-EOT\n",
            "    echo hi }\n",
            "  EOT\n",
            "}\n",
            "terraform {\n",
            "  required_version = \">= 1.9\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.9".to_string()));
    }

    #[test]
    fn strip_comments_keeps_a_plain_heredoc_open_past_an_indented_terminator() {
        let content = concat!("x = <<EOT\n", "  EOT\n", "# still inside the body\n", "EOT\n",);
        let (stripped, _) = strip_comments(content);
        assert!(
            stripped.contains("# still inside the body"),
            "body must survive intact; got: {stripped}"
        );
    }

    #[test]
    fn extract_required_version_after_a_non_heredoc_less_than() {
        let content = concat!(
            "locals {\n",
            "  cmp = 1 < 2\n",
            "}\n",
            "terraform {\n",
            "  required_version = \">= 1.4\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.4".to_string()));
    }

    #[test]
    fn extract_required_version_with_commented_block_opener() {
        let content =
            "terraform { # pinned for the shared modules\n  required_version = \">= 1.5\"\n}\n";
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_with_slash_commented_block_opener() {
        let content = "terraform { // pinned\n  required_version = \"~> 1.5\"\n}\n";
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_with_same_line_closing_brace() {
        let content = "terraform {\n  required_version = \">= 1.5\" }\n";
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_ignores_block_marker_inside_line_comment() {
        let content =
            "terraform {\n  # see https://example.com/*note\n  required_version = \"~> 1.5\"\n}\n";
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_ignores_unbalanced_quote_in_line_comment() {
        let content = concat!(
            "terraform {\n",
            "  # don't use \"old style\n",
            "  /* required_version = \">= 99.0\" */\n",
            "  required_version = \"~> 1.5\"\n",
            "}\n"
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_drops_value_with_ansi_escape() {
        let content =
            "terraform {\n  required_version = \"1.0\u{1b}[2J\u{1b}[31mCOMPROMISED\"\n}\n";
        assert!(content.len() < 128, "the payload fits under the cap");
        assert_eq!(extract_required_version(content, "test.tf"), None);
    }

    #[test]
    fn extract_required_version_drops_value_with_cr_and_bel() {
        assert_eq!(
            extract_required_version(
                "terraform {\n  required_version = \"1.0\rfake\u{7}\"\n}\n",
                "test.tf"
            ),
            None
        );
    }

    #[test]
    fn extract_required_version_keeps_ordinary_constraint() {
        assert_eq!(
            extract_required_version(
                "terraform {\n  required_version = \">= 1.0, < 2.0\"\n}\n",
                "test.tf"
            ),
            Some(">= 1.0, < 2.0".to_string())
        );
    }

    #[test]
    fn strip_comments_borrows_when_no_comment_present() {
        let content = "terraform {\n  required_version = \">= 1.5\"\n}\n";
        assert!(matches!(strip_comments(content).0, Cow::Borrowed(_)));
        assert!(matches!(strip_comments("terraform { # note\n}\n").0, Cow::Owned(_)));
    }

    #[test]
    fn extract_required_version_reports_unterminated_heredoc() {
        let content =
            concat!("locals {\n", "  script = <<EOT\n", "body that never sees its terminator\n",);
        let mut out = None;
        let logs = capture_warn(|| out = extract_required_version(content, "test.tf"));
        assert_eq!(out, None);
        assert!(
            logs.contains("unterminated heredoc"),
            "warn should name the unterminated heredoc, got: {logs}"
        );
    }

    #[test]
    fn extract_required_version_reports_unterminated_block_comment() {
        let content = "terraform {\n  required_version = \">= 1.5\"\n}\n/* trailing note\n";
        let mut out = None;
        let logs = capture_warn(|| out = extract_required_version(content, "test.tf"));
        assert_eq!(out, None);
        assert!(
            logs.contains("unterminated") && logs.contains("comment"),
            "warn should name the unterminated block comment, got: {logs}"
        );
    }

    #[test]
    fn extract_required_version_reports_unterminated_string() {
        let content = concat!(
            "terraform {\n",
            "  description = \"open\n",
            "  required_version = \">= 1.5\"\n",
            "}\n",
        );
        let mut out = None;
        let logs = capture_warn(|| out = extract_required_version(content, "test.tf"));
        assert_eq!(out, None);
        assert!(
            logs.contains("unterminated") && logs.contains("string"),
            "warn should name the unterminated string, got: {logs}"
        );
    }

    #[test]
    fn extract_required_version_reports_unclosed_block() {
        let content = "locals {\n  x = 1\n";
        let mut out = None;
        let logs = capture_warn(|| out = extract_required_version(content, "test.tf"));
        assert_eq!(out, None);
        assert!(
            logs.contains("unclosed block"),
            "warn should name the unclosed block, got: {logs}"
        );
    }

    #[test]
    fn extract_required_version_refuses_constraint_from_unclosed_block() {
        let content = "terraform {\n  required_version = \">= 1.5\"\n";
        let mut out = None;
        let logs = capture_warn(|| out = extract_required_version(content, "test.tf"));
        assert_eq!(out, None);
        assert!(
            logs.contains("unclosed block"),
            "warn should name the unclosed block, got: {logs}"
        );
    }

    #[test]
    fn extract_required_version_reports_string_open_at_eof_without_newline() {
        let content = "# note\nterraform {\n  description = \"open";
        let mut out = None;
        let logs = capture_warn(|| out = extract_required_version(content, "test.tf"));
        assert_eq!(out, None);
        assert!(
            logs.contains("unterminated") && logs.contains("string"),
            "warn should name the unterminated string, got: {logs}"
        );
    }

    #[test]
    fn string_state_is_line_local_in_both_stages() {
        // scan_line: an unterminated `"` on one line must not swallow the
        // next line's structure.
        let mut state = ScanState::new();
        let _ = scan_line("desc = \"open", &mut state);
        let _ = scan_line("terraform {", &mut state);
        assert!(
            matches!(state.stack.as_slice(), [Some(name)] if name == "terraform"),
            "scan_line string state must not cross lines: {:?}",
            state.stack
        );

        // strip_comments: the same line's string ends at the newline, so a
        // comment on the next line is still blanked — cross-line string
        // state would keep it verbatim for the rest of the file — and the
        // malformation is reported.
        let (stripped, eof) = strip_comments("desc = \"open\n# gone\n");
        assert!(
            !stripped.contains("# gone"),
            "comment after an unterminated string line must still be blanked; got: {stripped}"
        );
        assert_eq!(eof, StripEof::UnterminatedString);
    }

    #[test]
    fn extract_required_version_next_to_interpolation_with_escaped_nested_quote() {
        let content = r#"locals {
  x = "${replace(var.x, "\"", "")}"
}
terraform {
  required_version = ">= 1.5"
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_next_to_interpolation_with_brace_in_nested_string() {
        let content = r#"terraform {
  x = "${format("%s}", var.y)}"
  required_version = "~> 1.6"
}
"#;
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.6".to_string()));
    }

    #[test]
    fn escaped_interpolation_marker_opens_nothing() {
        let content =
            "terraform {\n  x = \"$${not_an_interpolation\"\n  required_version = \"1.7\"\n}\n";
        assert_eq!(extract_required_version(content, "test.tf"), Some("1.7".to_string()));
    }

    #[test]
    fn three_consecutive_markers_before_a_brace_open_nothing() {
        for marker in ['$', '%'] {
            let content = format!(
                "terraform {{\n  x = \"{marker}{marker}{marker}{{\"\n  required_version = \"1.7\"\n}}\n"
            );
            assert_eq!(
                extract_required_version(&content, "test.tf"),
                Some("1.7".to_string()),
                "marker {marker}"
            );
        }
    }

    #[test]
    fn both_stages_agree_on_interpolated_string_boundaries() {
        let content = "locals {\n  x = \"${format(\"#%s}\", var.y)}\" # trailing\n}\n";

        let (stripped, eof) = strip_comments(content);
        assert_eq!(eof, StripEof::Clean);
        assert!(stripped.contains("\"#%s}\""), "nested string must stay verbatim; got: {stripped}");
        assert!(!stripped.contains("trailing"), "real comment must be blanked; got: {stripped}");

        let mut state = ScanState::new();
        for line in stripped.lines() {
            assert!(matches!(scan_line(line, &mut state), LineScan::Continue));
        }
        assert!(state.stack.is_empty(), "block stack must balance: {:?}", state.stack);
        assert_eq!(state.end_of_file_refusal(), None);

        // A comment inside `${ … }` holding a brace and a quote is part of
        // the string to both stages: the stripper keeps it verbatim, blanks
        // only the comment after the outer close, and the scan sees a
        // closed string and a balanced block.
        let content = "locals {\n  x = \"${1 /* { \" */}\" # trailing\n}\n";

        let (stripped, eof) = strip_comments(content);
        assert_eq!(eof, StripEof::Clean);
        assert!(
            stripped.contains("\"${1 /* { \" */}\""),
            "interpolation comment must stay verbatim; got: {stripped}"
        );
        assert!(!stripped.contains("trailing"), "real comment must be blanked; got: {stripped}");

        let mut state = ScanState::new();
        for line in stripped.lines() {
            assert!(matches!(scan_line(line, &mut state), LineScan::Continue));
        }
        assert!(state.stack.is_empty(), "block stack must balance: {:?}", state.stack);
        assert_eq!(state.end_of_file_refusal(), None);
    }

    #[test]
    fn extract_required_version_next_to_interpolation_with_brace_in_block_comment() {
        let content = "terraform {\n  x = \"${1 /* { */}\"\n  required_version = \">= 1.5\"\n}\n";
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }

    #[test]
    fn extract_required_version_next_to_interpolation_with_closing_brace_in_block_comment() {
        let content = concat!(
            "terraform {\n",
            "  x = \"${1 /* } \" */ + 2}\"\n",
            "  required_version = \"~> 1.6\"\n",
            "}\n",
        );
        assert_eq!(extract_required_version(content, "test.tf"), Some("~> 1.6".to_string()));
    }

    #[test]
    fn line_comment_inside_multi_line_interpolation_is_line_local_in_both_stages() {
        for marker in ["#", "//"] {
            let content = format!("x = \"${{foo( {marker} {{ \"\n  1)}}\"\nterraform {{\n");

            let (stripped, eof) = strip_comments(&content);
            assert_eq!(eof, StripEof::UnterminatedString, "marker {marker}");

            let mut state = ScanState::new();
            let mut lines = content.lines();
            assert!(matches!(
                scan_line(lines.next().unwrap_or_default(), &mut state),
                LineScan::UnterminatedString
            ));
            let _ = lines.next();
            let _ = scan_line(lines.next().unwrap_or_default(), &mut state);
            assert!(
                matches!(state.stack.as_slice(), [Some(name)] if name == "terraform"),
                "comment frame must not cross lines (marker {marker}): {:?}",
                state.stack
            );
            assert!(stripped.contains("terraform {"), "next line kept; got: {stripped}");
        }
    }

    #[test]
    fn block_comment_marker_in_plain_string_is_literal() {
        let content = "terraform {\n  x = \"a /* { b\"\n  required_version = \">= 1.5\"\n}\n";
        let (stripped, eof) = strip_comments(content);
        assert_eq!(eof, StripEof::Clean);
        assert!(stripped.contains("\"a /* { b\""), "marker must stay literal; got: {stripped}");
        assert_eq!(extract_required_version(content, "test.tf"), Some(">= 1.5".to_string()));
    }
}
