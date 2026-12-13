//! Tests for the column-offset table parser and the compatible/breaking split.

use super::*;

#[test]
fn parse_upgrade_table_basic() {
    let stdout = "\
name   old req compatible latest  new req
====   ======= ========== ======  =======
serde  1.0.100 1.0.228    1.0.228 1.0.228
tokio  1.35.0  1.38.0     1.38.0  1.38.0
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "serde");
    assert_eq!(entries[0].old_req, "1.0.100");
    assert_eq!(entries[0].new_req, "1.0.228");
    assert!(entries[0].note.is_none());
    assert_eq!(entries[1].name, "tokio");
}

/// Multi-byte UTF-8 can put a separator offset mid-codepoint; slicing clamps, never panics.
#[test]
fn parse_upgrade_table_non_ascii_row_does_not_panic() {
    // A 4-byte char crosses the separator's note-column boundary.
    let stdout = "\
name   old req compatible latest  new req note
====   ======= ========== ======  ======= ====
serde  1.0.100 1.0.228    1.0.228 1.0.228 📦📦📦📦📦
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "serde");
}

#[test]
fn parse_upgrade_table_with_notes() {
    let stdout = "\
name   old req compatible latest  new req note
====   ======= ========== ======  ======= ====
clap   3.0.0   3.2.25     4.6.0   3.2.25  incompatible
serde  1.0.100 1.0.228    1.0.228 1.0.228
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "clap");
    assert_eq!(entries[0].note.as_deref(), Some("incompatible"));
    assert!(entries[1].note.is_none());
}

#[test]
fn parse_upgrade_table_empty() {
    let stdout = "";
    let entries = parse_upgrade_table(stdout);
    assert!(entries.is_empty(), "expected empty: {entries:?}");
}

#[test]
fn parse_upgrade_table_no_data_rows() {
    let stdout = "\
name   old req compatible latest  new req
====   ======= ========== ======  =======
";
    let entries = parse_upgrade_table(stdout);
    assert!(entries.is_empty(), "expected empty: {entries:?}");
}

/// cargo-edit's table format is not a stable API; header capitalisation may change.
#[test]
fn parse_upgrade_table_header_case_insensitive() {
    let stdout = "\
Name   Old Req Compatible Latest  New Req
====   ======= ========== ======  =======
serde  1.0.100 1.0.228    1.0.228 1.0.228
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 1, "case-flipped header must still be recognised; got: {entries:?}");
    assert_eq!(entries[0].name, "serde");
}

/// Pins only the breadcrumb; the fail-closed contract is tested in `exit_code_tests`.
#[test]
fn parse_upgrade_table_warns_on_missing_separator() {
    // Hypothetical drifted format: no `====` row and an unrecognised header.
    let stdout = "\
Paquete  Versión actual  Última
serde    1.0.100         1.0.228
tokio    1.35.0          1.38.0
";

    let (logged, entries) =
        crate::test_support::capture_tracing(tracing::Level::WARN, || parse_upgrade_table(stdout));
    assert!(entries.is_empty(), "no column geometry means no entries can be sliced");
    assert!(
        logged.contains("no `====` separator"),
        "expected a separator-drift warn; got: {logged}"
    );
}

#[test]
fn categorize_upgrades_splits_correctly() {
    let entries = vec![
        UpgradeEntry {
            name: "serde".into(),
            old_req: "1.0.100".into(),
            compatible: "1.0.228".into(),
            latest: "1.0.228".into(),
            new_req: "1.0.228".into(),
            note: None,
        },
        UpgradeEntry {
            name: "clap".into(),
            old_req: "3.0.0".into(),
            compatible: "3.2.25".into(),
            latest: "4.6.0".into(),
            new_req: "3.2.25".into(),
            note: Some("incompatible".into()),
        },
    ];
    let result = categorize_upgrades(entries);
    assert_eq!(result.compatible.len(), 1);
    assert_eq!(result.compatible[0].name, "serde");
    assert_eq!(result.incompatible.len(), 1);
    assert_eq!(result.incompatible[0].name, "clap");
}

