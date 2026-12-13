//! ANSI escape stripping, visible-width measurement and width-bounded
//! truncation.
//!
//! The workspace's only ANSI grammar lives in [`AnsiPieces`]; every public
//! helper here (and `ops-cargo-update`, via [`strip_ansi_preserving_raw`])
//! consumes it, so grammar fixes land in one place.
//!
//! - **CSI**: any final byte in `0x40..=0x7E`; any character outside the CSI
//!   ranges ends it as unterminated, so a stray `ESC [` cannot swallow
//!   visible text up to the next ASCII letter.
//! - **OSC / DCS / SOS / PM / APC**: terminated by `BEL` or ST, so OSC-8
//!   hyperlinks do not count toward the width.
//! - **nF escapes**: space is excluded from the intermediates even though
//!   ECMA-48 allows it: `ESC` + space is what a stray `ESC` in captured text
//!   looks like, and consuming it would swallow the following word.
//! - **8-bit C1 introducers** are treated like their two-byte `ESC` forms.
//! - **Unterminated escapes** (end of input, scan cap, malformed, stray
//!   introducer) become [`Raw`](AnsiPiece::Raw) pieces rather than draining
//!   to end-of-string. The display helpers drop them (they measure zero
//!   columns); [`strip_ansi_preserving_raw`] keeps them for a downstream
//!   validator.
//!
//! Control characters and tab are yielded as plain chars and each policy
//! decides. The display helpers drop controls (a bare `\r` still moves the
//! cursor) and rewrite tab to [`TAB_REPLACEMENT`]: a tab measures zero
//! columns but the terminal advances to a tab stop, and these helpers see a
//! fragment, not its column offset, so they cannot honour the stop.
use std::borrow::Cow;
use std::str::Chars;

use unicode_width::UnicodeWidthChar;

/// One unit of the ANSI grammar.
enum AnsiPiece<'a> {
    Escape(&'a str),
    /// The bytes of an escape that never terminated, introducer included.
    Raw(&'a str),
    Char(char),
}

struct AnsiPieces<'a> {
    chars: Chars<'a>,
}

/// C0 except tab, `DEL`, and the C1 block; the C1 introducers are matched
/// by the parser before this is reached.
const fn is_droppable_control(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{8}' | '\u{a}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

const fn is_escape_introducer(c: char) -> bool {
    matches!(c, '\x1b' | '\u{90}' | '\u{98}' | '\u{9b}' | '\u{9d}' | '\u{9e}' | '\u{9f}')
}

/// What a tab is rewritten to by the display policies (see the module docs).
pub const TAB_REPLACEMENT: char = ' ';

const fn is_rewritten(c: char) -> bool {
    c == '\t' || is_droppable_control(c)
}

/// Bounds each CSI/nF scan so a runaway sequence cannot swallow trailing
/// visible text. Real CSI sequences are ~10 bytes.
const CSI_SCAN_CAP: usize = 64;

/// String-sequence bodies carry URLs (cargo's OSC-8 hyperlinks), so they get
/// a larger — still bounded — budget.
const STRING_SCAN_CAP: usize = 1024;

impl<'a> Iterator for AnsiPieces<'a> {
    type Item = AnsiPiece<'a>;

    fn next(&mut self) -> Option<AnsiPiece<'a>> {
        let rest = self.chars.as_str();
        let ch = self.chars.next()?;
        match ch {
            '\x1b' => Some(self.consume_escape(rest)),
            '\u{9b}' => Some(self.consume_csi(rest)),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => {
                Some(self.consume_string_terminated(rest))
            }
            c => Some(AnsiPiece::Char(c)),
        }
    }
}

