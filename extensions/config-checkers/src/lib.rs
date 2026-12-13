//! `check-json` and `check-yaml`: read-only file validators modelled on the
//! same-named `pre-commit/pre-commit-hooks` hooks.

// Tests rely on `unwrap()`.
#![cfg_attr(test, allow(clippy::unwrap_used))]

mod error;
pub mod json;
mod options;
mod report;
mod runner;
#[cfg(test)]
mod tests;
pub mod yaml;

pub use error::{CheckError, LimitExceeded};
pub use options::CheckerOptions;
pub use report::{CheckerReport, FailedFile, FailureKind, write_summary};
pub use runner::{run_check_json, run_check_yaml};

use ops_extension::ExtensionType;

/// Extension identifier in the engine's extension registry.
pub const NAME: &str = "config-checkers";
/// Description shown by `ops about`.
pub const DESCRIPTION: &str = "JSON and YAML parse-validators";
/// Short identifier in the extension listing; not a subcommand.
pub const SHORTNAME: &str = "config-checkers";

/// Default per-file size cap (16 MiB).
///
/// Bounds input size only; nesting and alias expansion are bounded by
/// [`MAX_NESTING_DEPTH`] and [`yaml::MAX_EXPANDED_NODES`].
pub use ops_core::bounded_read::DEFAULT_MAX_BYTES;

/// Maximum nesting accepted by both checkers.
///
/// Matches `serde_json`'s `RECURSION_LIMIT` so strict and lenient JSON agree.
pub const MAX_NESTING_DEPTH: u64 = 128;

/// Command extension registering the `check-json` and `check-yaml`
/// subcommands.
pub struct ConfigCheckersExtension;

ops_extension::impl_extension! {
    ConfigCheckersExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::COMMAND,
    command_names: &["check-json", "check-yaml"],
    data_provider_name: None,
    register_commands: |_self, registry| {
        // `ops_subcommand` spawns the absolute current_exe() binary, so an
        // `ops` shim earlier on PATH cannot become the validator. The
        // checkers only read files, so they opt out of exclusivity.
        for subcommand in ["check-json", "check-yaml"] {
            let mut spec = ops_core::config::ExecCommandSpec::ops_subcommand(subcommand);
            spec.exclusive = false;
            registry.insert(
                subcommand.into(),
                ops_core::config::CommandSpec::Exec(spec),
            );
        }
    },
    register_data_providers: |_self, _registry| {},
    factory: CONFIG_CHECKERS_FACTORY = |_, _| {
        Some((NAME, Box::new(ConfigCheckersExtension)))
    },
}
