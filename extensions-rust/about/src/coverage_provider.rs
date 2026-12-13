//! Rust `project_coverage` data provider.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use ops_about::lru::BoundedLruCache;
use ops_core::project_identity::{CoverageStats, ProjectCoverage, UnitCoverage};
use ops_extension::{Context, DataProvider, DataProviderError};
use ops_sqlite::sql::{query_crate_coverage, query_or_warn, query_project_coverage, CrateCoverage};
use ops_sqlite::Sqlite;

use crate::manifest::{load_workspace_manifest, log_manifest_load_failure};
use crate::units::resolve_crate_display_name;

pub const PROVIDER_NAME: &str = "project_coverage";

/// Per-process memoization slot for `query_project_coverage`, shared by the
/// coverage and identity-metrics providers so one `ops about` runs one query and
/// logs at most one schema-drift warn (a failed query memoizes `None`).
///
/// Keyed by `Sqlite::id()`, never reused, so a re-allocated `Sqlite` cannot see
/// another instance's value. No invalidation within a handle's life: a caller
/// that re-ingests must open a fresh `Sqlite` to see new figures.
type CoverageSlot = Arc<OnceLock<Option<CrateCoverage>>>;

/// Soft cap: one `ops about` touches one `Sqlite`; the headroom lets a host
/// interleaving a few projects still hit the cache.
const MAX_COVERAGE_CACHE_ENTRIES: usize = 16;

/// Bounded LRU map backing [`cached_query_project_coverage`].
struct ProjectCoverageCache {
    cache: BoundedLruCache<u64, CoverageSlot>,
}

impl ProjectCoverageCache {
    fn new() -> Self {
        Self { cache: BoundedLruCache::new(MAX_COVERAGE_CACHE_ENTRIES) }
    }

    /// Return the slot for `key`, evicting the LRU entry at the cap. In-flight
    /// (uninitialized) slots are pinned so their caller's result is not dropped and
    /// the query re-run; the cache may transiently exceed its cap.
    fn slot_for(&mut self, key: u64) -> CoverageSlot {
        if let Some(slot) = self.cache.touch(&key) {
            return Arc::clone(slot);
        }
        let slot: CoverageSlot = Arc::new(OnceLock::new());
        self.cache.insert_filtered(key, Arc::clone(&slot), |slot| slot.get().is_some());
        slot
    }
}

fn project_coverage_cache() -> &'static Mutex<ProjectCoverageCache> {
    static CACHE: OnceLock<Mutex<ProjectCoverageCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(ProjectCoverageCache::new()))
}

/// Run `query_project_coverage` at most once per `Sqlite` per process.
///
/// The query runs outside the outer mutex; the per-slot `OnceLock` is what
/// guarantees one query and one warn when threads race.
pub fn cached_query_project_coverage(db: &Sqlite) -> Option<CrateCoverage> {
    let slot: CoverageSlot = {
        // Poison propagates via the shared `ops_core::sync` policy.
        let mut guard = ops_core::sync::lock(project_coverage_cache(), "project coverage cache");
        guard.slot_for(db.id())
    };

    slot.get_or_init(|| {
        query_or_warn("query_project_coverage", "reporting empty coverage", None, || {
            query_project_coverage(db).map(Some)
        })
    })
    .clone()
}

pub struct RustCoverageProvider;

impl DataProvider for RustCoverageProvider {
    fn name(&self) -> &'static str {
        PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let manifest = match load_workspace_manifest(ctx) {
            Ok(m) => Some(m),
            Err(e) => {
                log_manifest_load_failure(&e);
                None
            }
        };

        let Some(db) = ops_sqlite::get_db(ctx) else {
            return Ok(serde_json::to_value(ProjectCoverage::default())?);
        };

        // On query failure return a default `ProjectCoverage` rather than partial data.
        let Some(p) = cached_query_project_coverage(db) else {
            return Ok(serde_json::to_value(ProjectCoverage::default())?);
        };
        let total = CoverageStats::new(p.lines_percent, p.lines_covered, p.lines_count);

