//! Parsing logic for `cargo upgrade`, `cargo deny` and `cargo machete` output.

mod deny;
mod machete;
mod upgrade;

// The unguarded slicers stay `#[cfg(test)]`-only: they discard drift diagnostics.
pub use deny::run_cargo_deny;
pub use machete::run_cargo_machete;
pub use upgrade::{categorize_upgrades, run_cargo_upgrade_dry_run};

#[cfg(test)]
pub use deny::MISSING_SEVERITY_SENTINEL;

/// Truncate a log line for tracing so cargo-deny diagnostics do not flood logs.
pub fn truncate_for_log(s: &str) -> String {
    const MAX: usize = 200;
    if s.len() <= MAX {
        s.to_string()
    } else {
        let head = s.get(..s.floor_char_boundary(MAX)).unwrap_or_default();
        format!("{head}…")
    }
}
