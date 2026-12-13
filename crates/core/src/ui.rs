//! Thin user-facing reporter for CLI diagnostics.
//!
//! Distinguishes three output channels:
//! - `tracing::{warn,info,debug}` — structured logs, filtered by `OPS_LOG_LEVEL`.
//! - `ops_core::ui::{note,warn,error}` — always-on user-facing messages on
//!   stderr with a consistent `ops: ...` prefix.
//! - Command output — always stdout.
//!
//! These helpers swallow broken-pipe errors (there is no recovery channel for
//! a failed stderr write), but keep the message format uniform so downstream
//! tooling can grep for "ops: error:" / "ops: warning:".

use std::fmt::Write as _;
use std::io::Write;

/// Sanitise a single line for stderr emission.
///
/// C0, DEL and C1 controls render as `\xNN`; every other codepoint
/// [`crate::text::is_unsafe_display_char`] rejects (`Cf`, `Zl`, `Zp`) renders as
/// `\u{NNNN}`. C1 is escaped because `U+009B`/`U+009D` are single-character
/// CSI/OSC; bidi controls are escaped because they can make a `--dry-run`
/// preview show a command that is not the one that runs.
///
/// TAB passes through: harmless on stderr, but it measures as zero columns, so
/// width-sensitive layouts must still use `ops-theme`'s `truncate_to_width`.
/// Callers split newlines first so each line gets its own prefix.
pub fn sanitise_line(line: &str, out: &mut String) {
    for ch in line.chars() {
        match ch {
            '\t' => out.push('\t'),
            // The `Cc` category: C0 (ESC included), DEL and C1.
            c if c.is_control() => {
                let _ = write!(out, "\\x{:02x}", u32::from(c));
            }
            c if crate::text::is_unsafe_display_char(c) => {
                let _ = write!(out, "\\u{{{:04x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
}

/// Owned form of [`sanitise_line`].
#[must_use]
pub fn sanitise_to_string(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    sanitise_line(line, &mut out);
    out
}

fn emit(level: &str, message: &str) {
    emit_to(level, message, &mut std::io::stderr().lock());
}

/// Writer-generic core of [`emit`], so tests can assert on the exact bytes.
pub(crate) fn emit_to<W: Write>(level: &str, message: &str, w: &mut W) {
    // Split on `\n` so an injected newline cannot forge a top-level `ops:` line,
    // and emit one `write_all`: piped stderr is unbuffered, so per-line writes
    // would cost N syscalls and could interleave with parallel writers.
    let mut buf =
        String::with_capacity(message.len().saturating_add(level.len()).saturating_add(8));
    let mut first = true;
    for line in message.split('\n') {
        let prefix = if first { "" } else { "  " };
        let _ = write!(buf, "ops: {level}: {prefix}");
        sanitise_line(line, &mut buf);
        buf.push('\n');
        first = false;
    }
    let _ = w.write_all(buf.as_bytes());
}

/// Print an informational note, e.g. `ops: note: ...`.
pub fn note(message: impl AsRef<str>) {
    emit("note", message.as_ref());
}

/// Print a warning, e.g. `ops: warning: ...`.
pub fn warn(message: impl AsRef<str>) {
    emit("warning", message.as_ref());
}

/// Print an error, e.g. `ops: error: ...`.
pub fn error(message: impl AsRef<str>) {
    emit("error", message.as_ref());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Routes through production `emit_to`, not a parallel copy.
    fn render(level: &str, message: &str) -> String {
        let mut out: Vec<u8> = Vec::new();
        emit_to(level, message, &mut out);
        String::from_utf8(out).expect("emit_to writes UTF-8")
    }

    #[test]
    fn plain_message_unchanged() {
        assert_eq!(render("error", "boom"), "ops: error: boom\n");
    }

    #[test]
    fn injected_newline_does_not_forge_top_level_line() {
        let out = render("error", "real\nops: warning: forged");
        let mut lines = out.lines();
        assert_eq!(lines.next(), Some("ops: error: real"));
        let second = lines.next().expect("continuation line");
        assert!(
            !second.starts_with("ops: warning:") && !second.starts_with("ops: error:  ops:"),
            "continuation must not start a forged ops: line, got {second:?}"
        );
        assert!(second.starts_with("ops: error:   "));
    }

    #[test]
    fn c1_control_characters_are_escaped() {
        let mut out = String::new();
        sanitise_line("a\u{9b}31mb\u{9d}c\u{80}", &mut out);
        assert_eq!(out, "a\\x9b31mb\\x9dc\\x80");
        assert!(!out.contains('\u{9b}'), "CSI must not survive: {out:?}");
    }

    #[test]
    fn bidi_controls_are_escaped() {
        let mut out = String::new();
        sanitise_line("rm \u{202e}txt.exe\u{202c} now\u{2066}x\u{2069}", &mut out);
        assert_eq!(out, "rm \\u{202e}txt.exe\\u{202c} now\\u{2066}x\\u{2069}");
        assert!(
            !out.chars().any(crate::text::is_unsafe_display_char),
            "no policy-rejected codepoint may survive: {out:?}"
        );
    }

    #[test]
    fn policy_rejected_non_controls_are_escaped() {
        let mut out = String::new();
        sanitise_line("a\u{2029}b\u{206a}c\u{ad}d\u{feff}e", &mut out);
        assert_eq!(out, "a\\u{2029}b\\u{206a}c\\u{00ad}d\\u{feff}e");
    }

    /// Neighbouring code points stay: not a blanket non-ASCII filter.
    #[test]
    fn characters_adjacent_to_the_escaped_ranges_pass_through() {
        let mut out = String::new();
        sanitise_line("\u{7e}\u{a0}\u{2065}\u{205f}caf\u{e9} 名前", &mut out);
        assert_eq!(out, "\u{7e}\u{a0}\u{2065}\u{205f}caf\u{e9} 名前");
    }

    #[test]
    fn ansi_and_control_bytes_are_escaped() {
        let out = render("error", "x\u{1b}[31mred\u{07}\u{0c}y");
        assert!(!out.contains('\u{1b}'));
        assert!(!out.contains('\u{07}'));
        assert!(!out.contains('\u{0c}'));
        assert!(out.contains("\\x1b"));
        assert!(out.contains("\\x07"));
        assert!(out.contains("\\x0c"));
    }

    #[test]
    fn multiline_chain_renders_as_indented_continuations() {
        let out = render("error", "outer\n  caused by: inner");
        let mut lines = out.lines();
        assert_eq!(lines.next(), Some("ops: error: outer"));
        assert_eq!(lines.next(), Some("ops: error:     caused by: inner"));
    }

    #[test]
    fn tab_is_preserved() {
        let out = render("note", "a\tb");
        assert!(out.contains("a\tb"));
    }

    /// `main.rs` renders `{e:#}` before calling [`error`]; ESC inside a nested
    /// cause must still be escaped.
    #[test]
    fn anyhow_chain_alternate_display_routed_through_emit_sanitises_inner_cause() {
        let hostile_path = "evil\u{1b}[2J\u{1b}[31m.txt";
        let inner = anyhow::anyhow!("loading {hostile_path}");
        let err = inner.context("init failed");
        let assembled = format!("{err:#}");
        let out = render("error", &assembled);
        assert!(!out.contains('\u{1b}'), "ESC must be escaped end-to-end: {out:?}");
        assert!(out.contains("\\x1b"), "ESC must be rendered as \\x1b: {out:?}");
        assert!(out.contains("init failed"), "outer context preserved: {out:?}");
        assert!(out.contains("loading"), "inner message preserved: {out:?}");
    }
}
