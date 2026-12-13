//! Centralized table rendering via `OpsTable` wrapper around `comfy_table`.

use std::fmt;

use comfy_table::{presets::UTF8_FULL, ColumnConstraint, ContentArrangement, Table, Width::Fixed};

pub use comfy_table::{Cell, Color};

/// A TTY-aware table that centralizes styling and coloring decisions.
#[derive(Debug)]
pub struct OpsTable {
    inner: Table,
    is_tty: bool,
}

impl Default for OpsTable {
    fn default() -> Self {
        Self::new()
    }
}

impl OpsTable {
    /// Create a new table, using the shared `style::stdout_is_terminal` cache so it
    /// cannot disagree with `style::color_enabled`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_tty(crate::style::stdout_is_terminal())
    }

    /// Create a new table with explicit TTY control.
    #[must_use]
    pub fn with_tty(is_tty: bool) -> Self {
        let mut inner = Table::new();
        inner
            .load_style(UTF8_FULL.with_rounded_corners())
            .set_content_arrangement(ContentArrangement::Dynamic);
        Self { inner, is_tty }
    }

    /// Whether this table is rendering for a TTY.
    #[must_use]
    pub const fn is_tty(&self) -> bool {
        self.is_tty
    }

    /// A cell coloured only on a TTY. `value` is sanitised by [`sanitise_table_text`];
    /// colour is applied via `fg`, so sanitising cannot strip it.
    #[must_use]
    pub fn cell(&self, value: &str, color: Color) -> Cell {
        let cell = Self::text_cell(value);
        if self.is_tty {
            cell.fg(color)
        } else {
            cell
        }
    }

    /// An uncoloured cell sanitised by [`sanitise_table_text`]. Untrusted text (plan
    /// documents, config values, subprocess output) must come through here, not the
    /// re-exported `comfy_table::Cell::new`.
    #[must_use]
    pub fn text_cell(value: &str) -> Cell {
        Cell::new(sanitise_table_text(value))
    }

    /// Set the table header row.
    pub fn set_header(&mut self, headers: Vec<&str>) -> &mut Self {
        self.inner.set_header(headers);
        self
    }

    /// Add a row of cells to the table.
    pub fn add_row(&mut self, cells: Vec<Cell>) -> &mut Self {
        self.inner.add_row(cells);
        self
    }

    /// Set the maximum width for a column.
    pub fn set_max_width(&mut self, column: usize, width: u16) -> &mut Self {
        if let Some(col) = self.inner.column_mut(column) {
            col.set_constraint(ColumnConstraint::UpperBoundary(Fixed(width)));
        }
        self
    }
}

/// Strip every character a terminal or comfy-table would act on rather than draw.
///
/// Table cells carry untrusted text (terraform plans, config, tool output) on
/// the screen an operator reads before approving; a CSI sequence or bare CR can
/// erase and redraw rows. The dropped set is [`crate::text::is_unsafe_display_char`],
/// the same set [`crate::ui::sanitise_line`] escapes; cells drop rather than
/// escape because their width budget comes from the string.
#[must_use]
pub fn sanitise_table_text(value: &str) -> String {
    value.chars().filter(|c| !crate::text::is_unsafe_display_char(*c)).collect()
}

