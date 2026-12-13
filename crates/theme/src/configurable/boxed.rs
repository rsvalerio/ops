//! Boxed-layout frame geometry.
//!
//! Width-measurement and truncation policies are documented on the parent module.

use ops_core::config::theme_types::LayoutKind;
use ops_core::output::ErrorDetail;

use super::ConfigurableTheme;
use crate::render::render_error_block;
use crate::step_line_theme::{format_duration, BoxSnapshot, RunOutcome};
use crate::style::{apply_with_prefix_gated, color_enabled, truncate_to_width, visible_width};

/// Columns reserved by the boxed frame on a step line: `│ X  … │` = 7 cells,
/// `│` + ` ` + cell + `  ` + … + ` ` + `│`.
const BOX_STEP_RESERVE: u16 = 7;

/// The left and right `│` bars of the boxed frame.
const BOX_FRAME_BARS: usize = 2;

/// Columns between the rail glyph and the error icon: post-rail space,
/// step-cell alignment column and gutter.
const BOX_RAIL_PREFIX_PADDING: usize = 3;

impl ConfigurableTheme {
    /// Render an [`ErrorDetail`] as error-block lines, framed when boxed.
    #[must_use]
    pub fn render_error_detail(&self, detail: &ErrorDetail, columns: u16) -> Vec<String> {
        let lines = render_error_block(
            detail,
            self.icon_column_width(),
            &self.config.error_block,
            self.left_pad(),
        );
        if !matches!(self.config.layout_kind, LayoutKind::Boxed) {
            return lines;
        }
        let extra_indent = self.boxed_error_indent_columns();
        let inject = " ".repeat(extra_indent);
        let pad = self.left_pad_str();
        let prefix_with_rail = format!("{}{}", pad, self.config.error_block.rail);

        let outer = usize::from(columns);
        let right_target = outer.saturating_sub(self.left_pad()).saturating_sub(2);
        lines
            .into_iter()
            .map(|line| {
                let reindented = inject_gutter_indent(&line, &prefix_with_rail, &inject);
                right_pad_with_border(&reindented, right_target)
            })
            .collect()
    }

    /// Indent injected after the rail so boxed error glyphs align under the step icon column.
    fn boxed_error_indent_columns(&self) -> usize {
        let rail_width = visible_width(&self.config.error_block.rail);
        let target_gutter = usize::from(BOX_STEP_RESERVE)
            .saturating_sub(BOX_FRAME_BARS)
            .saturating_add(visible_width(self.step_indent()));
        target_gutter.saturating_sub(rail_width.saturating_add(BOX_RAIL_PREFIX_PADDING))
    }

    /// Columns the boxed frame reserves around a step line (0 when flat).
    #[must_use]
    pub const fn step_column_reserve(&self) -> u16 {
        match self.config.layout_kind {
            LayoutKind::Boxed => BOX_STEP_RESERVE,
            LayoutKind::Flat => 0,
        }
    }

    /// The boxed run's top border with its `Running:` title; `None` unless boxed.
    #[must_use]
    pub fn box_top_border(&self, snap: BoxSnapshot<'_>) -> Option<String> {
        if !matches!(self.config.layout_kind, LayoutKind::Boxed) {
            return None;
        }
        let title =
            format!(" {}Running: {} ", self.config.plan_header_prefix, snap.command_ids.join(", "));
        Some(build_horizontal_border(BorderArgs {
            title: &title,
            left_corner: "╭─",
            right_corner: "╮",
            columns: snap.columns,
            left_pad: self.left_pad(),
            title_prefix: self.header_prefix.as_deref(),
            color: color_enabled(),
        }))
    }

    /// The boxed run's bottom border with the outcome summary; `None` unless boxed.
    #[must_use]
    pub fn box_bottom_border(&self, snap: BoxSnapshot<'_>) -> Option<String> {
        if !matches!(self.config.layout_kind, LayoutKind::Boxed) {
            return None;
        }
        // A skip is not a success, so a partial run shows the full breakdown.
        let elapsed = format_duration(snap.elapsed_secs);
        let title = if snap.outcome == RunOutcome::Success {
            format!(" Done {}/{} in {} ", snap.completed, snap.total, elapsed)
        } else {
            let succeeded = snap.completed.saturating_sub(snap.failed).saturating_sub(snap.skipped);
            format!(
                " {} succeeded, {} skipped, {} failed of {} in {} ",
                succeeded, snap.skipped, snap.failed, snap.total, elapsed
            )
        };
        Some(build_horizontal_border(BorderArgs {
            title: &title,
            left_corner: "╰─",
            right_corner: "╯",
            columns: snap.columns,
            left_pad: self.left_pad(),
            title_prefix: self.summary_prefix.as_deref(),
            color: color_enabled(),
        }))
    }

