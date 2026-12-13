//! Tests that need private access to the crate.
//!
//! These call the private `render_error_block_gated`; public-API tests live in `tests/public_api/`.

use super::*;
use ops_core::output::ErrorDetail;

mod error_block_color;
mod error_block_sanitise;
