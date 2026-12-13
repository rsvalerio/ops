//! Step-line shared types and duration formatting.

use ops_core::output::StepStatus;

/// Whether a rendered row is a live, still-running step or a finished one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    /// The step is still running.
    Running,
    /// The step has reached a terminal state, or the row is not a step.
    Finished,
}

impl RowState {
    /// The row state a step in `status` is drawn with.
    #[must_use]
    pub const fn of(status: StepStatus) -> Self {
        if matches!(status, StepStatus::Running) {
            Self::Running
        } else {
            Self::Finished
        }
    }
}

/// Whether a run (so far) has succeeded, as shown in its summary line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    /// Every step succeeded.
    Success,
    /// At least one step did not succeed.
    Failure,
}

impl RunOutcome {
    /// [`Self::Success`] when `success`, otherwise [`Self::Failure`].
    #[must_use]
    pub const fn from_success(success: bool) -> Self {
        if success {
            Self::Success
        } else {
            Self::Failure
        }
    }
}

/// Format a duration in seconds: `5.37s`, `2m14s`, `1h2m3s`.
///
/// NaN, negative and infinite input renders as `"--"`.
#[must_use]
pub fn format_duration(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "--".to_string();
    }
    if secs < 60.0 {
        return format!("{secs:.2}s");
    }
    let total_secs = whole_secs(secs);
    if total_secs < 3600 {
        let mins = total_secs / 60;
        let remaining = total_secs % 60;
        format!("{mins}m{remaining}s")
    } else {
        let hours = total_secs / 3600;
        let remaining = total_secs % 3600;
        let mins = remaining / 60;
        let secs_part = remaining % 60;
        format!("{hours}h{mins}m{secs_part}s")
    }
}

/// Columns [`format_running_elapsed`] never exceeds: the `{elapsed:>6}` template field.
pub const RUNNING_ELAPSED_WIDTH: usize = 6;

/// Format a running step's elapsed time in at most [`RUNNING_ELAPSED_WIDTH`] columns.
///
/// Past an hour [`format_duration`] needs eight columns, so this drops seconds:
/// `1h00m` .. `99h59m`, then `4d04h` .. `99d23h`, then whole days.
#[must_use]
pub fn format_running_elapsed(secs: f64) -> String {
    if !secs.is_finite() || secs < 3600.0 {
        return format_duration(secs);
    }
    let total_secs = whole_secs(secs);
    let hours = total_secs / 3600;
    if hours < 100 {
        return format!("{hours}h{:02}m", (total_secs % 3600) / 60);
    }
    let days = total_secs / 86_400;
    if days < 100 {
        format!("{days}d{:02}h", (total_secs % 86_400) / 3600)
    } else {
        format!("{days}d")
    }
}

/// Whole seconds in a finite, non-negative `secs`, saturating at `u64::MAX`.
const fn whole_secs(secs: f64) -> u64 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "no From/TryFrom spells the intended guard-bounded conversion: \
                  `u64::MAX as f64` rounds up to the clamp bound, and the clamped \
                  value saturates to u64 there"
    )]
    let total_secs = {
        let clamped = secs.trunc().clamp(0.0, u64::MAX as f64);
        clamped as u64
    };
    total_secs
}

/// Snapshot of run-plan progress passed to the boxed layout border methods.
#[derive(Debug, Clone, Copy)]
pub struct BoxSnapshot<'a> {
    /// Steps in a terminal state so far, failed and skipped included.
    pub completed: usize,
    /// Steps that ended in `StepStatus::Failed`.
    pub failed: usize,
    /// Steps that ended in `StepStatus::Skipped` (cancelled, `fail_fast` orphans, …).
    pub skipped: usize,
    /// Total steps in the plan.
    pub total: usize,
    /// Elapsed seconds since the plan started (wall-clock).
    pub elapsed_secs: f64,
    /// Whether the run has been fully successful up to this point.
    pub outcome: RunOutcome,
    /// Terminal columns available for the border.
    pub columns: u16,
    /// Command IDs of the plan, for headers that list them (e.g. `Running: build, test`).
    pub command_ids: &'a [String],
}

/// Inputs to `ConfigurableTheme::render_slot`: left chrome, label, dotted separator
/// and a right-aligned trailing slot, shared by step lines and report rows.
#[derive(Debug, Clone, Copy)]
pub struct SlotLine<'a> {
    /// Glyph for the icon column (theme step icon OR report status icon).
    pub icon: &'a str,
    /// Command label / section name shown after the icon.
    pub label: &'a str,
    /// Right-aligned trailing string: `"1.20s"` | `"None"` | `"28 warnings"` | `""`.
    pub trailing: &'a str,
    /// Precomputed SGR prefix for the trailing slot; `None` renders plain.
    pub trailing_prefix: Option<&'a str>,
    /// Running rows drop the left pad and reserve spinner width.
    pub state: RowState,
}

/// The left portion of a step line, `{indent}{icon}{pad} `, shared by `render` and
/// `render_prefix` so they cannot drift.
#[derive(Debug, Clone)]
pub struct StepPrefixParts<'a> {
    /// Leading indent (empty for running rows; spinner template emits its own indent).
    pub indent: &'a str,
    /// Status icon glyph.
    pub icon: &'a str,
    /// Spaces padding the icon column to `icon_column_width`.
    pub pad: String,
}