        let units = match manifest.as_ref() {
            // `resolved_members()` is the post-glob-expansion list.
            Some(manifest) if !manifest.resolved_members().is_empty() => {
                // Key on the resolved workspace root, not the cwd, so running from a member
                // crate still fills the per-crate table.
                let root = manifest.workspace_root();
                // A lossy U+FFFD key could match an unrelated workspace's coverage rows.
                let Some(root_str) = root.to_str() else {
                    tracing::warn!(
                        workspace_root = ?root.display(),
                        "non-UTF-8 workspace root; skipping per-crate coverage to avoid lossy SQL key collapse"
                    );
                    return Ok(serde_json::to_value(ProjectCoverage::new(total, Vec::new()))?);
                };
                per_crate_units(db, manifest.resolved_members(), root, root_str)
            }
            _ => Vec::new(),
        };

        let coverage = ProjectCoverage::new(total, units);
        serde_json::to_value(&coverage).map_err(DataProviderError::from)
    }
}

/// Query per-crate coverage and pair each covered member with its display name.
fn per_crate_units(
    db: &Sqlite,
    members: &[String],
    workspace_root: &std::path::Path,
    workspace_root_str: &str,
) -> Vec<UnitCoverage> {
    let member_strs: Vec<&str> = members.iter().map(String::as_str).collect();
    let per_crate = query_or_warn(
        "query_crate_coverage",
        "per-crate coverage will be blank",
        HashMap::<String, CrateCoverage>::new(),
        || query_crate_coverage(db, &member_strs, workspace_root_str),
    );
    // Resolve display names once so each member's Cargo.toml is read at most once.
    let mut display_names: HashMap<&str, String> = HashMap::with_capacity(per_crate.len());
    for member in members {
        if per_crate.contains_key(member.as_str()) {
            display_names
                .insert(member.as_str(), resolve_crate_display_name(member, workspace_root));
        }
    }
    members
        .iter()
        .filter_map(|member| {
            let cov = per_crate.get(member)?;
            // `query_crate_coverage` zero-fills members with no rows, so omit them rather
            // than claim a measured 0%; covered members always have `lines_count > 0`.
            if cov.lines_count == 0 {
                return None;
            }
            let unit_name = display_names.remove(member.as_str())?;
            Some(UnitCoverage::new(
                unit_name,
                member.clone(),
                CoverageStats::new(cov.lines_percent, cov.lines_covered, cov.lines_count),
            ))
        })
        .collect()
}

#[cfg(test)]
mod cache_tests {
    use super::{
        cached_query_project_coverage, project_coverage_cache, ProjectCoverageCache,
        MAX_COVERAGE_CACHE_ENTRIES,
    };
    use ops_about::lru::VICTIM_QUEUE_SLACK;
    use ops_core::test_utils::{capture_tracing, pin_global_dispatcher, TracingBuf};
    use ops_sqlite::Sqlite;
    use std::sync::Arc;

    fn cache_len() -> usize {
        ops_core::sync::lock(project_coverage_cache(), "project coverage cache").cache.len()
    }

    fn contains(key: u64) -> bool {
        ops_core::sync::lock(project_coverage_cache(), "project coverage cache")
            .cache
            .contains_key(&key)
    }

