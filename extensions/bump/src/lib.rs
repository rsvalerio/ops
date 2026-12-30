//! Conventional commits as ops reads them: `ops lint-commits` and `ops bump`.

#![forbid(unsafe_code)]

mod bump;
mod commit;
mod error;
mod files;
mod history;
mod lint;
mod manifest;
mod version;

pub use bump::{BumpOptions, preview_bump};
pub use error::BumpError;
pub use lint::{LintOptions, LintOutcome, LintSource, run_lint_commits};
