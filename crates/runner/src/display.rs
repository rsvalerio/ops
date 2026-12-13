//! Progress display: step-line rendering, progress bars, and CLI event handling.

mod error_detail;
mod finalize;
mod github;
mod junit;
mod progress_state;
mod render_config;
mod style;
mod tap;
#[cfg(test)]
mod tests;

pub use error_detail::ErrorDetailRenderer;
pub use render_config::{DisplayOptions, RenderConfig, StderrTail};

use crate::command::RunnerEvent;
use ops_core::config::CommandId;
use ops_core::output::{StepLine, StepStatus};
use ops_theme::{self as theme, BoxSnapshot, RunOutcome};

use github::{GithubActions, StepOutcome};
use indicatif::{MultiProgress, ProgressBar, ProgressDrawTarget, ProgressStyle};
use junit::JunitReport;
use progress_state::ProgressState;
use std::io::{self, IsTerminal, Write};
use std::marker::PhantomData;
use std::time::{Duration, Instant};
use tap::TapWriter;

use style::{build_running_style, pending_style, SPINNER_TICK_INTERVAL_MS};

/// Default number of stderr tail lines to show in error details.
#[cfg(test)]
const DEFAULT_STDERR_TAIL_LINES: usize = 5;

/// Write to stderr, logging at debug level on failure (broken pipe, no TTY).
#[inline]
pub(super) fn write_stderr(line: Option<&str>) {
    let result =
        line.map_or_else(|| writeln!(io::stderr()), |text| writeln!(io::stderr(), "{text}"));
    if let Err(e) = result {
        tracing::debug!(error = %e, "stderr write failed");
    }
}

/// Progress bar state and rendering for the CLI event loop.
pub struct ProgressDisplay {
    pub(super) render: RenderConfig,
    pub(super) multi: MultiProgress,
    pub(crate) state: ProgressState,
    // Cloned per bar because `ProgressBar::with_style` takes ownership.
    running_style: ProgressStyle,
    footer_separator: Option<ProgressBar>,
    pub(super) footer_bar: Option<ProgressBar>,
    pub(super) header_bar: Option<ProgressBar>,
    /// Steps that reached a terminal state (succeeded, failed or skipped), not
    /// only successes; the name matches `BoxSnapshot.completed`.
    pub(crate) completed_steps: usize,
    pub(super) failed_steps: usize,
    pub(super) skipped_steps: usize,
    pub(super) total_steps: usize,
    run_started_at: Option<Instant>,
    /// Tap-file writer; `None` when no tap was requested.
    pub(super) tap: Option<TapWriter>,
    /// GitHub Actions reporter, present only when running under
    /// `GITHUB_ACTIONS=true` without a TTY (the runner's log is plain text).
    github: Option<GithubActions>,
    /// `JUnit` XML report for `--junit <file>`, written at `RunFinished`.
    junit: Option<JunitReport>,
    /// `!Send` marker keeping [`Self::handle_event`], which does blocking stderr
    /// and tap writes, off multi-thread tokio workers. No field needs it, so
    /// remove it only together with a move to async writes.
    _not_send: PhantomData<*const ()>,
}

/// Pins [`ProgressDisplay`] as `!Send` in every build profile.
///
/// Autoref specialization: if the type became `Send`, the `MustBeSend` impl
/// would also apply and the call below fails to resolve (E0034).
#[allow(dead_code)]
mod assert_progress_display_not_send {
    use super::ProgressDisplay;

    trait NotSend {
        fn assert_not_send(&self) {}
    }
    impl<T: ?Sized> NotSend for T {}

    trait MustBeSend {
        fn assert_not_send(&self) {}
    }
    impl<T: ?Sized + Send> MustBeSend for T {}

    fn _typecheck(d: &ProgressDisplay) {
        d.assert_not_send();
    }
}

impl ProgressDisplay {
    fn is_stderr_tty() -> bool {
        std::io::stderr().is_terminal()
    }

    /// # Errors
    ///
    /// If the configured theme name does not resolve to a built-in or
    /// `[themes]` entry, or the tap file cannot be opened.
    pub fn new(opts: DisplayOptions<'_>) -> anyhow::Result<Self> {
        Self::new_with_tty_check(opts, Self::is_stderr_tty)
    }

