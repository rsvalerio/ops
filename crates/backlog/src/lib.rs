//! Minimal backlog.md-compatible task manager: the task create/edit/list/view,
//! search, and cleanup subset the ops skills use, operating directly on the
//! `.backlog` markdown tree. Files round-trip with backlog.md CLI v1.51.0.

// `forbid`, not `deny`, so a scoped `#[allow(unsafe_code)]` cannot lift it;
// a crate attribute because Cargo cannot merge a per-crate lints table with
// workspace lint inheritance.
#![forbid(unsafe_code)]

pub mod clock;
pub mod cmd;
pub mod config;
pub mod model;
pub mod render;
pub mod store;
