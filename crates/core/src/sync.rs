//! Shared `Mutex` poison policy: propagate, never recover.
//!
//! A poisoned `Mutex` may hold a mid-update value (a cache map and its eviction
//! queue out of step), so the workspace never reaches inside one: no
//! `into_inner`, `get_ref`/`get_mut` or `clear_poison()`. The panic is re-raised
//! in every later holder.
//!
//! A lock with no multi-step invariant today gets no exemption: critical sections grow.
//!
//! [`lock`] is public so extension crates share it.

use std::sync::{Mutex, MutexGuard};

/// Acquire `m`, propagating poison as a panic naming the lock.
///
/// `name` points the panic at the seam that observed the poison.
///
/// # Panics
///
/// When `m` is poisoned: the protected state may be torn.
#[track_caller]
#[expect(
    clippy::panic,
    reason = "CONC-16: a poisoned lock is propagated, never recovered; the panic is the handling"
)]
pub fn lock<'a, T: ?Sized>(m: &'a Mutex<T>, name: &'static str) -> MutexGuard<'a, T> {
    m.lock().unwrap_or_else(|_| panic!("{name} mutex poisoned by a panicking holder"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Poison `m` from a scoped thread, so the mutex can live on the stack.
    fn poison(m: &Mutex<u32>) {
        let joined = std::thread::scope(|s| {
            s.spawn(|| {
                let _guard = m.lock().expect("uncontended lock");
                panic!("synthetic poison");
            })
            .join()
        });
        assert!(joined.is_err(), "the poisoning thread must have panicked");
        assert!(m.is_poisoned(), "lock must be poisoned for this test to mean anything");
    }

    #[test]
    fn lock_hands_out_the_guard_on_a_healthy_lock() {
        let m = Mutex::new(7u32);
        assert_eq!(*lock(&m, "test_seam"), 7);
    }

    /// A poisoned lock is propagated as a panic naming the seam, and the
    /// poison flag is left in place so every later holder fails too.
    #[test]
    fn lock_propagates_poison_as_a_panic_naming_the_seam() {
        let m = Mutex::new(7u32);
        poison(&m);

        let err = std::panic::catch_unwind(|| *lock(&m, "test_seam"))
            .expect_err("a poisoned lock must not hand out its guard");
        let msg = err
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| err.downcast_ref::<&str>().copied())
            .unwrap_or_default();
        assert!(msg.contains("test_seam"), "panic must name the seam, got: {msg}");
        assert!(msg.contains("poisoned"), "panic must say the lock was poisoned, got: {msg}");
        assert!(m.is_poisoned(), "poison must not be cleared");
    }
}
