//! The provider dispatch budget: [`Deadline`] and [`DEFAULT_PROVIDER_BUDGET`].

use crate::error::DataProviderError;
use ops_core::config::Config;
use std::time::{Duration, Instant};

/// Default wall-clock budget for one provider dispatch.
///
/// Cooperative, not preemptive: it cannot interrupt a blocked syscall. Generous
/// because providers range up to `cargo llvm-cov` over a whole workspace; it is
/// an upper bound on a stall, not a latency target.
///
/// It must stay above every subprocess timeout a provider waits on, or it fires
/// first; such providers size their timeout from [`crate::context::Context::deadline`].
pub const DEFAULT_PROVIDER_BUDGET: Duration = Duration::from_mins(20);

/// The budget installed for the provider dispatch currently in flight.
///
/// Inherited by nested dispatches, so nesting cannot multiply the budget.
/// `Clone + Send + Sync` so walkers on worker threads can poll it without `&Context`.
#[derive(Debug, Clone)]
pub struct Deadline {
    /// The outermost provider, the one worth naming in the failure.
    provider: String,
    budget: Duration,
    expires_at: Instant,
    /// Carried so a detached handle reads the same clock as its context.
    clock: Clock,
}

/// The source of "now" for deadline arithmetic; the system clock in production.
#[derive(Debug, Clone, Default)]
pub enum Clock {
    /// [`Instant::now`].
    #[default]
    System,
    /// A test clock that only moves when advanced.
    #[cfg(feature = "test-support")]
    Manual(ManualClock),
}

impl Clock {
    /// The current instant according to this clock.
    pub fn now(&self) -> Instant {
        match self {
            Self::System => Instant::now(),
            #[cfg(feature = "test-support")]
            Self::Manual(clock) => clock.now(),
        }
    }
}

/// A shareable test clock that only moves when [`ManualClock::advance`] is
/// called; clones share one reading.
#[cfg(feature = "test-support")]
#[derive(Debug, Clone)]
pub struct ManualClock {
    now: std::sync::Arc<std::sync::Mutex<Instant>>,
}

#[cfg(feature = "test-support")]
impl ManualClock {
    /// A clock frozen at the current wall-clock instant.
    #[must_use]
    pub fn new() -> Self {
        Self { now: std::sync::Arc::new(std::sync::Mutex::new(Instant::now())) }
    }

    /// The clock's current reading.
    #[must_use]
    pub fn now(&self) -> Instant {
        *ops_core::sync::lock(&self.now, "manual clock")
    }

    /// Move the clock forward by `by`, for every clone at once.
    ///
    /// # Panics
    ///
    /// If the advanced instant overflows the monotonic clock's range.
    #[expect(
        clippy::expect_used,
        reason = "test-support clock: overflowing Instant is a broken test, and the panic reports it"
    )]
    pub fn advance(&self, by: Duration) {
        let mut now = ops_core::sync::lock(&self.now, "manual clock");
        *now = now.checked_add(by).expect("manual clock advanced past the representable range");
    }
}

#[cfg(feature = "test-support")]
impl Default for ManualClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Deadline {
    /// Private fields so external code cannot forge an expired or mis-attributed budget.
    pub(crate) const fn from_parts(
        provider: String,
        budget: Duration,
        expires_at: Instant,
        clock: Clock,
    ) -> Self {
        Self { provider, budget, expires_at, clock }
    }

    /// When this dispatch's budget runs out.
    #[must_use]
    pub const fn expires_at(&self) -> Instant {
        self.expires_at
    }

    /// Whether the budget has already run out.
    #[must_use]
    pub fn is_expired(&self) -> bool {
        self.is_expired_at(self.clock.now())
    }

    /// Whether the budget has run out as of `now`, inclusive of [`Deadline::expires_at`].
    #[must_use]
    pub fn is_expired_at(&self, now: Instant) -> bool {
        now >= self.expires_at
    }

    /// The cooperative cancellation point for code holding a detached deadline.
    ///
    /// # Errors
    ///
    /// [`DataProviderError::TimedOut`] once the deadline has passed.
    pub fn check(&self) -> Result<(), DataProviderError> {
        self.check_at(self.clock.now())
    }

    /// [`Deadline::check`] evaluated as of `now`.
    ///
    /// # Errors
    ///
    /// [`DataProviderError::TimedOut`] when `now` is at or past the deadline.
    pub fn check_at(&self, now: Instant) -> Result<(), DataProviderError> {
        if self.is_expired_at(now) {
            return Err(DataProviderError::TimedOut {
                provider: self.provider.clone(),
                budget: self.budget,
            });
        }
        Ok(())
    }
}

/// Resolve the configured dispatch budget, defaulting to [`DEFAULT_PROVIDER_BUDGET`].
///
/// `provider_budget_secs = 0` means unbounded, not a zero budget that would
/// time every dispatch out instantly.
pub const fn configured_provider_budget(config: &Config) -> Option<Duration> {
    match config.data.provider_budget_secs {
        None => Some(DEFAULT_PROVIDER_BUDGET),
        Some(0) => None,
        Some(secs) => Some(Duration::from_secs(secs)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUDGET: Duration = Duration::from_millis(20);

    fn deadline_at(expires_at: Instant) -> Deadline {
        Deadline::from_parts("slow".to_string(), BUDGET, expires_at, Clock::System)
    }

    #[test]
    fn not_expired_just_before_the_deadline() {
        let expires_at = Instant::now() + BUDGET;
        let deadline = deadline_at(expires_at);
        let just_before = expires_at
            .checked_sub(Duration::from_nanos(1))
            .expect("expires_at is a budget past now");
        assert!(!deadline.is_expired_at(just_before));
        assert!(deadline.check_at(just_before).is_ok());
    }

    #[test]
    fn expired_exactly_at_the_deadline() {
        let expires_at = Instant::now() + BUDGET;
        let deadline = deadline_at(expires_at);
        assert!(deadline.is_expired_at(expires_at));
        match deadline.check_at(expires_at) {
            Err(DataProviderError::TimedOut { provider, budget }) => {
                assert_eq!(provider, "slow");
                assert_eq!(budget, BUDGET);
            }
            other => panic!("expected TimedOut, got {other:?}"),
        }
    }

    #[test]
    fn expired_after_the_deadline() {
        let expires_at = Instant::now() + BUDGET;
        let deadline = deadline_at(expires_at);
        let after = expires_at + Duration::from_nanos(1);
        assert!(deadline.is_expired_at(after));
        assert!(deadline.check_at(after).is_err());
    }
}
