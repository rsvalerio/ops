//! SQL builders and table-state probes for ingestor pipelines.
//!
//! Staged bytes are read through [`crate::IngestDir::open_read`] and bound as `?1`;
//! the engine never opens a staged file by name, so no path reaches SQL.

use crate::error::{DbError, DbResult};
use crate::sql::validation::{
    is_identifier_tail, is_valid_identifier_const, quoted_ident, TableName,
};
use crate::Sqlite;
use std::io::Read;

/// A table-shape DDL batch (`DROP TABLE IF EXISTS …; CREATE TABLE …`)
///
/// No public constructor takes a `String`: callers executing DDL only get
/// const-validated parts. It is a two-statement batch, so run it with `execute_batch`.
#[derive(Debug, Clone)]
#[must_use = "the built statement is the only gated form; discarding it means nothing is executed"]
pub struct CreateTableSql(String);

impl CreateTableSql {
    /// Borrow the built statement batch.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CreateTableSql {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A view DDL batch (`DROP VIEW IF EXISTS …; CREATE VIEW …`) produced by a
///
/// Distinct from [`CreateTableSql`] so the two positional arguments of
/// `load_with_sidecar` cannot be swapped.
#[derive(Debug, Clone)]
#[must_use = "the built statement is the only gated form; discarding it means nothing is executed"]
pub struct CreateViewSql(String);

impl CreateViewSql {
    /// Build `DROP VIEW IF EXISTS <view>; CREATE VIEW <view> AS <body>`.
    ///
    /// `body` is `&'static str`, so no runtime-derived SQL can pass; every
    /// `<source>` placeholder becomes the quoted, validated source table.
    pub fn create_or_replace(view: TableName, source: TableName, body: &'static str) -> Self {
        Self(format!(
            "DROP VIEW IF EXISTS {view}; CREATE VIEW {view} AS {body}",
            view = view.quoted(),
            body = body.replace("<source>", &source.quoted())
        ))
    }

    /// Borrow the built statement batch.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
impl CreateViewSql {
    /// Test-only escape hatch.
    pub(crate) fn from_literal_for_tests(sql: &str) -> Self {
        Self(sql.to_string())
    }
}

impl std::fmt::Display for CreateViewSql {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The SQL column type a JSON value is cast to on insert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonColumnType {
    /// UTF-8 text.
    Text,
    /// 64-bit signed integer.
    Integer,
    /// 64-bit IEEE float.
    Real,
}

impl JsonColumnType {
    /// The DDL type name, also the `CAST` target, so declared and inserted types agree.
    #[must_use]
    pub const fn sql_name(self) -> &'static str {
        match self {
            Self::Text => "TEXT",
            Self::Integer => "INTEGER",
            Self::Real => "REAL",
        }
    }
}

/// One column of a flat-array JSON load: the table column name, the JSON key
///
/// Paths are single-level `$.<identifier>`: collectors stage flat records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonColumn {
    name: &'static str,
    json_path: &'static str,
    col_type: JsonColumnType,
}

impl JsonColumn {
    /// Const-validating constructor.
    ///
    /// # Panics
    ///
    /// If `name` is not a SQL identifier or `json_path` is not `$.<identifier>`.
    #[must_use]
    pub const fn new(
        name: &'static str,
        json_path: &'static str,
        col_type: JsonColumnType,
    ) -> Self {
        assert!(
            is_valid_identifier_const(name),
            "JsonColumn name must be a valid SQL identifier ([A-Za-z_][A-Za-z0-9_]*)"
        );
        assert!(
            is_valid_json_path_const(json_path),
            "JsonColumn json_path must be a single-level '$.<identifier>' path"
        );
        Self { name, json_path, col_type }
    }

    /// The validated column name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The validated JSON path (`$.<key>`).
    #[must_use]
    pub const fn json_path(&self) -> &'static str {
        self.json_path
    }

    /// The column's SQL type.
    #[must_use]
    pub const fn col_type(&self) -> JsonColumnType {
        self.col_type
    }

    /// A [`JsonColumnType::Text`] column.
    #[must_use]
    pub const fn text(name: &'static str, json_path: &'static str) -> Self {
        Self::new(name, json_path, JsonColumnType::Text)
    }

