//! Hierarchical configuration parsing and command resolution.
//!
//! Resolution order, lowest precedence first:
//!
//! 1. base defaults: the embedded `.default.ops.toml`, plus the stack's default commands, which
//!    the runner consults only after `config.commands` misses,
//! 2. the global config (`~/.config/ops/config.toml`),
//! 3. `.ops.toml`,
//! 4. `.ops.d/*.toml` fragments in sorted filename order, so they win over `.ops.toml`,
//! 5. `OPS__*` environment variables.
//!
//! After merging, `loader::load_config_at` applies `[extend.<target>]` and the other load-time
//! rewrites.

mod clone;
pub(crate) mod command_id;
pub(crate) mod commands;
mod doctests;
mod edit;
pub(crate) mod extend;
mod feature_sets;
mod history;
mod init;
mod loader;
mod locked;
pub(crate) mod merge;
pub(crate) mod overlay;
pub(crate) mod root;
pub(crate) mod sections;
mod skip;
pub(crate) mod strategy;
pub mod theme_types;
mod workspaces;

pub use command_id::CommandId;
pub use commands::{
    current_ops_program, CloneCommandSpec, CommandSpec, CompositeCommandSpec, ExecCommandSpec,
    MatrixCellSpec,
};
pub use edit::{
    atomic_write, command_names, edit_ops_toml, ensure_table, insert_command, read_ops_toml,
    write_ops_toml,
};
pub use extend::ExtendEntry;
pub use history::{
    fields_used, minimum_version, mise_ops_pin, MiseOpsPin, OpsVersion, ParseOpsVersionError,
    UsedField,
};
pub use init::{default_ops_toml, init_template, InitSections};
pub use overlay::{
    AboutConfigOverlay, ConfigOverlay, DataConfigOverlay, ExtensionConfigOverlay,
    OutputConfigOverlay,
};
pub use root::{CloneOrigin, CommandProvenance, Config, MAX_COMPOSITE_DEPTH};
pub use sections::{
    AboutConfig, BacklogSection, BumpSection, BumpType, CargoSection, DataConfig, ExtensionConfig,
    FoundationSection, LintActionsSection, OutputConfig,
};
pub use strategy::{
    substitute as substitute_matrix_refs, Matrix, MatrixCell, MatrixEntry, MatrixExpandError,
    MatrixRefError, Strategy, MAX_MATRIX_CELLS,
};
pub use workspaces::WORKSPACE_COMMANDS;

#[cfg(test)]
pub(crate) use loader::resolve_global_config_path;
pub use loader::{
    config_or_default, load_config, load_config_at, load_config_or_default,
    load_config_or_default_at, ops_toml_max_bytes, read_capped_toml_file, read_config_file,
};
#[cfg(any(test, feature = "test-support"))]
pub use loader::{
    load_config_call_count, reset_global_config_path_cache, reset_load_config_call_count,
    GlobalConfigPathResetToken,
};
pub use merge::merge_config;

#[cfg(test)]
mod tests;
