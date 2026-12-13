//! SQL utilities for tokei code statistics.
//!
//! # Security
//!
//! Identifiers are validated by `ops_sqlite::sql`; the staged JSON is bound, never interpolated.

use ops_sqlite::sql::{CreateViewSql, JsonColumn, JsonTableLoad, TableName};

/// The `tokei_files` load spec, mirroring `report_to_json`'s record shape.
/// A missing key fails the `NOT NULL` insert, so drift surfaces as an ingest error.
pub const TOKEI_FILES_LOAD: JsonTableLoad = JsonTableLoad::flat_array(
    "tokei_files",
    &[
        JsonColumn::text("language", "$.language"),
        JsonColumn::text("file", "$.file"),
        JsonColumn::integer("code", "$.code"),
        JsonColumn::integer("comments", "$.comments"),
        JsonColumn::integer("blanks", "$.blanks"),
        JsonColumn::integer("lines", "$.lines"),
    ],
);

/// Builds the `tokei_languages` view statement aggregating `tokei_files`
/// into per-language totals. Infallible: [`TableName::from_static`] asserts at
/// build time.
pub fn tokei_languages_view_sql() -> CreateViewSql {
    CreateViewSql::create_or_replace(
        TableName::from_static("tokei_languages"),
        TableName::from_static("tokei_files"),
        "SELECT language, COUNT(*) AS files, SUM(code) AS code, \
         SUM(comments) AS comments, SUM(blanks) AS blanks, SUM(lines) AS lines \
         FROM <source> GROUP BY language ORDER BY code DESC",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokei_files_load_declares_typed_quoted_columns() {
        let sql = TOKEI_FILES_LOAD.create_table_sql().to_string();
        assert!(
            sql.contains("CREATE TABLE \"tokei_files\" (\"language\" TEXT NOT NULL"),
            "expected quoted text column: {sql}"
        );
        assert!(sql.contains("\"file\" TEXT NOT NULL"), "expected quoted file column: {sql}");
        assert!(
            sql.contains("\"code\" INTEGER NOT NULL")
                && sql.contains("\"comments\" INTEGER NOT NULL")
                && sql.contains("\"blanks\" INTEGER NOT NULL")
                && sql.contains("\"lines\" INTEGER NOT NULL"),
            "expected integer count columns: {sql}"
        );
    }

    #[test]
    fn tokei_languages_view_sql_quotes_identifiers() {
        let sql = tokei_languages_view_sql().to_string();
        assert!(sql.contains("\"tokei_languages\""), "view name should be double-quoted: {sql}");
        assert!(sql.contains("\"tokei_files\""), "table name should be double-quoted: {sql}");
    }
}