    /// The query and its warn fire once across both providers' call sites.
    #[test]
    #[serial_test::serial(project_coverage_cache)]
    fn project_coverage_warn_fires_once_across_both_call_sites() {
        let db = Sqlite::open_in_memory().expect("open in-memory db");

        // A VARCHAR `lines_count` makes the aggregation fail with a type error.
        {
            let conn = db.lock().expect("lock");
            conn.execute_batch(
                "CREATE TABLE coverage_files (\
                    filename VARCHAR, \
                    lines_count VARCHAR, \
                    lines_covered VARCHAR, \
                    lines_percent VARCHAR\
                 ); \
                 INSERT INTO coverage_files VALUES ('a.rs', 'x', 'y', 'z');",
            )
            .expect("seed broken-schema coverage_files");
        }

        let (logs, (first, second)) = capture_tracing(tracing::Level::WARN, || {
            let a = cached_query_project_coverage(&db);
            let b = cached_query_project_coverage(&db);
            (a, b)
        });

        assert!(first.is_none(), "first call must hit fallback");
        assert!(second.is_none(), "second call must hit cached fallback");

        // Count the tracing field: the label also appears in the error context.
        let warn_count = logs.matches("query=\"query_project_coverage\"").count();
        assert_eq!(
            warn_count, 1,
            "warn must fire exactly once across both call sites; got {warn_count} in:\n{logs}"
        );
    }

    /// Two concurrent first-callers still dispatch the query once.
    #[test]
    #[serial_test::serial(project_coverage_cache)]
    fn project_coverage_warn_fires_once_under_concurrent_first_callers() {
        let db = Arc::new(Sqlite::open_in_memory().expect("open in-memory db"));
        // Same broken-schema seed as the sister test.
        {
            let conn = db.lock().expect("lock");
            conn.execute_batch(
                "CREATE TABLE coverage_files (\
                    filename VARCHAR, \
                    lines_count VARCHAR, \
                    lines_covered VARCHAR, \
                    lines_percent VARCHAR\
                 ); \
                 INSERT INTO coverage_files VALUES ('a.rs', 'x', 'y', 'z');",
            )
            .expect("seed broken-schema coverage_files");
        }

        // This test owns its buffer, so it must pin the global dispatcher or
        // `tracing` may cache `Interest::never()` for the warn callsite.
        pin_global_dispatcher();
        let captured = TracingBuf::default();

        let make_subscriber = || {
            tracing_subscriber::fmt()
                .with_writer(captured.clone())
                .with_max_level(tracing::Level::WARN)
                .with_ansi(false)
                .finish()
        };

        let barrier = Arc::new(std::sync::Barrier::new(2));
        let db_a = Arc::clone(&db);
        let bar_a = Arc::clone(&barrier);
        let sub_a = make_subscriber();
        let h_a = std::thread::spawn(move || {
            // `with_default` is thread-local, so each thread installs its own.
            tracing::subscriber::with_default(sub_a, move || {
                bar_a.wait();
                cached_query_project_coverage(&db_a)
            })
        });
        let db_b = Arc::clone(&db);
        let bar_b = Arc::clone(&barrier);
        let sub_b = make_subscriber();
        let h_b = std::thread::spawn(move || {
            tracing::subscriber::with_default(sub_b, move || {
                bar_b.wait();
                cached_query_project_coverage(&db_b)
            })
        });
        let _ = h_a.join().unwrap();
        let _ = h_b.join().unwrap();
        let logs = captured.captured();

        // See sibling test on counting the `query=` field.
        let warn_count = logs.matches("query=\"query_project_coverage\"").count();
        assert_eq!(
            warn_count, 1,
            "warn must fire exactly once under concurrent first-callers; got {warn_count} in:\n{logs}"
        );
    }

    /// A dropped and re-allocated `Sqlite` gets a fresh key, so no ABA aliasing.
    #[test]
    #[serial_test::serial(project_coverage_cache)]
    fn distinct_db_instances_do_not_alias_cache_via_aba() {
        // Record that the cache was primed, not its (`None`) payload.
        let a_id = {
            let a = Sqlite::open_in_memory().expect("open a");
            let id = a.id();
            let _primed = cached_query_project_coverage(&a);
            assert!(contains(id), "priming must insert a slot for instance a's id");
            id
        };
        let b = Sqlite::open_in_memory().expect("open b");
        let b_id = b.id();
        assert_ne!(
            a_id, b_id,
            "ABA-resistant id allocator: post-drop reallocation must not reuse a's id"
        );
        let _b_payload = cached_query_project_coverage(&b);
        assert!(contains(b_id), "b's lookup must populate a slot under its own id");
    }

