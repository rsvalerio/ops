//! ANSI styling subsystem.
//!
//! `strip` is the read-only ANSI grammar with no TTY/env coupling; `sgr`
//! owns the gated SGR application. The flat re-exports below are the only
//! public path to these items.

mod sgr;
mod strip;

pub(crate) use sgr::color_enabled;
pub use sgr::{apply_style, apply_style_gated, apply_with_prefix_gated, precompute_sgr_prefix};
pub use strip::{
    strip_ansi, strip_ansi_preserving_raw, truncate_to_width, visible_width, ELLIPSIS,
    TAB_REPLACEMENT,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_ansi_removes_osc8_hyperlink_escapes() {
        let link = "\x1b]8;;https://example.com\x1b\\click\x1b]8;;\x1b\\ next";
        let out = strip_ansi(link);
        assert_eq!(out, "click next");
        assert!(!out.contains('\x1b'));
    }

    #[test]
    fn strip_ansi_removes_osc_terminated_by_bel() {
        let s = "\x1b]0;window-title\x07after";
        assert_eq!(strip_ansi(s), "after");
    }

    #[test]
    fn strip_ansi_handles_csi_with_non_m_final() {
        let s = "\x1b[2Jhello\x1b[1;2Hworld";
        assert_eq!(strip_ansi(s), "helloworld");
    }

    /// Inputs mixing every grammar arm with arbitrary visible text.
    fn ansi_corpus() -> impl proptest::strategy::Strategy<Value = String> {
        use proptest::prelude::*;

        let escapes = prop_oneof![
            Just("\x1b[m".to_string()),
            Just("\x1b[1;31m".to_string()),
            Just("\x1b[2J".to_string()),
            Just("\x1b[1;2H".to_string()),
            Just("\x1b]0;title\x07".to_string()),
            Just("\x1b]8;;https://example.com\x1b\\".to_string()),
            Just("\x1b]8;;\x1b\\".to_string()),
            Just("\x1bPpayload\x1b\\".to_string()),
            Just("\x1bX\x07".to_string()),
            Just("\x1bN".to_string()),
            Just("\x1b(B".to_string()),
            Just("\x1b)0".to_string()),
            Just("\x1b#8".to_string()),
        ];
        let unterminated = prop_oneof![
            Just("\x1b".to_string()),
            Just("\x1b[".to_string()),
            Just("\x1b[12345678".to_string()),
            Just("\x1b[1;".to_string()),
            Just("\x1b(".to_string()),
            Just("\x1b(#".to_string()),
            Just("\x1b]unterminated".to_string()),
            Just("\u{9b}12".to_string()),
        ];
        // `UnicodeWidthStr` and `UnicodeWidthChar` disagree on controls, but
        // both helpers drop them (tab becomes a space), so the contract holds.
        let controls = prop_oneof![
            Just("\r".to_string()),
            Just("\n".to_string()),
            Just("\u{8}".to_string()),
            Just("\u{7}".to_string()),
            Just("\u{7f}".to_string()),
            Just("\u{85}".to_string()),
            Just("\u{9b}2J".to_string()),
            Just("\u{9d}0;title\u{9c}".to_string()),
            Just("\u{90}payload\u{9c}".to_string()),
            Just("\t".to_string()),
        ];
        let visible = "[a-zA-Z0-9 résumé café 🚀ビルド\\[(#;]{0,8}";
        let chunk = prop_oneof![escapes, unterminated, controls, visible.prop_map(String::from)];
        proptest::collection::vec(chunk, 0..12).prop_map(|v| v.concat())
    }

    #[test]
    fn visible_width_matches_display_width_proptest() {
        use ops_core::output::display_width;
        use proptest::prelude::*;

        let strategy = ansi_corpus();

        proptest!(|(s in strategy)| {
            prop_assert_eq!(
                visible_width(&s),
                display_width(&strip_ansi(&s)),
                "visible_width disagrees with display_width(&strip_ansi(_)) for {:?}",
                s
            );
            let stripped = strip_ansi(&s);
            prop_assert!(!stripped.contains('\x1b'));
            prop_assert!(
                !stripped
                    .chars()
                    .any(|c| c.is_control() || ('\u{80}'..='\u{9f}').contains(&c)),
                "control byte survived strip_ansi for {:?} -> {:?}",
                s,
                stripped
            );
        });
    }

    #[test]
    fn c1_introducers_are_consumed_like_their_esc_forms() {
        assert_eq!(strip_ansi("\u{9b}2Jhello"), "hello");
        assert_eq!(strip_ansi("\u{9b}1;31mred\u{9b}0m"), "red");
        assert_eq!(strip_ansi("\u{9d}0;window-title\u{7}after"), "after");
        assert_eq!(strip_ansi("\u{9d}8;;https://example.com\u{9c}link"), "link");
        assert_eq!(strip_ansi("\u{90}payload\u{9c}tail"), "tail");
        assert_eq!(strip_ansi("\u{9e}pm\u{9c}x"), "x");
        assert_eq!(strip_ansi("\u{9f}apc\u{9c}x"), "x");
        assert_eq!(visible_width("\u{9b}2Jhello"), 5);
    }

    #[test]
    fn bare_control_bytes_are_stripped() {
        assert_eq!(strip_ansi("a\rb\nc\u{8}d\u{7f}e"), "abcde");
        assert_eq!(strip_ansi("\u{85}next"), "next");
        assert_eq!(visible_width("a\rb"), 2);
    }

    #[test]
    fn tab_is_rewritten_to_one_space_in_every_helper() {
        assert_eq!(strip_ansi("a\tb"), "a b");
        assert_eq!(visible_width("a\tb"), 3);
        assert_eq!(truncate_to_width("a\tb", 10), "a b");
        assert_eq!(truncate_to_width("a\tb", 2), "a\u{2026}");
        assert!(!strip_ansi("\tstart").contains('\t'));
        assert_eq!(TAB_REPLACEMENT, ' ');
    }

    #[test]
    fn truncate_to_width_bounds_visible_width() {
        assert_eq!(truncate_to_width("hello", 10), "hello");
        assert_eq!(truncate_to_width("hello", 5), "hello");
        assert_eq!(truncate_to_width("hello", 3), "he\u{2026}");
        assert_eq!(truncate_to_width("hello", 1), "\u{2026}");
        assert_eq!(truncate_to_width("hello", 0), "");
        // Wide glyphs never straddle the budget.
        let cjk = truncate_to_width("构建项目", 5);
        assert_eq!(visible_width(&cjk), 5);
        assert_eq!(cjk, "构建\u{2026}");
        let styled = truncate_to_width("\x1b[31mredtext\x1b[0m", 4);
        assert_eq!(visible_width(&styled), 4);
        assert!(styled.starts_with("\x1b[31m"));
        assert!(styled.ends_with("\x1b[0m"));
        // Control characters are dropped even when the string already fits.
        assert_eq!(truncate_to_width("a\rb", 10), "ab");
    }

    /// A control character next to a stray introducer is not part of the
    /// Raw run; it is dropped by the Char policy.
    #[test]
    fn truncate_to_width_drops_unterminated_escapes() {
        assert_eq!(truncate_to_width("abc\x1b[12345678", 3), "abc");
        assert_eq!(truncate_to_width("ab\x1b(\u{e9}xyz", 3), "ab\u{2026}");
        assert_eq!(truncate_to_width("\x1b(\rtext", 10), "text");
        assert_eq!(truncate_to_width("\x1b(\rtext", 3), "te\u{2026}");
        for (s, n) in [("abc\x1b[12345678", 3), ("ab\x1b(\u{e9}xyz", 3)] {
            let out = truncate_to_width(s, n);
            assert!(visible_width(&out) <= n, "{s:?} at {n} cols -> {out:?}");
            assert!(!out.contains('['), "unterminated CSI bytes survived: {out:?}");
        }
        for cols in [0, 1, 3, 10] {
            let out = truncate_to_width("\x1b(\rte\nxt", cols);
            assert!(
                !out.chars().any(|c| matches!(c, '\r' | '\n')),
                "control survived at {cols} cols: {out:?}"
            );
        }
    }

    #[test]
    fn truncate_to_width_bound_proptest() {
        use proptest::prelude::*;

        proptest!(|(s in ansi_corpus(), n in 0usize..40)| {
            let out = truncate_to_width(&s, n);
            prop_assert!(
                visible_width(&out) <= n,
                "visible_width(truncate_to_width({:?}, {})) = {} for {:?}",
                s,
                n,
                visible_width(&out),
                out
            );
        });
    }

    #[test]
    fn stray_csi_before_non_ascii_does_not_swallow_text() {
        let s = "\x1b[日本語abc";
        assert_eq!(strip_ansi(s), "日本語abc");
        assert_eq!(visible_width(s), 9);
        assert_eq!(strip_ansi_preserving_raw(s), s);
        // A non-ASCII character after parameter bytes ends it the same way.
        assert_eq!(strip_ansi("\x1b[1;\u{2014}abc"), "\u{2014}abc");
    }

    #[test]
    fn stray_nf_before_non_ascii_keeps_the_character() {
        let s = "ab\x1b(\u{e9}xyz";
        assert_eq!(strip_ansi(s), "ab\u{e9}xyz");
        assert_eq!(visible_width(s), 6);
        assert_eq!(strip_ansi_preserving_raw(s), s);
    }

    #[test]
    fn strip_ansi_preserving_raw_removes_only_complete_sequences() {
        assert_eq!(strip_ansi_preserving_raw("\x1b[1;31mred\x1b[0m"), "red");
        assert_eq!(strip_ansi_preserving_raw("\x1b]0;title\x07after"), "after");
        assert_eq!(
            strip_ansi_preserving_raw("\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\"),
            "link"
        );
        assert_eq!(strip_ansi_preserving_raw("\u{9b}2Jhello"), "hello");
        assert_eq!(strip_ansi_preserving_raw("\u{9d}0;t\u{9c}x"), "x");
        // Truncated and stray escapes are kept verbatim.
        assert_eq!(strip_ansi_preserving_raw("abc\x1b[12"), "abc\x1b[12");
        assert_eq!(strip_ansi_preserving_raw("trailing\x1b"), "trailing\x1b");
        assert_eq!(strip_ansi_preserving_raw("\x1b]8;;no-terminator"), "\x1b]8;;no-terminator");
        // Control characters and tab are kept, unlike `strip_ansi`.
        assert_eq!(strip_ansi_preserving_raw("\x1b[1ma\rb\tc\u{85}d"), "a\rb\tc\u{85}d");
    }

    #[test]
    fn strip_ansi_preserving_raw_borrows_without_an_introducer() {
        let s = "plain\ttext\r";
        let out = strip_ansi_preserving_raw(s);
        assert!(matches!(out, std::borrow::Cow::Borrowed(_)), "{out:?}");
        assert_eq!(out, s);
        assert!(matches!(strip_ansi_preserving_raw("x\x1b[1my"), std::borrow::Cow::Owned(_)));
    }

    #[test]
    fn visible_width_matches_display_width_of_stripped() {
        use ops_core::output::display_width;
        let cases: &[&str] = &[
            "",
            "plain",
            "plain ascii",
            "\x1b[1;31mred bold\x1b[0m",
            "\x1b[2Jhello\x1b[1;2Hworld",
            "\x1b]8;;https://example.com\x1b\\click\x1b]8;;\x1b\\ next",
            "\x1b]0;window-title\x07after",
            "résumé café",
            "🚀 deploy",
            "ビルド",
            "mix \x1b[33mwarn\x1b[0m and 🚀 emoji",
            "trailing-esc\x1b",
            "\x1bN single-shift two-byte",
            "\x1b(B charset selector",
        ];
        for s in cases {
            assert_eq!(
                visible_width(s),
                display_width(&strip_ansi(s)),
                "visible_width disagrees with display_width(&strip_ansi(_)) for {s:?}"
            );
        }
    }
}