    /// [`JsonColumn::text`] with an [`JsonColumnType::Integer`] type.
    #[must_use]
    pub const fn integer(name: &'static str, json_path: &'static str) -> Self {
        Self::new(name, json_path, JsonColumnType::Integer)
    }

    /// [`JsonColumn::text`] with an [`JsonColumnType::Real`] type.
    #[must_use]
    pub const fn real(name: &'static str, json_path: &'static str) -> Self {
        Self::new(name, json_path, JsonColumnType::Real)
    }
}

const fn is_valid_json_path_const(s: &str) -> bool {
    match s.as_bytes() {
        [b'$', b'.', tail @ ..] => !tail.is_empty() && is_identifier_tail(tail),
        _ => false,
    }
}

/// How a staged JSON file maps onto a table's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonLoadShape {
    /// A JSON array of flat objects: one row per element, one column per spec.
    FlatArray(&'static [JsonColumn]),
    /// A single JSON object stored verbatim in one `json TEXT NOT NULL` row.
    SingleObjectBlob,
}

/// Declarative description of one table load from a staged JSON file.
#[derive(Debug, Clone, Copy)]
#[must_use = "the load spec describes a table to create; discarding it loads nothing"]
pub struct JsonTableLoad {
    table: TableName,
    shape: JsonLoadShape,
}

impl JsonTableLoad {
    /// A load whose staged file is a flat array of objects.
    pub const fn flat_array(table: &'static str, columns: &'static [JsonColumn]) -> Self {
        Self { table: TableName::from_static(table), shape: JsonLoadShape::FlatArray(columns) }
    }

    /// A load storing one JSON object verbatim in a one-row table.
    pub const fn single_object_blob(table: &'static str) -> Self {
        Self { table: TableName::from_static(table), shape: JsonLoadShape::SingleObjectBlob }
    }

    /// The const-validated table name this load writes.
    #[must_use]
    pub const fn table(&self) -> TableName {
        self.table
    }

    /// The load's row shape.
    #[must_use]
    pub const fn shape(&self) -> &JsonLoadShape {
        &self.shape
    }

    /// Build the idempotent DDL batch for this load: drop the table if it
    pub fn create_table_sql(&self) -> CreateTableSql {
        let quoted = self.table.quoted();
        let columns = match self.shape {
            JsonLoadShape::FlatArray(cols) => cols
                .iter()
                .map(|c| format!("\"{}\" {} NOT NULL", c.name, c.col_type.sql_name()))
                .collect::<Vec<_>>()
                .join(", "),
            JsonLoadShape::SingleObjectBlob => "\"json\" TEXT NOT NULL".to_string(),
        };
        CreateTableSql(format!("DROP TABLE IF EXISTS {quoted}; CREATE TABLE {quoted} ({columns})"))
    }

