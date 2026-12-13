//! TOML-configurable theme implementation.
//!
//! Every width here is measured with the ANSI-aware [`visible_width`], never
//! `display_width`: labels, results and icons may carry escapes, and mixing the
//! two would skew the boxed frame by the escape's byte length.
//!
//! No rendered line may exceed its column budget: chrome, the trailing slot and
//! [`MIN_SEP_GLYPHS`] are reserved first and the label is truncated to the rest.
//! Frame wrappers clamp to their own interior budget. A budget of `0` means unknown.

use ops_core::output::{StepLine, StepStatus, ALL_STATUSES};

use super::step_line_theme::{format_duration, RowState, RunOutcome, SlotLine, StepPrefixParts};
use super::style::{
    apply_with_prefix_gated, color_enabled, precompute_sgr_prefix, truncate_to_width, visible_width,
};
use super::{PlanHeaderStyle, ThemeConfig};

mod boxed;
mod config_access;
mod report;

/// Minimum separator run in columns, including its leading space.
const MIN_SEP_GLYPHS: usize = 3;

/// A theme backed by a [`ThemeConfig`], with SGR prefixes precomputed at construction.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ConfigurableTheme {
    config: ThemeConfig,
    header_prefix: Option<String>,
    summary_prefix: Option<String>,
    label_prefix: Option<String>,
    separator_prefix: Option<String>,
    duration_prefix: Option<String>,
    report_ok_prefix: Option<String>,
    report_info_prefix: Option<String>,
    report_warning_prefix: Option<String>,
    report_error_prefix: Option<String>,
    report_title_prefix: Option<String>,
    left_pad_str: String,
    icon_column_width: usize,
    /// Widest glyph in `tick_chars`: an emoji tick set is two columns wide.
    spinner_reserve_cols: usize,
    separator_char_cols: usize,
}

impl ConfigurableTheme {
    /// Build a theme from `config`, precomputing every derived value.
    #[must_use]
    pub fn new(config: ThemeConfig) -> Self {
        let left_pad_str = " ".repeat(config.left_pad);
        let icon_column_width =
            ALL_STATUSES.iter().map(|s| visible_width(config.status_icon(*s))).max().unwrap_or(0);
        // Floor at one cell: a zero-width glyph would break the column budget.
        let spinner_reserve_cols = config
            .tick_chars
            .chars()
            .map(|c| visible_width(c.encode_utf8(&mut [0u8; 4])))
            .max()
            .unwrap_or(1)
            .max(1);
        let separator_char_cols =
            visible_width(config.separator_char.encode_utf8(&mut [0u8; 4])).max(1);
        Self {
            header_prefix: precompute_sgr_prefix(&config.header_color),
            summary_prefix: precompute_sgr_prefix(&config.summary_color),
            label_prefix: precompute_sgr_prefix(&config.label_color),
            separator_prefix: precompute_sgr_prefix(&config.separator_color),
            duration_prefix: precompute_sgr_prefix(&config.duration_color),
            report_ok_prefix: precompute_sgr_prefix(&config.report.color_ok),
            report_info_prefix: precompute_sgr_prefix(&config.report.color_info),
            report_warning_prefix: precompute_sgr_prefix(&config.report.color_warning),
            report_error_prefix: precompute_sgr_prefix(&config.report.color_error),
            report_title_prefix: precompute_sgr_prefix(&config.report.title_color),
            left_pad_str,
            icon_column_width,
            spinner_reserve_cols,
            separator_char_cols,
            config,
        }
    }

    /// The `running_template_overhead` mis-budget diagnostic, as a value.
    ///
    /// The template's literal text plus the widest spinner glyph is a lower bound
    /// on the hand-maintained overhead; below it, running rows over-run the terminal.
    #[must_use]
    pub fn template_overhead_diagnostic(&self) -> Option<String> {
        let minimum = template_literal_width(&self.config.running_template)
            .saturating_add(self.spinner_reserve_cols);
        (self.config.running_template_overhead < minimum).then(|| {
            format!(
                "theme running_template_overhead is {} but the template's literal text and \
                 spinner glyph already occupy {minimum} columns; running step lines will \
                 over-run the terminal width",
                self.config.running_template_overhead
            )
        })
    }

