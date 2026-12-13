//! LOC, file count, and per-language queries over `tokei_files`, plus the
//! Rust production / test / example breakdown over `rust_loc_summary`.

use crate::Sqlite;
use std::collections::HashMap;

use ops_core::project_identity::LanguageStat;

use super::super::ingest::table_exists;
use super::super::validation::TableName;
use super::helpers::{
    query_per_crate_i64, query_project_scalar, query_rows_fold, ColumnAlias, ColumnName,
    PerCrateI64Query, QuerySpec,
};

const TOKEI_FILES: TableName = TableName::from_static("tokei_files");
const FILE_ALIAS: ColumnAlias = ColumnAlias::from_static("f");
const FILE_COLUMN: ColumnName = ColumnName::from_static("file");

/// Query total file count across the whole project from `tokei_files`.
///
/// # Errors
///
/// If the database lock is poisoned, or the query fails. A missing table
/// is not an error — it yields `0`.
pub fn query_project_file_count(db: &Sqlite) -> anyhow::Result<i64> {
    query_project_scalar(
        db,
        "tokei_files",
        "SELECT COUNT(*) FROM tokei_files",
        "query_project_file_count",
    )
}

/// Query per-crate file counts from `tokei_files`.
///
/// # Errors
///
/// If the database lock is poisoned, or the query fails. A missing table
/// is not an error — every member maps to `0`.
pub fn query_crate_file_count(
    db: &Sqlite,
    member_paths: &[&str],
) -> anyhow::Result<HashMap<String, i64>> {
    query_per_crate_i64(&PerCrateI64Query {
        db,
        table: TOKEI_FILES,
        member_paths,
        select_expr: "COUNT(f.file)",
        join_alias: FILE_ALIAS,
        join_column: FILE_COLUMN,
        label: "query_crate_file_count",
    })
}

/// Query total lines of code across the whole project from `tokei_files`.
///
/// # Errors
///
/// If the database lock is poisoned, or the query fails. A missing table
/// is not an error — it yields `0`.
pub fn query_project_loc(db: &Sqlite) -> anyhow::Result<i64> {
    query_project_scalar(
        db,
        "tokei_files",
        "SELECT COALESCE(SUM(code), 0) FROM tokei_files",
        "query_project_loc",
    )
}

