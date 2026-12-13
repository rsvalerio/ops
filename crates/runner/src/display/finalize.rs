//! Run-finished finalization helpers for `ProgressDisplay`.

use super::github::StepOutcome;
use super::style::pending_style;
use super::{write_stderr, ProgressDisplay};
use indicatif::ProgressBar;
use ops_core::output::{StepLine, StepStatus};
use ops_theme::{self as theme, BoxSnapshot, RunOutcome};
use std::io::{self, Write};

impl ProgressDisplay {
    /// Finalize step bars still running (e.g. cancelled by `fail_fast`), which
    /// would otherwise vanish from the frame and disagree with the `Done N/M` count.
    pub(super) fn finalize_orphan_bars(&mut self) {
        // `bars` and `steps` are filled in lock-step; zip tolerates divergence.
        for (bar, (id, display)) in self.state.bars.iter().zip(self.state.steps.iter()) {
            if bar.is_finished() {
                continue;
            }
            bar.disable_steady_tick();
            let elapsed = bar.elapsed().as_secs_f64();
            let step = StepLine::new(StepStatus::Skipped, display.clone(), Some(elapsed));
            self.completed_steps = self.completed_steps.saturating_add(1);
            self.skipped_steps = self.skipped_steps.saturating_add(1);
            if let Some(ref mut github) = self.github {
                github.record_skipped(display, elapsed);
            }
            if let Some(ref mut junit) = self.junit {
                junit.step_finished(
                    display,
                    &StepOutcome {
                        id,
                        status: StepStatus::Skipped,
                        duration_secs: elapsed,
                        failure: None,
                    },
                );
            }
            let line = self.render_and_wrap_step(&step);
            self.finish_bar(bar, line);
        }
    }

    /// Write the `--junit` report; a failure is reported but never fails the run.
    pub(super) fn write_junit_report(&self, duration_secs: f64) {
        let Some(ref junit) = self.junit else {
            return;
        };
        if let Err(e) = junit.write(duration_secs) {
            // Debug-format so a path with newlines or ANSI escapes cannot forge log records.
            tracing::warn!(
                path = ?junit.path().display(),
                error = %e,
                "failed to write JUnit report"
            );
            write_stderr(Some(&format!(
                "[ops] failed to write JUnit report {:?}: {e}",
                junit.path().display()
            )));
        }
    }

    /// Report tap truncation once, to stderr and as a marker in the tap file, so a
    /// partial tap is never read as "no failures".
    pub(super) fn report_tap_truncation(&mut self) {
        let Some(ref mut tap) = self.tap else {
            return;
        };
        // Flushing here completes the file and surfaces deferred write failures in time.
        tap.flush();
        let Some((step_id, kind)) = tap.take_truncation() else {
            return;
        };
        tracing::warn!(
            target: "ops::tap",
            step_id = %step_id,
            kind = %kind,
            "tap file truncated after step"
        );
        let line = format!("[ops] tap file truncated after step {step_id} due to: {kind}");
        write_stderr(Some(&line));
        tap.append_marker(&line);
    }

    /// Finalize the boxed layout; returns `true` when the theme renders one.
    pub(super) fn finalize_boxed_layout(&self, duration_secs: f64, success: bool) -> bool {
        let Some(bottom) = self.render.theme.box_bottom_border(BoxSnapshot {
            completed: self.completed_steps,
            failed: self.failed_steps,
            skipped: self.skipped_steps,
            total: self.total_steps,
            elapsed_secs: duration_secs,
            outcome: RunOutcome::from_success(success),
            columns: self.render.columns,
            command_ids: &self.state.plan_command_ids,
        }) else {
            return false;
        };
        if let Some(ref hb) = self.header_bar {
            hb.finish_with_message(self.render_header_message());
        }
        if let Some(ref fb) = self.footer_bar {
            fb.finish_with_message(bottom.clone());
            self.write_non_tty(&bottom);
        } else {
            let pb = self.multi.add(ProgressBar::new(0));
            self.finish_bar(&pb, bottom);
        }
        true
    }

    /// Finalize the flat layout, falling back to a separator + summary when no plan started.
    pub(super) fn finalize_flat_layout(&self, duration_secs: f64, success: bool) {
        let summary = self.format_summary(duration_secs, success);

        if let Some(ref fb) = self.footer_bar {
            fb.finish_with_message(summary.clone());
            self.write_non_tty(&summary);
            return;
        }

        self.render_fallback_separator();
        let summary_pb = self.multi.add(ProgressBar::new(0));
        self.finish_bar(&summary_pb, summary);
    }

    fn format_summary(&self, duration_secs: f64, success: bool) -> String {
        if self.total_steps > 0 {
            let elapsed = theme::format_duration(duration_secs);
            // On failure, show the breakdown: "Failed N/M" conflated terminal and successful steps.
            let body = if success {
                format!("Done {}/{} in {}", self.completed_steps, self.total_steps, elapsed)
            } else {
                let succeeded = self
                    .completed_steps
                    .saturating_sub(self.failed_steps)
                    .saturating_sub(self.skipped_steps);
                format!(
                    "{} succeeded, {} skipped, {} failed of {} in {}",
                    succeeded, self.skipped_steps, self.failed_steps, self.total_steps, elapsed
                )
            };
            let colored = theme::style::apply_style(&body, self.render.theme.summary_color());
            format!(
                "{}{}{}",
                self.render.theme.left_pad_str(),
                self.render.theme.summary_prefix(),
                colored
            )
        } else {
            self.render.theme.render_summary(RunOutcome::from_success(success), duration_secs)
        }
    }

    fn render_fallback_separator(&self) {
        let separator = self.render.theme.render_summary_separator(self.render.columns);

        if self.render.is_tty {
            let separator_message = if separator.is_empty() { " ".to_string() } else { separator };
            let pb = self.state.bars.last().map_or_else(
                || self.multi.add(ProgressBar::new(0)),
                |last_bar| self.multi.insert_after(last_bar, ProgressBar::new(0)),
            );
            pb.set_style(pending_style());
            pb.finish_with_message(separator_message);
        } else if separator.is_empty() {
            write_stderr(None);
        } else if let Err(e) = write!(io::stderr(), "{separator}") {
            tracing::debug!(error = %e, "stderr write failed");
        }
    }
}
