//! Step line data types and display-width helpers.
//!
//! Rendering (themes, step lines, error blocks) lives in the theme crate.

use unicode_width::UnicodeWidthStr;

/// Display width of a string in terminal columns (e.g. checkmark/cross = 1, wide emoji = 2).
#[must_use]
pub fn display_width(s: &str) -> usize {
    s.width()
}

/// Append spaces to `name` until its display width reaches `target_cols`.
///
/// Counts terminal columns, not `char`s, so wide glyphs align with ASCII.
#[must_use]
pub fn pad_to_display_width(name: &str, target_cols: usize) -> String {
    let cols = display_width(name);
    if cols >= target_cols {
        return name.to_string();
    }
    let pad = target_cols.saturating_sub(cols);
    let mut out = String::with_capacity(name.len().saturating_add(pad));
    out.push_str(name);
    out.extend(std::iter::repeat_n(' ', pad));
    out
}

/// Live terminal width reported by the OS, or `None` when no terminal is attached.
///
/// Preferred over `COLUMNS`, which non-interactive parents usually leave unset.
#[must_use]
pub fn detect_terminal_width() -> Option<usize> {
    static WIDTH: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *WIDTH.get_or_init(|| {
        TERMINAL_WIDTH_PROBES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        terminal_size::terminal_size().map(|(w, _)| usize::from(w.0))
    })
}