    /// The map is capped; every `Sqlite` mints a fresh id.
    #[test]
    #[serial_test::serial(project_coverage_cache)]
    fn project_coverage_cache_stays_bounded_across_many_db_instances() {
        for _ in 0..(MAX_COVERAGE_CACHE_ENTRIES * 3) {
            let db = Sqlite::open_in_memory().expect("open in-memory db");
            let _ = cached_query_project_coverage(&db);
        }
        let len = cache_len();
        assert!(
            len <= MAX_COVERAGE_CACHE_ENTRIES,
            "cache size {len} must stay within MAX_COVERAGE_CACHE_ENTRIES = {MAX_COVERAGE_CACHE_ENTRIES}"
        );
    }

    /// The LRU victim queue stays proportional to live entries below the cap,
    /// where its drain never runs.
    #[test]
    fn repeated_hits_below_cap_keep_the_victim_queue_bounded() {
        let mut cache = ProjectCoverageCache::new();
        const KEYS: u64 = 3;
        const PASSES: usize = 500;
        for _ in 0..PASSES {
            for key in 0..KEYS {
                let _ = cache.slot_for(key);
            }
        }

        let map_len = cache.cache.len();
        assert_eq!(map_len, usize::try_from(KEYS).unwrap());
        assert!(
            map_len < MAX_COVERAGE_CACHE_ENTRIES,
            "the test must stay below the cap or it stops covering the leak"
        );
        // Without compaction this is KEYS * PASSES == 1500 stamps.
        let bound = map_len.saturating_mul(2).saturating_add(VICTIM_QUEUE_SLACK);
        let queue_len = cache.cache.victim_queue_len();
        assert!(
            queue_len <= bound,
            "victim queue holds {queue_len} stamps after {} accesses of {map_len} keys; \
             expected at most {bound} — it is growing with the access count again",
            usize::try_from(KEYS).unwrap().saturating_mul(PASSES)
        );
    }
}

#[cfg(all(test, unix))]
mod tests {

    /// A non-UTF-8 workspace root must not collapse to a lossy SQL key.
    #[test]
    // APFS cannot create non-UTF-8 directory names.
    #[cfg(not(target_os = "macos"))]
    #[serial_test::serial(typed_manifest_cache, project_coverage_cache)]
    fn non_utf8_workspace_root_skips_per_crate_coverage_with_warn() {
        use super::RustCoverageProvider;
        use ops_core::test_utils::capture_tracing;
        use ops_extension::{Context, DataProvider};
        use ops_sqlite::Sqlite;
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        use std::sync::Arc;
        let dir = tempfile::tempdir().expect("tempdir");
        // 0xC3 0x28 is an invalid UTF-8 sequence.
        let mut bytes = dir.path().as_os_str().as_bytes().to_vec();
        bytes.extend_from_slice(b"/ws-\xC3\x28");
        let root = std::path::PathBuf::from(OsStr::from_bytes(&bytes));
        assert!(root.to_str().is_none(), "test premise: root is not UTF-8");

        std::fs::create_dir_all(root.join("crates/foo")).expect("create ws");
        std::fs::write(
            root.join("crates/foo/Cargo.toml"),
            "[package]\nname=\"foo\"\nversion=\"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();

        let db = Sqlite::open_in_memory().expect("open in-memory db");
        {
            let conn = db.lock().expect("lock");
            conn.execute_batch(
                "CREATE TABLE coverage_files (\
                    filename VARCHAR, \
                    lines_count BIGINT, \
                    lines_covered BIGINT, \
                    lines_percent DOUBLE\
                 ); \
                 INSERT INTO coverage_files VALUES ('crates/foo/src/lib.rs', 10, 5, 50.0);",
            )
            .expect("seed coverage_files");
        }

        let mut ctx = Context::test_context(root);
        ctx.attach_db(Arc::new(db));

        let (logs, value) = capture_tracing(tracing::Level::WARN, || {
            RustCoverageProvider.provide(&mut ctx).expect("provide")
        });

        assert_eq!(
            value.get("total").and_then(|t| t.get("lines_count")),
            Some(&serde_json::json!(10)),
            "the project total must still be reported, got: {value}"
        );
        assert_eq!(
            value.get("units").and_then(|u| u.as_array()).map(Vec::len),
            Some(0),
            "per-crate coverage must be skipped for a non-UTF-8 root, got: {value}"
        );
        assert!(
            logs.contains("non-UTF-8 workspace root"),
            "the short-circuit must leave a breadcrumb, got: {logs}"
        );
    }
}

/// Happy-path coverage for `per_crate_units` and `RustCoverageProvider::provide`.
#[cfg(test)]
mod provider_tests {
    use super::{per_crate_units, RustCoverageProvider};
    use ops_core::test_utils::capture_tracing;
    use ops_extension::{Context, DataProvider};
    use ops_sqlite::Sqlite;
    use std::path::PathBuf;
    use std::sync::Arc;