impl fmt::Display for OpsTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_tty_false_reports_not_tty() {
        let table = OpsTable::with_tty(false);
        assert!(!table.is_tty());
    }

    #[test]
    fn with_tty_true_reports_tty() {
        let table = OpsTable::with_tty(true);
        assert!(table.is_tty());
    }

    #[test]
    fn cell_renders_content_regardless_of_tty() {
        let mut table = OpsTable::with_tty(false);
        table.set_header(vec!["Val"]);
        let row = vec![table.cell("hello", Color::Cyan)];
        table.add_row(row);
        let output = table.to_string();
        assert!(output.contains("hello"));
    }

    #[test]
    fn set_header_and_add_row() {
        let mut table = OpsTable::with_tty(false);
        table.set_header(vec!["Name", "Value"]);
        let row = vec![table.cell("a", Color::Cyan), table.cell("b", Color::White)];
        table.add_row(row);
        let output = table.to_string();
        assert!(output.contains("Name"));
        assert!(output.contains('a'));
    }

    #[test]
    fn set_max_width_constrains_rendered_column() {
        let mut table = OpsTable::with_tty(false);
        table.set_header(vec!["Col"]);
        table.add_row(vec![Cell::new("a".repeat(200))]);
        table.set_max_width(0, 10);
        let rendered = table.to_string();
        assert!(
            !rendered.contains(&"a".repeat(50)),
            "column width constraint not applied: {rendered}"
        );
    }

    #[test]
    fn set_max_width_out_of_range_is_noop() {
        let mut table = OpsTable::with_tty(false);
        table.set_header(vec!["Col"]);
        table.add_row(vec![Cell::new("x")]);
        let before = table.to_string();
        table.set_max_width(99, 20);
        let after = table.to_string();
        assert_eq!(before, after);
    }

    /// The counter advances on every accessor call, so a bypass drops the delta to
    /// zero. `>=` because parallel tests use the same accessor.
    #[test]
    fn new_routes_tty_probe_through_shared_cache() {
        const CONSTRUCTIONS: usize = 16;
        let before = crate::style::stdout_tty_query_count();
        for _ in 0..CONSTRUCTIONS {
            let _ = OpsTable::new();
        }
        let after = crate::style::stdout_tty_query_count();
        assert!(
            after - before >= CONSTRUCTIONS,
            "shared stdout TTY cache consulted {} times across {CONSTRUCTIONS} constructions; \
             OpsTable::new must route every construction through it",
            after - before
        );
    }

    #[test]
    fn rendered_cells_carry_no_control_bytes() {
        let hostile = "aws_db\u{1b}[2J\u{1b}[1A_instance\rforged";
        let mut table = OpsTable::with_tty(false);
        table.set_header(vec!["Name"]);
        table.add_row(vec![OpsTable::text_cell(hostile)]);
        table.add_row(vec![table.cell(hostile, Color::Cyan)]);
        let rendered = table.to_string();
        assert!(!rendered.contains('\u{1b}'), "ESC survived: {rendered}");
        assert!(!rendered.contains('\r'), "CR survived: {rendered}");
        // `\n` is the table's own row separator, so assert per line.
        assert!(
            rendered.lines().all(|l| !l.chars().any(char::is_control)),
            "control byte survived: {rendered}"
        );
        assert!(
            rendered.contains("aws_db[2J[1A_instanceforged"),
            "the text itself must still render: {rendered}"
        );
    }

    #[test]
    fn cell_sanitises_on_both_tty_paths() {
        for is_tty in [false, true] {
            let table = OpsTable::with_tty(is_tty);
            let mut t = OpsTable::with_tty(false);
            t.add_row(vec![table.cell("a\u{1b}[2Jb", Color::Cyan)]);
            let rendered = t.to_string();
            assert!(!rendered.contains('\u{1b}'), "is_tty={is_tty}: {rendered}");
        }
    }

    #[test]
    fn sanitise_table_text_preserves_printable_and_unicode() {
        assert_eq!(
            sanitise_table_text("module.vpc/subnet-\u{f6}\u{e4} \u{540d}\u{524d}"),
            "module.vpc/subnet-\u{f6}\u{e4} \u{540d}\u{524d}"
        );
        assert_eq!(sanitise_table_text("a\tb\nc"), "abc");
        assert_eq!(sanitise_table_text(""), "");
    }

    /// `Cf` characters are invisible to width accounting but change what is read.
    #[test]
    fn sanitise_table_text_strips_bidi_and_zero_width() {
        assert_eq!(
            sanitise_table_text("aws_db_instance.\u{202e}etaerc\u{202c}"),
            "aws_db_instance.etaerc"
        );
        assert_eq!(sanitise_table_text("\u{2066}mod\u{2067}ule\u{2068}.a\u{2069}"), "module.a");
        assert_eq!(
            sanitise_table_text("aws\u{200b}_db\u{200d}_inst\u{feff}ance"),
            "aws_db_instance"
        );
        assert_eq!(sanitise_table_text("a\u{2060}b\u{200e}c"), "abc");
        for c in ['\u{202a}', '\u{202d}', '\u{2069}', '\u{feff}', '\u{200f}'] {
            assert_eq!(sanitise_table_text(&c.to_string()), "");
        }
    }

    #[test]
    fn display_delegates_to_inner() {
        let mut table = OpsTable::with_tty(false);
        table.set_header(vec!["X"]);
        let row = vec![Cell::new("val")];
        table.add_row(row);
        let displayed = format!("{table}");
        assert!(displayed.contains("val"));
    }
}
