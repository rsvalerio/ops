//! ANSI terminal styling helpers for CLI output.
//!
//! Helpers gate on `stdout().is_terminal() && !NO_COLOR`
//! before emitting SGR escape codes so redirected output (CI logs, pipes,
//! captured test buffers) stays plain text.
//!
//! The per-stream TTY probes are shared with the theme crate, which renders to
//! stderr and gates on [`stderr_is_terminal`] alone.

use std::borrow::Cow;
use std::io::IsTerminal;
use std::sync::OnceLock;

/// Shared color-enablement resolver: cached TTY probes for both streams, enabled
/// when either is a TTY and `NO_COLOR` is unset. The theme crate gates on
/// [`stderr_is_terminal`] alone instead.
#[must_use]
pub fn color_enabled() -> bool {
    color_enabled_from(stdout_is_terminal(), stderr_is_terminal(), no_color_env())
}

/// Pure resolver behind [`color_enabled`], testable without a terminal.
#[must_use]
pub const fn color_enabled_from(stdout_tty: bool, stderr_tty: bool, no_color: bool) -> bool {
    (stdout_tty || stderr_tty) && !no_color
}

/// Shared, memoised `stdout().is_terminal()` probe, so tables and styled lines
/// cannot disagree after a redirect. Counted per call, not per initialisation,
/// so a caller that bypasses the cache is observable.
#[must_use]
pub fn stdout_is_terminal() -> bool {
    STDOUT_TTY_QUERIES.fetch_add(1, Ordering::Relaxed);
    static STDOUT_TTY: OnceLock<bool> = OnceLock::new();
    *STDOUT_TTY.get_or_init(|| std::io::stdout().is_terminal())
}

/// Shared, memoised `stderr().is_terminal()` probe.
#[must_use]
pub fn stderr_is_terminal() -> bool {
    static STDERR_TTY: OnceLock<bool> = OnceLock::new();
    *STDERR_TTY.get_or_init(|| std::io::stderr().is_terminal())
}

/// Counts calls to [`stdout_is_terminal`], so a test can detect callers that bypass it.
static STDOUT_TTY_QUERIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
use std::sync::atomic::Ordering;

/// Number of [`stdout_is_terminal`] calls so far in this process.
#[must_use]
#[doc(hidden)]
pub fn stdout_tty_query_count() -> usize {
    STDOUT_TTY_QUERIES.load(Ordering::Relaxed)
}

/// True if `NO_COLOR` is set to any non-empty value (<https://no-color.org/>).
#[must_use]
pub fn no_color_env() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
}

macro_rules! ansi_style {
    ($(#[$meta:meta])* $name:ident, $gated_name:ident, $code:expr) => {
        $(#[$meta])*
        pub fn $name(s: &str) -> Cow<'_, str> {
            style_gated(s, $code, color_enabled())
        }

        #[doc = concat!("Same as [`", stringify!($name), "`] but with an explicit color-enabled override.")]
        ///
        /// For callers that compute their own TTY state, e.g. against an injected writer.
        pub fn $gated_name(s: &str, enabled: bool) -> Cow<'_, str> {
            style_gated(s, $code, enabled)
        }
    };
}

// `Cow::Borrowed` skips the allocation in the dominant colour-disabled case.
fn style_gated(s: &str, code: u8, enabled: bool) -> Cow<'_, str> {
    if enabled {
        Cow::Owned(format!("\x1b[{code}m{s}\x1b[0m"))
    } else {
        Cow::Borrowed(s)
    }
}

ansi_style!(cyan, cyan_gated, 36);
ansi_style!(white, white_gated, 37);
ansi_style!(grey, grey_gated, 90);
ansi_style!(dim, dim_gated, 2);
ansi_style!(green, green_gated, 32);
ansi_style!(red, red_gated, 31);
ansi_style!(yellow, yellow_gated, 33);
ansi_style!(bold, bold_gated, 1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gated_disabled_returns_plain() {
        let out = style_gated("hi", 36, false);
        assert_eq!(out, "hi");
        assert!(matches!(out, Cow::Borrowed(_)));
    }

    #[test]
    fn gated_enabled_emits_sgr() {
        assert_eq!(style_gated("hi", 36, true), "\x1b[36mhi\x1b[0m");
    }
}
