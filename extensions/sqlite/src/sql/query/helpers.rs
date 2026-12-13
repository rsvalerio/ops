//! Shared query scaffolding: locking, table-existence checks, per-crate builders.

use crate::Sqlite;
use std::collections::HashMap;

use super::super::ingest::table_exists;
use super::super::validation::{is_valid_identifier_const, validate_path_chars, TableName};

/// Const-validated SQL identifier wrappers: built in a `const` item, an
/// invalid literal fails the build, so the inner `&str` is safe to interpolate.
macro_rules! sql_ident_newtype {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy)]
        pub struct $name(&'static str);

        impl $name {
            /// Wraps `s`, a valid SQL identifier.
            ///
            /// # Panics
            ///
            /// If `s` is not a valid identifier (a compile error in `const`).
            pub(crate) const fn from_static(s: &'static str) -> Self {
                assert!(
                    is_valid_identifier_const(s),
                    "SQL identifier must match [A-Za-z_][A-Za-z0-9_]*"
                );
                Self(s)
            }

            pub(crate) const fn as_str(self) -> &'static str {
                self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.0)
            }
        }
    };
}

sql_ident_newtype!(ColumnAlias, "A validated SQL column/table alias.");
sql_ident_newtype!(ColumnName, "A validated SQL column name.");

/// Per-crate coverage data from `coverage_files`; each file counts toward
/// exactly one crate (longest matching prefix).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CrateCoverage {
    /// Total measured lines.
    pub lines_count: i64,
    /// Lines executed by the tests.
    pub lines_covered: i64,
    /// `lines_covered / lines_count` as a percentage (0–100).
    pub lines_percent: f64,
}

impl CrateCoverage {
    /// Builds a coverage record from its raw counts and percentage.
    #[must_use = "store the returned record; it computes nothing"]
    pub const fn new(lines_count: i64, lines_covered: i64, lines_percent: f64) -> Self {
        Self { lines_count, lines_covered, lines_percent }
    }

    /// The all-zero record used when a crate has no coverage data at all.
    #[must_use = "render the returned zero record instead of skipping the crate"]
    pub const fn zero() -> Self {
        Self { lines_count: 0, lines_covered: 0, lines_percent: 0.0 }
    }
}

/// SELECT expressions for coverage aggregation. The prefix is a
/// `ColumnAlias`, not `&str`, so no unvalidated alias reaches the SQL.
pub(super) fn coverage_col_select(prefix: Option<&ColumnAlias>) -> String {
    let prefix = prefix.map_or_else(String::new, |alias| format!("{}.", alias.as_str()));
    format!(
        "COALESCE(SUM({prefix}lines_count), 0), \
         COALESCE(SUM({prefix}lines_covered), 0), \
         CASE WHEN SUM({prefix}lines_count) > 0 \
             THEN ROUND(SUM({prefix}lines_covered) * 100.0 / SUM({prefix}lines_count), 2) \
             ELSE 0.0 END"
    )
}

pub(super) struct QuerySpec<'a> {
    pub table: &'a str,
    pub sql: &'a str,
    pub label: &'a str,
}

