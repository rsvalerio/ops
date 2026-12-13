//! Tests for the metadata extension; shared fixtures live in `crate::test_support`.

use super::*;

ops_extension::test_datasource_extension!(
    MetadataExtension,
    name: "metadata",
    data_provider: "metadata"
);

mod output_cap;
mod payload_cap;
mod wiring;
