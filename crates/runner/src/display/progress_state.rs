//! Per-plan progress bookkeeping for [`super::ProgressDisplay`].

use indicatif::ProgressBar;
use ops_core::config::CommandId;
use std::collections::{HashMap, VecDeque};

/// Per-plan progress state, filled by `on_plan_started` and drained on `RunFinished`.
///
/// The stderr ring stores owned lines, not `OutputLine` views: a view pins the
/// step's whole capture buffer (up to `OPS_OUTPUT_BYTE_CAP`) until the next plan.
pub struct ProgressState {
    pub bars: Vec<ProgressBar>,
    pub steps: Vec<(String, String)>,
    pub step_stderr: HashMap<String, VecDeque<Box<str>>>,
    pub display_map: HashMap<String, String>,
    pub plan_command_ids: Vec<String>,
    /// `id -> steps` index. A queue per id because a composite may fan the
    /// same leaf twice: `step_index` peeks, `consume_step_index` pops on terminal events.
    pub index_by_id: HashMap<String, VecDeque<usize>>,
}

impl ProgressState {
    /// Construct a state seeded with caller-supplied id → display overrides.
    pub fn new(display_map: HashMap<String, String>) -> Self {
        Self {
            bars: Vec::new(),
            steps: Vec::new(),
            step_stderr: HashMap::new(),
            display_map,
            plan_command_ids: Vec::new(),
            index_by_id: HashMap::new(),
        }
    }

    /// Bar/step row index for the current occurrence of `id`, if any.
    pub fn step_index(&self, id: &str) -> Option<usize> {
        self.index_by_id.get(id).and_then(|q| q.front().copied())
    }

    /// Pop the current row index for `id` so a duplicate id advances to its next bar.
    pub fn consume_step_index(&mut self, id: &str) -> Option<usize> {
        let q = self.index_by_id.get_mut(id)?;
        let idx = q.pop_front()?;
        if q.is_empty() {
            self.index_by_id.remove(id);
        }
        Some(idx)
    }

    /// Resolve a `CommandId` to `(id, display)`, applying the `display_map` override.
    pub fn resolve_step_display(&self, id: &CommandId) -> (String, String) {
        let id_str = id.to_string();
        let display = self.display_map.get(id.as_str()).cloned().unwrap_or_else(|| {
            tracing::trace!(id = ?id.as_str(), "display_map fallback: using id as display");
            id_str.clone()
        });
        (id_str, display)
    }

    /// Append a stderr line for `id`, keeping at most `cap` lines (`0` records nothing).
    /// Copies the text so the ring does not pin the step's capture buffer.
    pub fn record_stderr(&mut self, id: &str, line: &str, cap: usize) {
        if cap == 0 {
            return;
        }
        let buf = self.step_stderr.entry(id.to_string()).or_default();
        if buf.len() == cap {
            buf.pop_front();
        }
        buf.push_back(Box::from(line));
    }

