//! Env-knob parsers for the subprocess timeout and per-stream byte cap.

use std::sync::OnceLock;
use std::time::Duration;

/// Environment variable used to override the per-operation default timeout.
pub const TIMEOUT_ENV: &str = "OPS_SUBPROCESS_TIMEOUT_SECS";

/// Environment variable overriding the per-stream byte cap of
/// [`super::run_with_timeout`]'s drain threads; same knob as the runner's.
pub const OUTPUT_CAP_ENV: &str = "OPS_OUTPUT_BYTE_CAP";

/// Default per-stream byte cap for [`super::run_with_timeout`], matching the runner's
/// `DEFAULT_OUTPUT_BYTE_CAP`. Bytes past it are read and discarded so the child never blocks.
pub const DEFAULT_OUTPUT_BYTE_CAP: usize = 4 * 1024 * 1024;

/// Fallback timeout applied when a caller has no operation-specific default
/// and `OPS_SUBPROCESS_TIMEOUT_SECS` is unset or unparseable.
pub const FALLBACK_TIMEOUT: Duration = Duration::from_mins(3);

/// Upper bound on `OPS_SUBPROCESS_TIMEOUT_SECS`, so an env value like `u64::MAX`
/// cannot disable the bounded-wait contract.
pub const MAX_TIMEOUT_SECS: u64 = 3600;

/// Resolve the per-stream byte cap once per process via the shared
/// [`crate::text::cached_byte_cap_env`], so oversized values clamp like the other caps.
pub(super) fn output_byte_cap() -> usize {
    static CAP: OnceLock<u64> = OnceLock::new();
    // Widening 4 MiB to `u64` cannot fail; the fallback keeps even that bounded.
    let resolved = crate::text::cached_byte_cap_env(
        &CAP,
        OUTPUT_CAP_ENV,
        u64::try_from(DEFAULT_OUTPUT_BYTE_CAP).unwrap_or(crate::text::BYTE_CAP_ENV_MAX),
    );
    // Clamped to 1 GiB, which fits `usize` on every 32/64-bit target.
    usize::try_from(resolved).unwrap_or(DEFAULT_OUTPUT_BYTE_CAP)
}

/// Parse a raw `OPS_SUBPROCESS_TIMEOUT_SECS`: `Some(secs)` clamped to
/// [`MAX_TIMEOUT_SECS`] for a positive `u64`, `None` otherwise. Testable without the cache.
pub(super) fn parse_subprocess_timeout(raw: Option<&str>) -> Option<u64> {
    let parsed = raw?.parse::<u64>().ok().filter(|&s| s > 0)?;
    if parsed > MAX_TIMEOUT_SECS {
        tracing::warn!(
            requested = parsed,
            clamped_to = MAX_TIMEOUT_SECS,
            env = TIMEOUT_ENV,
            "ASYNC-6: clamping subprocess timeout to upper bound; bounded execution is the helper's contract"
        );
        Some(MAX_TIMEOUT_SECS)
    } else {
        Some(parsed)
    }
}

/// `OPS_SUBPROCESS_TIMEOUT_SECS`, parsed and clamped once per process.
fn cached_subprocess_timeout() -> Option<u64> {
    static CACHED: OnceLock<Option<u64>> = OnceLock::new();
    *CACHED.get_or_init(|| parse_subprocess_timeout(std::env::var(TIMEOUT_ENV).ok().as_deref()))
}

/// Resolve an effective timeout for a subprocess wait: a positive
/// `OPS_SUBPROCESS_TIMEOUT_SECS` (clamped to [`MAX_TIMEOUT_SECS`], with a warning)
/// overrides `op_default`. The env knob is read once per process.
#[must_use]
pub fn default_timeout(op_default: Duration) -> Duration {
    cached_subprocess_timeout().map_or(op_default, Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests use the pure parser: [`default_timeout`] memoises, so env-mutating tests
    /// would depend on ordering.
    mod env_override {
        use super::*;

        #[test]
        fn clamps_huge_value_to_max() {
            let secs = parse_subprocess_timeout(Some(&u64::MAX.to_string()))
                .expect("huge value clamps but is still Some");
            assert_eq!(secs, MAX_TIMEOUT_SECS);
        }

        #[test]
        fn zero_value_falls_back_to_op_default() {
            assert!(
                parse_subprocess_timeout(Some("0")).is_none(),
                "zero must fall back so default_timeout returns op_default"
            );
        }

        #[test]
        fn unset_returns_op_default() {
            assert!(
                parse_subprocess_timeout(None).is_none(),
                "unset must fall back so default_timeout returns op_default"
            );
        }

        #[test]
        fn within_bounds_is_honored() {
            assert_eq!(parse_subprocess_timeout(Some("30")), Some(30));
        }

        #[test]
        fn unparseable_falls_back() {
            assert!(parse_subprocess_timeout(Some("not-a-number")).is_none());
        }
    }

    /// The production `OnceLock` is process-global, so this drives a fresh local slot
    /// through the shared parser to pin the 1 GiB clamp.
    #[test]
    #[serial_test::serial]
    fn output_byte_cap_clamps_u64_max_to_env_max() {
        let prev = std::env::var_os(OUTPUT_CAP_ENV);
        // SAFETY: `#[serial]` ensures no parallel test observes this env mutation.
        unsafe { std::env::set_var(OUTPUT_CAP_ENV, u64::MAX.to_string()) };
        static SLOT: OnceLock<u64> = OnceLock::new();
        let resolved = crate::text::cached_byte_cap_env(
            &SLOT,
            OUTPUT_CAP_ENV,
            u64::try_from(DEFAULT_OUTPUT_BYTE_CAP).unwrap_or(crate::text::BYTE_CAP_ENV_MAX),
        );
        match prev {
            Some(v) => unsafe { std::env::set_var(OUTPUT_CAP_ENV, v) },
            None => unsafe { std::env::remove_var(OUTPUT_CAP_ENV) },
        }
        assert_eq!(
            resolved,
            crate::text::BYTE_CAP_ENV_MAX,
            "u64::MAX must clamp to the shared BYTE_CAP_ENV_MAX, got {resolved}"
        );
    }
}
