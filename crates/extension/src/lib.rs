//! Extension trait and registries: `CommandRegistry`, `DataRegistry`, Context.

// No hand-written `unsafe` here; `forbid`, not `deny`, so no scoped allow can
// reintroduce it. Hence `impl_extension!`'s `factory:` arms, which expand to
// `#[link_section]` statics, must never be expanded inside this crate.
// Crate-root attribute: Cargo cannot merge a per-crate lints table with `workspace = true`.
#![forbid(unsafe_code)]

mod context;
mod data;
mod db_handle;
mod deadline;
mod error;
mod extension;
mod macros;
pub mod provider_names;

pub use context::Context;
pub use data::{DataField, DataProvider, DataProviderSchema, DataRegistry};
#[cfg(feature = "test-support")]
pub use deadline::ManualClock;
pub use deadline::{Deadline, DEFAULT_PROVIDER_BUDGET};
pub use error::{DataProviderError, SharedError};
pub use extension::{
    sort_compiled_extensions, CommandRegistry, Extension, ExtensionFactory, ExtensionInfo,
    ExtensionType, Stack, EXTENSION_REGISTRY,
};

#[cfg(feature = "sqlite")]
pub use db_handle::SqliteHandle;

/// Macro support for `impl_extension!`; not public API.
#[doc(hidden)]
pub mod __private {
    pub use linkme;
}
