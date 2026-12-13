//! Drain machinery for [`super::run_with_timeout`].

use std::io::{self, Read};
use std::thread;
use std::time::{Duration, Instant};

use super::cap::OUTPUT_CAP_ENV;
use super::RunError;

/// `(captured, dropped, error_during_read)`: `captured.len() <= cap`, `dropped`
/// counts bytes read past the cap.
pub(super) type DrainResult = (Vec<u8>, u64, Option<io::Error>);

/// Drain `reader` into `buf` up to `cap` bytes, then read and discard the rest so the
/// child does not block on a full pipe. Returns the bytes dropped plus any mid-read error.
pub(super) fn read_capped<R: Read>(
    mut reader: R,
    buf: &mut Vec<u8>,
    cap: usize,
) -> (u64, Option<io::Error>) {
    let mut chunk = [0u8; 8 * 1024];
    // Pre-size, bounded by `cap` and by 64 KiB so empty streams under a large cap
    // do not allocate up front.
    const INITIAL_CAP: usize = 64 * 1024;
    let want = cap.min(INITIAL_CAP);
    if buf.capacity() < want {
        // `buf.len() <= buf.capacity() < want` here, so this is exact.
        buf.reserve(want.saturating_sub(buf.len()));
    }
    let mut dropped: u64 = 0;
    loop {
        if buf.len() >= cap {
            // Past the cap, let `io::copy` drive the discard loop (it handles `Interrupted`).
            return match io::copy(&mut reader, &mut io::sink()) {
                Ok(n) => (dropped.saturating_add(n), None),
                Err(e) => (dropped, Some(e)),
            };
        }
        match reader.read(&mut chunk) {
            Ok(0) => return (dropped, None),
            Ok(n) => {
                let remaining = cap.saturating_sub(buf.len());
                // `get` keeps a reader that over-reports `n` from panicking here.
                if let Some(slice) = chunk.get(..n.min(remaining)) {
                    buf.extend_from_slice(slice);
                }
                if n > remaining {
                    // Exact under `n > remaining`; the `u64` widening is total.
                    dropped = dropped.saturating_add(
                        u64::try_from(n.saturating_sub(remaining)).unwrap_or(u64::MAX),
                    );
                }
            }
            Err(ref e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return (dropped, Some(e)),
        }
    }
}

/// Spawn a drain thread capturing one pipe, bounded by `cap`; shared by stdout and stderr.
pub(super) fn spawn_drain<R>(mut pipe: R, cap: usize) -> thread::JoinHandle<DrainResult>
where
    R: Read + Send + 'static,
{
    thread::spawn(move || -> DrainResult {
        let mut buf = Vec::new();
        let (dropped, err) = read_capped(&mut pipe, &mut buf, cap);
        (buf, dropped, err)
    })
}

/// Join a drain thread and return its bytes, logging a read failure or truncation
/// against `label`/`stream`. A panicked thread is `RunError::Io`, never an empty buffer
/// that would pass for a clean empty stream.
pub(super) fn collect_drain(
    handle: Option<thread::JoinHandle<DrainResult>>,
    label: &str,
    stream: &'static str,
) -> Result<Vec<u8>, RunError> {
    let Some(handle) = handle else {
        return Ok(Vec::new());
    };
    match handle.join() {
        Ok((buf, dropped, None)) => {
            // Breadcrumb so truncated output is not mistaken for a parser bug.
            if dropped > 0 {
                tracing::warn!(
                    label,
                    stream,
                    bytes_kept = buf.len(),
                    bytes_dropped = dropped,
                    env_var = OUTPUT_CAP_ENV,
                    "subprocess output exceeded cap; trailing bytes were discarded"
                );
            }
            Ok(buf)
        }
        Ok((buf, dropped, Some(err))) => {
            // A failure before any byte would look like a clean empty stream, so surface it;
            // partial reads keep their bytes with a warning.
            if buf.is_empty() {
                tracing::warn!(
                    label,
                    stream,
                    bytes_dropped = dropped,
                    error = %err,
                    "subprocess pipe drain failed with no bytes captured; surfacing as RunError::Io"
                );
                return Err(RunError::Io(io::Error::other(format!(
                    "subprocess `{label}` {stream} drain failed before any bytes were captured: {err}"
                ))));
            }
            tracing::warn!(
                label,
                stream,
                bytes_read = buf.len(),
                bytes_dropped = dropped,
                error = %err,
                "subprocess pipe drain failed mid-read; captured output is truncated"
            );
            Ok(buf)
        }
        Err(_) => {
            tracing::warn!(
                label,
                stream,
                "subprocess pipe drain thread panicked; surfacing as RunError::Io"
            );
            Err(RunError::Io(io::Error::other(format!(
                "subprocess `{label}` {stream} drain thread panicked; captured output is unrecoverable"
            ))))
        }
    }
}

/// Minimum time the reaper waits for a drain to see EOF before abandoning it, after the
/// child was killed or exited.
pub(super) const DRAIN_GRACE: Duration = Duration::from_millis(500);

/// Cap on the doubling poll interval (from 1 ms) while waiting for a drain thread.
const DRAIN_POLL: Duration = Duration::from_millis(10);

/// The instant `wait` from now, saturating rather than overflowing.
pub(super) fn instant_after(wait: Duration) -> Instant {
    let now = Instant::now();
    let mut wait = wait;
    loop {
        if let Some(at) = now.checked_add(wait) {
            return at;
        }
        // Halving reaches zero, which `checked_add` always accepts.
        wait = wait.checked_div(2).unwrap_or(Duration::ZERO);
    }
}

/// Wait until `handle` finishes or `until` passes. Returns `None`, after a warning,
/// when it is still blocked: the thread is abandoned and exits once the pipe closes.
///
/// EOF needs every write-end holder closed, and a grandchild left running inherits
/// them, so an unbounded `join` could block for that grandchild's lifetime.
pub(super) fn await_drain(
    handle: Option<thread::JoinHandle<DrainResult>>,
    until: Instant,
    label: &str,
    stream: &'static str,
    context: &'static str,
) -> Option<thread::JoinHandle<DrainResult>> {
    let handle = handle?;
    let mut poll = Duration::from_millis(1);
    while !handle.is_finished() {
        let now = Instant::now();
        if now >= until {
            tracing::warn!(
                label,
                stream,
                context,
                "pipe drain still blocked after the child {context}; abandoning it — \
                 a surviving descendant is holding the pipe open, and captured bytes are lost"
            );
            return None;
        }
        thread::sleep(poll.min(until.saturating_duration_since(now)));
        poll = poll.saturating_mul(2).min(DRAIN_POLL);
    }
    Some(handle)
}

/// Post-timeout-kill reaper: joins both drains within [`DRAIN_GRACE`] (see
/// [`await_drain`]) and warns per stream that ended in an error or panic, so lost
/// bytes correlate with the `RunError::Timeout`.
pub(super) fn drain_after_timeout(
    stdout: Option<thread::JoinHandle<DrainResult>>,
    stderr: Option<thread::JoinHandle<DrainResult>>,
    label: &str,
) {
    let until = instant_after(DRAIN_GRACE);
    for (handle, stream) in [(stdout, "stdout"), (stderr, "stderr")] {
        let Some(handle) = await_drain(handle, until, label, stream, "was killed on timeout")
        else {
            continue;
        };
        if let Err(e) = collect_drain(Some(handle), label, stream) {
            tracing::warn!(
                label,
                stream,
                error = %e,
                "drain failed during timeout cleanup; captured bytes are unrecoverable"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_capped_bounds_buffer_and_counts_overflow() {
        let input: Vec<u8> = (0..=u8::MAX).cycle().take(100_000).collect();
        let cap = 1024;
        let mut buf = Vec::new();
        let (dropped, err) = read_capped(std::io::Cursor::new(&input), &mut buf, cap);
        assert!(err.is_none(), "in-memory cursor must not error");
        assert_eq!(buf.len(), cap, "buffer must be capped exactly to {cap}");
        assert_eq!(
            u64::try_from(buf.len()).unwrap_or(u64::MAX) + dropped,
            u64::try_from(input.len()).unwrap_or(u64::MAX),
            "kept + dropped must equal input length"
        );
        // The *first* cap bytes are kept, not the tail.
        assert_eq!(&buf[..16], &input[..16]);
    }

    #[test]
    fn read_capped_under_cap_is_lossless() {
        let input = b"short payload";
        let mut buf = Vec::new();
        let (dropped, err) = read_capped(&input[..], &mut buf, 4096);
        assert!(err.is_none());
        assert_eq!(dropped, 0);
        assert_eq!(buf, input);
    }

    /// A large cap pre-allocates ~64 KiB instead of doubling from zero.
    #[test]
    fn read_capped_pre_sizes_buffer_for_large_cap() {
        let mut buf = Vec::new();
        let input: Vec<u8> = vec![b'x'; 1024 * 1024];
        let (dropped, err) = read_capped(std::io::Cursor::new(&input), &mut buf, 4 * 1024 * 1024);
        assert!(err.is_none());
        assert_eq!(dropped, 0);
        assert_eq!(buf.len(), input.len());
        assert!(
            buf.capacity() >= 64 * 1024,
            "expected pre-sized capacity >= 64 KiB, got {}",
            buf.capacity()
        );
    }

    /// A tiny cap must not over-reserve 64 KiB.
    #[test]
    fn read_capped_pre_size_respects_small_cap() {
        let mut buf = Vec::new();
        let input: &[u8] = b"";
        let (_dropped, err) = read_capped(input, &mut buf, 128);
        assert!(err.is_none());
        assert!(
            buf.capacity() <= 128,
            "small-cap reservation must not over-allocate, got {}",
            buf.capacity()
        );
    }

    /// No timing assertion: it could only fail under load, and a counting reader would
    /// defeat the `BufRead` specialisation that `io::copy` relies on.
    #[test]
    fn read_capped_post_cap_discard_keeps_cap_and_accounts_for_the_rest() {
        let cap = 64 * 1024;
        let input: Vec<u8> = vec![b'a'; 16 * 1024 * 1024];
        let mut buf = Vec::new();
        let (dropped, err) = read_capped(std::io::Cursor::new(&input), &mut buf, cap);
        assert!(err.is_none(), "in-memory cursor must not error");
        assert_eq!(buf.len(), cap);
        assert_eq!(
            u64::try_from(buf.len()).unwrap_or(u64::MAX) + dropped,
            u64::try_from(input.len()).unwrap_or(u64::MAX),
            "kept + dropped must equal input length"
        );
    }

    #[test]
    fn collect_drain_empty_with_error_surfaces_io_error() {
        let handle = thread::spawn(|| -> DrainResult {
            (Vec::new(), 0, Some(io::Error::other("synthetic EIO")))
        });
        let err = collect_drain(Some(handle), "arch-2 test", "stdout")
            .expect_err("empty-buf + Some(err) must propagate as RunError::Io");
        match err {
            RunError::Io(e) => {
                let s = e.to_string();
                assert!(
                    s.contains("arch-2 test") && s.contains("stdout"),
                    "rendered error {s:?} should name label and stream"
                );
                assert!(
                    s.contains("synthetic EIO"),
                    "rendered error {s:?} should chain the underlying io error"
                );
            }
            other => panic!("expected RunError::Io, got {other:?}"),
        }
    }

    #[test]
    fn collect_drain_partial_read_with_error_returns_captured_bytes() {
        let handle = thread::spawn(|| -> DrainResult {
            (b"partial".to_vec(), 0, Some(io::Error::other("synthetic mid-read EIO")))
        });
        let buf = collect_drain(Some(handle), "arch-2 test", "stdout")
            .expect("non-empty buf + Some(err) must keep the truncated-Ok contract");
        assert_eq!(buf, b"partial");
    }

    #[test]
    fn drain_after_timeout_panic_fires_breadcrumb() {
        let panicking: thread::JoinHandle<DrainResult> =
            thread::spawn(|| panic!("synthetic drain-thread panic"));
        let (logs, ()) = crate::test_utils::capture_tracing(tracing::Level::WARN, || {
            drain_after_timeout(Some(panicking), None, "task-1466-test");
        });
        assert!(logs.contains("task-1466-test"), "warn must name the caller label, got: {logs}");
        assert!(logs.contains("stdout"), "warn must name the offending stream, got: {logs}");
        assert!(logs.contains("drain"), "warn must mention the drain failure, got: {logs}");
    }
}
