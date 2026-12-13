//! Tests for configuration loading and merging.
//!
//! Some tests are `#[serial]` because they modify environment variables, which are process-global.

use super::*;
use crate::config::sections::{scale_columns, AUTO_COLUMNS};
use crate::test_utils::{exec_spec, TestConfigBuilder};
use indexmap::IndexMap;
use std::path::PathBuf;

mod matrix_tests;
mod merge_tests;
mod serde_tests;
mod template_tests;
mod validate_tests;

fn base_config() -> Config {
    TestConfigBuilder::new()
        .theme("classic")
        .columns(80)
        .show_error_detail(true)
        .exec("build", "cargo", &["build"])
        .build()
}

fn make_exec_spec(program: &str, args: &[&str]) -> CommandSpec {
    CommandSpec::Exec(exec_spec(program, args))
}
