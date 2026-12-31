//! Conventional commits as ops reads them: `ops lint-commits` and `ops bump`.

#![forbid(unsafe_code)]

mod apply;
mod bump;
mod changelog;
mod commit;
mod error;
mod files;
mod history;
mod lint;
mod manifest;
mod rewrite;
mod version;

pub use bump::{BumpOptions, run_bump};
pub use error::BumpError;
pub use lint::{LintOptions, LintOutcome, LintSource, run_lint_commits};