    /// Reseed `steps`, `plan_command_ids` and the id index; clears the previous run.
    pub fn reset_for_plan(&mut self, command_ids: &[CommandId]) {
        self.steps = command_ids.iter().map(|id| self.resolve_step_display(id)).collect();
        self.plan_command_ids = command_ids.iter().map(std::string::ToString::to_string).collect();
        self.index_by_id.clear();
        self.index_by_id.reserve(self.steps.len());
        for (idx, (sid, _)) in self.steps.iter().enumerate() {
            // Duplicate ids (legal in parallel composites) get one bar per occurrence.
            let entry = self.index_by_id.entry(sid.clone()).or_default();
            if !entry.is_empty() {
                tracing::warn!(
                    id = ?sid.as_str(),
                    occurrence = entry.len().saturating_add(1),
                    "ProgressState::reset_for_plan: duplicate command id; allocating an additional bar (TASK-1109)"
                );
            }
            entry.push_back(idx);
        }
        self.bars.clear();
        self.step_stderr.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_index_returns_position_of_registered_id() {
        let mut s = ProgressState::new(HashMap::new());
        s.reset_for_plan(&["a".into(), "b".into()]);
        assert_eq!(s.step_index("a"), Some(0));
        assert_eq!(s.step_index("b"), Some(1));
        assert_eq!(s.step_index("missing"), None);
    }

    #[test]
    fn step_index_resolves_via_o1_map_for_large_plan() {
        let ids: Vec<CommandId> = (0..32).map(|i| CommandId::from(format!("step{i}"))).collect();
        let mut s = ProgressState::new(HashMap::new());
        s.reset_for_plan(&ids);
        for (i, id) in ids.iter().enumerate() {
            for _ in 0..32 {
                assert_eq!(s.step_index(id.as_str()), Some(i));
            }
        }
        assert_eq!(s.step_index("missing"), None);
        s.reset_for_plan(&[CommandId::from("solo")]);
        assert_eq!(s.step_index("step0"), None);
        assert_eq!(s.step_index("solo"), Some(0));
    }

    #[test]
    fn resolve_step_display_uses_override_when_present() {
        let mut map = HashMap::new();
        map.insert("build".to_string(), "cargo build".to_string());
        let s = ProgressState::new(map);
        let (id, display) = s.resolve_step_display(&"build".into());
        assert_eq!(id, "build");
        assert_eq!(display, "cargo build");
    }

    #[test]
    fn resolve_step_display_falls_back_to_id_when_no_override() {
        let s = ProgressState::new(HashMap::new());
        let (id, display) = s.resolve_step_display(&"missing".into());
        assert_eq!(id, "missing");
        assert_eq!(display, "missing");
    }

    #[test]
    fn record_stderr_accumulates_per_id() {
        let mut s = ProgressState::new(HashMap::new());
        s.record_stderr("a", "line1", 16);
        s.record_stderr("a", "line2", 16);
        s.record_stderr("b", "other", 16);
        let a: Vec<String> =
            s.step_stderr["a"].iter().map(std::string::ToString::to_string).collect();
        assert_eq!(a, vec!["line1".to_string(), "line2".to_string()]);
        let b: Vec<String> =
            s.step_stderr["b"].iter().map(std::string::ToString::to_string).collect();
        assert_eq!(b, vec!["other".to_string()]);
    }

    #[test]
    fn record_stderr_bounded_ring_keeps_only_tail() {
        let mut s = ProgressState::new(HashMap::new());
        // Peak memory stays at the cap; only the tail is kept.
        let cap = 5;
        for i in 0..100_000 {
            s.record_stderr("noisy", &format!("line {i}"), cap);
            assert!(s.step_stderr["noisy"].len() <= cap);
        }
        let tail: Vec<String> =
            s.step_stderr["noisy"].iter().map(std::string::ToString::to_string).collect();
        assert_eq!(
            tail,
            vec![
                "line 99995".to_string(),
                "line 99996".to_string(),
                "line 99997".to_string(),
                "line 99998".to_string(),
                "line 99999".to_string(),
            ]
        );
    }

    /// Production lines all view one shared `Arc<str>` buffer; the ring must not retain it.
    #[test]
    fn record_stderr_does_not_pin_the_shared_capture_buffer() {
        use std::sync::Arc;
        let mut s = ProgressState::new(HashMap::new());
        let buf: Arc<str> = Arc::from("line one\nline two\nline three\nline four\n");
        assert_eq!(Arc::strong_count(&buf), 1);
        for line in buf.lines() {
            s.record_stderr("noisy", line, 2);
        }
        assert_eq!(s.step_stderr["noisy"].len(), 2);
        assert_eq!(
            Arc::strong_count(&buf),
            1,
            "the ring must not retain a handle on the step's capture buffer"
        );
        let tail: Vec<String> =
            s.step_stderr["noisy"].iter().map(std::string::ToString::to_string).collect();
        assert_eq!(tail, vec!["line three".to_string(), "line four".to_string()]);
    }

    #[test]
    fn record_stderr_high_cap_preserves_full_tail() {
        let mut s = ProgressState::new(HashMap::new());
        for i in 0..1_000 {
            s.record_stderr("verbose", &format!("v{i}"), usize::MAX);
        }
        assert_eq!(s.step_stderr["verbose"].len(), 1_000);
    }

    #[test]
    fn record_stderr_zero_cap_records_nothing() {
        let mut s = ProgressState::new(HashMap::new());
        s.record_stderr("a", "ignored", 0);
        assert!(!s.step_stderr.contains_key("a"));
    }

    #[test]
    fn reset_for_plan_clears_previous_state_and_seeds_steps() {
        let mut s = ProgressState::new(HashMap::new());
        s.steps = vec![("old".into(), "old".into())];
        s.step_stderr.insert("old".into(), VecDeque::from(vec!["leak".into()]));
        s.plan_command_ids = vec!["old".into()];
        s.reset_for_plan(&["new".into()]);
        assert_eq!(s.steps, vec![("new".to_string(), "new".to_string())]);
        assert_eq!(s.plan_command_ids, vec!["new".to_string()]);
        assert!(s.step_stderr.is_empty(), "stderr from prior plan must not leak");
        assert!(s.bars.is_empty());
    }

    #[test]
    fn duplicate_ids_route_to_distinct_bars_via_consume() {
        let mut s = ProgressState::new(HashMap::new());
        s.reset_for_plan(&[CommandId::from("x"), CommandId::from("y"), CommandId::from("x")]);
        assert_eq!(s.steps.len(), 3);
        assert_eq!(s.steps[0].0, "x");
        assert_eq!(s.steps[2].0, "x");
        assert_eq!(s.step_index("x"), Some(0));
        assert_eq!(s.consume_step_index("x"), Some(0));
        assert_eq!(s.step_index("x"), Some(2));
        assert_eq!(s.consume_step_index("x"), Some(2));
        assert_eq!(s.step_index("x"), None);
        assert_eq!(s.consume_step_index("x"), None);
        assert_eq!(s.step_index("y"), Some(1));
    }

    #[test]
    fn consume_step_index_on_unknown_id_returns_none() {
        let mut s = ProgressState::new(HashMap::new());
        s.reset_for_plan(&[CommandId::from("a")]);
        assert_eq!(s.consume_step_index("missing"), None);
        assert_eq!(s.step_index("a"), Some(0));
    }
}