    fn new_with_tty_check<F>(opts: DisplayOptions<'_>, is_tty_fn: F) -> anyhow::Result<Self>
    where
        F: FnOnce() -> bool,
    {
        let DisplayOptions { output, display_map, custom_themes, tap, junit, verbose } = opts;
        let is_tty = is_tty_fn();
        let multi = MultiProgress::with_draw_target(if is_tty {
            ProgressDrawTarget::stderr()
        } else {
            ProgressDrawTarget::hidden()
        });
        let resolved_theme = theme::resolve_theme(&output.theme, custom_themes)?;
        let running_style = build_running_style(&resolved_theme, &output.theme)?;
        let tap = tap.map(TapWriter::new);
        let junit = junit.map(JunitReport::new);
        let github = if is_tty { None } else { GithubActions::from_env() };
        // Verbose means unbounded; otherwise the configured value.
        let stderr_tail = if verbose {
            StderrTail::Unbounded
        } else {
            StderrTail::Limited(output.stderr_tail_lines)
        };

        Ok(Self {
            render: RenderConfig {
                theme: resolved_theme,
                columns: output.resolve_columns(),
                is_tty,
                show_error_detail: output.show_error_detail,
                stderr_tail,
            },
            multi,
            state: ProgressState::new(display_map),
            running_style,
            footer_separator: None,
            footer_bar: None,
            header_bar: None,
            completed_steps: 0,
            failed_steps: 0,
            skipped_steps: 0,
            total_steps: 0,
            run_started_at: None,
            tap,
            github,
            junit,
            _not_send: PhantomData,
        })
    }

    /// Returns a reference to the render config for testing.
    #[cfg(test)]
    #[must_use]
    pub const fn render_config(&self) -> &RenderConfig {
        &self.render
    }

    fn step_index(&self, id: &str) -> Option<usize> {
        self.state.step_index(id)
    }

    /// Helper to write line to stderr when not in TTY mode.
    #[inline]
    pub(super) fn write_non_tty(&self, line: &str) {
        if !self.render.is_tty {
            write_stderr(Some(line));
        }
    }

    fn emit_line(&self, line: &str) {
        if self.render.is_tty {
            if let Err(e) = self.multi.println(line) {
                tracing::debug!(error = %e, "MultiProgress println failed");
            }
        } else if line.is_empty() {
            write_stderr(None);
        } else {
            write_stderr(Some(line));
        }
    }

    /// Takes `String` so indicatif's `finish_with_message` can move it.
    pub(super) fn finish_bar(&self, bar: &ProgressBar, line: String) {
        bar.set_style(pending_style());
        self.write_non_tty(&line);
        bar.finish_with_message(line);
    }

    /// Dispatch a `RunnerEvent` to the appropriate handler method.
    ///
    /// Performs blocking I/O, so it must only run from a synchronous event pump;
    /// [`ProgressDisplay`] is `!Send` to make that structural.
    ///
    /// ```compile_fail
    /// fn assert_send<T: Send>() {}
    /// assert_send::<ops_runner::display::ProgressDisplay>();
    /// ```
    pub fn handle_event(&mut self, event: RunnerEvent) {
        match event {
            RunnerEvent::PlanStarted { command_ids } => self.on_plan_started(&command_ids),
            RunnerEvent::StepStarted { id, .. } => self.on_step_started(&id),
            RunnerEvent::StepOutput { id, line, stderr } => self.on_step_output(&id, &line, stderr),
            RunnerEvent::StepFinished { id, duration_secs, display_cmd } => {
                self.on_step_finished(&id, duration_secs, display_cmd.as_deref());
            }
            RunnerEvent::StepSkipped { id, display_cmd } => {
                self.on_step_skipped(&id, display_cmd.as_deref());
            }
            RunnerEvent::StepFailed { id, duration_secs, message, display_cmd } => {
                self.on_step_failed(&id, duration_secs, &message, display_cmd.as_deref());
            }
            RunnerEvent::RunFinished { duration_secs, success } => {
                self.on_run_finished(duration_secs, success);
            }
            RunnerEvent::StepOutputDropped { id, dropped_count } => {
                // Always shown: drops only happen while aborting, and the reader must know
                // the failure box's last lines are not the step's real last lines.
                let line = format!(
                    "[ops] {id}: {dropped_count} trailing output line(s) dropped: the run was aborted"
                );
                self.emit_line(&line);
                self.tap_line_for(&line, Some(id.as_str()));
            }
        }
    }

    fn on_plan_started(&mut self, command_ids: &[CommandId]) {
        self.state.reset_for_plan(command_ids);
        if let Some(ref mut github) = self.github {
            github.reset();
        }
        if let Some(ref mut junit) = self.junit {
            junit.reset();
        }

        self.total_steps = command_ids.len();
        self.completed_steps = 0;
        self.failed_steps = 0;
        self.skipped_steps = 0;
        self.run_started_at = Some(Instant::now());

        let is_boxed = self
            .render
            .theme
            .box_top_border(BoxSnapshot {
                completed: 0,
                failed: 0,
                skipped: 0,
                total: self.total_steps,
                elapsed_secs: 0.0,
                outcome: RunOutcome::Success,
                columns: self.render.columns,
                command_ids: &self.state.plan_command_ids,
            })
            .is_some();

        if !is_boxed {
            let header_lines = self
                .render
                .theme
                .render_plan_header(&self.state.plan_command_ids, self.render.columns);
            for line in &header_lines {
                self.emit_line(line);
            }
        }

        // Boxed layout: emit the top border bar first so step bars appear below it.
        if is_boxed {
            self.create_header_bar();
        }

        self.create_pending_bars();

        self.create_footer();
    }

    fn create_header_bar(&mut self) {
        let msg = self.render_header_message();
        let pb = self
            .multi
            .add(ProgressBar::new(0).with_style(pending_style()).with_message(msg.clone()));
        pb.tick();
        self.write_non_tty(&msg);
        self.header_bar = Some(pb);
    }

    /// Build a [`BoxSnapshot`] of the plan's live state for header and footer.
    fn live_box_snapshot(&self) -> BoxSnapshot<'_> {
        let elapsed = self.run_started_at.map_or(0.0, |t| t.elapsed().as_secs_f64());
        let success_so_far = self.failed_steps == 0;
        BoxSnapshot {
            completed: self.completed_steps,
            failed: self.failed_steps,
            skipped: self.skipped_steps,
            total: self.total_steps,
            elapsed_secs: elapsed,
            outcome: RunOutcome::from_success(success_so_far),
            columns: self.render.columns,
            command_ids: &self.state.plan_command_ids,
        }
    }