/// Runs no-param SQL folding rows into `init`; `init` if the table is missing.
pub(super) fn query_rows_fold<V, T, RM, FA>(
    db: &Sqlite,
    spec: &QuerySpec<'_>,
    row_mapper: RM,
    init: T,
    mut fold_fn: FA,
) -> anyhow::Result<T>
where
    RM: Fn(&rusqlite::Row<'_>) -> Result<V, rusqlite::Error>,
    FA: FnMut(&mut T, V),
{
    use anyhow::Context;
    let label = spec.label;
    let conn = db.lock().with_context(|| format!("acquiring db lock for {label}"))?;
    if !table_exists(&conn, spec.table)? {
        return Ok(init);
    }
    let mut stmt = conn.prepare(spec.sql).with_context(|| format!("preparing {label}"))?;
    let rows =
        stmt.query_map([], |row| row_mapper(row)).with_context(|| format!("querying {label}"))?;
    let mut acc = init;
    for row in rows {
        let v = row.with_context(|| format!("reading {label} row"))?;
        fold_fn(&mut acc, v);
    }
    drop(stmt);
    drop(conn);
    Ok(acc)
}

/// Single-row project query; `default` when the table is missing.
pub(super) fn query_project_row<T, F>(
    db: &Sqlite,
    spec: &QuerySpec<'_>,
    default: T,
    row_mapper: F,
) -> anyhow::Result<T>
where
    F: FnOnce(&rusqlite::Row<'_>) -> Result<T, rusqlite::Error>,
{
    use anyhow::Context;

    let label = spec.label;
    let conn = db.lock().with_context(|| format!("acquiring db lock for {label}"))?;

    if !table_exists(&conn, spec.table)? {
        return Ok(default);
    }

    conn.query_row(spec.sql, [], row_mapper)
        // Lazy `with_context`: the success path allocates nothing.
        .with_context(|| label.to_string())
}

/// Scalar aggregate query; `Ok(0)` if the table doesn't exist.
pub(super) fn query_project_scalar(
    db: &Sqlite,
    table: &str,
    sql: &str,
    label: &str,
) -> anyhow::Result<i64> {
    query_project_row(db, &QuerySpec { table, sql, label }, 0, |row| row.get(0))
}

/// `Ready` carries the lock and a `(?),...,(?)` placeholder clause.
pub(super) enum PerCrateSetup<'a> {
    Empty,
    NoTable,
    Ready(std::sync::MutexGuard<'a, rusqlite::Connection>, String),
}

/// Shared scaffolding: validate paths, lock db, check table exists, build VALUES CTE.
pub(super) fn prepare_per_crate<'a>(
    db: &'a Sqlite,
    table: &str,
    member_paths: &[&str],
    label: &str,
) -> anyhow::Result<PerCrateSetup<'a>> {
    use anyhow::Context;

    if member_paths.is_empty() {
        return Ok(PerCrateSetup::Empty);
    }

    for path in member_paths {
        validate_path_chars(path)?;
    }

    let conn = db.lock().with_context(|| format!("acquiring db lock for {label}"))?;

    if !table_exists(&conn, table)? {
        return Ok(PerCrateSetup::NoTable);
    }

    let n = member_paths.len();
    let mut placeholders = String::with_capacity(n.saturating_mul(5)); // "(?), " is 5 bytes
    for i in 0..n {
        if i > 0 {
            placeholders.push_str(", ");
        }
        placeholders.push_str("(?)");
    }

    Ok(PerCrateSetup::Ready(conn, placeholders))
}

/// `Done` is the early-return map; `Continue` hands back lock and placeholders.
pub(super) enum Resolved<'a, T> {
    Done(HashMap<String, T>),
    Continue(std::sync::MutexGuard<'a, rusqlite::Connection>, String),
}

/// `default_fn` zero-fills every member when the table is missing.
pub(super) fn resolve_per_crate<'a, T, F>(
    setup: PerCrateSetup<'a>,
    member_paths: &[&str],
    default_fn: F,
) -> Resolved<'a, T>
where
    F: Fn() -> T,
{
    match setup {
        PerCrateSetup::Empty => Resolved::Done(HashMap::new()),
        PerCrateSetup::NoTable => {
            Resolved::Done(member_paths.iter().map(|p| ((*p).to_string(), default_fn())).collect())
        }
        PerCrateSetup::Ready(conn, placeholders) => Resolved::Continue(conn, placeholders),
    }
}

pub(super) fn members_cte_prefix(placeholders: &str) -> String {
    format!("WITH members(path) AS (VALUES {placeholders})")
}

/// Execute a per-crate SQL with bound params and collect rows via a row-mapper.
pub(super) fn collect_per_crate_map<'p, T, F, I>(
    conn: &rusqlite::Connection,
    sql: &str,
    label: &str,
    params: I,
    row_mapper: F,
) -> anyhow::Result<HashMap<String, T>>
where
    F: Fn(&rusqlite::Row<'_>) -> Result<(String, T), rusqlite::Error>,
    I: IntoIterator<Item = &'p str>,
{
    use anyhow::Context;
    let mut stmt = conn.prepare(sql).with_context(|| format!("preparing {label}"))?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(params), |row| row_mapper(row))
        .with_context(|| format!("querying {label}"))?;
    let mut result = HashMap::new();
    for row in rows {
        let (path, val) = row.with_context(|| format!("reading {label} row"))?;
        // A duplicate key means a broken query shape; warn, later value wins.
        if result.insert(path.clone(), val).is_some() {
            tracing::warn!(
                label,
                path = %path,
                "duplicate row in per-crate query; later value overwrites earlier"
            );
        }
    }
    Ok(result)
}

/// Parameters for a per-crate i64 query; identifiers are newtyped so they are
/// validated once and cannot be swapped.
pub(super) struct PerCrateI64Query<'a> {
    pub db: &'a Sqlite,
    pub table: TableName,
    pub member_paths: &'a [&'a str],
    /// Interpolated SQL fragment; `&'static str` so no dynamic source can reach it.
    pub select_expr: &'static str,
    pub join_alias: ColumnAlias,
    pub join_column: ColumnName,
    pub label: &'a str,
}

