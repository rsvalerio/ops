//! Theme types and step-line rendering.
//!
//! [`ConfigurableTheme`] wraps a `ThemeConfig` (re-exported from `ops-core`).

// `forbid` so a scoped `#[allow(unsafe_code)]` cannot lift it; crate-root because
// Cargo cannot merge a per-crate lints table with `workspace = true`.
#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )
)]

mod configurable;
mod render;
mod resolve;
mod step_line_theme;
pub mod style;

pub use configurable::ConfigurableTheme;
pub use ops_core::config::theme_types::{ErrorBlockChars, PlanHeaderStyle, ThemeConfig};
pub use render::render_error_block;
pub use resolve::{list_theme_names, resolve_theme, resolve_theme_owned, ThemeError};
pub use step_line_theme::{
    format_duration, format_running_elapsed, BoxSnapshot, RowState, RunOutcome, SlotLine,
    StepPrefixParts, RUNNING_ELAPSED_WIDTH,
};

#[cfg(test)]
mod tests;
