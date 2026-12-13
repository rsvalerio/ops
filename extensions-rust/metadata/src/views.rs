//! SQL utilities for cargo metadata.

use ops_sqlite::sql::{CreateViewSql, JsonTableLoad, TableName};

/// Load spec for `metadata.json`: the whole `cargo metadata` document stored
/// verbatim as a single JSON blob row in `metadata_raw`, bound as `?1`.
pub const METADATA_RAW_LOAD: JsonTableLoad = JsonTableLoad::single_object_blob("metadata_raw");

/// The `crate_dependencies` view: one row per dependency declaration of each
/// workspace member.
///
/// Path dependencies (`source` NULL) are kept: filtering them would undercount
/// workspace-internal coupling. `target` (NULL for all targets) keeps
/// cfg-conditional declarations of the same dep distinct. `crate_manifest_path`
/// is the unique per-crate key, since `pkg.name` can collide; it is last, after
/// the columns positional consumers read.
#[must_use = "the view statement is the only gated form; discarding it means nothing is executed"]
pub fn crate_dependencies_view_sql() -> CreateViewSql {
    CreateViewSql::create_or_replace(
        TableName::from_static("crate_dependencies"),
        TableName::from_static("metadata_raw"),
        "WITH pkgs AS (SELECT p.value AS pkg FROM <source> m, json_each(m.json,'$.packages') p), \
     ws AS (SELECT w.value AS member_id FROM <source> m, json_each(m.json,'$.workspace_members') w), \
     member_deps AS ( \
         SELECT json_extract(pkg,'$.name') AS crate_name, \
                json_extract(pkg,'$.manifest_path') AS crate_manifest_path, \
                d.value AS dep \
         FROM pkgs, json_each(pkgs.pkg,'$.dependencies') d \
         WHERE json_extract(pkg,'$.id') IN (SELECT member_id FROM ws) \
     ) \
     SELECT crate_name, json_extract(dep,'$.name') AS dependency_name, \
            json_extract(dep,'$.req') AS version_req, \
            COALESCE(json_extract(dep,'$.kind'),'normal') AS dependency_kind, \
            COALESCE(json_extract(dep,'$.optional'),0) AS is_optional, \
            NULLIF(json_extract(dep,'$.target'),'') AS target, \
            crate_manifest_path \
     FROM member_deps \
     ORDER BY crate_name, dependency_kind, dependency_name, target",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_dependencies_view_sql_contains_expected_clauses() {
        let sql = crate_dependencies_view_sql().to_string();
        // SQLite has no CREATE OR REPLACE: the batch drops first.
        assert!(sql.contains("DROP VIEW IF EXISTS \"crate_dependencies\""));
        assert!(sql.contains("CREATE VIEW \"crate_dependencies\""));
        assert!(sql.contains("json_each(m.json,'$.packages')"));
        assert!(sql.contains("workspace_members"));
        assert!(!sql.contains("dep.source IS NOT NULL"));
        assert!(sql.contains("dependency_kind"));
        // Target-conditional duplicates must not collapse into identical tuples.
        assert!(sql.contains("dep,'$.target'"));
        assert!(sql.contains("AS target"));
    }

    #[test]
    fn metadata_raw_load_declares_single_json_blob() {
        let sql = METADATA_RAW_LOAD.create_table_sql().to_string();
        assert!(
            sql.contains("DROP TABLE IF EXISTS \"metadata_raw\";"),
            "expected drop+create batch: {sql}"
        );
        assert!(
            sql.contains("CREATE TABLE \"metadata_raw\" (\"json\" TEXT NOT NULL)"),
            "expected single JSON blob column: {sql}"
        );
    }
}