    /// Seed `coverage_files` with (`filename`, `lines_count`, `lines_covered`) rows.
    fn seed_coverage(db: &Sqlite, rows: &[(&str, i64, i64)]) {
        use std::fmt::Write as _;
        let mut sql = String::from(
            "CREATE TABLE coverage_files (\
                filename VARCHAR, \
                lines_count BIGINT, \
                lines_covered BIGINT\
             );",
        );
        for (filename, count, covered) in rows {
            write!(sql, " INSERT INTO coverage_files VALUES ('{filename}', {count}, {covered});")
                .expect("write to String cannot fail");
        }
        let conn = db.lock().expect("lock");
        conn.execute_batch(&sql).expect("seed coverage_files");
    }

    /// A three-member workspace: `foo` and `bar` get coverage rows, `baz` none.
    /// Package names differ from directory names to catch transpositions.
    fn workspace_fixture(tag: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("tempdir");
        // Canonicalize: member manifests are read through the symlink-refusing opener.
        let root = dir.path().canonicalize().expect("canonical root").join(tag);
        for (dir_name, pkg) in [
            ("crates/foo", "alpha-crate"),
            ("crates/bar", "beta-crate"),
            ("crates/baz", "gamma-crate"),
        ] {
            std::fs::create_dir_all(root.join(dir_name)).expect("member dir");
            std::fs::write(
                root.join(dir_name).join("Cargo.toml"),
                format!("[package]\nname = \"{pkg}\"\nversion = \"0.1.0\"\n"),
            )
            .expect("member manifest");
        }
        std::fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n")
            .expect("root manifest");
        (dir, root)
    }

    #[test]
    #[serial_test::serial(typed_manifest_cache, project_coverage_cache)]
    fn per_crate_units_maps_rows_onto_named_units() {
        let (_dir, root) = workspace_fixture("map-rows");
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        seed_coverage(
            &db,
            &[
                // foo: 150 count, 105 covered → 70.0%
                ("crates/foo/src/lib.rs", 100, 80),
                ("crates/foo/src/util.rs", 50, 25),
                // bar: 10 count, 1 covered → 10.0%
                ("crates/bar/src/lib.rs", 10, 1),
            ],
        );
        let root_str = root.to_str().expect("root is UTF-8");

        let units = per_crate_units(
            &db,
            &["crates/foo".to_string(), "crates/bar".to_string()],
            &root,
            root_str,
        );

        assert_eq!(units.len(), 2, "one unit per covered member: {units:?}");
        let foo = &units[0];
        assert_eq!(foo.unit_name, "alpha-crate", "display name from manifest");
        assert_eq!(foo.unit_path, "crates/foo", "member path verbatim");
        // Distinct magnitudes catch argument-order transpositions.
        assert!((foo.stats.lines_percent - 70.0).abs() < f64::EPSILON);
        assert_eq!(foo.stats.lines_covered, 105);
        assert_eq!(foo.stats.lines_count, 150);
        let bar = &units[1];
        assert_eq!(bar.unit_name, "beta-crate");
        assert_eq!(bar.unit_path, "crates/bar");
        assert!((bar.stats.lines_percent - 10.0).abs() < f64::EPSILON);
        assert_eq!(bar.stats.lines_covered, 1);
        assert_eq!(bar.stats.lines_count, 10);
    }

