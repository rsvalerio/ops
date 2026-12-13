//! Error-block rendering: SGR wrapping rules around the rail/top/mid/bottom
//! glyphs, gutter geometry, and width invariance under unknown color specs.

use super::*;
use crate::render::render_error_block_gated;
use crate::style::visible_width;
use ops_core::config::theme_types::ErrorBlockChars;

fn icon_column_width() -> usize {
    ConfigurableTheme::new(ThemeConfig::compact()).icon_column_width()
}

fn render_with(chars: &ErrorBlockChars, enabled: bool) -> Vec<String> {
    let detail = ErrorDetail::new("exit status: 1".to_string(), vec![]);
    render_error_block_gated(&detail, icon_column_width(), chars, 0, enabled)
}

fn boxed_chars(color: &str) -> ErrorBlockChars {
    ErrorBlockChars {
        top: "┌─".into(),
        mid: "│".into(),
        bottom: "└─".into(),
        rail: "│".into(),
        color: color.into(),
    }
}

#[test]
fn error_block_color_wraps_top_mid_bottom_with_sgr_when_enabled() {
    let lines = render_with(&boxed_chars("red dim"), true);
    assert_eq!(lines.len(), 3, "top + message + bottom: {lines:?}");
    for line in &lines {
        assert!(line.contains('\x1b'), "glyph should carry SGR when color enabled: {line}");
    }
}

#[test]
fn error_block_rail_remains_unstyled_when_color_set() {
    let lines = render_with(&boxed_chars("red"), true);
    for line in &lines {
        assert!(line.starts_with('│'), "rail glyph must not be wrapped in SGR: {line}");
    }
}

#[test]
fn error_block_unknown_color_does_not_change_display_width() {
    let plain_lines = render_with(&boxed_chars(""), true);
    let colored_lines = render_with(&boxed_chars("not-a-color zzz"), true);
    assert_eq!(plain_lines.len(), colored_lines.len());
    for (p, c) in plain_lines.iter().zip(colored_lines.iter()) {
        assert_eq!(
            visible_width(p),
            visible_width(c),
            "layout must be invariant: plain={p} colored={c}"
        );
    }
}

/// The railless gutter is `icon_column_width + 3` spaces.
#[test]
fn error_block_gutter_width_tracks_icon_column_width() {
    let chars = ErrorBlockChars { rail: String::new(), ..boxed_chars("red") };
    let detail = ErrorDetail::new("exit status: 1".to_string(), vec![]);
    for icon_width in [1usize, 2, 4] {
        let lines = render_error_block_gated(&detail, icon_width, &chars, 0, true);
        let top = &lines[0];
        let leading = top.chars().take_while(|c| *c == ' ').count();
        assert_eq!(leading, icon_width + 3, "gutter must be icon_column_width + 3 spaces: {top:?}");
    }
}

#[test]
fn error_block_stderr_tail_branch_is_colored_and_indented() {
    let detail = ErrorDetail::new(
        "exit status: 1".to_string(),
        vec!["boom".to_string(), "kaboom".to_string()],
    );
    let chars = boxed_chars("red");
    let lines = render_error_block_gated(&detail, icon_column_width(), &chars, 0, true);
    // top + message + "stderr (last 2 lines):" + 2 entries + bottom
    assert_eq!(lines.len(), 6, "{lines:?}");
    assert!(
        crate::style::strip_ansi(&lines[2]).ends_with("stderr (last 2 lines):"),
        "{:?}",
        lines[2]
    );
    for line in &lines[2..5] {
        assert!(
            line.contains('\x1b'),
            "mid glyph on the stderr_tail branch must carry SGR: {line}"
        );
    }
    assert!(crate::style::strip_ansi(&lines[4]).ends_with("   kaboom"), "{:?}", lines[4]);

    let plain = render_error_block_gated(&detail, icon_column_width(), &chars, 0, false);
    for line in &plain {
        assert!(!line.contains('\x1b'), "gate off must be plain: {line}");
    }
}