    /// Wrap one rendered step line in the boxed `│ cell … │` frame; unchanged unless boxed.
    #[must_use]
    pub fn wrap_step_line(&self, inner: &str, progress_cell: &str, columns: u16) -> String {
        if !matches!(self.config.layout_kind, LayoutKind::Boxed) {
            return inner.to_string();
        }
        let pad = self.left_pad_str();
        let outer = usize::from(columns);
        // The reserve already includes both `│` bars.
        let frame_overhead =
            self.left_pad().saturating_mul(2).saturating_add(usize::from(BOX_STEP_RESERVE));
        let inner_budget = outer.saturating_sub(frame_overhead);
        // Clamp so the closing bar lines up with the borders even for an over-wide line.
        let inner = truncate_to_width(inner, inner_budget);
        let inner_visible = visible_width(&inner);
        let right_pad = inner_budget.saturating_sub(inner_visible);
        let mut out = String::with_capacity(
            pad.len()
                .saturating_add(inner.len())
                .saturating_add(right_pad)
                .saturating_add("│   │".len())
                .saturating_add(progress_cell.len())
                .saturating_add(2),
        );
        out.push_str(pad);
        out.push('│');
        out.push(' ');
        out.push_str(progress_cell);
        out.push_str("  ");
        out.push_str(&inner);
        for _ in 0..right_pad {
            out.push(' ');
        }
        out.push(' ');
        out.push('│');
        out
    }

    /// Wrap a report detail line in the boxed `│ … │` frame, aligned with
    /// [`Self::wrap_step_line`].
    pub(super) fn wrap_box_content(&self, inner: &str, columns: u16) -> String {
        let pad = self.left_pad_str();
        // Interior minus the two inner spaces, so the right edge matches `wrap_step_line`'s bar.
        let content_area = usize::from(columns)
            .saturating_sub(self.left_pad().saturating_mul(2))
            .saturating_sub(4);
        let inner = truncate_to_width(inner, content_area);
        let right_pad = content_area.saturating_sub(visible_width(&inner));
        format!("{pad}│ {inner}{} │", " ".repeat(right_pad))
    }
}

/// Insert `indent` after the rail prefix so error-block glyphs line up under the
/// step label column; lines without the prefix are returned unchanged.
fn inject_gutter_indent(line: &str, rail_prefix: &str, indent: &str) -> String {
    if rail_prefix.is_empty() || !line.starts_with(rail_prefix) {
        return line.to_string();
    }
    let (head, tail) = line.split_at(rail_prefix.len());
    format!("{head}{indent}{tail}")
}

/// Right-pad `line` to `right_target` columns and append the closing ` │`.
fn right_pad_with_border(line: &str, right_target: usize) -> String {
    // Sanitised stderr is arbitrary-length, so clamp before padding.
    let line = truncate_to_width(line, right_target);
    let visible = visible_width(&line);
    let fill = right_target.saturating_sub(visible);
    let spaces = " ".repeat(fill);
    format!("{line}{spaces} │")
}

/// Inputs to [`build_horizontal_border`].
#[derive(Clone, Copy)]
pub(super) struct BorderArgs<'a> {
    pub(super) title: &'a str,
    pub(super) left_corner: &'a str,
    pub(super) right_corner: &'a str,
    pub(super) columns: u16,
    pub(super) left_pad: usize,
    pub(super) title_prefix: Option<&'a str>,
    /// Resolved once by the caller so a multi-border render reads `NO_COLOR` once.
    pub(super) color: bool,
}

/// Render a horizontal border like `╭─ title ────╮`, never wider than `columns`.
/// `title_prefix` styles only the title, so the border stays plain.
pub(super) fn build_horizontal_border(args: BorderArgs<'_>) -> String {
    let BorderArgs { title, left_corner, right_corner, columns, left_pad, title_prefix, color } =
        args;
    let pad = " ".repeat(left_pad);
    let outer = usize::from(columns);
    let inner = outer.saturating_sub(left_pad.saturating_mul(2));
    let corner_l_w = visible_width(left_corner);
    let corner_r_w = visible_width(right_corner);
    // Corners are fixed, so the title gets only the interior left over.
    let interior = inner.saturating_sub(corner_l_w.saturating_add(corner_r_w));
    let title = truncate_to_width(title, interior);
    let title_w = visible_width(&title);
    let fill = interior.saturating_sub(title_w);
    let fill_str = "─".repeat(fill);
    let colored_title = apply_with_prefix_gated(&title, title_prefix, color);
    format!("{pad}{left_corner}{colored_title}{fill_str}{right_corner}")
}