    pub(super) fn render_header_message(&self) -> String {
        self.render.theme.box_top_border(self.live_box_snapshot()).unwrap_or_default()
    }

    /// Progress cell glyph for a step: `█` done, `▓` running, `░` pending.
    /// Driven by status, not row order, since parallel steps finish out of order.
    const fn progress_cell(status: StepStatus) -> &'static str {
        match status {
            StepStatus::Pending => "░",
            StepStatus::Running => "▓",
            // Done; the wildcard also covers future `#[non_exhaustive]` variants.
            _ => "█",
        }
    }

    /// Render a step with the theme, reserving columns for the box frame and
    /// wrapping the result for boxed layouts.
    pub(super) fn render_and_wrap_step(&self, step: &StepLine) -> String {
        let reserve = self.render.theme.step_column_reserve();
        let effective = self.render.columns.saturating_sub(reserve);
        let inner = self.render.theme.render(step, effective);
        let cell = Self::progress_cell(step.status);
        self.render.theme.wrap_step_line(&inner, cell, self.render.columns)
    }

    fn create_pending_bars(&mut self) {
        let pending_lines: Vec<String> = self
            .state
            .steps
            .iter()
            .map(|(_, display)| {
                let step = StepLine::new(StepStatus::Pending, display.clone(), None);
                self.render_and_wrap_step(&step)
            })
            .collect();

        self.state.bars.clear();
        for line in &pending_lines {
            let pb = self.multi.add(
                ProgressBar::new_spinner().with_style(pending_style()).with_message(line.clone()),
            );
            pb.tick();
            self.write_non_tty(line);
            self.state.bars.push(pb);
        }
    }

    fn create_footer(&mut self) {
        let is_boxed = self.header_bar.is_some();
        if is_boxed {
            // Boxed layout: the footer bar is a live bottom border, locked at RunFinished.
            let footer_pb = self.multi.add(
                ProgressBar::new(0)
                    .with_style(pending_style())
                    .with_message(self.render_footer_message()),
            );
            footer_pb.tick();
            self.footer_bar = Some(footer_pb);
            return;
        }

        let separator = self.render.theme.render_summary_separator(self.render.columns);
        let separator_message = if separator.is_empty() { " ".to_string() } else { separator };

        let sep_pb = self.multi.add(ProgressBar::new(0));
        sep_pb.set_style(pending_style());
        sep_pb.finish_with_message(separator_message);
        self.footer_separator = Some(sep_pb);

        let footer_msg = self.render_footer_message();
        let footer_pb = self
            .multi
            .add(ProgressBar::new(0).with_style(pending_style()).with_message(footer_msg));
        footer_pb.tick();
        self.footer_bar = Some(footer_pb);
    }

    fn render_footer_message(&self) -> String {
        // Boxed layout: a live bottom border keeps the frame closed while running.
        if self.header_bar.is_some() {
            if let Some(bottom) = self.render.theme.box_bottom_border(self.live_box_snapshot()) {
                return bottom;
            }
        }
        format!(
            "{}{}Done {}/{}…",
            self.render.theme.left_pad_str(),
            self.render.theme.summary_prefix(),
            self.completed_steps,
            self.total_steps
        )
    }

    fn on_step_started(&self, id: &str) {
        let Some(i) = self.step_index(id) else {
            return;
        };
        // `steps` and `bars` are filled in lock-step, so a valid index addresses
        // both; skip the update rather than panic if that ever breaks.
        let Some(display) = self.state.steps.get(i).map(|(_, d)| d.clone()) else {
            return;
        };
        let step = StepLine::new(StepStatus::Running, display, None);
        // The running template reserves its own chrome width, so pass the full
        // `columns`; subtracting `step_column_reserve` would double-count it.
        let line = self.render.theme.render(&step, self.render.columns);
        if let Some(bar) = self.state.bars.get(i) {
            bar.set_style(self.running_style.clone());
            bar.set_message(line);
            bar.enable_steady_tick(Duration::from_millis(SPINNER_TICK_INTERVAL_MS));
        }
        self.refresh_header_bar();
        self.refresh_footer_bar();
    }

    fn refresh_header_bar(&self) {
        if let Some(ref hb) = self.header_bar {
            hb.set_message(self.render_header_message());
        }
    }

    fn refresh_footer_bar(&self) {
        // Boxed layout only; flat themes set Done N/M per step in finish_step.
        if self.header_bar.is_some() {
            if let Some(ref fb) = self.footer_bar {
                fb.set_message(self.render_footer_message());
            }
        }
    }

    fn tap_line_for(&mut self, line: &str, step_id: Option<&str>) {
        if let Some(ref mut tap) = self.tap {
            tap.write_line(line, step_id);
        }
    }

    fn on_step_output(&mut self, id: &str, line: &crate::command::OutputLine, stderr: bool) {
        if stderr {
            // Pass the borrowed text so the ring does not retain the capture buffer.
            self.state.record_stderr(id, line.as_str(), self.render.stderr_tail.cap());
        }
        if let Some(ref mut github) = self.github {
            github.record_output(id, line.as_str());
        }
        if let Some(ref mut junit) = self.junit {
            junit.record_output(id, line.as_str());
        }
        self.tap_line_for(line.as_str(), Some(id));
    }

    fn finish_step(
        &mut self,
        id: &str,
        status: StepStatus,
        duration_secs: f64,
        display_cmd: Option<&str>,
    ) -> Option<usize> {
        // Terminal events consume the front of the per-id occurrence queue, so a
        // repeated id routes its second pair to the second bar.
        let i = self.state.consume_step_index(id)?;
        // A missing bar means the row is gone: return None rather than panic.
        let bar = self.state.bars.get(i)?;
        bar.disable_steady_tick();
        // Same fallback as `resolve_step_display` when no override exists.
        let fallback = self.state.steps.get(i).map_or(id, |step| step.1.as_str());
        let display = display_cmd.unwrap_or(fallback);
        let step = StepLine::new(status, display.to_string(), Some(duration_secs));
        // Count before rendering so the row shows the done glyph; each counter
        // advances once per terminal event.
        self.completed_steps = self.completed_steps.saturating_add(1);
        if matches!(status, StepStatus::Failed) {
            self.failed_steps = self.failed_steps.saturating_add(1);
        } else if matches!(status, StepStatus::Skipped) {
            self.skipped_steps = self.skipped_steps.saturating_add(1);
        }
        let line = self.render_and_wrap_step(&step);
        self.finish_bar(bar, line);
        if let Some(ref fb) = self.footer_bar {
            let msg = self.render_footer_message();
            fb.set_message(msg);
        }
        self.refresh_header_bar();

        Some(i)
    }

    fn on_step_finished(&mut self, id: &str, duration_secs: f64, display_cmd: Option<&str>) {
        if let Some(i) = self.finish_step(id, StepStatus::Succeeded, duration_secs, display_cmd) {
            let outcome =
                StepOutcome { id, status: StepStatus::Succeeded, duration_secs, failure: None };
            self.emit_step_reports(i, display_cmd, &outcome);
        }
    }

    /// Feed the finished step at row `i` to the GitHub Actions and `JUnit`
    /// reporters, if active.
    fn emit_step_reports(
        &mut self,
        i: usize,
        display_cmd: Option<&str>,
        outcome: &StepOutcome<'_>,
    ) {
        if self.github.is_none() && self.junit.is_none() {
            return;
        }
        let fallback = self.state.steps.get(i).map_or(outcome.id, |step| step.1.as_str());
        let display = display_cmd.unwrap_or(fallback);
        if let Some(ref mut junit) = self.junit {
            junit.step_finished(display, outcome);
        }
        if let Some(ref mut github) = self.github {
            for line in github.step_finished(display, outcome) {
                write_stderr(Some(&line));
            }
        }
    }

    fn on_step_skipped(&mut self, id: &str, display_cmd: Option<&str>) {
        // Read the bar's elapsed before `finish_step` disables its tick.
        let elapsed = self
            .step_index(id)
            .and_then(|i| self.state.bars.get(i))
            .map_or(0.0, |bar| bar.elapsed().as_secs_f64());
        if let Some(i) = self.finish_step(id, StepStatus::Skipped, elapsed, display_cmd) {
            let outcome = StepOutcome {
                id,
                status: StepStatus::Skipped,
                duration_secs: elapsed,
                failure: None,
            };
            self.emit_step_reports(i, display_cmd, &outcome);
        }
    }

    fn render_error_details_tty(&self, bar_index: usize, detail_lines: &[String]) {
        // Without an anchor row there is nothing to insert after; skip.
        let Some(mut anchor) = self.state.bars.get(bar_index).cloned() else {
            return;
        };
        for detail_line in detail_lines {
            let pb = self.multi.insert_after(&anchor, ProgressBar::new(0));
            pb.set_style(pending_style());
            pb.finish_with_message(detail_line.clone());
            anchor = pb;
        }
    }

    fn render_error_details_non_tty(detail_lines: &[String]) {
        for detail_line in detail_lines {
            write_stderr(Some(detail_line));
        }
    }

    fn on_step_failed(
        &mut self,
        id: &str,
        duration_secs: f64,
        message: &str,
        display_cmd: Option<&str>,
    ) {
        let Some(i) = self.finish_step(id, StepStatus::Failed, duration_secs, display_cmd) else {
            return;
        };
        let outcome =
            StepOutcome { id, status: StepStatus::Failed, duration_secs, failure: Some(message) };
        self.emit_step_reports(i, display_cmd, &outcome);

        if !self.render.show_error_detail {
            return;
        }

        let stderr_tail = self.state.step_stderr.get_mut(id).map_or_default(|buf| {
            ErrorDetailRenderer::extract_stderr_tail(
                buf.make_contiguous(),
                self.render.stderr_tail.max_lines(),
            )
        });
        let renderer = ErrorDetailRenderer::new(&self.render.theme, self.render.columns);
        let detail_lines = renderer.render(message, &stderr_tail);

        if self.render.is_tty {
            self.render_error_details_tty(i, &detail_lines);
        } else {
            Self::render_error_details_non_tty(&detail_lines);
        }
    }

    fn on_run_finished(&mut self, duration_secs: f64, success: bool) {
        self.finalize_orphan_bars();
        self.report_tap_truncation();
        if let Some(ref github) = self.github {
            github.write_summary(success, duration_secs);
        }
        self.write_junit_report(duration_secs);
        if self.finalize_boxed_layout(duration_secs, success) {
            return;
        }
        self.finalize_flat_layout(duration_secs, success);
    }
}
