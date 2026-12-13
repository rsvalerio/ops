//! SQL utilities for LLVM coverage data; validation and escaping live in
//! `ops_sqlite::sql`.

use ops_sqlite::sql::{CreateViewSql, JsonColumn, JsonTableLoad, TableName};

/// Load spec for `coverage_files.json`: one row per source file, counts as
/// INTEGER and percentages as REAL.
pub const COVERAGE_FILES_LOAD: JsonTableLoad = JsonTableLoad::flat_array(
    "coverage_files",
    &[
        JsonColumn::text("filename", "$.filename"),
        JsonColumn::integer("lines_count", "$.lines_count"),
        JsonColumn::integer("lines_covered", "$.lines_covered"),
        JsonColumn::real("lines_percent", "$.lines_percent"),
        JsonColumn::integer("functions_count", "$.functions_count"),
        JsonColumn::integer("functions_covered", "$.functions_covered"),
        JsonColumn::real("functions_percent", "$.functions_percent"),
        JsonColumn::integer("regions_count", "$.regions_count"),
        JsonColumn::integer("regions_covered", "$.regions_covered"),
        JsonColumn::integer("regions_notcovered", "$.regions_notcovered"),
        JsonColumn::real("regions_percent", "$.regions_percent"),
        JsonColumn::integer("branches_count", "$.branches_count"),
        JsonColumn::integer("branches_covered", "$.branches_covered"),
        JsonColumn::integer("branches_notcovered", "$.branches_notcovered"),
        JsonColumn::real("branches_percent", "$.branches_percent"),
    ],
);

/// The `coverage_summary` view. SUMs are wrapped in `COALESCE(..., 0)`
/// because an empty table yields one all-NULL row; percentages fall to
/// `ELSE 0.0` since `NULL > 0` is NULL.
pub fn coverage_summary_view_sql() -> CreateViewSql {
    CreateViewSql::create_or_replace(
        TableName::from_static("coverage_summary"),
        TableName::from_static("coverage_files"),
        "SELECT \
         COALESCE(SUM(lines_count), 0) AS lines_count, \
         COALESCE(SUM(lines_covered), 0) AS lines_covered, \
         CASE WHEN SUM(lines_count) > 0 \
             THEN SUM(lines_covered) * 100.0 / SUM(lines_count) \
             ELSE 0.0 END AS lines_percent, \
         COALESCE(SUM(functions_count), 0) AS functions_count, \
         COALESCE(SUM(functions_covered), 0) AS functions_covered, \
         CASE WHEN SUM(functions_count) > 0 \
             THEN SUM(functions_covered) * 100.0 / SUM(functions_count) \
             ELSE 0.0 END AS functions_percent, \
         COALESCE(SUM(regions_count), 0) AS regions_count, \
         COALESCE(SUM(regions_covered), 0) AS regions_covered, \
         COALESCE(SUM(regions_notcovered), 0) AS regions_notcovered, \
         CASE WHEN SUM(regions_count) > 0 \
             THEN SUM(regions_covered) * 100.0 / SUM(regions_count) \
             ELSE 0.0 END AS regions_percent, \
         COALESCE(SUM(branches_count), 0) AS branches_count, \
         COALESCE(SUM(branches_covered), 0) AS branches_covered, \
         COALESCE(SUM(branches_notcovered), 0) AS branches_notcovered, \
         CASE WHEN SUM(branches_count) > 0 \
             THEN SUM(branches_covered) * 100.0 / SUM(branches_count) \
             ELSE 0.0 END AS branches_percent \
         FROM <source>",
    )
}