    /// Width of the icon column: the widest [`ALL_STATUSES`] glyph.
    #[must_use]
    pub const fn icon_column_width(&self) -> usize {
        self.icon_column_width
    }

    /// Render the plan-header lines announcing `command_ids`, wrapped to `columns`.
    ///
    /// Continuation lines are indented under the first id (keeping the `Tree`
    /// rail); every line is clamped to `columns`. `columns == 0` keeps one line.
    #[must_use]
    pub fn render_plan_header(&self, command_ids: &[String], columns: u16) -> Vec<String> {
        let color = color_enabled();
        let pad = self.left_pad_str();
        let (lead, rail, closing) = match self.config.plan_header_style {
            PlanHeaderStyle::Plain => {
                (format!("{}Running: ", self.config.plan_header_prefix), "", String::new())
            }
            PlanHeaderStyle::Tree => ("┌ Running: ".to_string(), "│", format!("{pad}│")),
        };
        let lead_width = visible_width(&lead);
        let budget = if columns == 0 {
            usize::MAX
        } else {
            usize::from(columns)
                .saturating_sub(visible_width(pad).saturating_add(lead_width))
                .max(1)
        };
        let indent = " ".repeat(lead_width.saturating_sub(visible_width(rail)));
        let mut lines = vec![String::new()];
        for (i, text) in wrap_ids(command_ids, budget).iter().enumerate() {
            let line = if i == 0 {
                let body = format!("{lead}{text}");
                apply_with_prefix_gated(&body, self.header_prefix.as_deref(), color).into_owned()
            } else {
                let colored = apply_with_prefix_gated(text, self.header_prefix.as_deref(), color);
                format!("{rail}{indent}{colored}")
            };
            lines.push(format!("{pad}{line}"));
        }
        lines.push(closing);
        if columns > 0 {
            for line in &mut lines {
                *line = truncate_to_width(line, usize::from(columns)).into_owned();
            }
        }
        lines
    }

    /// Render the configured summary separator line, clamped to `columns`.
    ///
    /// Empty when no separator is configured.
    #[must_use]
    pub fn render_summary_separator(&self, columns: u16) -> String {
        if self.config.summary_separator.is_empty() {
            String::new()
        } else {
            let line = format!("{}{}", self.left_pad_str(), self.config.summary_separator);
            if columns > 0 {
                truncate_to_width(&line, usize::from(columns)).into_owned()
            } else {
                line
            }
        }
    }