/// Query per-language LOC and file counts from `tokei_files`, LOC descending.
///
/// Languages below 0.1% are omitted even when that leaves the vec empty.
///
/// # Errors
///
/// If the database lock is poisoned, or the query or row decode fails. A
/// missing `tokei_files` table is not an error — it yields an empty vec.
pub fn query_project_languages(db: &Sqlite) -> anyhow::Result<Vec<LanguageStat>> {
    use anyhow::Context;

    let conn = db.lock().context("acquiring db lock for query_project_languages")?;

    if !table_exists(&conn, "tokei_files")? {
        return Ok(vec![]);
    }

    let mut stmt = conn
        .prepare(
            "WITH totals AS (SELECT COALESCE(SUM(code), 0) AS total_loc, COUNT(*) AS total_files FROM tokei_files) \
             SELECT language, \
                    SUM(code) AS loc, \
                    COUNT(*) AS files, \
                    COALESCE(ROUND(SUM(code) * 100.0 / NULLIF(totals.total_loc, 0), 1), 0) AS loc_pct, \
                    COALESCE(ROUND(COUNT(*) * 100.0 / NULLIF(totals.total_files, 0), 1), 0) AS files_pct \
             FROM tokei_files, totals \
             GROUP BY language, totals.total_loc, totals.total_files \
             ORDER BY SUM(code) DESC",
        )
        .context("preparing query_project_languages")?;

    let rows = stmt
        .query_map([], |row: &rusqlite::Row<'_>| {
            Ok(LanguageStat::new(
                row.get::<_, String>(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .context("querying project languages")?;

    let mut filtered = Vec::new();
    for row in rows {
        let stat = row.context("reading language row")?;
        if stat.loc_pct >= 0.1 {
            filtered.push(stat);
        }
    }
    drop(stmt);
    drop(conn);
    Ok(filtered)
}

/// One row of the `rust_loc_summary` view: totals for a single region.
///
/// `region` is a `String` because the region list lives in `ops-rust-loc`,
/// which depends on this crate. Not `#[non_exhaustive]`: sibling crates
/// build it by struct literal, which labels the six same-typed counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustLocStat {
    /// Region name (`main`, `test`, `example`).
    pub region: String,
    /// Number of files counted in the region.
    pub files: i64,
    /// Lines of executable code.
    pub code: i64,
    /// Doc-comment lines (`///`, `//!`).
    pub docs: i64,
    /// Non-doc comment lines.
    pub comments: i64,
    /// Whitespace-only lines.
    pub blanks: i64,
    /// Total lines: `code + docs + comments + blanks`.
    pub lines: i64,
}

/// Query the Rust production / test / example line breakdown from the
/// `rust_loc_summary` view, in the view's order (code descending).
///
/// # Errors
///
/// If the database lock is poisoned, or the query or row decode fails. A
/// missing `rust_loc_summary` table is not an error — it yields an empty vec.
pub fn query_rust_loc_summary(db: &Sqlite) -> anyhow::Result<Vec<RustLocStat>> {
    use anyhow::Context;

    let conn = db.lock().context("acquiring db lock for query_rust_loc_summary")?;

    if !table_exists(&conn, "rust_loc_summary")? {
        return Ok(vec![]);
    }

    let mut stmt = conn
        .prepare(
            "SELECT region, files, code, docs, comments, blanks, lines \
             FROM rust_loc_summary",
        )
        .context("preparing query_rust_loc_summary")?;

    let rows = stmt
        .query_map([], |row: &rusqlite::Row<'_>| {
            Ok(RustLocStat {
                region: row.get(0)?,
                files: row.get(1)?,
                code: row.get(2)?,
                docs: row.get(3)?,
                comments: row.get(4)?,
                blanks: row.get(5)?,
                lines: row.get(6)?,
            })
        })
        .context("querying rust loc summary")?;

    let stats =
        rows.map(|row| row.context("reading rust loc row")).collect::<anyhow::Result<Vec<_>>>()?;
    drop(stmt);
    drop(conn);
    Ok(stats)
}

/// Count the distinct `.rs` files behind `rust_loc_files`.
///
/// A file with a `#[cfg(test)]` block has both `main` and `test` rows, so
/// summing the summary's per-region `files` would count it twice.
///
/// # Errors
///
/// If the database lock is poisoned, or the query fails. A missing table
/// is not an error — it yields `0`.
pub fn query_rust_loc_file_count(db: &Sqlite) -> anyhow::Result<i64> {
    query_project_scalar(
        db,
        "rust_loc_files",
        "SELECT COUNT(DISTINCT file) FROM rust_loc_files",
        "query_rust_loc_file_count",
    )
}

/// Every `rust_loc_files` row as `(workspace-relative file, region stat)`,
/// each stat's `files` set to `1`.
///
/// Empty vec when the table is absent.
///
/// # Errors
///
/// If the database lock is poisoned, or the query or row decode fails.
pub fn query_rust_loc_files(db: &Sqlite) -> anyhow::Result<Vec<(String, RustLocStat)>> {
    query_rows_fold(
        db,
        &QuerySpec {
            table: "rust_loc_files",
            sql: "SELECT file, region, code, docs, comments, blanks, lines \
                  FROM rust_loc_files ORDER BY file, region",
            label: "query_rust_loc_files",
        },
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                RustLocStat {
                    region: row.get(1)?,
                    files: 1,
                    code: row.get(2)?,
                    docs: row.get(3)?,
                    comments: row.get(4)?,
                    blanks: row.get(5)?,
                    lines: row.get(6)?,
                },
            ))
        },
        Vec::new(),
        Vec::push,
    )
}

/// Query per-crate lines of code from `tokei_files`.
///
/// # Errors
///
/// If the database lock is poisoned, or the query fails. A missing table
/// is not an error — every member maps to `0`.
pub fn query_crate_loc(db: &Sqlite, member_paths: &[&str]) -> anyhow::Result<HashMap<String, i64>> {
    query_per_crate_i64(&PerCrateI64Query {
        db,
        table: TOKEI_FILES,
        member_paths,
        select_expr: "COALESCE(SUM(f.code), 0)",
        join_alias: FILE_ALIAS,
        join_column: FILE_COLUMN,
        label: "query_crate_loc",
    })
}
