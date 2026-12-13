//! Shared name+description row renderer for CLI list views.

use std::io::Write;

use ops_core::output::pad_to_display_width;
use ops_core::style::{cyan, dim};

/// A single styled list row.
///
/// `leading` is emitted verbatim; it is already styled.
#[derive(Clone, Copy)]
pub struct ListRow<'a> {
    pub leading: &'a str,
    pub name: &'a str,
    pub name_width: usize,
    pub gap: &'a str,
    pub description: &'a str,
    pub suffix: &'a str,
}

/// Write one aligned list row to `w`.
pub fn write_list_row(w: &mut dyn Write, row: ListRow<'_>) -> std::io::Result<()> {
    let padded = pad_to_display_width(row.name, row.name_width);
    writeln!(
        w,
        "{}{}{}{}{}",
        row.leading,
        cyan(&padded),
        row.gap,
        dim(row.description),
        dim(row.suffix),
    )
}
