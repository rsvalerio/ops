//! Report rendering: the `render_slot` seam shared with the runner step line,
//! `render_report`, and the `render_summary_text` split.

use super::*;
use ops_core::config::theme_types::LayoutKind;
use ops_core::report::{Report, ReportRow, ReportStatus};
use ops_theme::SlotLine;

/// Separator width depends only on the trailing slot's display width, which lets a
/// report result string reuse the runner's duration slot.
#[test]
fn render_slot_separator_depends_only_on_trailing_width() {
    let theme = ConfigurableTheme::new(ThemeConfig::compact());
    let slot = |trailing: &'static str| {
        theme.render_slot(
            &SlotLine {
                icon: "\u{2713}",
                label: "Section",
                trailing,
                trailing_prefix: None,
                state: RowState::Finished,
            },
            80,
        )
    };

    assert_eq!(slot("None").matches('.').count(), slot("abcd").matches('.').count());
    assert_eq!(
        slot("None").replace("None", "abcd"),
        slot("abcd"),
        "lines must be identical apart from the trailing text"
    );

    let narrow_dots = slot("None").matches('.').count();
    let wide_dots = slot("1 error, 1 warning").matches('.').count();
    assert!(
        wide_dots < narrow_dots,
        "wider trailing must shorten the dotted separator: {wide_dots} !< {narrow_dots}"
    );
}

/// Detail lines pass through verbatim, without a dotted separator.
#[test]
fn render_report_emits_title_rows_details_and_footer() {
    let theme = ConfigurableTheme::new(ThemeConfig::compact());
    let mut report = Report::new("Health Report");
    report.push(ReportRow::new(ReportStatus::Ok, "Clean Section", "None"));
    report.push(
        ReportRow::new(ReportStatus::Warning, "Dups", "1 warning")
            .with_details(vec!["      note line".to_string()]),
    );

    let lines = theme.render_report(&report, 80);
    let joined = lines.join("\n");

    assert_eq!(lines[0], "");
    assert!(lines[1].contains("Health Report"));
    assert_eq!(lines[2], "");

    assert!(joined.contains("\u{2713}"));
    assert!(joined.contains("Clean Section"));
    assert!(joined.contains("None"));

    // The detail shares the rows' left margin, or it hangs a column left of its row.
    assert!(joined.contains("\u{26a0}"));
    assert!(joined.contains("1 warning"));
    let expected_detail = format!("{}      note line", theme.left_pad_str());
    assert!(
        lines.contains(&expected_detail),
        "detail line must be emitted verbatim behind the theme's left pad: {lines:?}"
    );

    assert!(joined.contains("Done 2 checks \u{b7} 1 warning"));
}

/// Overriding the `[report]` block changes the glyph in the output.
#[test]
fn report_icons_come_from_theme_block() {
    let mut cfg = ThemeConfig::compact();
    cfg.report.icon_ok = "PASS".into();
    let theme = ConfigurableTheme::new(cfg);

    let mut report = Report::new("R");
    report.push(ReportRow::new(ReportStatus::Ok, "Section", "None"));
    let joined = theme.render_report(&report, 80).join("\n");

    assert!(joined.contains("PASS"), "custom report icon must appear in output: {joined}");
    assert!(!joined.contains("\u{2713}"), "default glyph must be replaced");
}

