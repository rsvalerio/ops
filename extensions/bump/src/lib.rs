//! Conventional commits as ops reads them: `ops lint-commits`.

#![forbid(unsafe_code)]

mod commit;
mod history;
mod lint;

pub use lint::{LintOptions, LintOutcome, LintSource, run_lint_commits};