    /// Shared layout for the left portion of a step line.
    ///
    /// `render` and `render_prefix` must agree byte-for-byte on these parts,
    /// since `render_separator` derives its layout math from the prefix width.
    #[must_use]
    pub fn step_prefix_parts(&self, status: StepStatus, state: RowState) -> StepPrefixParts<'_> {
        self.icon_prefix_parts(self.status_icon(status), state)
    }

    /// [`step_prefix_parts`](Self::step_prefix_parts) over an explicit icon, so
    /// report rows share the step icon-column alignment.
    #[must_use]
    pub fn icon_prefix_parts<'a>(&'a self, icon: &'a str, state: RowState) -> StepPrefixParts<'a> {
        let icon_width = visible_width(icon);
        let max_icon_width = self.icon_column_width();
        let (indent, spinner_cols) = match state {
            RowState::Running => ("", self.spinner_reserve_cols),
            RowState::Finished => (self.step_indent(), 0usize),
        };
        let pad =
            " ".repeat(max_icon_width.saturating_sub(icon_width.saturating_add(spinner_cols)));
        StepPrefixParts { indent, icon, pad }
    }

    /// Build the left portion of a step line: indent + icon + padding + label.
    #[must_use]
    pub fn render_prefix(&self, step: &StepLine, state: RowState) -> String {
        let parts = self.step_prefix_parts(step.status, state);
        format!("{}{}{} {}", parts.indent, parts.icon, parts.pad, step.label)
    }

    /// Build the separator (dots/dashes) between label and elapsed time.
    ///
    /// Solves `columns = reserved_chrome + prefix + space + sep + space + duration`
    /// for the separator run, floored at `MIN_SEP_GLYPHS`.
    #[must_use]
    pub fn render_separator(
        &self,
        prefix: &str,
        duration_str: &str,
        columns: usize,
        state: RowState,
    ) -> String {
        let line_budget = columns.saturating_sub(self.reserved_chrome(state));

        let prefix_width = visible_width(prefix);
        let leading_space = 1usize;
        let fixed_inside =
            prefix_width.saturating_add(visible_width(duration_str)).saturating_add(leading_space);

        let space_for_sep = line_budget.saturating_sub(fixed_inside);
        let sep_cols = space_for_sep.max(MIN_SEP_GLYPHS);
        let sep = self.separator_char();

        // `sep_cols` is in columns: divide by glyph width so a full-width
        // separator yields half as many repetitions.
        let dots_count =
            sep_cols.saturating_sub(1).checked_div(self.separator_char_cols).unwrap_or(0);
        let trailing_space = duration_str.is_empty();
        let sep_len = sep.len_utf8();
        let mut out = String::with_capacity(
            dots_count
                .saturating_mul(sep_len)
                .saturating_add(1)
                .saturating_add(usize::from(trailing_space)),
        );
        out.push(' ');
        for _ in 0..dots_count {
            out.push(sep);
        }
        if trailing_space {
            out.push(' ');
        }
        out
    }

    /// Render one `StepLine` within `columns`, as the runner prints it.
    #[must_use]
    pub fn render(&self, step: &StepLine, columns: u16) -> String {
        let trailing = step.elapsed.map_or_default(|d| self.format_elapsed(d));
        self.render_slot(
            &SlotLine {
                icon: self.status_icon(step.status),
                label: &step.label,
                trailing: &trailing,
                trailing_prefix: self.duration_prefix.as_deref(),
                state: RowState::of(step.status),
            },
            columns,
        )
    }

    /// Shared render path for one line of `{indent}{icon}{pad} label … trailing`,
    /// used by step lines and report rows.
    #[must_use]
    pub fn render_slot(&self, slot: &SlotLine<'_>, columns: u16) -> String {
        self.render_slot_gated(slot, columns, color_enabled())
    }

    /// [`Self::render_slot`] with an explicit colour gate.
    fn render_slot_gated(&self, slot: &SlotLine<'_>, columns: u16, color: bool) -> String {
        let parts = self.icon_prefix_parts(slot.icon, slot.state);
        let budget = usize::from(columns);
        let label = truncate_to_width(slot.label, self.label_budget(&parts, slot, budget));
        let plain_prefix = format!("{}{}{} {}", parts.indent, parts.icon, parts.pad, label);
        let plain_separator =
            self.render_separator(&plain_prefix, slot.trailing, budget, slot.state);

        let colored_label = apply_with_prefix_gated(&label, self.label_prefix.as_deref(), color);
        let colored_prefix =
            format!("{}{}{} {}", parts.indent, parts.icon, parts.pad, colored_label);
        let colored_separator =
            apply_with_prefix_gated(&plain_separator, self.separator_prefix.as_deref(), color);

        let body = if slot.trailing.is_empty() {
            format!("{colored_prefix}{colored_separator}")
        } else {
            let colored_trailing =
                apply_with_prefix_gated(slot.trailing, slot.trailing_prefix, color);
            format!("{colored_prefix}{colored_separator} {colored_trailing}")
        };
        // A trailing slot wider than the whole budget leaves no label to give
        // back, so clamp regardless.
        let body = if budget == 0 {
            body
        } else {
            truncate_to_width(&body, budget.saturating_sub(self.reserved_chrome(slot.state)))
                .into_owned()
        };
        // A running row's left pad is emitted by the running style, not here.
        match slot.state {
            RowState::Running => body,
            RowState::Finished => {
                let pad = self.left_pad_str();
                let pad = if budget == 0 { pad } else { pad.get(..budget).unwrap_or(pad) };
                format!("{pad}{body}")
            }
        }
    }

    /// Columns spent outside label, separator and trailing slot: the left pad,
    /// plus `running_template_overhead` on a running row (whose pad and template
    /// text the running style prepends). Single source of truth for all budgets.
    const fn reserved_chrome(&self, state: RowState) -> usize {
        let template_overhead = match state {
            RowState::Running => self.running_template_overhead(),
            RowState::Finished => 0,
        };
        template_overhead.saturating_add(self.left_pad())
    }

    fn label_budget(
        &self,
        parts: &StepPrefixParts<'_>,
        slot: &SlotLine<'_>,
        budget: usize,
    ) -> usize {
        if budget == 0 {
            // `usize::MAX` still routes the label through control-char stripping.
            return usize::MAX;
        }
        let spaces = 2usize;
        let reserved = self
            .reserved_chrome(slot.state)
            .saturating_add(visible_width(parts.indent))
            .saturating_add(visible_width(parts.icon))
            .saturating_add(parts.pad.len())
            .saturating_add(visible_width(slot.trailing))
            .saturating_add(spaces)
            .saturating_add(MIN_SEP_GLYPHS);
        budget.saturating_sub(reserved)
    }

    /// Render the run summary line: `Done`/`Failed` plus the elapsed time.
    #[must_use]
    pub fn render_summary(&self, outcome: RunOutcome, elapsed_secs: f64) -> String {
        let label = match outcome {
            RunOutcome::Success => "Done",
            RunOutcome::Failure => "Failed",
        };
        self.render_summary_text(&format!("{} in {}", label, format_duration(elapsed_secs)))
    }

    /// Render an arbitrary summary body with the theme's summary chrome.
    #[must_use]
    pub fn render_summary_text(&self, body: &str) -> String {
        self.render_summary_text_gated(body, color_enabled())
    }

    /// [`Self::render_summary_text`] with an explicit colour gate.
    fn render_summary_text_gated(&self, body: &str, color: bool) -> String {
        let colored = apply_with_prefix_gated(body, self.summary_prefix.as_deref(), color);
        format!("{}{}{}", self.left_pad_str(), self.summary_prefix(), colored)
    }
}