/// Zeroed map if the table doesn't exist, empty map if no `member_paths`.
pub(super) fn query_per_crate_i64(
    q: &PerCrateI64Query<'_>,
) -> anyhow::Result<HashMap<String, i64>> {
    let setup = prepare_per_crate(q.db, q.table.as_str(), q.member_paths, q.label)?;
    let (conn, placeholders) = match resolve_per_crate(setup, q.member_paths, || 0_i64) {
        Resolved::Done(map) => return Ok(map),
        Resolved::Continue(conn, placeholders) => (conn, placeholders),
    };

    let (table, select_expr, join_alias, join_column, label) =
        (q.table.as_str(), q.select_expr, q.join_alias.as_str(), q.join_column.as_str(), q.label);

    let cte = members_cte_prefix(&placeholders);
    let owns = member_owns_file(&format!("{join_alias}.{join_column}"));
    let sql = format!(
        "{cte} \
         SELECT m.path, {select_expr} \
         FROM members m \
         LEFT JOIN {table} {join_alias} ON {owns} \
         GROUP BY m.path",
    );

    collect_per_crate_map(&conn, &sql, label, q.member_paths.iter().copied(), |row| {
        let path = row.get::<_, String>(0)?;
        let value = clamp_non_negative_i64(row.get::<_, i64>(1)?, label, &path);
        Ok((path, value))
    })
}

/// Join condition attributing `file_expr` to the member with the **longest**
/// matching prefix, so nested members do not double-count. The trailing '/'
/// keeps "crates/foo" off "crates/foobar". `file_expr` must never be input.
pub(super) fn member_owns_file(file_expr: &str) -> String {
    format!(
        "substr({file_expr}, 1, length(m.path || '/')) = m.path || '/' \
         AND NOT EXISTS (SELECT 1 FROM members inner_m \
             WHERE length(inner_m.path) > length(m.path) \
             AND substr({file_expr}, 1, length(inner_m.path || '/')) = inner_m.path || '/')"
    )
}

/// Per-crate aggregates cannot legitimately go negative; warn and clamp to 0.
pub(super) fn clamp_non_negative_i64(value: i64, label: &str, path: &str) -> i64 {
    if value < 0 {
        tracing::warn!(
            label,
            path,
            value,
            "per-crate i64 query returned negative value; coercing to 0"
        );
        0
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_col_select_with_no_prefix() {
        let sql = coverage_col_select(None);
        assert!(sql.contains("SUM(lines_count)"));
        assert!(sql.contains("SUM(lines_covered)"));
        assert!(!sql.contains(".lines_count"), "got: {sql}");
    }

    #[test]
    fn coverage_col_select_with_validated_alias() {
        const ALIAS: ColumnAlias = ColumnAlias::from_static("c");
        let sql = coverage_col_select(Some(&ALIAS));
        assert!(sql.contains("SUM(c.lines_count)"));
        assert!(sql.contains("SUM(c.lines_covered)"));
    }

    #[test]
    fn collect_per_crate_map_keeps_one_entry_for_duplicate_keys() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE t (path VARCHAR, val INT);
             INSERT INTO t VALUES ('a', 1), ('a', 2), ('b', 3);",
        )
        .unwrap();
        let res = collect_per_crate_map::<i64, _, _>(
            &conn,
            "SELECT path, val FROM t",
            "dup-test",
            std::iter::empty::<&str>(),
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .unwrap();
        assert_eq!(res.len(), 2, "duplicate-key collision must collapse to one entry per key");
        assert_eq!(res.get("a").copied(), Some(2));
    }

    #[test]
    fn clamp_non_negative_i64_clamps_negatives_to_zero() {
        assert_eq!(clamp_non_negative_i64(-1, "label", "path"), 0);
        assert_eq!(clamp_non_negative_i64(i64::MIN, "label", "path"), 0);
        assert_eq!(clamp_non_negative_i64(0, "label", "path"), 0);
        assert_eq!(clamp_non_negative_i64(42, "label", "path"), 42);
    }

    #[test]
    fn collect_per_crate_map_clamps_negative_value_to_zero() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE t (path VARCHAR, val INT);
             INSERT INTO t VALUES ('a', -123), ('b', 5);",
        )
        .unwrap();
        let res = collect_per_crate_map::<i64, _, _>(
            &conn,
            "SELECT path, val FROM t",
            "neg-test",
            std::iter::empty::<&str>(),
            |row| {
                let path = row.get::<_, String>(0)?;
                let value = clamp_non_negative_i64(row.get::<_, i64>(1)?, "neg-test", &path);
                Ok((path, value))
            },
        )
        .unwrap();
        assert_eq!(res.get("a").copied(), Some(0));
        assert_eq!(res.get("b").copied(), Some(5));
    }

    #[test]
    fn column_alias_rejects_non_identifier_prefix() {
        for bad in ["c.", "c; DROP TABLE coverage_files; --", "", "1c", "c d"] {
            assert!(!is_valid_identifier_const(bad), "{bad:?} must be rejected");
        }
    }

    #[test]
    #[should_panic(expected = "SQL identifier must match")]
    fn column_alias_from_static_panics_on_an_invalid_identifier() {
        let _ = ColumnAlias::from_static("c d");
    }
}
