//! Events emitted during command execution for plain-text (theme) output,
//! plus the [`PlanLifecycle`] bookend that emits `PlanStarted` / `RunFinished`
//! around every plan run.

use ops_core::config::CommandId;
use serde::{Serialize, Serializer};
use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

/// A captured stdout/stderr line carried by [`RunnerEvent::StepOutput`].
///
/// A byte range into an `Arc<str>` shared by every line of a capture buffer,
/// so per-line events cost a refcount bump; serializes as a plain string.
#[derive(Clone)]
pub struct OutputLine {
    buf: Arc<str>,
    range: Range<usize>,
}

impl OutputLine {
    /// Build an `OutputLine` over the entire `Arc<str>` buffer.
    #[must_use]
    pub fn whole(buf: Arc<str>) -> Self {
        let len = buf.len();
        Self { buf, range: 0..len }
    }

    /// Build an `OutputLine` over a sub-range of `buf`.
    ///
    /// `range` must be in bounds and on UTF-8 char boundaries.
    #[must_use]
    pub fn slice(buf: Arc<str>, range: Range<usize>) -> Self {
        debug_assert!(range.end <= buf.len());
        debug_assert!(buf.is_char_boundary(range.start));
        debug_assert!(buf.is_char_boundary(range.end));
        Self { buf, range }
    }

    /// Visible bytes of this line.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Degrade to an empty line rather than panicking mid-render if the
        // `slice` invariant ever breaks.
        self.buf.get(self.range.clone()).unwrap_or("")
    }

    /// Backing buffer, so tests can pin Arc sharing with `Arc::ptr_eq`.
    #[cfg(test)]
    pub(crate) const fn buf_arc(&self) -> &Arc<str> {
        &self.buf
    }
}

impl std::fmt::Debug for OutputLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl std::fmt::Display for OutputLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::ops::Deref for OutputLine {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl Serialize for OutputLine {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        ser.serialize_str(self.as_str())
    }
}

impl PartialEq for OutputLine {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}
impl Eq for OutputLine {}

impl From<&str> for OutputLine {
    fn from(s: &str) -> Self {
        Self::whole(Arc::from(s))
    }
}

impl From<String> for OutputLine {
    fn from(s: String) -> Self {
        Self::whole(Arc::from(s))
    }
}

/// Tracks the lifecycle of a plan execution (`PlanStarted` → `RunFinished` bookends).
pub struct PlanLifecycle {
    start: Instant,
}

impl PlanLifecycle {
    pub(crate) fn begin(command_ids: &[CommandId], on_event: &mut impl FnMut(RunnerEvent)) -> Self {
        on_event(RunnerEvent::PlanStarted { command_ids: command_ids.to_vec() });
        Self { start: Instant::now() }
    }

    /// Takes `success` rather than the results so a partial slice cannot
    /// misreport the run outcome.
    pub(crate) fn finish(self, success: bool, on_event: &mut impl FnMut(RunnerEvent)) {
        on_event(RunnerEvent::RunFinished {
            duration_secs: self.start.elapsed().as_secs_f64(),
            success,
        });
    }
}

/// Events emitted during command execution for plain-text (theme) output.
///
/// `#[non_exhaustive]`: cross-crate `match` sites need a wildcard arm.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub enum RunnerEvent {
    /// Execution plan started (list of command ids).
    PlanStarted { command_ids: Vec<CommandId> },
    /// A single command started.
    ///
    /// `display_cmd` stays `Option<String>` so the serde shape is a plain string.
    StepStarted {
        id: CommandId,
        /// Display string for the command (e.g. "cargo build --all-targets").
        display_cmd: Option<String>,
    },
    /// A single command produced a stdout/stderr line.
    StepOutput { id: CommandId, line: OutputLine, stderr: bool },
    /// A parallel step stopped forwarding output because the run aborted, so
    /// the display can say `dropped_count` trailing lines are missing.
    StepOutputDropped { id: CommandId, dropped_count: u64 },
    /// A single command finished successfully.
    StepFinished { id: CommandId, duration_secs: f64, display_cmd: Option<String> },
    /// A single command was skipped (e.g. abort flag set before execution).
    StepSkipped { id: CommandId, display_cmd: Option<String> },
    /// A single command failed.
    StepFailed { id: CommandId, duration_secs: f64, message: String, display_cmd: Option<String> },
    /// Entire run finished (total duration, success).
    RunFinished { duration_secs: f64, success: bool },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runner_event_serializes_to_json() {
        let event = RunnerEvent::PlanStarted { command_ids: vec!["build".into(), "test".into()] };
        let json = serde_json::to_string(&event).expect("should serialize");
        assert!(json.contains("PlanStarted"));
        assert!(json.contains("build"));
        assert!(json.contains("test"));
    }

    #[test]
    fn step_finished_serializes_with_duration() {
        let event = RunnerEvent::StepFinished {
            id: "cargo build".into(),
            duration_secs: 1.234,
            display_cmd: Some("cargo build --release".to_string()),
        };
        let json = serde_json::to_string(&event).expect("should serialize");
        assert!(json.contains("StepFinished"));
        assert!(json.contains("1.234"));
    }

    #[test]
    fn step_failed_serializes_with_message() {
        let event = RunnerEvent::StepFailed {
            id: "test".into(),
            duration_secs: 0.5,
            message: "exit status: 101".to_string(),
            display_cmd: None,
        };
        let json = serde_json::to_string(&event).expect("should serialize");
        assert!(json.contains("StepFailed"));
        assert!(json.contains("exit status: 101"));
    }

    #[test]
    fn run_finished_serializes_success_flag() {
        let event_success = RunnerEvent::RunFinished { duration_secs: 5.0, success: true };
        let event_failure = RunnerEvent::RunFinished { duration_secs: 2.0, success: false };
        let json_success = serde_json::to_string(&event_success).expect("should serialize");
        let json_failure = serde_json::to_string(&event_failure).expect("should serialize");
        assert!(json_success.contains("true"));
        assert!(json_failure.contains("false"));
    }

    #[test]
    fn step_output_serializes_stderr_flag() {
        let event = RunnerEvent::StepOutput {
            id: "build".into(),
            line: OutputLine::from("warning: unused variable"),
            stderr: true,
        };
        let json = serde_json::to_string(&event).expect("should serialize");
        assert!(json.contains("StepOutput"));
        assert!(json.contains("stderr"));
    }

    #[test]
    fn step_skipped_serializes() {
        let event = RunnerEvent::StepSkipped {
            id: "lint".into(),
            display_cmd: Some("cargo clippy".to_string()),
        };
        let json = serde_json::to_string(&event).expect("should serialize");
        assert!(json.contains("StepSkipped"));
    }
}