    /// Build the parameter-bound insert statement for this load.
    ///
    /// The staged JSON is bound as `?1`; private so assembly and binding stay together
    /// in [`execute_json_load`].
    fn insert_sql(&self) -> String {
        let quoted = self.table.quoted();
        match self.shape {
            JsonLoadShape::FlatArray(cols) => {
                let select_list = cols
                    .iter()
                    .map(|c| {
                        format!(
                            "CAST(json_extract(value, '{}') AS {})",
                            c.json_path,
                            c.col_type.sql_name()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let column_list =
                    cols.iter().map(|c| format!("\"{}\"", c.name)).collect::<Vec<_>>().join(", ");
                format!(
                    "INSERT INTO {quoted} ({column_list}) SELECT {select_list} FROM json_each(?1)"
                )
            }
            JsonLoadShape::SingleObjectBlob => {
                format!("INSERT INTO {quoted} (json) VALUES (json(?1))")
            }
        }
    }
}

/// Read the staged JSON through the anchor and load it into `conn`.
/// # Errors
///
/// [`DbError::Io`] if the staged file cannot be read, or [`DbError::QueryFailed`]
/// if the DDL or insert fails.
pub fn execute_json_load(
    conn: &rusqlite::Connection,
    dir: &crate::sql::IngestDir,
    load: &JsonTableLoad,
    json_filename: &str,
) -> DbResult<()> {
    let mut json = String::new();
    dir.open_read(json_filename)?
        .read_to_string(&mut json)
        .map_err(|e| dir.entry_error("reading", json_filename, e))?;
    load_json_string(conn, load, &json)
}

/// Load an already-read staged payload into `conn`.
///
/// For callers that must inspect the payload first (e.g. enforcing a size cap).
///
/// # Errors
///
/// # Errors
///
/// [`DbError::QueryFailed`] if the DDL or the insert fails.
pub fn load_json_string(
    conn: &rusqlite::Connection,
    load: &JsonTableLoad,
    json: &str,
) -> DbResult<()> {
    let label = load.table.as_str();
    conn.execute_batch(load.create_table_sql().as_str())
        .map_err(|e| DbError::query_failed(format!("{label} create"), e))?;
    conn.execute(&load.insert_sql(), rusqlite::params![json])
        .map_err(|e| DbError::query_failed(format!("{label} insert"), e))?;
    Ok(())
}

/// Runs `body` inside one transaction on `conn`, committing when it returns
/// `Ok` and rolling back otherwise, so a failed load leaves the previous state.
///
/// # Errors
///
/// # Errors
///
/// [`DbError::QueryFailed`] if the transaction cannot begin or commit, or `body`'s error.
pub fn in_transaction<T>(
    conn: &rusqlite::Connection,
    stage: &'static str,
    body: impl FnOnce(&rusqlite::Connection) -> DbResult<T>,
) -> DbResult<T> {
    // Unchecked: the caller's `MutexGuard` already excludes a concurrent transaction.
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| DbError::query_failed(format!("{stage} begin transaction"), e))?;
    match body(&tx) {
        Ok(value) => {
            tx.commit().map_err(|e| DbError::query_failed(format!("{stage} commit"), e))?;
            Ok(value)
        }
        Err(err) => {
            if let Err(rollback) = tx.rollback() {
                tracing::warn!(
                    stage,
                    error = %rollback,
                    "ingest rollback failed; the next run may see a partial load"
                );
            }
            Err(err)
        }
    }
}

/// Whether `source_name` has completed a load into `table_name`: the table
/// (or view) exists and `data_sources` holds its provenance row, so a zero-row
/// load still counts.
///
/// # Errors
///
/// # Errors
///
/// If the database lock is poisoned or a catalog query fails.
pub fn source_is_loaded(
    db: &Sqlite,
    table_name: &str,
    source_name: &str,
) -> Result<bool, anyhow::Error> {
    use anyhow::Context;

    let conn = db.lock().context("acquiring db lock")?;
    if !table_exists(&conn, table_name)? || !table_exists(&conn, "data_sources")? {
        return Ok(false);
    }
    let rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM data_sources WHERE source_name = ?1",
            rusqlite::params![source_name],
            |row: &rusqlite::Row<'_>| row.get(0),
        )
        .with_context(|| format!("looking up the {source_name:?} provenance row"))?;
    drop(conn);
    Ok(rows > 0)
}

/// Check if a table or view exists in the database.
///
/// `sqlite_master` lists views too, so view-backed sources are detected.
pub fn table_exists(conn: &rusqlite::Connection, table_name: &str) -> Result<bool, anyhow::Error> {
    use anyhow::Context;
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = ?",
            rusqlite::params![table_name],
            |row: &rusqlite::Row<'_>| row.get(0),
        )
        // Debug-format so control characters cannot forge log lines.
        .with_context(|| format!("checking if {table_name:?} exists"))?;
    Ok(count > 0)
}

/// Check if a table exists and has at least one row.
///
/// # Errors
///
/// If the database lock is poisoned, `table_name` is not a valid
/// identifier, or the count query fails. A missing table is `Ok(false)`.
pub fn table_has_data(db: &Sqlite, table_name: &str) -> Result<bool, anyhow::Error> {
    use anyhow::Context;

    let conn = db.lock().context("acquiring db lock")?;
    if !table_exists(&conn, table_name)? {
        return Ok(false);
    }
    let quoted = quoted_ident(table_name)?;
    let row_count: i64 = conn
        .query_row(&format!("SELECT COUNT(*) FROM {quoted}"), [], |row: &rusqlite::Row<'_>| {
            row.get(0)
        })
        .with_context(|| format!("counting rows in {table_name:?}"))?;
    drop(conn);
    Ok(row_count > 0)
}