/// Display columns of an `indicatif` template outside its `{…}` placeholders.
fn template_literal_width(template: &str) -> usize {
    let mut literal = String::with_capacity(template.len());
    let mut depth = 0usize;
    for ch in template.chars() {
        match ch {
            '{' => depth = depth.saturating_add(1),
            '}' => depth = depth.saturating_sub(1),
            c if depth == 0 => literal.push(c),
            _ => {}
        }
    }
    visible_width(&literal)
}

/// Join `ids` with `, `, breaking into lines of at most `width` columns.
///
/// Lines break only between ids; an over-wide id is truncated on its own line.
/// Always returns at least one line.
fn wrap_ids(ids: &[String], width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for (i, id) in ids.iter().enumerate() {
        let comma = usize::from(i.saturating_add(1) < ids.len());
        let needed = visible_width(id).saturating_add(comma);
        if current.is_empty() {
            current.push_str(id);
        } else if visible_width(&current).saturating_add(2).saturating_add(needed) <= width {
            current.push_str(", ");
            current.push_str(id);
        } else {
            // Only a lone over-wide id needs the cut; the `,` survives it.
            let kept = truncate_to_width(&current, width.saturating_sub(1));
            lines.push(format!("{kept},"));
            current.clone_from(id);
        }
    }
    lines.push(truncate_to_width(&current, width).into_owned());
    lines
}