    /// A member with no coverage row is omitted, not emitted at 0%.
    #[test]
    #[serial_test::serial(typed_manifest_cache, project_coverage_cache)]
    fn per_crate_units_omits_members_without_coverage_rows() {
        let (_dir, root) = workspace_fixture("omit-uncovered");
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        seed_coverage(&db, &[("crates/foo/src/lib.rs", 100, 80)]);
        let root_str = root.to_str().expect("root is UTF-8");

        let units = per_crate_units(
            &db,
            &[
                "crates/foo".to_string(),
                "crates/baz".to_string(), // no coverage rows
            ],
            &root,
            root_str,
        );

        assert_eq!(
            units.len(),
            1,
            "a member with no coverage data must be omitted, not zeroed: {units:?}"
        );
        assert_eq!(units[0].unit_path, "crates/foo");
        assert!(
            !units.iter().any(|u| u.unit_path == "crates/baz"),
            "baz must not appear with zeroed stats: {units:?}"
        );
    }

    #[test]
    #[serial_test::serial(typed_manifest_cache, project_coverage_cache)]
    fn provide_reports_project_total_and_per_crate_table() {
        let (_dir, root) = workspace_fixture("end-to-end");
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        seed_coverage(
            &db,
            &[
                ("crates/foo/src/lib.rs", 100, 80),
                ("crates/foo/src/util.rs", 50, 25),
                ("crates/bar/src/lib.rs", 10, 1),
            ],
        );

        let mut ctx = Context::test_context(root);
        ctx.attach_db(Arc::new(db));
        let (logs, value) = capture_tracing(tracing::Level::WARN, || {
            RustCoverageProvider.provide(&mut ctx).expect("provide")
        });
        assert!(logs.is_empty(), "a healthy query must not warn: {logs}");

        // Project total: 160 count, 106 covered → 66.25%.
        assert_eq!(
            value["total"]["lines_count"],
            serde_json::json!(160),
            "project total counts every row: {value}"
        );
        assert_eq!(value["total"]["lines_covered"], serde_json::json!(106));
        assert_eq!(value["total"]["lines_percent"], serde_json::json!(66.25));

        let units = value["units"].as_array().expect("units array");
        assert_eq!(units.len(), 2, "foo and bar covered, baz not: {value}");
        let by_path: std::collections::BTreeMap<&str, &serde_json::Value> =
            units.iter().map(|u| (u["unit_path"].as_str().expect("path"), u)).collect();
        let foo = by_path.get("crates/foo").expect("foo unit");
        assert_eq!(foo["unit_name"], "alpha-crate");
        assert_eq!(foo["stats"]["lines_percent"], serde_json::json!(70.0));
        assert_eq!(foo["stats"]["lines_covered"], serde_json::json!(105));
        assert_eq!(foo["stats"]["lines_count"], serde_json::json!(150));
    }

    #[test]
    #[serial_test::serial(typed_manifest_cache, project_coverage_cache)]
    fn provide_without_sqlite_yields_default_project_coverage() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut ctx = Context::test_context(dir.path().to_path_buf());
        let (logs, value) = capture_tracing(tracing::Level::WARN, || {
            RustCoverageProvider.provide(&mut ctx).expect("provide")
        });
        assert_eq!(
            value,
            serde_json::json!({
                "total": {
                    "lines_percent": 0.0,
                    "lines_covered": 0,
                    "lines_count": 0
                },
                "units": []
            }),
            "no SQLite must yield the default ProjectCoverage: {value}"
        );
        assert!(
            logs.is_empty(),
            "an absent SQLite is not a degraded mode; no warn expected: {logs}"
        );
    }