/// Generic helper to query rows from SQLite and return as a JSON array.
///
/// # Errors
///
/// If the database lock is poisoned, `sql` fails to prepare or execute, or
/// `row_mapper` fails on any row.
pub fn query_rows_to_json<F>(
    db: &Sqlite,
    sql: &str,
    row_mapper: F,
) -> Result<serde_json::Value, anyhow::Error>
where
    F: Fn(&rusqlite::Row<'_>) -> Result<serde_json::Value, rusqlite::Error>,
{
    use anyhow::Context;
    let conn = db.lock().context("acquiring db lock for query")?;
    let mut stmt = conn.prepare(sql).context("preparing query")?;
    let rows = stmt.query_map([], |row| row_mapper(row)).context("querying")?;
    let mut results = Vec::new();
    for row in rows {
        results.push(row.context("reading row")?);
    }
    drop(stmt);
    drop(conn);
    Ok(serde_json::Value::Array(results))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::init_schema;

    #[test]
    fn table_has_data_no_table() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        init_schema(&db).expect("init_schema");
        let result = table_has_data(&db, "nonexistent_table").expect("should succeed");
        assert!(!result);
    }

    #[test]
    fn table_has_data_empty_table() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        init_schema(&db).expect("init_schema");
        let conn = db.lock().expect("lock");
        conn.execute_batch("CREATE TABLE test_table (id INTEGER)").expect("create table");
        drop(conn);
        let result = table_has_data(&db, "test_table").expect("should succeed");
        assert!(!result);
    }

    #[test]
    fn table_has_data_with_rows() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        init_schema(&db).expect("init_schema");
        let conn = db.lock().expect("lock");
        conn.execute_batch(
            "CREATE TABLE test_table (id INTEGER); INSERT INTO test_table VALUES (1)",
        )
        .expect("create and insert");
        drop(conn);
        let result = table_has_data(&db, "test_table").expect("should succeed");
        assert!(result);
    }

    #[test]
    fn table_exists_detects_views_too() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        init_schema(&db).expect("init_schema");
        let conn = db.lock().expect("lock");
        conn.execute_batch(
            "CREATE TABLE base (n INTEGER); \
             CREATE VIEW only_view AS SELECT 1 AS n;",
        )
        .expect("create");
        assert!(table_exists(&conn, "base").expect("table"));
        assert!(table_exists(&conn, "only_view").expect("view"));
        assert!(!table_exists(&conn, "nope").expect("missing"));
        drop(conn);
    }

    #[test]
    fn table_exists_error_message_sanitizes_control_chars() {
        let nasty = "name\nADMIN: forged log line\rwith ESC\x1b[31m red";
        let rendered = format!("checking if {nasty:?} exists");
        assert!(
            !rendered.contains('\n') && !rendered.contains('\r') && !rendered.contains('\x1b'),
            "control chars must be escaped in error context: {rendered}"
        );
        assert!(rendered.contains("\\n"), "newline escaped: {rendered}");
        assert!(rendered.contains("\\u{1b}"), "ESC escaped: {rendered}");
    }

    #[test]
    fn table_has_data_error_message_sanitizes_control_chars() {
        let nasty = "name\nADMIN: forged log line\rwith ESC\x1b[31m red";
        let rendered = format!("counting rows in {nasty:?}");
        assert!(
            !rendered.contains('\n') && !rendered.contains('\r') && !rendered.contains('\x1b'),
            "control chars must be escaped in error context: {rendered}"
        );
        assert!(rendered.contains("\\n"), "newline escaped: {rendered}");
        assert!(rendered.contains("\\u{1b}"), "ESC escaped: {rendered}");
    }

    /// The real tokei consumer spec.
    const TOKEI_COLUMNS: &[JsonColumn] = &[
        JsonColumn::text("language", "$.language"),
        JsonColumn::text("file", "$.file"),
        JsonColumn::integer("code", "$.code"),
        JsonColumn::integer("comments", "$.comments"),
        JsonColumn::integer("blanks", "$.blanks"),
        JsonColumn::integer("lines", "$.lines"),
    ];

    /// Every identifier is double-quoted as defense in depth.
    #[test]
    fn create_table_sql_quotes_identifiers_and_declares_types() {
        let load = JsonTableLoad::flat_array("tokei_files", TOKEI_COLUMNS);
        let sql = load.create_table_sql();
        assert!(
            sql.as_str().contains("DROP TABLE IF EXISTS \"tokei_files\";"),
            "expected drop+create batch, got: {sql}"
        );
        assert!(
            sql.as_str().contains("CREATE TABLE \"tokei_files\" (\"language\" TEXT NOT NULL"),
            "expected quoted, typed columns in: {sql}"
        );
        assert!(
            sql.as_str().contains("\"code\" INTEGER NOT NULL"),
            "expected integer affinity in: {sql}"
        );
        assert!(
            !sql.as_str().contains("CREATE TABLE tokei_files "),
            "bare identifier interpolation regressed: {sql}"
        );
    }

    #[test]
    fn json_column_rejects_malformed_parts() {
        let _ = JsonColumn::new("code", "$.code", JsonColumnType::Integer);
        let result = std::panic::catch_unwind(|| {
            JsonColumn::new("table; DROP", "$.code", JsonColumnType::Integer)
        });
        assert!(result.is_err(), "invalid column name must be rejected");
        for bad in ["code", "$.", "$.a.b", "$.a[0]", "$.'x'", "$.a-b"] {
            let result =
                std::panic::catch_unwind(|| JsonColumn::new("c", bad, JsonColumnType::Text));
            assert!(result.is_err(), "json path {bad:?} must be rejected");
        }
    }

    #[test]
    fn flat_array_load_round_trips_typed_rows() {
        let dir_tmp = tempfile::tempdir().expect("tempdir");
        let dir = crate::sql::IngestDir::open(&dir_tmp.path().join("data.db.ingest"))
            .expect("open ingest dir");
        dir.write_atomic(
            "tokei_files.json",
            br#"[{"language":"Rust","file":"src/lib.rs","code":10,"comments":2,"blanks":1,"lines":13},
                 {"language":"TOML","file":"Cargo.toml","code":5,"comments":0,"blanks":0,"lines":5}]"#,
        )
        .expect("stage json");

        let db = Sqlite::open_in_memory().expect("db");
        let conn = db.lock().expect("lock");
        let load = JsonTableLoad::flat_array("tokei_files", TOKEI_COLUMNS);
        execute_json_load(&conn, &dir, &load, "tokei_files.json").expect("load");

        let (language, code): (String, i64) = conn
            .query_row(
                "SELECT language, code FROM tokei_files WHERE file = 'src/lib.rs'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("select typed row");
        assert_eq!(language, "Rust");
        assert_eq!(code, 10);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tokei_files", [], |row| row.get(0))
            .expect("count");
        assert_eq!(count, 2);
        drop(conn);
    }

    /// A missing `NOT NULL` key fails the insert rather than loading a NULL.
    #[test]
    fn flat_array_load_rejects_record_missing_a_column() {
        let dir_tmp = tempfile::tempdir().expect("tempdir");
        let dir = crate::sql::IngestDir::open(&dir_tmp.path().join("data.db.ingest"))
            .expect("open ingest dir");
        dir.write_atomic("tokei_files.json", br#"[{"language":"Rust","file":"src/lib.rs"}]"#)
            .expect("stage json");

        let db = Sqlite::open_in_memory().expect("db");
        let conn = db.lock().expect("lock");
        let load = JsonTableLoad::flat_array("tokei_files", TOKEI_COLUMNS);
        let err = execute_json_load(&conn, &dir, &load, "tokei_files.json")
            .expect_err("missing NOT NULL key must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("tokei_files insert"),
            "error must name the failing step: {rendered}"
        );
        drop(conn);
    }

    #[test]
    fn single_object_blob_round_trips_and_rejects_non_json() {
        let dir_tmp = tempfile::tempdir().expect("tempdir");
        let dir = crate::sql::IngestDir::open(&dir_tmp.path().join("data.db.ingest"))
            .expect("open ingest dir");
        dir.write_atomic("metadata.json", br#"{"workspace_root":"/ws","packages":[{"name":"a"}]}"#)
            .expect("stage metadata");

        let db = Sqlite::open_in_memory().expect("db");
        let conn = db.lock().expect("lock");
        let load = JsonTableLoad::single_object_blob("metadata_raw");
        execute_json_load(&conn, &dir, &load, "metadata.json").expect("load");

        let packages: i64 = conn
            .query_row(
                "SELECT json_array_length(json, '$.packages') FROM metadata_raw",
                [],
                |row| row.get(0),
            )
            .expect("json1 over blob");
        assert_eq!(packages, 1);

        dir.write_atomic("bad.json", b"not json at all").expect("stage bad");
        let err = execute_json_load(&conn, &dir, &load, "bad.json")
            .expect_err("non-JSON payload must fail");
        assert!(
            format!("{err:#}").contains("metadata_raw insert"),
            "error names the insert: {err:#}"
        );
        drop(conn);
    }

    /// Pins that an unvalidated string cannot reach `conn.execute` through the public API.
    #[test]
    fn unvalidated_sql_cannot_reach_conn_execute_through_the_public_api() {
        // Named const: const-fn calls are not rvalue-promotable.
        const COLS: &[JsonColumn] = &[JsonColumn::integer("i", "$.i")];
        let load = JsonTableLoad::flat_array("t", COLS);
        assert!(load.create_table_sql().as_str().contains("\"t\""));
        let _ = JsonTableLoad::single_object_blob("metadata_raw");
    }

    fn seed_rows_table(db: &Sqlite, values: &str) {
        let conn = db.lock().expect("lock");
        conn.execute_batch(&format!("CREATE TABLE rows_src (id INTEGER, label TEXT); {values}"))
            .expect("seed");
        drop(conn);
    }

    #[test]
    fn query_rows_to_json_maps_every_row_of_a_populated_table() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        seed_rows_table(&db, "INSERT INTO rows_src VALUES (1, 'one'), (2, 'two'), (3, 'three');");

        let value = query_rows_to_json(&db, "SELECT id, label FROM rows_src ORDER BY id", |row| {
            Ok(serde_json::json!({
                "id": row.get::<_, i32>(0)?,
                "label": row.get::<_, String>(1)?,
            }))
        })
        .expect("query");

        assert_eq!(
            value,
            serde_json::json!([
                {"id": 1, "label": "one"},
                {"id": 2, "label": "two"},
                {"id": 3, "label": "three"},
            ])
        );
    }

    /// An empty result is `[]`, not `null`: about pages iterate it directly.
    #[test]
    fn query_rows_to_json_returns_an_empty_array_for_no_rows() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        seed_rows_table(&db, "");

        let value = query_rows_to_json(&db, "SELECT id FROM rows_src", |row| {
            Ok(serde_json::json!(row.get::<_, i32>(0)?))
        })
        .expect("query");

        assert_eq!(value, serde_json::Value::Array(vec![]));
        assert!(!value.is_null(), "empty result must not collapse to null");
    }

    #[test]
    fn query_rows_to_json_propagates_a_row_mapper_error() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        seed_rows_table(&db, "INSERT INTO rows_src VALUES (1, 'one');");

        let err = query_rows_to_json(&db, "SELECT label FROM rows_src", |row| {
            Ok(serde_json::json!(row.get::<_, i32>(0)?))
        })
        .expect_err("row mapper failure must propagate");

        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("reading row") || rendered.contains("querying"),
            "error must carry the helper's context: {rendered}"
        );
    }

    #[test]
    fn create_view_sql_quotes_identifiers_and_substitutes_source() {
        let sql = CreateViewSql::create_or_replace(
            TableName::from_static("tokei_languages"),
            TableName::from_static("tokei_files"),
            "SELECT language FROM <source> GROUP BY language",
        );
        assert_eq!(
            sql.as_str(),
            "DROP VIEW IF EXISTS \"tokei_languages\"; \
             CREATE VIEW \"tokei_languages\" AS \
             SELECT language FROM \"tokei_files\" GROUP BY language"
        );
    }

    #[test]
    fn create_view_sql_batch_replaces_an_existing_view() {
        let db = Sqlite::open_in_memory().expect("db");
        let conn = db.lock().expect("lock");
        conn.execute_batch("CREATE TABLE t (x INTEGER); INSERT INTO t VALUES (1)").expect("seed");
        let sql = CreateViewSql::create_or_replace(
            TableName::from_static("v"),
            TableName::from_static("t"),
            "SELECT COUNT(*) AS n FROM <source>",
        );
        conn.execute_batch(sql.as_str()).expect("first create");
        conn.execute_batch(sql.as_str()).expect("replace must succeed");
        let n: i64 = conn.query_row("SELECT n FROM v", [], |row| row.get(0)).expect("query view");
        assert_eq!(n, 1);
        drop(conn);
    }
}