/// Counts `terminal_size` probes by [`detect_terminal_width`]. The width is
/// cached for the whole command; a resize mid-render is not observed.
static TERMINAL_WIDTH_PROBES: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[must_use]
#[doc(hidden)]
pub fn detect_terminal_width_probe_count() -> usize {
    TERMINAL_WIDTH_PROBES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Return the last `n` lines from a slice, or all lines if fewer than `n`.
pub fn tail_lines<T>(lines: &[T], n: usize) -> &[T] {
    let start = lines.len().saturating_sub(n);
    lines.get(start..).unwrap_or(lines)
}

/// Format the last `n` lines of stderr for error display.
///
/// Only the tail is decoded, so cost is O(n * line length) however large
/// `stderr` is. A single trailing terminator is dropped, and trailing `\r` is
/// stripped and embedded bare `\r` replaced with `\n` so the tail cannot move
/// the terminal cursor.
#[must_use]
pub fn format_error_tail(stderr: &[u8], n: usize) -> String {
    format_error_tail_with_stats(stderr, n).0
}

/// Also returns the number of backwards line scans, so tests can assert the
/// walk is bounded by `n` without wall-clock timing.
fn format_error_tail_with_stats(stderr: &[u8], n: usize) -> (String, usize) {
    if n == 0 || stderr.is_empty() {
        return (String::new(), 0);
    }
    let trimmed_end = trim_trailing_terminator(stderr);
    let buf = stderr.get(..trimmed_end).unwrap_or(stderr);
    let mut ranges = TailRanges::new(n);
    let line_scans = collect_tail_ranges(buf, n, &mut ranges);
    if ranges.is_empty() {
        return (String::new(), line_scans);
    }
    let out = decode_with_cr_normalisation(buf, &ranges);
    (out, line_scans)
}

/// Trim a single trailing CRLF, LF or bare CR; returns the new logical end.
const fn trim_trailing_terminator(stderr: &[u8]) -> usize {
    // Slice patterns work in a `const fn` and prove the length each arm subtracts.
    match stderr {
        [.., b'\r', b'\n'] => stderr.len().saturating_sub(2),
        [.., b'\n' | b'\r'] => stderr.len().saturating_sub(1),
        _ => stderr.len(),
    }
}

/// Collect up to `n` tail line ranges walking backwards; returns the scan count.
fn collect_tail_ranges(buf: &[u8], n: usize, ranges: &mut TailRanges) -> usize {
    let mut tail_end = buf.len();
    let mut line_scans = 0usize;
    while tail_end > 0 && ranges.len() < n {
        line_scans = line_scans.saturating_add(1);
        let start = buf
            .iter()
            .take(tail_end)
            .rposition(|b| *b == b'\n')
            .map_or(0, |idx| idx.saturating_add(1));
        // Strip a trailing CR so CRLF-terminated lines render cleanly.
        let mut line_end = tail_end;
        if line_end > start && buf.get(line_end.saturating_sub(1)) == Some(&b'\r') {
            line_end = line_end.saturating_sub(1);
        }
        ranges.push_oldest_front((start, line_end));
        tail_end = start.saturating_sub(1);
        if start == 0 {
            break;
        }
    }
    line_scans
}

/// Decode the ranges into one `String`, replacing embedded bare CR with `\n`
/// so progress-bar stderr cannot move the cursor.
fn decode_with_cr_normalisation(buf: &[u8], ranges: &TailRanges) -> String {
    let total_len: usize = ranges.iter().map(|(s, e)| e.saturating_sub(*s)).sum();
    let mut out = String::with_capacity(total_len.saturating_add(ranges.len()));
    let mut first = true;
    for &(s, e) in ranges.iter() {
        // Ranges come from this buffer; skipping a miss keeps the decode total.
        let Some(line) = buf.get(s..e) else { continue };
        if !first {
            out.push('\n');
        }
        first = false;
        let decoded = String::from_utf8_lossy(line);
        for ch in decoded.chars() {
            out.push(if ch == '\r' { '\n' } else { ch });
        }
    }
    out
}

/// Inline capacity for tail ranges; `n` is small (5 by default), and a larger
/// `n` spills to a `Vec`.
const TAIL_STACK_CAP: usize = 32;

struct TailRanges {
    stack: [(usize, usize); TAIL_STACK_CAP],
    stack_len: usize,
    // Ranges older than everything in `stack`, newest first; `iter` reverses it.
    // Empty (unallocated) unless `n > TAIL_STACK_CAP`.
    spill: Vec<(usize, usize)>,
}

impl TailRanges {
    fn new(n: usize) -> Self {
        let spill = if n > TAIL_STACK_CAP {
            Vec::with_capacity(n.saturating_sub(TAIL_STACK_CAP))
        } else {
            Vec::new()
        };
        Self { stack: [(0, 0); TAIL_STACK_CAP], stack_len: 0, spill }
    }

    const fn len(&self) -> usize {
        self.stack_len.saturating_add(self.spill.len())
    }

    const fn is_empty(&self) -> bool {
        self.stack_len == 0 && self.spill.is_empty()
    }

    /// Insert `range` as the new oldest entry.
    ///
    /// Invariant for [`Self::iter`]: `spill` reversed, then `stack[0..stack_len]`,
    /// is buffer order. Once the array is full it holds the newest ranges and is
    /// left untouched; further (older) pushes append to the spill in O(1).
    fn push_oldest_front(&mut self, range: (usize, usize)) {
        if self.stack_len < TAIL_STACK_CAP {
            self.stack.copy_within(0..self.stack_len, 1);
            self.stack[0] = range;
            self.stack_len = self.stack_len.saturating_add(1);
        } else {
            self.spill.push(range);
        }
    }

    fn iter(&self) -> impl Iterator<Item = &(usize, usize)> {
        self.spill.iter().rev().chain(self.stack.iter().take(self.stack_len))
    }
}

/// Logical status of a step for step-line rendering.
///
/// `#[non_exhaustive]`: out-of-crate matches need a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StepStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Skipped,
}

/// Data for one step line: status, command label, and optional elapsed time.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct StepLine {
    pub status: StepStatus,
    pub label: String,
    pub elapsed: Option<f64>,
}

impl StepLine {
    /// Constructor; struct literals are unavailable under `#[non_exhaustive]`.
    #[must_use]
    pub fn new(status: StepStatus, label: impl Into<String>, elapsed: Option<f64>) -> Self {
        Self { status, label: label.into(), elapsed }
    }
}

/// Error details shown inline below a failed step line.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ErrorDetail {
    /// Primary error message (e.g. "exit status: 101").
    pub message: String,
    /// Last N lines of stderr captured from the failed command.
    pub stderr_tail: Vec<String>,
}

impl ErrorDetail {
    /// Constructor; struct literals are unavailable under `#[non_exhaustive]`.
    #[must_use]
    pub fn new(message: impl Into<String>, stderr_tail: Vec<String>) -> Self {
        Self { message: message.into(), stderr_tail }
    }
}