impl<'a> AnsiPieces<'a> {
    fn consumed_from(&self, rest: &'a str) -> &'a str {
        let taken = rest.len().saturating_sub(self.chars.as_str().len());
        rest.get(..taken).unwrap_or(rest)
    }

    /// Peeks rather than takes so an `ESC` that begins nothing recognised
    /// leaves the following character for the main loop to re-emit.
    fn consume_escape(&mut self, rest: &'a str) -> AnsiPiece<'a> {
        match self.chars.clone().next() {
            Some('[') => {
                self.chars.next();
                self.consume_csi(rest)
            }
            Some(']' | 'P' | 'X' | '^' | '_') => {
                self.chars.next();
                self.consume_string_terminated(rest)
            }
            // nF-class; space is excluded, see the module docs.
            Some(c) if ('\u{21}'..='\u{2f}').contains(&c) => {
                self.chars.next();
                self.consume_nf(rest)
            }
            Some(c) if ('\u{30}'..='\u{7e}').contains(&c) => {
                self.chars.next();
                AnsiPiece::Escape(self.consumed_from(rest))
            }
            _ => AnsiPiece::Raw(self.consumed_from(rest)),
        }
    }

    /// A character outside the CSI ranges ends the scan as a Raw piece
    /// without being consumed, so the main loop re-emits it.
    fn consume_csi(&mut self, rest: &'a str) -> AnsiPiece<'a> {
        for _ in 0..CSI_SCAN_CAP {
            match self.chars.clone().next() {
                Some(c) if ('\u{40}'..='\u{7e}').contains(&c) => {
                    self.chars.next();
                    return AnsiPiece::Escape(self.consumed_from(rest));
                }
                Some(c) if ('\u{20}'..='\u{3f}').contains(&c) => {
                    self.chars.next();
                }
                Some(_) | None => break,
            }
        }
        AnsiPiece::Raw(self.consumed_from(rest))
    }

    /// An `ESC` that does not open an ST still ends the sequence.
    fn consume_string_terminated(&mut self, rest: &'a str) -> AnsiPiece<'a> {
        for _ in 0..STRING_SCAN_CAP {
            match self.chars.next() {
                Some('\x07' | '\u{9c}') => {
                    return AnsiPiece::Escape(self.consumed_from(rest));
                }
                Some('\x1b') => {
                    if self.chars.clone().next() == Some('\\') {
                        self.chars.next();
                    }
                    return AnsiPiece::Escape(self.consumed_from(rest));
                }
                Some(_) => {}
                None => break,
            }
        }
        AnsiPiece::Raw(self.consumed_from(rest))
    }

    /// As with CSI, a character outside the nF ranges is left unconsumed.
    fn consume_nf(&mut self, rest: &'a str) -> AnsiPiece<'a> {
        for _ in 0..CSI_SCAN_CAP {
            match self.chars.clone().next() {
                Some(c) if ('\u{30}'..='\u{7e}').contains(&c) => {
                    self.chars.next();
                    return AnsiPiece::Escape(self.consumed_from(rest));
                }
                Some(c) if ('\u{21}'..='\u{2f}').contains(&c) => {
                    self.chars.next();
                }
                Some(_) | None => break,
            }
        }
        AnsiPiece::Raw(self.consumed_from(rest))
    }
}

fn ansi_pieces(s: &str) -> AnsiPieces<'_> {
    AnsiPieces { chars: s.chars() }
}

/// Visible terminal width of `s` after stripping ANSI escapes.
///
/// Equivalent to `display_width(&strip_ansi(s))` without the allocation;
/// prefer it on hot paths.
#[must_use]
pub fn visible_width(s: &str) -> usize {
    ansi_pieces(s)
        .filter_map(|p| match p {
            AnsiPiece::Char('\t') => Some(1),
            AnsiPiece::Char(c) if is_droppable_control(c) => None,
            AnsiPiece::Char(c) => Some(c.width().unwrap_or(0)),
            AnsiPiece::Escape(_) | AnsiPiece::Raw(_) => None,
        })
        .fold(0usize, usize::saturating_add)
}

/// Remove every ANSI escape sequence and every control character from `s`,
/// rewriting tab to [`TAB_REPLACEMENT`].
///
/// The result is safe both to print and to measure.
#[must_use]
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    out.extend(ansi_pieces(s).filter_map(|p| match p {
        AnsiPiece::Char('\t') => Some(TAB_REPLACEMENT),
        AnsiPiece::Char(c) if is_droppable_control(c) => None,
        AnsiPiece::Char(c) => Some(c),
        AnsiPiece::Escape(_) | AnsiPiece::Raw(_) => None,
    }));
    out
}

/// Remove complete ANSI escape sequences from `s`, preserving everything
/// else verbatim, including unterminated escapes and control characters.
///
/// Keeping them lets a downstream validator reject the malformed line; use
/// [`strip_ansi`] for display-safe output.
#[must_use]
pub fn strip_ansi_preserving_raw(s: &str) -> Cow<'_, str> {
    if !s.chars().any(is_escape_introducer) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    for piece in ansi_pieces(s) {
        match piece {
            AnsiPiece::Escape(_) => {}
            AnsiPiece::Raw(raw) => out.push_str(raw),
            AnsiPiece::Char(c) => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// The single-column marker appended when [`truncate_to_width`] drops content.
pub const ELLIPSIS: char = '…';

const RESET: &str = "\x1b[0m";

/// Truncate `s` so its visible width is at most `max_cols`.
///
/// Escapes are preserved, with a reset appended after a cut so the terminal
/// is not left styled. Unterminated escapes, controls and tab are treated as
/// [`strip_ansi`] does, so `visible_width(&out) <= max_cols` always holds.
/// A cut spends the last column on [`ELLIPSIS`].
#[must_use]
pub fn truncate_to_width(s: &str, max_cols: usize) -> Cow<'_, str> {
    let fits = visible_width(s) <= max_cols;
    if fits && !s.chars().any(is_rewritten) {
        return Cow::Borrowed(s);
    }
    let mut budget = BodyBudget::new(fits, max_cols);
    let mut out = String::with_capacity(s.len());
    let mut had_escape = false;
    for piece in ansi_pieces(s) {
        let c = match piece {
            AnsiPiece::Escape(seq) => {
                had_escape = true;
                out.push_str(seq);
                continue;
            }
            // Zero columns in `visible_width`, so it must not survive here.
            AnsiPiece::Raw(_) => continue,
            AnsiPiece::Char('\t') => TAB_REPLACEMENT,
            AnsiPiece::Char(c) if is_droppable_control(c) => continue,
            AnsiPiece::Char(c) => c,
        };
        budget.push(&mut out, c);
    }
    if budget.truncated() && had_escape && !out.ends_with(RESET) {
        out.push_str(RESET);
    }
    Cow::Owned(out)
}

/// Visible-column budget for [`truncate_to_width`]'s emission loop.
struct BodyBudget {
    body_cols: usize,
    max_cols: usize,
    used: usize,
    truncated: bool,
}

impl BodyBudget {
    /// Reserves the last column for the ellipsis unless `s` already fits.
    const fn new(fits: bool, max_cols: usize) -> Self {
        let body_cols = if fits { max_cols } else { max_cols.saturating_sub(1) };
        Self { body_cols, max_cols, used: 0, truncated: false }
    }

    const fn truncated(&self) -> bool {
        self.truncated
    }

    /// The cut is marked in place so the ellipsis inherits the styling of
    /// the text it replaces and a trailing source reset still follows it.
    fn push(&mut self, out: &mut String, c: char) {
        if self.truncated {
            return;
        }
        let w = c.width().unwrap_or(0);
        if self.used.saturating_add(w) > self.body_cols {
            self.truncated = true;
            if self.max_cols > 0 {
                out.push(ELLIPSIS);
            }
            return;
        }
        self.used = self.used.saturating_add(w);
        out.push(c);
    }
}
