//! SGR token parsing and gated style application.
//!
//! The keyword grammar matches `indicatif` templates (`"bold cyan"`,
//! `"yellow.dim"`); unknown tokens are ignored so a misconfigured theme
//! degrades to plain text.

use std::borrow::Cow;

/// Wrap `text` in ANSI SGR codes derived from `spec`, if **stderr** is a TTY
/// (and `NO_COLOR` is unset) and the spec contains any recognized tokens.
///
/// Tests should call [`apply_style_gated`] directly.
#[must_use]
pub fn apply_style<'a>(text: &'a str, spec: &str) -> Cow<'a, str> {
    apply_style_gated(text, spec, color_enabled())
}

/// Whether this crate may emit SGR codes.
///
/// Gated on stderr alone, the only stream this crate renders to. Not
/// `ops_core::style::color_enabled`, whose stdout-or-stderr OR would fill
/// `ops verify 2> build.log` with escape codes when stdout is a TTY.
#[must_use]
pub fn color_enabled() -> bool {
    color_enabled_for(ops_core::style::stderr_is_terminal(), ops_core::style::no_color_env())
}

/// Pure resolver behind [`color_enabled`].
#[must_use]
pub const fn color_enabled_for(stderr_tty: bool, no_color: bool) -> bool {
    stderr_tty && !no_color
}

/// Same as [`apply_style`] but with explicit TTY gating — used in tests.
#[must_use]
pub fn apply_style_gated<'a>(text: &'a str, spec: &str, enabled: bool) -> Cow<'a, str> {
    if !enabled || spec.is_empty() {
        return Cow::Borrowed(text);
    }
    let codes = parse_spec(spec);
    if codes.is_empty() {
        return Cow::Borrowed(text);
    }
    Cow::Owned(format!("\x1b[{}m{}\x1b[0m", codes.join(";"), text))
}

fn parse_spec(spec: &str) -> Vec<&'static str> {
    spec.split([' ', '.']).filter(|s| !s.is_empty()).filter_map(token_code).collect()
}

/// Precompute the SGR prefix for `spec`.
///
/// Returns `None` when the spec contains no recognized tokens.
#[must_use]
pub fn precompute_sgr_prefix(spec: &str) -> Option<String> {
    let codes = parse_spec(spec);
    if codes.is_empty() {
        None
    } else {
        Some(format!("\x1b[{}m", codes.join(";")))
    }
}

/// Apply a precomputed SGR prefix to `text`.
///
/// The gate is an argument so a render entry point resolves `color_enabled`
/// once instead of re-reading `NO_COLOR` per styled segment.
#[must_use]
pub fn apply_with_prefix_gated<'a>(
    text: &'a str,
    prefix: Option<&str>,
    enabled: bool,
) -> Cow<'a, str> {
    if !enabled {
        return Cow::Borrowed(text);
    }
    prefix.map_or(Cow::Borrowed(text), |pfx| Cow::Owned(format!("{pfx}{text}\x1b[0m")))
}

fn token_code(token: &str) -> Option<&'static str> {
    Some(match token {
        "bold" => "1",
        "dim" => "2",
        "italic" => "3",
        "underline" => "4",
        "black" => "30",
        "red" => "31",
        "green" => "32",
        "yellow" => "33",
        "blue" => "34",
        "magenta" => "35",
        "cyan" => "36",
        "white" => "37",
        "bright_black" => "90",
        "bright_red" => "91",
        "bright_green" => "92",
        "bright_yellow" => "93",
        "bright_blue" => "94",
        "bright_magenta" => "95",
        "bright_cyan" => "96",
        "bright_white" => "97",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_spec_returns_borrowed_unchanged() {
        let out = apply_style_gated("hello", "", true);
        assert_eq!(out, "hello");
        assert!(matches!(out, Cow::Borrowed(_)));
    }

    #[test]
    fn disabled_tty_returns_borrowed_unchanged() {
        let out = apply_style_gated("hello", "bold green", false);
        assert_eq!(out, "hello");
        assert!(matches!(out, Cow::Borrowed(_)));
    }

    #[test]
    fn bold_green_emits_sgr() {
        let out = apply_style_gated("Done", "bold green", true);
        assert_eq!(out, "\x1b[1;32mDone\x1b[0m");
    }

    #[test]
    fn dot_separated_tokens_parse() {
        let out = apply_style_gated("x", "yellow.dim", true);
        assert_eq!(out, "\x1b[33;2mx\x1b[0m");
    }

    #[test]
    fn unknown_tokens_ignored() {
        let out = apply_style_gated("y", "not-a-color bold", true);
        assert_eq!(out, "\x1b[1my\x1b[0m");
    }

    #[test]
    fn only_unknown_tokens_returns_plain() {
        let out = apply_style_gated("y", "nope zzz", true);
        assert_eq!(out, "y");
        assert!(matches!(out, Cow::Borrowed(_)));
    }

    #[test]
    fn gate_ignores_stdout_and_follows_stderr() {
        // `2> build.log` from a terminal: theme is off, core's OR is on.
        assert!(!color_enabled_for(false, false));
        assert!(ops_core::style::color_enabled_from(true, false, false));
        assert!(color_enabled_for(true, false));
        assert!(!color_enabled_for(true, true));
        assert!(!color_enabled_for(false, true));
    }

    #[test]
    fn core_and_theme_color_subsystems_agree_on_enablement() {
        let theme_off = apply_style_gated("hi", "cyan", false);
        let core_off = ops_core::style::cyan_gated("hi", false);
        assert_eq!(theme_off, "hi");
        assert_eq!(core_off, "hi");
        let theme_on = apply_style_gated("hi", "cyan", true);
        let core_on = ops_core::style::cyan_gated("hi", true);
        assert_eq!(theme_on, "\x1b[36mhi\x1b[0m");
        assert_eq!(core_on, "\x1b[36mhi\x1b[0m");
    }

    #[test]
    fn bright_colors_map_to_9x() {
        let out = apply_style_gated("z", "bright_white", true);
        assert_eq!(out, "\x1b[97mz\x1b[0m");
    }
}
