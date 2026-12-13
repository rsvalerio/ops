//! `trailing-whitespace` and `end-of-file-fixer` — generic-stack text fixers
//! modelled on the same-named hooks from `pre-commit/pre-commit-hooks`.
//!
//! With [`FixerOptions::check`] set nothing is written. The CLI exits non-zero
//! when [`FixerReport::changed`] or [`FixerReport::failed`] is true: a hook
//! driver reads exit zero as "clean", so a file that could not be read or
//! written back (or a directory the walk could not enter) must not pass as
//! clean. Deliberate skips (over the cap, non-regular, vanished, not text) are
//! counted, not failures.
//!
//! Rewrites go through [`atomic::replace`]; symlinks are never followed (see
//! [`discovery`]); reads are bounded by [`FixerOptions::max_bytes`].

pub mod atomic;
pub mod binary;
pub mod discovery;
pub mod eof;
mod options;
mod report;
mod runner;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
pub mod trailing;

use ops_extension::ExtensionType;

pub use options::{DEFAULT_MAX_BYTES, FixerOptions};
pub use report::{FailedFile, FailureKind, FixerReport, SkipReason, write_summary};
pub use runner::{run_end_of_file_fixer, run_trailing_whitespace};

/// Extension name, as registered with the extension registry.
pub const NAME: &str = "text-fixers";
/// One-line description shown in extension listings.
pub const DESCRIPTION: &str = "Trailing whitespace and end-of-file fixers";
/// Short identifier shown in extension listings.
pub const SHORTNAME: &str = "text-fixers";

/// The `text-fixers` extension: registers both fixers and their `-check` twins.
pub struct TextFixersExtension;

ops_extension::impl_extension! {
    TextFixersExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::COMMAND,
    command_names: &[
        "trailing-whitespace",
        "end-of-file-fixer",
        "trailing-whitespace-check",
        "end-of-file-fixer-check",
    ],
    data_provider_name: None,
    register_commands: |_self, registry| {
        // Absolute current_exe() binary, so a PATH shim cannot shadow `ops`. Both
        // fixers rewrite files other steps read, so they keep the exclusive default.
        for subcommand in ["trailing-whitespace", "end-of-file-fixer"] {
            registry.insert(
                subcommand.into(),
                ops_core::config::CommandSpec::Exec(
                    ops_core::config::ExecCommandSpec::ops_subcommand(subcommand),
                ),
            );
            // The read-only `--check` twin, which may overlap other readers.
            registry.insert(
                format!("{subcommand}-check").into(),
                ops_core::config::CommandSpec::Exec(
                    ops_core::config::ExecCommandSpec::ops_subcommand_check(subcommand),
                ),
            );
        }
    },
    register_data_providers: |_self, _registry| {},
    factory: TEXT_FIXERS_FACTORY = |_, _| {
        Some((NAME, Box::new(TextFixersExtension)))
    },
}