/// Guards against wording drift like "incompatible (semver bump)" flipping to compatible.
#[test]
fn categorize_upgrades_matches_incompatible_substring() {
    let mk = |name: &str, note: Option<&str>| UpgradeEntry {
        name: name.into(),
        old_req: String::new(),
        compatible: String::new(),
        latest: String::new(),
        new_req: String::new(),
        note: note.map(str::to_string),
    };
    let entries = vec![
        mk("a", Some("incompatible")),
        mk("b", Some("Incompatible (semver bump)")),
        mk("c", Some("INCOMPATIBLE")),
        mk("d", Some("pinned by parent")),
        mk("e", None),
    ];
    let result = categorize_upgrades(entries);
    let inc_names: Vec<_> = result.incompatible.iter().map(|e| e.name.as_str()).collect();
    let cmp_names: Vec<_> = result.compatible.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(inc_names, vec!["a", "b", "c"]);
    assert_eq!(cmp_names, vec!["d", "e"]);
}

#[test]
fn categorize_upgrades_perf3_parity_after_alloc_free_scan() {
    let mk = |name: &str, note: Option<&str>| UpgradeEntry {
        name: name.into(),
        old_req: String::new(),
        compatible: String::new(),
        latest: String::new(),
        new_req: String::new(),
        note: note.map(str::to_string),
    };
    let entries = vec![
        mk("upper", Some("INCOMPATIBLE")),
        mk("embedded", Some("semver incompatible")),
        mk("compat_only", Some("compatible")),
    ];
    let result = categorize_upgrades(entries);
    let inc_names: Vec<_> = result.incompatible.iter().map(|e| e.name.as_str()).collect();
    let cmp_names: Vec<_> = result.compatible.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(inc_names, vec!["upper", "embedded"]);
    assert_eq!(cmp_names, vec!["compat_only"]);
}

#[test]
fn parse_upgrade_table_lines_before_header_ignored() {
    let stdout = "\
some preamble text
another line
name   old req compatible latest  new req
====   ======= ========== ======  =======
serde  1.0.100 1.0.228    1.0.228 1.0.228
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "serde");
}

#[test]
fn parse_upgrade_table_row_too_few_columns_skipped() {
    let stdout = "\
name   old req compatible latest  new req
====   ======= ========== ======  =======
serde  1.0.100 1.0.228    1.0.228 1.0.228
bad    1.0.0   1.0.1
tokio  1.35.0  1.38.0     1.38.0  1.38.0
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "serde");
    assert_eq!(entries[1].name, "tokio");
}

/// cargo-edit sizes the `=` run to the header token; reading `1.10.100` against a 7-wide
/// separator must not truncate it to `1.10.10`.
#[test]
fn parse_upgrade_table_last_column_wider_than_its_header_token() {
    let stdout = "\
name   old req compatible latest  new req
====   ======= ========== ======  =======
serde  1.0.100 1.0.228    1.0.228 1.10.100
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].new_req, "1.10.100",
        "the last fixed column must read to the end of the data row"
    );
    assert!(entries[0].note.is_none());
}

/// The end-of-row rule for the last fixed column must not swallow the note.
#[test]
fn parse_upgrade_table_note_column_bounds_the_new_req_column() {
    let stdout = "\
name   old req compatible latest  new req note
====   ======= ========== ======  ======= ====
clap   3.0.0   3.2.25     4.6.0   3.2.25  pinned by parent
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].new_req, "3.2.25");
    assert_eq!(entries[0].note.as_deref(), Some("pinned by parent"));
}

#[test]
fn parse_upgrade_table_multi_word_note() {
    let stdout = "\
name   old req compatible latest  new req note
====   ======= ========== ======  ======= ====
clap   3.0.0   3.2.25     4.6.0   3.2.25  pinned by user
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].note.as_deref(), Some("pinned by user"));
}

#[test]
fn classify_header() {
    assert!(matches!(
        classify_upgrade_line("name   old req compatible latest  new req"),
        UpgradeLine::Header
    ));
    assert!(matches!(
        classify_upgrade_line("Name   Old Req Compatible Latest  New Req"),
        UpgradeLine::Header
    ));
}

#[test]
fn classify_separator() {
    assert!(matches!(
        classify_upgrade_line("====   ======= ========== ======  ======="),
        UpgradeLine::Separator
    ));
}

#[test]
fn classify_body() {
    assert!(matches!(
        classify_upgrade_line("serde  1.0.100 1.0.228    1.0.228 1.0.228"),
        UpgradeLine::Body
    ));
    assert!(matches!(classify_upgrade_line("Updating crates.io index"), UpgradeLine::Body));
}
