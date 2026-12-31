//! Overlay structs for hierarchical config merging: each mirrors a [`super::Config`] field with
//! `Option` leaves, so an overlay overwrites only what its source sets.

use std::path::PathBuf;

use indexmap::IndexMap;
use serde::Deserialize;

use super::commands::CommandSpec;
use super::sections::{
    BacklogSection, BumpSection, CargoSection, FoundationSection, LintActionsSection,
};
use super::theme_types::ThemeConfig;

/// Overlay configuration; only explicitly-set values overwrite the base.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigOverlay {
    #[serde(default)]
    pub output: Option<OutputConfigOverlay>,
    #[serde(default)]
    pub commands: Option<IndexMap<String, CommandSpec>>,
    #[serde(default)]
    pub extend: Option<IndexMap<String, super::extend::ExtendEntry>>,
    /// Steps merge per composite; a later layer never drops an earlier one.
    #[serde(default)]
    pub skip: Option<IndexMap<String, super::skip::SkippedSteps>>,
    #[serde(default)]
    pub data: Option<DataConfigOverlay>,
    #[serde(default)]
    pub themes: Option<IndexMap<String, ThemeConfig>>,
    #[serde(default)]
    pub extensions: Option<ExtensionConfigOverlay>,
    #[serde(default)]
    pub about: Option<AboutConfigOverlay>,
    /// Already all-`Option`, so it nests directly.
    #[serde(default)]
    pub backlog: Option<BacklogSection>,
    /// Waivers merge per key; a later layer never drops an earlier one.
    #[serde(default)]
    pub foundation: Option<FoundationSection>,
    /// The allow-list accumulates across layers.
    #[serde(default)]
    pub lint_actions: Option<LintActionsSection>,
    /// Types merge per key; a later layer never drops an earlier one.
    #[serde(default)]
    pub bump: Option<BumpSection>,
    /// All-`Option` like `backlog`.
    #[serde(default)]
    pub cargo: Option<CargoSection>,
    #[serde(default)]
    pub stack: Option<String>,
}

/// Generate a single-field overlay struct with `serde(deny_unknown_fields)`.
macro_rules! single_field_overlay {
    ($( #[$meta:meta] )* $name:ident, $field:ident : $ty:ty) => {
        $( #[$meta] )*
        #[derive(Debug, Clone, Default, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            pub $field: Option<$ty>,
        }
    };
}

single_field_overlay!(
    /// Overlay for extension settings.
    ExtensionConfigOverlay, enabled: Vec<String>
);

single_field_overlay!(
    /// Overlay for about settings.
    AboutConfigOverlay, fields: Vec<String>
);

single_field_overlay!(
    /// Overlay for data settings.
    DataConfigOverlay, path: PathBuf
);

/// Overlay for output settings; every field is optional so partial configs keep base values.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputConfigOverlay {
    pub theme: Option<String>,
    pub columns: Option<u16>,
    pub show_error_detail: Option<bool>,
    pub stderr_tail_lines: Option<usize>,
    pub category_order: Option<Vec<String>>,
}
