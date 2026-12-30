//! Conventional commits as ops reads them: `ops lint-commits`.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used))]

mod commit;
mod history;
mod lint;

pub use lint::{LintOptions, LintOutcome, LintSource, run_lint_commits};
