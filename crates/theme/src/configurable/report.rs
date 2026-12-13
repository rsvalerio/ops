//! Report rendering through the runner's `render_slot` seam.

use ops_core::config::theme_types::LayoutKind;
use ops_core::report::{Report, ReportStatus};

use super::boxed::{build_horizontal_border, BorderArgs};
use super::ConfigurableTheme;
use crate::render::sanitise;
use crate::step_line_theme::{RowState, SlotLine};
use crate::style::{apply_with_prefix_gated, color_enabled};

impl ConfigurableTheme {
    /// Icon glyph for a [`ReportStatus`], from the theme's `[report]` block.
    #[must_use]
    pub fn report_icon(&self, status: ReportStatus) -> &str {
        self.config.report.icon(status)
    }

    /// Precomputed SGR prefix for a [`ReportStatus`] result slot.
    fn report_prefix(&self, status: ReportStatus) -> Option<&str> {
        match status {
            ReportStatus::Ok => self.report_ok_prefix.as_deref(),
            ReportStatus::Info => self.report_info_prefix.as_deref(),
            ReportStatus::Warning => self.report_warning_prefix.as_deref(),
            ReportStatus::Error => self.report_error_prefix.as_deref(),
            // `ReportStatus` is `#[non_exhaustive]`: unknown severities render uncolored.
            _ => None,
        }
    }

    /// Render a [`Report`] (title, status rows, footer) in the runner's themed look,
    /// flat or boxed per the active layout.
    #[must_use]
    pub fn render_report(&self, report: &Report, columns: u16) -> Vec<String> {
        let color = color_enabled();
        if matches!(self.config.layout_kind, LayoutKind::Boxed) {
            return self.render_report_boxed(report, columns, color);
        }

        let pad = self.left_pad_str();
        let mut out = Vec::with_capacity(report.rows.len().saturating_mul(2).saturating_add(4));
        out.push(String::new());
        // Producer-supplied text: sanitise before it is styled or measured.
        let safe_title = sanitise(&report.title);
        let title =
            apply_with_prefix_gated(&safe_title, self.report_title_prefix.as_deref(), color);
        out.push(format!("{pad}{title}"));
        out.push(String::new());
        for row in &report.rows {
            let (label, result) = sanitised_row_text(row);
            out.push(self.render_slot_gated(
                &self.report_slot(row, &label, &result),
                columns,
                color,
            ));
            for detail in &row.details {
                out.push(format!("{pad}{}", sanitise(detail)));
            }
        }
        // Blank line before the summary, matching the runner's flat layout.
        out.push(String::new());
        out.push(self.render_summary_text_gated(&report.footer_text(), color));
        out
    }

    /// Boxed-layout report; reserves box columns as `render_and_wrap_step` does
    /// (render at the reduced budget, then wrap).
    fn render_report_boxed(&self, report: &Report, columns: u16, color: bool) -> Vec<String> {
        let mut out = Vec::with_capacity(report.rows.len().saturating_mul(2).saturating_add(4));
        let reserve = self.step_column_reserve();
        let effective = columns.saturating_sub(reserve);

        out.push(String::new());
        out.push(build_horizontal_border(BorderArgs {
            title: &format!(" {} ", sanitise(&report.title)),
            left_corner: "╭─",
            right_corner: "╮",
            columns,
            left_pad: self.left_pad(),
            title_prefix: self.report_title_prefix.as_deref(),
            color,
        }));
        for row in &report.rows {
            let (label, result) = sanitised_row_text(row);
            let inner =
                self.render_slot_gated(&self.report_slot(row, &label, &result), effective, color);
            // All report rows are terminal: use the runner's "done" cell.
            out.push(self.wrap_step_line(&inner, "█", columns));
            for detail in &row.details {
                out.push(self.wrap_box_content(&sanitise(detail), columns));
            }
        }
        out.push(build_horizontal_border(BorderArgs {
            title: &format!(" {} ", report.footer_text()),
            left_corner: "╰─",
            right_corner: "╯",
            columns,
            left_pad: self.left_pad(),
            title_prefix: self.summary_prefix.as_deref(),
            color,
        }));
        out
    }

    /// `label` and `result` arrive already sanitised because `render_slot`
    /// measures and truncates them; sanitising afterwards would break width math.
    fn report_slot<'a>(
        &'a self,
        row: &ops_core::report::ReportRow,
        label: &'a str,
        result: &'a str,
    ) -> SlotLine<'a> {
        SlotLine {
            icon: self.report_icon(row.status),
            label,
            trailing: result,
            trailing_prefix: self.report_prefix(row.status),
            state: RowState::Finished,
        }
    }
}

/// Sanitise producer-supplied row text before `render_slot` measures it.
fn sanitised_row_text(row: &ops_core::report::ReportRow) -> (String, String) {
    (sanitise(&row.label), sanitise(&row.result))
}