    #[test]
    #[serial_test::serial(typed_manifest_cache, project_coverage_cache)]
    fn provide_warns_and_falls_back_when_the_query_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        {
            let conn = db.lock().expect("lock");
            conn.execute_batch(
                "CREATE TABLE coverage_files (\
                    filename VARCHAR, \
                    lines_count VARCHAR, \
                    lines_covered VARCHAR\
                 ); \
                 INSERT INTO coverage_files VALUES ('a.rs', 'x', 'y');",
            )
            .expect("seed broken-schema coverage_files");
        }

        let mut ctx = Context::test_context(dir.path().to_path_buf());
        ctx.attach_db(Arc::new(db));
        let (logs, value) = capture_tracing(tracing::Level::WARN, || {
            RustCoverageProvider.provide(&mut ctx).expect("provide")
        });

        assert_eq!(
            value["units"].as_array().map(Vec::len),
            Some(0),
            "the fallback must be a valid empty ProjectCoverage: {value}"
        );
        assert_eq!(value["total"]["lines_count"], serde_json::json!(0));
        assert!(
            logs.contains("query=\"query_project_coverage\""),
            "the failure must warn before falling back: {logs}"
        );
    }

    /// Without a workspace manifest, the project total is reported with no per-crate rows.
    #[test]
    #[serial_test::serial(typed_manifest_cache, project_coverage_cache)]
    fn provide_without_manifest_reports_total_with_empty_units() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = Sqlite::open_in_memory().expect("open in-memory db");
        seed_coverage(&db, &[("crates/foo/src/lib.rs", 100, 80)]);

        let mut ctx = Context::test_context(dir.path().to_path_buf());
        ctx.attach_db(Arc::new(db));
        let (_logs, value) = capture_tracing(tracing::Level::WARN, || {
            RustCoverageProvider.provide(&mut ctx).expect("provide")
        });

        assert_eq!(
            value["total"]["lines_count"],
            serde_json::json!(100),
            "the project total must survive a missing manifest: {value}"
        );
        assert_eq!(
            value["units"].as_array().map(Vec::len),
            Some(0),
            "no manifest → no per-crate table: {value}"
        );
    }

    /// An insert at the cap evicts an initialized entry, never an in-flight one.
    #[test]
    fn slot_for_pins_in_flight_slots_at_the_cap() {
        use super::{ProjectCoverageCache, MAX_COVERAGE_CACHE_ENTRIES};

        let mut cache = ProjectCoverageCache::new();
        let cap = u64::try_from(MAX_COVERAGE_CACHE_ENTRIES).expect("cap fits in u64");

        // The in-flight slot is inserted first, so it is the oldest and
        // the natural LRU victim.
        let in_flight = cache.slot_for(1);

        // `None` is the easiest initialized payload.
        for key in 2..=cap {
            let slot = cache.slot_for(key);
            assert!(slot.set(None).is_ok());
        }

        let _fresh = cache.slot_for(cap + 1);
        assert_eq!(
            cache.cache.len(),
            MAX_COVERAGE_CACHE_ENTRIES,
            "an initialized entry was evicted in the in-flight slot's place"
        );

        let again = cache.slot_for(1);
        assert!(
            Arc::ptr_eq(&again, &in_flight),
            "an in-flight slot must stay pinned so the memoized query lands in the cache"
        );

        // Once initialized, the pin lifts and the entry can be evicted again.
        assert!(in_flight.set(None).is_ok());
        for key in cap + 2..=2 * cap + 1 {
            let slot = cache.slot_for(key);
            assert!(slot.set(None).is_ok());
        }
        assert!(
            cache.cache.touch(&1u64).is_none(),
            "the now-initialized slot must be evictable again — the pin lifts"
        );
    }
}
