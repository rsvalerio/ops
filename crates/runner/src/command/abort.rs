//! Cooperative abort signal for parallel exec.
//!
//! Pairs an `AtomicBool` (cheap synchronous `is_set`) with a `Notify` so
//! awaiters park instead of busy-polling. Race it in `tokio::select!`:
//!
//! ```text
//! tokio::select! {
//!     biased;
//!     _ = some_io_op() => { ... }
//!     () = abort.cancelled() => { /* fail_fast tripped */ }
//! }
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;

/// Cooperative cancellation signal shared across parallel tasks.
#[derive(Debug, Default)]
pub struct AbortSignal {
    flag: AtomicBool,
    notify: Notify,
}

impl AbortSignal {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Synchronous, lock-free check.
    pub(crate) fn is_set(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }

    /// Trip the abort and wake every `cancelled()` awaiter. Idempotent.
    pub(crate) fn set(&self) {
        // `swap` so concurrent `set` calls notify only once.
        if !self.flag.swap(true, Ordering::AcqRel) {
            self.notify.notify_waiters();
        }
    }

    /// Resolve once `set()` has been called.
    ///
    /// The flag is re-read after registering `notified()`, so a `set()` landing
    /// between the first load and registration is not lost.
    pub(crate) async fn cancelled(&self) {
        if self.is_set() {
            return;
        }
        loop {
            let notified = self.notify.notified();
            if self.is_set() {
                return;
            }
            notified.await;
            if self.is_set() {
                return;
            }
            // Spurious wake: re-arm and re-check.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    #[tokio::test]
    async fn cancelled_resolves_after_set() {
        let signal = Arc::new(AbortSignal::new());
        assert!(!signal.is_set());

        let waiter = {
            let s = Arc::clone(&signal);
            tokio::spawn(async move { s.cancelled().await })
        };
        // Yield so the waiter actually parks on `notified().await`.
        tokio::task::yield_now().await;

        signal.set();
        tokio::time::timeout(Duration::from_secs(1), waiter)
            .await
            .expect("waiter must wake within 1s after set()")
            .expect("waiter task ok");
        assert!(signal.is_set());
    }

    #[tokio::test]
    async fn cancelled_returns_immediately_when_already_set() {
        let signal = AbortSignal::new();
        signal.set();
        tokio::time::timeout(Duration::from_millis(10), signal.cancelled())
            .await
            .expect("already-set signal must resolve immediately");
    }

    #[tokio::test]
    async fn set_is_idempotent() {
        let signal = AbortSignal::new();
        signal.set();
        signal.set();
        assert!(signal.is_set());
    }

    /// Many waiters must all wake from a single set.
    #[tokio::test]
    async fn many_waiters_all_wake_on_set() {
        let signal = Arc::new(AbortSignal::new());
        let mut handles = Vec::new();
        for _ in 0..64 {
            let s = Arc::clone(&signal);
            handles.push(tokio::spawn(async move { s.cancelled().await }));
        }
        tokio::task::yield_now().await;
        signal.set();
        for h in handles {
            tokio::time::timeout(Duration::from_secs(1), h)
                .await
                .expect("waiter wake within 1s")
                .expect("ok");
        }
    }
}
