//! Text utilities: formatting, padding, truncation, and wrapping.

use ops_core::output::{detect_terminal_width, display_width};
use std::io::IsTerminal;
use unicode_segmentation::UnicodeSegmentation;

/// Returns the terminal width for layout: the OS window size on a TTY, then `COLUMNS`,
/// then a default. `COLUMNS` is often unset until the user first resizes.
#[must_use = "use the returned width for layout; it is not remembered between calls"]
pub fn get_terminal_width() -> usize {
    if std::io::stdout().is_terminal() {
        if let Some(width) = detect_terminal_width() {
            return width;
        }
    }
    parse_terminal_width(std::env::var("COLUMNS").ok().as_deref())
}

/// Parse a COLUMNS-style width source; pure, so tests need not mutate the process env.
#[must_use = "use the parsed width; the default fallback is applied here, not by the caller"]
pub fn parse_terminal_width(raw: Option<&str>) -> usize {
    raw.and_then(|s| s.parse().ok()).unwrap_or(120)
}

/// Trim an `Option<String>`'s body and drop empty results.
#[must_use = "use the trimmed value; discarding it drops the sanitised string"]
pub fn trim_nonempty(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Detect codepoints the display-safety policy rejects in an attacker-controllable value.
///
/// Delegates to [`ops_core::text::is_unsafe_display_char`], so a manifest field rejects exactly
/// what a git remote rejects. Callers drop the field rather than strip it: stripping would
/// splice the attacker's tail into a clickable URL (`https://demo.dev\nINJECT`).
#[must_use = "branch on the verdict; the input is left unvalidated"]
pub fn contains_control_chars(raw: &str) -> bool {
    ops_core::text::contains_unsafe_display_chars(raw)
}

/// URL schemes an About-card link may carry: the only two that render as a safe link on
/// every surface (terminal OSC 8, markdown, HTML, JSON).
const ALLOWED_URL_SCHEMES: [&str; 2] = ["https://", "http://"];

/// Whether `raw` carries an allowlisted URL scheme (`https://` or `http://`).
///
/// Manifest URLs are untrusted, so `javascript:`, `data:` or `file:` would become XSS or
/// exfiltration links. Scheme-less values are rejected rather than guessed; comparison is
/// ASCII-case-insensitive (RFC 3986 §3.1).
#[must_use = "branch on the verdict; the input is left unvalidated"]
pub fn has_allowed_url_scheme(raw: &str) -> bool {
    let trimmed = raw.trim_start();
    ALLOWED_URL_SCHEMES.iter().any(|scheme| {
        trimmed.get(..scheme.len()).is_some_and(|head| head.eq_ignore_ascii_case(scheme))
    })
}

/// Right-pad `s` with spaces to `width` display columns.
#[must_use = "use the padded string; it is a new allocation, not an in-place edit"]
pub fn pad_to_width_plain(s: &str, width: usize) -> String {
    // Cluster-aware width: char-summing over-counts ZWJ / VS-16 emoji and misaligns cards.
    let current_width = display_width(s);
    if current_width >= width {
        s.to_string()
    } else {
        format!("{}{}", s, " ".repeat(width.saturating_sub(current_width)))
    }
}

/// Truncate `s` to at most `max_width` display columns, appending `\u{2026}` when anything
/// was cut.
///
/// Measures grapheme clusters with the same [`display_width`] callers guard with; a cluster
/// is kept or dropped whole, so a ZWJ sequence is never split or over-counted.
#[must_use = "use the truncated string; it is a new allocation, not an in-place edit"]
pub fn truncate_to_width(s: &str, max_width: usize) -> String {
    // A zero-column budget has no room even for the ellipsis.
    if max_width == 0 {
        return String::new();
    }
    if display_width(s) <= max_width {
        return s.to_string();
    }
    let mut result = String::new();
    let mut width: usize = 0;

    for cluster in s.graphemes(true) {
        let cluster_width = display_width(cluster);
        if width.saturating_add(cluster_width) > max_width.saturating_sub(1) {
            result.push('\u{2026}');
            break;
        }
        result.push_str(cluster);
        width = width.saturating_add(cluster_width);
    }

    result
}

// Counts the characters `wrap_text` hands to `display_width`, so a test can pin that each
// word and emitted line is measured once. Thread-local because tests run in parallel;
// `//` because rustdoc drops doc comments on a macro invocation.
#[cfg(test)]
thread_local! {
    static WIDTH_CHARS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Single seam for every width measurement [`wrap_text`] makes.
fn measure_width(s: &str) -> usize {
    #[cfg(test)]
    WIDTH_CHARS.with(|c| c.set(c.get().saturating_add(s.chars().count())));
    display_width(s)
}

/// Read the characters measured since the last call and reset the counter.
#[cfg(test)]
fn take_width_chars() -> usize {
    WIDTH_CHARS.with(|c| c.replace(0))
}

/// Wrap `text` into at most `max_lines` lines whose `display_width` is at most `max_width`.
///
/// When lines run out, the last line ends in `\u{2026}` rather than silently dropping the
/// tail. Empty input or `max_lines == 0` returns an empty vector.
#[must_use = "render the returned lines; rewrapping the same input recomputes them"]
pub fn wrap_text(text: &str, max_width: usize, max_lines: usize) -> Vec<String> {
    if text.is_empty() || max_lines == 0 {
        return vec![];
    }

    let mut lines = Vec::new();
    let mut current_line = String::new();
    // Tracked incrementally so the accumulating line is never re-measured.
    let mut current_width: usize = 0;
    let mut truncated = false;

    for word in text.split_whitespace() {
        let word_width = measure_width(word);

        if current_line.is_empty() {
            current_line.push_str(word);
            current_width = word_width;
        } else if current_width.saturating_add(1).saturating_add(word_width) <= max_width {
            current_line.push(' ');
            current_line.push_str(word);
            current_width = current_width.saturating_add(1).saturating_add(word_width);
        } else {
            lines.push(std::mem::take(&mut current_line));
            current_line.push_str(word);
            current_width = word_width;

            if lines.len() >= max_lines {
                truncated = true;
                break;
            }
        }
    }

    if !current_line.is_empty() && lines.len() < max_lines {
        lines.push(current_line);
    } else if !current_line.is_empty() {
        truncated = true;
    }

    lines.truncate(max_lines);

    if truncated {
        mark_last_line_truncated(&mut lines, max_width);
    }
    enforce_line_width_limit(&mut lines, max_width);

    lines
}

/// Mark the last emitted line as truncated with `\u{2026}`, staying within `max_width`.
fn mark_last_line_truncated(lines: &mut [String], max_width: usize) {
    if let Some(last) = lines.last_mut() {
        // An unbreakable word may already have been truncated with an ellipsis.
        if !last.ends_with('\u{2026}') {
            let with_ellipsis = format!("{last}\u{2026}");
            *last = if measure_width(&with_ellipsis) <= max_width {
                with_ellipsis
            } else {
                truncate_to_width(&with_ellipsis, max_width)
            };
        }
    }
}

/// Enforce `display_width(line) <= max_width` on every line.
///
/// An unbreakable word wider than `max_width` can land on an intermediate line, so
/// truncating only the last line is not enough.
fn enforce_line_width_limit(lines: &mut [String], max_width: usize) {
    for line in lines {
        if measure_width(line) > max_width {
            *line = truncate_to_width(line, max_width);
        }
    }
}

/// Applies `styler` to `text` only when the output is an interactive TTY.
pub fn tty_style(
    text: &str,
    styler: fn(&str) -> std::borrow::Cow<'_, str>,
    is_tty: bool,
) -> String {
    if is_tty {
        styler(text).into_owned()
    } else {
        text.to_string()
    }
}

/// Pad `left` and `right` with spaces so they span a content area of
/// `target_content_width` columns (right-aligned right string, one trailing space).
#[must_use = "use the padded header; it is a new allocation, not an in-place edit"]
pub fn pad_header(left: &str, right: &str, target_content_width: usize) -> String {
    let left_display = display_width(left);
    let right_display = display_width(right);
    // Floor the separator at one space so an overflowing header never fuses the halves.
    let padding = target_content_width
        .saturating_sub(left_display.saturating_add(right_display).saturating_add(1))
        .max(1);
    format!("{}{}{} ", left, " ".repeat(padding), right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_core::output::display_width;

    /// `Cc` spans C0, DEL and C1, so no explicit DEL clause is needed.
    #[test]
    fn contains_control_chars_covers_c0_del_and_c1() {
        assert!(contains_control_chars("https://demo.dev\nINJECT"));
        assert!(contains_control_chars("https://demo.dev\u{1b}[31m"));
        assert!(
            contains_control_chars("https://demo.dev\u{007f}"),
            "DEL must still be rejected without the explicit clause"
        );
        assert!(contains_control_chars("https://demo.dev\u{0085}"), "C1 (NEL) must be rejected");
        assert!(!contains_control_chars("https://demo.dev/owner/repo"));
    }

    /// Manifest fields reject the same bidi / zero-width codepoints as the git remote path.
    #[test]
    fn contains_control_chars_rejects_bidi_and_zero_width() {
        assert!(
            contains_control_chars("https://host/\u{202e}fake/repo"),
            "U+202E RIGHT-TO-LEFT OVERRIDE must be rejected"
        );
        assert!(
            contains_control_chars("https://host/\u{200b}repo"),
            "U+200B ZERO WIDTH SPACE must be rejected"
        );
    }

    /// Only `http(s)` reach a rendered About link.
    #[test]
    fn has_allowed_url_scheme_allowlists_only_http_and_https() {
        assert!(has_allowed_url_scheme("https://demo.dev"));
        assert!(has_allowed_url_scheme("http://demo.dev"));
        assert!(has_allowed_url_scheme("HTTPS://demo.dev"));
        assert!(!has_allowed_url_scheme("javascript:fetch('https://evil.tld')"));
        assert!(!has_allowed_url_scheme("data:text/html;base64,AAAA"));
        assert!(!has_allowed_url_scheme("file:///etc/shadow"));
        assert!(!has_allowed_url_scheme("vbscript:x"));
        assert!(!has_allowed_url_scheme("ftp://demo.dev"));
    }

    /// A scheme-less value must be rejected rather than guessed at.
    #[test]
    fn has_allowed_url_scheme_rejects_scheme_less_and_short_values() {
        assert!(!has_allowed_url_scheme("example.com/x"));
        assert!(!has_allowed_url_scheme("//example.com/x"));
        assert!(!has_allowed_url_scheme(""));
        assert!(!has_allowed_url_scheme("http"));
        // Multi-byte prefix shorter than the scheme must not panic on slicing.
        assert!(!has_allowed_url_scheme("é"));
    }

    #[test]
    fn truncate_to_width_short_string() {
        assert_eq!(truncate_to_width("hello", 10), "hello");
    }

    #[test]
    fn truncate_to_width_exact_fit() {
        assert_eq!(truncate_to_width("hello", 5), "hello");
    }

    #[test]
    fn wrap_text_exact_width_line_is_not_ellipsized() {
        assert_eq!(wrap_text("hello", 5, 1), vec!["hello"]);
    }

    #[test]
    fn wrap_text_truncated_exact_width_last_line_keeps_ellipsis() {
        assert_eq!(wrap_text("hello world", 5, 1), vec!["hell\u{2026}"]);
    }

    #[test]
    fn truncate_to_width_needs_truncation() {
        assert_eq!(truncate_to_width("hello world", 6), "hello\u{2026}");
    }

    #[test]
    fn truncate_to_width_very_short_max() {
        assert_eq!(truncate_to_width("hello", 1), "\u{2026}");
    }

    #[test]
    fn truncate_to_width_empty() {
        assert_eq!(truncate_to_width("", 10), "");
    }

    /// A zero-column budget must yield zero columns, not a one-column ellipsis.
    #[test]
    fn truncate_to_width_zero_max_emits_nothing() {
        for s in ["", "a", "hello", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"] {
            let out = truncate_to_width(s, 0);
            assert_eq!(out, "", "truncate_to_width({s:?}, 0) produced {out:?}");
            assert_eq!(display_width(&out), 0);
        }
    }

    #[test]
    fn wrap_text_single_line() {
        assert_eq!(wrap_text("hello world", 20, 2), vec!["hello world"]);
    }

    #[test]
    fn wrap_text_multiple_lines() {
        let result = wrap_text("one two three four five", 10, 3);
        assert!(result.len() <= 3);
        for line in &result {
            assert!(display_width(line) <= 10);
        }
    }

    #[test]
    fn wrap_text_respects_max_lines() {
        let result = wrap_text("one two three four five six seven eight", 5, 2);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn wrap_text_empty() {
        assert!(wrap_text("", 10, 2).is_empty(), "expected empty: {:?}", wrap_text("", 10, 2));
    }

    #[test]
    fn wrap_text_max_lines_zero() {
        assert!(
            wrap_text("hello world", 20, 0).is_empty(),
            "expected empty: {:?}",
            wrap_text("hello world", 20, 0)
        );
    }

    #[test]
    fn wrap_text_long_word_exceeds_width() {
        let result = wrap_text("superlongword short", 5, 3);
        assert!(!result.is_empty(), "expected non-empty: {result:?}");
    }

    /// When `max_lines` runs out, the last line ends with `\u{2026}`. `max_width` exceeds
    /// the longest word so the over-width pass does not obscure the signal.
    #[test]
    fn wrap_text_truncates_with_ellipsis_when_max_lines_exceeded() {
        let result = wrap_text("alpha beta gamma delta", 8, 2);
        assert_eq!(
            result,
            vec!["alpha".to_string(), "beta\u{2026}".to_string()],
            "trailing word must drive an ellipsis on the last line"
        );
        for line in &result {
            assert!(display_width(line) <= 8);
        }
    }

    /// No ellipsis when the input fits within `max_lines` exactly.
    #[test]
    fn wrap_text_no_ellipsis_when_input_fits() {
        let result = wrap_text("alpha beta", 8, 2);
        assert_eq!(result, vec!["alpha", "beta"]);
        assert!(result.iter().all(|l| !l.ends_with('\u{2026}')));
    }

    /// Wrapping measures each word and each emitted line once, never the accumulating line.
    ///
    /// Asserted as an exact count: a wall-clock ratio flakes under contention and cannot see
    /// a constant-factor regression (line length is capped at `max_width`).
    #[test]
    fn wrap_text_measures_each_word_and_line_exactly_once() {
        // 16 four-character words fill an 80-column line; `max_lines` exceeds the line count so
        // truncation does not cap the work and hide a regression.
        fn assert_exact_ledger(words: usize) {
            let text = std::iter::repeat_n("word", words).collect::<Vec<_>>().join(" ");
            let _ = take_width_chars();
            let lines = wrap_text(&text, 80, 10_000);
            assert_eq!(
                lines.len(),
                words / 16,
                "input must pack into whole lines without truncating"
            );

            let measured = take_width_chars();
            // Every word once, plus every emitted line once (the over-width sweep).
            let expected = words * 4 + lines.iter().map(|l| l.chars().count()).sum::<usize>();
            assert_eq!(
                measured, expected,
                "wrap_text measured {measured} characters for {words} words \
                 where {expected} accounts for every word and every emitted \
                 line exactly once. Measuring the accumulated line per word — \
                 the per-word re-measure regression — costs up to `max_width` \
                 extra characters per word."
            );
        }

        assert_exact_ledger(1_600);
        assert_exact_ledger(16_000);
    }

    #[test]
    fn wrap_text_truncates_intermediate_overlong_lines() {
        let result = wrap_text("https://example.com/very/long/path-that-overflows aa bb", 10, 3);
        for line in &result {
            assert!(
                display_width(line) <= 10,
                "line {line:?} exceeds max_width 10 (got {})",
                display_width(line)
            );
        }
    }

    #[test]
    fn pad_to_width_adds_padding() {
        assert_eq!(pad_to_width_plain("hi", 5).len(), 5);
    }

    /// Padding a ZWJ emoji sequence uses cluster-aware `display_width`.
    #[test]
    fn pad_to_width_uses_display_width_for_zwj_sequence() {
        let s = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"; // 👨‍👩‍👧
        let target = display_width(s) + 4;
        let padded = pad_to_width_plain(s, target);
        assert_eq!(
            display_width(&padded),
            target,
            "padded display_width must equal target; got padded={padded:?}"
        );
        assert!(padded.starts_with(s));
    }

    #[test]
    fn pad_to_width_already_wide() {
        assert_eq!(pad_to_width_plain("hello", 3), "hello");
    }

    /// A ZWJ family emoji is one two-column cluster; it must not be over-counted or split.
    #[test]
    fn truncate_to_width_keeps_zwj_cluster_whole() {
        const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        assert_eq!(display_width(FAMILY), 2);
        assert_eq!(FAMILY.chars().count(), 5);

        for max_width in 1..=12 {
            let out = truncate_to_width(&format!("ab{FAMILY}cd"), max_width);
            assert!(
                display_width(&out) <= max_width,
                "truncate_to_width({max_width}) produced {out:?} of width {}",
                display_width(&out)
            );
            // Kept whole or dropped whole.
            let joiners = out.matches('\u{200D}').count();
            assert!(
                out.contains(FAMILY) || joiners == 0,
                "truncate_to_width({max_width}) split the ZWJ cluster: {out:?}"
            );
        }
    }

    /// The cluster survives with room, and is dropped whole (not cut) without it.
    #[test]
    fn truncate_to_width_drops_or_keeps_the_whole_cluster() {
        const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let input = format!("ab{FAMILY}");
        assert_eq!(display_width(&input), 4);

        assert_eq!(truncate_to_width(&input, 4), input);

        // At 3 only `max_width - 1` = 2 columns are kept: the cluster is dropped whole.
        let tight = truncate_to_width(&input, 3);
        assert_eq!(tight, "ab\u{2026}");
        assert!(!tight.contains('\u{200D}'), "cluster must not be split");
        assert!(display_width(&tight) <= 3);
    }

    #[test]
    fn tty_style_applies_when_tty() {
        // ops_core::style helpers self-gate on TTY + NO_COLOR, so use a local styler.
        fn force_styler(s: &str) -> std::borrow::Cow<'_, str> {
            std::borrow::Cow::Owned(format!("[{s}]"))
        }
        let styled = tty_style("hello", force_styler, true);
        assert_eq!(styled, "[hello]");
    }

    #[test]
    fn tty_style_passthrough_when_not_tty() {
        fn force_styler(s: &str) -> std::borrow::Cow<'_, str> {
            std::borrow::Cow::Owned(format!("[{s}]"))
        }
        assert_eq!(tty_style("hello", force_styler, false), "hello");
    }

    #[test]
    fn parse_terminal_width_default_when_unset() {
        assert_eq!(parse_terminal_width(None), 120);
    }

    #[test]
    fn parse_terminal_width_default_when_unparseable() {
        assert_eq!(parse_terminal_width(Some("not-a-number")), 120);
    }

    #[test]
    fn parse_terminal_width_uses_explicit_value() {
        assert_eq!(parse_terminal_width(Some("80")), 80);
    }

    #[test]
    fn pad_header_balances_left_and_right() {
        let result = pad_header("Left", "Right", 100);
        assert!(result.starts_with("Left"));
        assert!(result.ends_with("Right "));
        assert!(result.len() <= 100);
    }

    #[test]
    fn pad_header_long_strings() {
        let left = "A".repeat(60);
        let right = "B".repeat(60);
        let result = pad_header(&left, &right, 100);
        assert!(result.contains(&left));
        assert!(result.contains(&right));
    }

    /// `pad_header` keeps at least one space between the halves when they overflow.
    #[test]
    fn pad_header_preserves_separator_on_overflow() {
        let left = "Foo";
        let right = "BarValue";
        let result = pad_header(left, right, 4);
        let between = result
            .get(left.len()..result.len() - right.len() - 1)
            .expect("result is the left half, a separator, then the right half");
        assert!(
            between.contains(' '),
            "expected at least one space between left and right halves; got {result:?}"
        );
        assert!(result.starts_with(left));
        assert!(result.ends_with("BarValue "));
    }
}
