//! Dependency count and per-crate dependency queries.

use crate::Sqlite;
use std::collections::HashMap;

use super::helpers::{query_project_scalar, query_rows_fold, QuerySpec};

/// Query total normal-dependency count from `crate_dependencies`.
///
/// Normal deps only, to match the "Dependencies" identity-card label.
///
/// # Errors
///
/// If the database lock is poisoned, or the query or row decode fails. A
/// missing `crate_dependencies` table is not an error.
pub fn query_dependency_count(db: &Sqlite) -> anyhow::Result<usize> {
    let count = query_project_scalar(
        db,
        "crate_dependencies",
        "SELECT COUNT(DISTINCT dependency_name) FROM crate_dependencies \
         WHERE dependency_kind = 'normal'",
        "query_dependency_count",
    )?;
    Ok(coerce_count_to_usize(count))
}

/// Converts a `COUNT` scalar to `usize`, warning on an (impossible) negative
/// so a schema bug does not pass as "no data".
fn coerce_count_to_usize(count: i64) -> usize {
    match usize::try_from(count) {
        Ok(n) => n,
        Err(e) => {
            tracing::warn!(
                count,
                error = %e,
                "query_dependency_count: negative scalar from COUNT; coercing to 0"
            );
            0
        }
    }
}

/// Query per-crate external dependencies (name + `version_req`) from `crate_dependencies` view.
///
/// Empty map if the view doesn't exist.
///
/// # Errors
///
/// If the database lock is poisoned, or the query or row decode fails. A
/// missing `crate_dependencies` table is not an error.
pub fn query_crate_deps(db: &Sqlite) -> anyhow::Result<HashMap<String, Vec<(String, String)>>> {
    query_rows_fold(
        db,
        &QuerySpec {
            table: "crate_dependencies",
            sql: "SELECT crate_name, dependency_name, version_req \
                  FROM crate_dependencies \
                  WHERE dependency_kind = 'normal' \
                  ORDER BY crate_name, dependency_name",
            label: "query_crate_deps",
        },
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?)),
        HashMap::new(),
        |map, (crate_name, dep_name, version_req)| {
            map.entry(crate_name).or_default().push((dep_name, version_req));
        },
    )
}

/// Query per-crate external dependency counts from `crate_dependencies` view.
///
/// Keyed by `crate_manifest_path`, not `crate_name`, so members sharing a
/// package name do not collapse. Empty map if the view doesn't exist.
///
/// # Errors
///
/// If the database lock is poisoned, or the query or row decode fails. A
/// missing `crate_dependencies` table is not an error.
pub fn query_crate_dep_counts(db: &Sqlite) -> anyhow::Result<HashMap<String, i64>> {
    let rows = query_rows_fold(
        db,
        &QuerySpec {
            table: "crate_dependencies",
            sql: "SELECT crate_manifest_path, crate_name, COUNT(*) AS dep_count \
                  FROM crate_dependencies \
                  WHERE dependency_kind = 'normal' \
                  GROUP BY crate_manifest_path, crate_name",
            label: "query_crate_dep_counts",
        },
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?)),
        Vec::<(String, String, i64)>::new(),
        |acc, (manifest_path, name, count)| {
            acc.push((manifest_path, name, count));
        },
    )?;

    let mut name_seen: HashMap<&str, usize> = HashMap::new();
    for (_, name, _) in &rows {
        let seen = name_seen.entry(name.as_str()).or_default();
        *seen = seen.saturating_add(1);
    }
    for (name, count) in name_seen.iter().filter(|(_, c)| **c > 1) {
        tracing::debug!(
            crate_name = name,
            occurrences = count,
            "crate_name maps to multiple manifest_paths; dep_counts are keyed by crate_manifest_path"
        );
    }

    let mut map = HashMap::with_capacity(rows.len());
    for (manifest_path, _, count) in rows {
        map.insert(manifest_path, count);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::coerce_count_to_usize;

    #[test]
    fn negative_count_coerces_to_zero() {
        assert_eq!(coerce_count_to_usize(-1), 0);
        assert_eq!(coerce_count_to_usize(i64::MIN), 0);
    }

    #[test]
    fn non_negative_count_round_trips() {
        assert_eq!(coerce_count_to_usize(0), 0);
        assert_eq!(coerce_count_to_usize(42), 42);
    }
}