#[test]
fn boxed_theme_frames_the_report() {
    let theme = ConfigurableTheme::new(ThemeConfig {
        layout_kind: LayoutKind::Boxed,
        left_pad: 0,
        ..ThemeConfig::compact()
    });
    let cols: u16 = 70;
    let mut report = Report::new("Dependency Health Report");
    report.push(ReportRow::new(ReportStatus::Ok, "Advisories", "None"));
    report.push(
        ReportRow::new(ReportStatus::Warning, "Duplicate Crates", "1 warning")
            .with_details(vec!["      (transitive, usually harmless)".to_string()]),
    );

    let lines = theme.render_report(&report, cols);
    // Lines: ["", top, row, row, detail, bottom].
    assert_eq!(lines[0], "");
    let body = &lines[1..];

    let top = strip_ansi(body.first().unwrap());
    assert!(top.starts_with("╭─"), "top corner: {top}");
    assert!(top.ends_with('╮'), "top corner end: {top}");
    assert!(top.contains("Dependency Health Report"));

    let bottom = strip_ansi(body.last().unwrap());
    assert!(bottom.starts_with("╰─"), "bottom corner: {bottom}");
    assert!(bottom.ends_with('╯'), "bottom corner end: {bottom}");
    assert!(bottom.contains("Done 2 checks \u{b7} 1 warning"));

    for line in body {
        let plain = strip_ansi(line);
        assert_eq!(
            ops_core::output::display_width(&plain),
            usize::from(cols),
            "framed line must span full width: {plain:?}"
        );
    }
    for inner in &body[1..body.len() - 1] {
        assert!(
            strip_ansi(inner).ends_with('│'),
            "interior line must close with a frame bar: {inner:?}"
        );
    }

    // Visual aid under `--nocapture`.
    for line in &lines {
        println!("{line}");
    }
}

#[test]
fn render_summary_text_matches_render_summary_done_case() {
    for theme in [
        ConfigurableTheme::new(ThemeConfig::classic()),
        ConfigurableTheme::new(ThemeConfig::compact()),
    ] {
        let via_summary = theme.render_summary(RunOutcome::Success, 1.5);
        let via_text = theme.render_summary_text("Done in 1.50s");
        assert_eq!(via_summary, via_text);
    }
}

/// An SGR in a row label must not bend the frame: prefix and line are both measured
/// with ANSI-aware `visible_width`.
#[test]
fn boxed_report_row_with_sgr_label_matches_border_width() {
    use ops_theme::style::visible_width;
    let theme = ConfigurableTheme::new(ThemeConfig {
        layout_kind: LayoutKind::Boxed,
        left_pad: 0,
        ..ThemeConfig::compact()
    });
    let cols: u16 = 70;

    let mut plain = Report::new("Health");
    plain.push(ReportRow::new(ReportStatus::Ok, "Advisories", "None"));
    let mut styled = Report::new("Health");
    styled.push(ReportRow::new(ReportStatus::Ok, "\x1b[1;31mAdvisories\x1b[0m", "None"));

    let plain_lines = theme.render_report(&plain, cols);
    let styled_lines = theme.render_report(&styled, cols);
    assert_eq!(plain_lines.len(), styled_lines.len());
    for (p, s) in plain_lines.iter().zip(styled_lines.iter()) {
        assert_eq!(
            visible_width(p),
            visible_width(s),
            "an SGR-carrying label must not change the geometry: {p:?} vs {s:?}"
        );
    }
    for line in styled_lines.iter().skip(1) {
        assert_eq!(visible_width(line), usize::from(cols), "{line:?}");
    }
}

/// Sanitisation runs before `render_slot` measures, so layout sees the emitted string.
#[test]
fn report_title_label_and_result_are_sanitised() {
    for layout in [LayoutKind::Flat, LayoutKind::Boxed] {
        let theme = ConfigurableTheme::new(ThemeConfig {
            layout_kind: layout,
            left_pad: 0,
            ..ThemeConfig::compact()
        });
        let mut report = Report::new("Health\u{1b}[2J");
        report.push(ReportRow::new(ReportStatus::Ok, "Advisories\u{1b}[31m", "None\u{7}"));

        let lines = theme.render_report(&report, 200);
        let joined = lines.join("\n");
        // Check the exact payloads are gone, not "no ESC": sanitising leaves `\x1b[2J` as text
        // and colour-on rendering emits SGR of its own.
        assert!(
            !joined.contains("\u{1b}[2J"),
            "raw ESC from the title must not survive: {joined:?}"
        );
        assert!(
            !joined.contains("\u{1b}[31m"),
            "raw ESC from the label must not survive: {joined:?}"
        );
        assert!(
            !joined.contains('\u{7}'),
            "raw control byte from the result must not survive: {joined:?}"
        );
        assert!(joined.contains("\\x1b[2J"), "title ESC must be escaped: {joined:?}");
        assert!(joined.contains("\\x1b[31m"), "label ESC must be escaped: {joined:?}");
        assert!(joined.contains("\\x07"), "result control byte must be escaped: {joined:?}");
    }
}