/// All possible step statuses, used by themes to compute max icon width.
pub const ALL_STATUSES: [StepStatus; 5] = [
    StepStatus::Pending,
    StepStatus::Running,
    StepStatus::Succeeded,
    StepStatus::Failed,
    StepStatus::Skipped,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_width_ascii() {
        assert_eq!(display_width("hello"), 5);
    }

    #[test]
    fn display_width_emoji() {
        assert_eq!(display_width("\u{2705}"), 2);
    }

    #[test]
    fn tail_lines_returns_last_n() {
        let lines = vec!["a", "b", "c", "d", "e"];
        assert_eq!(tail_lines(&lines, 3), &["c", "d", "e"]);
    }

    #[test]
    fn tail_lines_returns_all_when_fewer_than_n() {
        let lines = vec!["a", "b"];
        assert_eq!(tail_lines(&lines, 5), &["a", "b"]);
    }

    #[test]
    fn tail_lines_empty_returns_empty() {
        let lines: Vec<&str> = vec![];
        assert!(tail_lines(&lines, 3).is_empty(), "expected empty: {:?}", tail_lines(&lines, 3));
    }

    #[test]
    fn step_line_construction() {
        let line = StepLine {
            status: StepStatus::Succeeded,
            label: "cargo build".to_string(),
            elapsed: Some(1.5),
        };
        assert_eq!(line.status, StepStatus::Succeeded);
        assert_eq!(line.label, "cargo build");
        assert_eq!(line.elapsed, Some(1.5));
    }

    #[test]
    fn error_detail_construction() {
        let detail = ErrorDetail {
            message: "exit status: 1".to_string(),
            stderr_tail: vec!["error line 1".to_string(), "error line 2".to_string()],
        };
        assert_eq!(detail.message, "exit status: 1");
        assert_eq!(detail.stderr_tail.len(), 2);
    }

    #[test]
    fn display_width_empty_string() {
        assert_eq!(display_width(""), 0);
    }

    #[test]
    fn display_width_unicode_combining() {
        assert!(display_width("e\u{0301}") >= 1);
    }

    #[test]
    fn display_width_very_long_string() {
        let long = "a".repeat(1000);
        assert_eq!(display_width(&long), 1000);
    }

    #[test]
    fn display_width_zero_width_joiner() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        assert!(display_width(family) >= 2, "family emoji should have display width");
    }

    #[test]
    fn display_width_control_chars() {
        assert!(display_width("\x00\x01\x02") > 0, "control chars are counted by unicode-width");
    }

    #[test]
    fn display_width_mixed_ascii_unicode() {
        assert_eq!(display_width("abc\u{2713}def"), 7);
    }

    /// The probe counter advances at most once: another test may have primed it.
    #[test]
    fn detect_terminal_width_memoises_probe() {
        let before = detect_terminal_width_probe_count();
        for _ in 0..32 {
            let _ = detect_terminal_width();
        }
        let after = detect_terminal_width_probe_count();
        assert!(
            after - before <= 1,
            "terminal_size probed {} times across 32 calls; expected ≤1",
            after - before
        );
    }

    #[test]
    fn format_error_tail_returns_last_n_lines() {
        let stderr = b"line1\nline2\nline3\nline4\nline5";
        let result = format_error_tail(stderr, 3);
        assert_eq!(result, "line3\nline4\nline5");
    }

    #[test]
    fn format_error_tail_handles_fewer_lines() {
        let stderr = b"line1\nline2";
        let result = format_error_tail(stderr, 5);
        assert_eq!(result, "line1\nline2");
    }

    /// `n = 33` is the first value that overflows the inline array.
    #[test]
    fn format_error_tail_preserves_buffer_order_at_first_overflow() {
        let lines: Vec<String> = (1..=40).map(|i| format!("line{i}")).collect();
        let stderr = lines.join("\n");
        let result = format_error_tail(stderr.as_bytes(), 33);
        let expected = lines[40 - 33..].join("\n");
        assert_eq!(result, expected);
    }

    #[test]
    fn format_error_tail_preserves_buffer_order_well_past_cap() {
        let lines: Vec<String> = (1..=60).map(|i| format!("line{i}")).collect();
        let stderr = lines.join("\n");
        let result = format_error_tail(stderr.as_bytes(), 40);
        let expected = lines[60 - 40..].join("\n");
        assert_eq!(result, expected);
    }

    /// Pins the O(n) shape structurally: `TAIL_STACK_CAP` inline, the rest spilled.
    #[test]
    fn tail_ranges_overflow_appends_to_spill_and_leaves_stack_intact() {
        let mut ranges = TailRanges::new(40);
        // Push newest-to-oldest, the order `collect_tail_ranges` walks in.
        for i in (0..40).rev() {
            ranges.push_oldest_front((i, i));
        }
        assert_eq!(ranges.stack_len, TAIL_STACK_CAP);
        assert_eq!(ranges.spill.len(), 40 - TAIL_STACK_CAP);
        let collected: Vec<(usize, usize)> = ranges.iter().copied().collect();
        let expected: Vec<(usize, usize)> = (0..40).map(|i| (i, i)).collect();
        assert_eq!(collected, expected, "iter must yield buffer order");
    }

    #[test]
    fn format_error_tail_handles_empty() {
        let result = format_error_tail(b"", 5);
        assert!(result.is_empty(), "expected empty: {result:?}");
    }

    #[test]
    fn format_error_tail_handles_invalid_utf8() {
        let stderr = b"line1\n\xff\xfe\nline3";
        let result = format_error_tail(stderr, 5);
        assert!(result.contains("line1"));
        assert!(result.contains("line3"));
    }

    /// The scan count must be exactly `n` and the output only the last `n` lines,
    /// proving the prefix was never decoded.
    #[test]
    fn format_error_tail_does_not_decode_entire_buffer() {
        let mut buf = Vec::with_capacity(4 * 1024 * 1024);
        for i in 0..200_000 {
            buf.extend_from_slice(format!("line {i}\n").as_bytes());
        }
        let buf_len = buf.len();
        let (tail, line_scans) = format_error_tail_with_stats(&buf, 5);
        assert!(tail.ends_with("line 199999"));
        assert!(tail.contains("line 199995"));
        assert_eq!(
            line_scans, 5,
            "byte-walk should perform exactly n=5 backwards scans, got {line_scans}"
        );
        assert!(tail.len() < 1024, "tail length {} should be O(n*line) not O(buffer)", tail.len());
        assert!(buf_len > 1_000_000, "sanity: input buffer should be multi-MiB, got {buf_len}");
    }

    #[test]
    fn format_error_tail_strips_trailing_newline() {
        let stderr = b"line1\nline2\n";
        let result = format_error_tail(stderr, 5);
        assert_eq!(result, "line1\nline2");
    }

    #[test]
    fn format_error_tail_handles_crlf() {
        let stderr = b"line1\r\nline2\r\n";
        let result = format_error_tail(stderr, 5);
        assert_eq!(result, "line1\nline2");
    }

    #[test]
    fn format_error_tail_n_zero_returns_empty() {
        let stderr = b"line1\nline2";
        assert!(
            format_error_tail(stderr, 0).is_empty(),
            "expected empty: {:?}",
            format_error_tail(stderr, 0)
        );
    }

    #[test]
    fn format_error_tail_strips_trailing_bare_cr() {
        let stderr = b"line1\nline2\r";
        let result = format_error_tail(stderr, 5);
        assert!(!result.contains('\r'), "rendered tail must not contain a raw CR; got {result:?}");
        assert_eq!(result, "line1\nline2");
    }

    #[test]
    fn format_error_tail_strips_leading_bare_cr() {
        let stderr = b"\rfoo";
        let result = format_error_tail(stderr, 5);
        assert!(!result.contains('\r'), "rendered tail must not contain a raw CR; got {result:?}");
        assert!(result.contains("foo"));
    }

    #[test]
    fn format_error_tail_normalises_embedded_bare_cr() {
        // A bare CR would move the cursor to column 0.
        let stderr = b"first\nbar\rbaz\n";
        let result = format_error_tail(stderr, 5);
        assert!(!result.contains('\r'), "rendered tail must not contain a raw CR; got {result:?}");
    }

    #[test]
    fn format_error_tail_only_bare_cr_buffer() {
        let stderr = b"\r";
        let result = format_error_tail(stderr, 5);
        assert!(!result.contains('\r'), "rendered tail must not contain a raw CR; got {result:?}");
        assert!(result.is_empty(), "expected empty: {result:?}");
    }
}
