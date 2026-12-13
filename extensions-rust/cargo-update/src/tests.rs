//! Tests for the `cargo_update` extension.

use super::*;

use ops_about::test_support::assert_rendered_escapes_control_chars;
use ops_core::test_utils::capture_warn;

mod extension_tests {
    use super::*;

    ops_extension::test_datasource_extension!(
        CargoUpdateExtension,
        name: "cargo-update",
        data_provider: "cargo_update"
    );
}

/// Log fields use `?` so an attacker-shaped crate name cannot forge a record; asserted on
/// the captured record, so switching a field to `%` fails.
#[test]
fn warn_breadcrumb_debug_escapes_control_characters() {
    // A bare ESC + space survives stripping and reaches the crate-name position.
    let stderr = "    Updating evil\u{1b} v1.0.0 -> v2.0.0\n".as_bytes();
    let logged = capture_warn(|| {
        let result = parse_update_output(stderr);
        assert!(
            result.entries.is_empty(),
            "a crate name carrying a control character must not produce an entry"
        );
    });
    let record = logged.trim_end();
    assert!(!record.is_empty(), "the rejected line must be logged at WARN");
    assert_rendered_escapes_control_chars(record);
    assert!(
        record.contains("\\u{1b}"),
        "the ESC must appear in its Debug-escaped form; got {record:?}"
    );
}

#[test]
fn parse_single_update() {
    let stderr = b"    Updating serde v1.0.0 -> v1.0.1\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.update_count, 1);
    assert_eq!(result.add_count, 0);
    assert_eq!(result.remove_count, 0);

    let entry = &result.entries[0];
    assert_eq!(entry.action(), UpdateAction::Update);
    assert_eq!(entry.name(), "serde");
    assert_eq!(entry.from(), Some("1.0.0"));
    assert_eq!(entry.to(), Some("1.0.1"));
}

#[test]
fn parse_single_add() {
    let stderr = b"      Adding new-crate v0.1.0\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.add_count, 1);

    let entry = &result.entries[0];
    assert_eq!(entry.action(), UpdateAction::Add);
    assert_eq!(entry.name(), "new-crate");
    assert_eq!(entry.from(), None);
    assert_eq!(entry.to(), Some("0.1.0"));
}

#[test]
fn parse_single_remove() {
    let stderr = b"    Removing old-crate v0.2.0\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.remove_count, 1);

    let entry = &result.entries[0];
    assert_eq!(entry.action(), UpdateAction::Remove);
    assert_eq!(entry.name(), "old-crate");
    assert_eq!(entry.from(), Some("0.2.0"));
    assert_eq!(entry.to(), None);
}

/// `Downgrading` must produce an entry and a count, never be silently dropped.
#[test]
fn parse_single_downgrade() {
    let stderr = b" Downgrading serde v1.0.220 -> v1.0.219\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.downgrade_count, 1);
    assert_eq!(result.update_count, 0);

    let entry = &result.entries[0];
    assert_eq!(entry.action(), UpdateAction::Downgrade);
    assert_eq!(entry.name(), "serde");
    assert_eq!(entry.from(), Some("1.0.220"));
    assert_eq!(entry.to(), Some("1.0.219"));
}

/// A `Downgrading` line is a recognised verb, never format drift.
#[test]
fn downgrade_line_does_not_warn() {
    let logged = capture_warn(|| {
        let result = parse_update_output(b" Downgrading serde v1.0.220 -> v1.0.219\n");
        assert_eq!(result.downgrade_count, 1);
    });
    assert!(
        !logged.contains("possible format drift"),
        "a recognised Downgrading line must not warn; got {logged:?}"
    );
}

/// The verbose-only `Unchanged` verb is noise: no entry and no drift warn.
#[test]
fn parse_skips_unchanged_line_without_warning() {
    let logged = capture_warn(|| {
        let stderr = b"    Unchanged serde v1.0.0 (latest: v1.1.0)\n";
        let result = parse_update_output(stderr);
        assert!(
            result.entries.is_empty(),
            "Unchanged lines carry no change and must produce no entry"
        );
    });
    assert!(
        !logged.contains("possible format drift"),
        "Unchanged is filtered on purpose and must not warn; got {logged:?}"
    );
}

/// An unhandled shape of a known verb, `Downgrading` included, still warns as drift.
#[test]
fn downgrade_line_with_drifted_shape_warns() {
    let logged = capture_warn(|| {
        let result = parse_update_output(b" Downgrading serde v1.0.220 to v1.0.219\n");
        assert!(result.entries.is_empty(), "expected empty: {:?}", result.entries);
    });
    assert!(
        logged.contains("possible format drift"),
        "a drifted Downgrading shape must warn; got {logged:?}"
    );
}

#[test]
fn parse_mixed_output() {
    let stderr = b"\
    Updating crates.io index
    Locking 3 packages to latest compatible versions
    Updating serde v1.0.0 -> v1.0.1
      Adding new-dep v0.5.0
    Removing old-dep v0.3.0
 Downgrading down-dep v2.0.0 -> v1.9.0
    Updating tokio v1.28.0 -> v1.29.0
";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 5);
    assert_eq!(result.update_count, 2);
    assert_eq!(result.add_count, 1);
    assert_eq!(result.remove_count, 1);
    assert_eq!(result.downgrade_count, 1);

    assert_eq!(result.entries[0].name(), "serde");
    assert_eq!(result.entries[1].name(), "new-dep");
    assert_eq!(result.entries[2].name(), "old-dep");
    assert_eq!(result.entries[3].name(), "down-dep");
    assert_eq!(result.entries[4].name(), "tokio");
}

#[test]
fn parse_empty_output() {
    let stderr = b"";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "expected empty: {:?}", result.entries);
    assert_eq!(result.update_count, 0);
    assert_eq!(result.add_count, 0);
    assert_eq!(result.remove_count, 0);
    assert_eq!(result.downgrade_count, 0);
}

#[test]
fn parse_no_updates_available() {
    let stderr = b"\
    Updating crates.io index
    Locking 0 packages to latest compatible versions
";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "expected empty: {:?}", result.entries);
}

#[test]
fn parse_strips_v_prefix() {
    let stderr = b"    Updating serde v1.0.0 -> v1.0.1\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries[0].from(), Some("1.0.0"));
    assert_eq!(result.entries[0].to(), Some("1.0.1"));
}

#[test]
fn parse_no_v_prefix_passthrough() {
    let stderr = b"    Updating serde 1.0.0 -> 1.0.1\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries[0].from(), Some("1.0.0"));
    assert_eq!(result.entries[0].to(), Some("1.0.1"));
}

#[test]
fn parse_skips_warning_lines() {
    let stderr = b"\
warning: some warning message
    Updating serde v1.0.0 -> v1.0.1
note: some note
";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.entries[0].name(), "serde");
}

#[test]
fn parse_skips_index_update_line() {
    let stderr = b"    Updating crates.io index\n";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "expected empty: {:?}", result.entries);
}

/// Drift-shaped lines warn; an arrow line yields no entry, extra trailing tokens keep it.
#[test]
fn arrow_drift_and_extra_tokens_warn_fires_with_expected_entries() {
    let logged = capture_warn(|| {
        // Drift shape: `to` instead of `->`.
        let stderr = b"    Updating serde v1.0.0 to v1.0.1\n";
        let result = parse_update_output(stderr);
        assert!(result.entries.is_empty(), "arrow-drift Updating line must produce no entry");
        assert_eq!(result.update_count, 0);
    });
    assert!(
        logged.contains("WARN") && logged.contains("possible format drift"),
        "arrow-drift must emit the format-drift warn at default level; got {logged:?}"
    );

    let logged = capture_warn(|| {
        // `(locked)` must not be glued onto the version.
        let stderr = b"      Adding new-crate v0.1.0 (locked)\n";
        let result = parse_update_output(stderr);
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].to(), Some("0.1.0"));
    });
    assert!(
        logged.contains("WARN") && logged.contains("unexpected trailing tokens"),
        "Adding extra-tokens must emit the trailing-tokens warn at default level; got {logged:?}"
    );

    let logged = capture_warn(|| {
        let stderr = b"    Removing old-crate v0.2.0 (yanked)\n";
        let result = parse_update_output(stderr);
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].from(), Some("0.2.0"));
    });
    assert!(
        logged.contains("WARN") && logged.contains("unexpected trailing tokens"),
        "Removing extra-tokens must emit the trailing-tokens warn at default level; got {logged:?}"
    );
}

/// A verb-prefixed line of unexpected shape yields no entry but warns at the default level.
#[test]
fn parse_drops_verb_prefixed_line_with_unexpected_shape() {
    // Hypothetical future cargo format: "Updating serde from v1 to v2"
    let stderr = b"    Updating serde from v1 to v2\n";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "unexpected-shape verb line should not produce an entry");
    assert_eq!(result.update_count, 0);
}

/// `Updatingxyz` is not a known verb: no entry and no drift warn.
#[test]
fn verb_prefix_requires_whitespace_boundary() {
    assert!(
        !starts_with_known_verb("Updatingxyz serde v1 -> v2"),
        "verb prefix without word boundary must not classify as known verb"
    );
    let stderr = b"    Updatingxyz serde v1 -> v2\n";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "Updatingxyz must not produce a parsed entry");

    assert!(starts_with_known_verb("Updating serde v1 -> v2"));
    let stderr_ok = b"    Updating serde v1.0.0 -> v1.0.1\n";
    let result_ok = parse_update_output(stderr_ok);
    assert_eq!(result_ok.entries.len(), 1);
    assert_eq!(result_ok.entries[0].name(), "serde");
    assert_eq!(result_ok.entries[0].from(), Some("1.0.0"));
    assert_eq!(result_ok.entries[0].to(), Some("1.0.1"));
}

/// Both verb checks share one boundary match, so they cannot drift apart.
#[test]
fn match_verb_is_the_single_boundary_definition() {
    for verb in ["Updating", "Downgrading", "Adding", "Removing"] {
        assert!(
            match_verb(&format!("{verb} crate-a v1.0.0")).is_some(),
            "{verb} with a whitespace boundary must match"
        );
        assert!(
            match_verb(&format!("{verb}xyz crate-a v1.0.0")).is_none(),
            "{verb} without a whitespace boundary must not match"
        );
        // Bare verb, end-of-string boundary.
        assert!(match_verb(verb).is_some(), "{verb} alone must match");
    }
    assert!(match_verb("Compiling crate-a v1.0.0").is_none());
}

#[test]
fn parse_skips_locking_line() {
    let stderr = b"      Locking 5 packages to latest compatible versions\n";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "expected empty: {:?}", result.entries);
}

#[test]
fn serialization_round_trip() {
    let result = CargoUpdateResult {
        entries: vec![
            UpdateEntry::Update {
                name: "serde".to_string(),
                from: "1.0.0".to_string(),
                to: "1.0.1".to_string(),
            },
            UpdateEntry::Add { name: "new-crate".to_string(), to: "0.1.0".to_string() },
        ],
        update_count: 1,
        downgrade_count: 0,
        add_count: 1,
        remove_count: 0,
    };

    let json = serde_json::to_value(&result).expect("serialize");
    assert_eq!(json["update_count"], 1);
    assert_eq!(json["downgrade_count"], 0);
    assert_eq!(json["add_count"], 1);
    assert_eq!(json["remove_count"], 0);
    assert_eq!(json["entries"].as_array().unwrap().len(), 2);
    assert_eq!(json["entries"][0]["action"], "update");
    assert_eq!(json["entries"][1]["action"], "add");
}

#[test]
fn strip_v_prefix_with_v() {
    assert_eq!(strip_v_prefix("v1.0.0"), "1.0.0");
}

#[test]
fn strip_v_prefix_without_v() {
    assert_eq!(strip_v_prefix("1.0.0"), "1.0.0");
}

/// The no-escape fast path returns `Cow::Borrowed` (no allocation).
#[test]
fn strip_ansi_borrows_when_no_escape() {
    use std::borrow::Cow;
    let input = "    Updating serde v1.0.0 -> v1.0.1";
    let out = strip_ansi_preserving_raw(input);
    assert!(matches!(out, Cow::Borrowed(_)), "expected borrow on no-escape input");
    assert_eq!(out, input);
}

#[test]
fn strip_ansi_owns_when_escape_present() {
    use std::borrow::Cow;
    let input = "\x1b[32mhi\x1b[0m";
    let out = strip_ansi_preserving_raw(input);
    assert!(matches!(out, Cow::Owned(_)), "expected owned rewrite when ANSI present");
    assert_eq!(out, "hi");
}

#[test]
fn strip_ansi_removes_escape_codes() {
    let input = "\x1b[1m\x1b[32mUpdating\x1b[0m serde v1.0.0 -> v1.0.1";
    let clean = strip_ansi_preserving_raw(input);
    assert_eq!(clean, "Updating serde v1.0.0 -> v1.0.1");
}

/// Cargo emits OSC-8 hyperlinks (`ESC ] … BEL`) when `term.hyperlinks` is auto-detected.
#[test]
fn strip_ansi_removes_osc8_hyperlink() {
    let bel = "\x1b]8;;https://crates.io/crates/serde\x07serde\x1b]8;;\x07";
    assert_eq!(strip_ansi_preserving_raw(bel), "serde");
    // The ST-terminated form (`ESC \`) is equally valid.
    let st = "\x1b]8;;https://crates.io/crates/serde\x1b\\serde\x1b]8;;\x1b\\";
    assert_eq!(strip_ansi_preserving_raw(st), "serde");
}

/// Two-character escapes (`ESC c`) and charset selects (`ESC ( B`) are stripped.
#[test]
fn strip_ansi_removes_two_character_escapes() {
    assert_eq!(strip_ansi_preserving_raw("a\x1bcb"), "ab");
    assert_eq!(strip_ansi_preserving_raw("a\x1b(Bb"), "ab");
}

#[test]
fn parse_output_with_ansi_codes() {
    let stderr = b"\x1b[1m\x1b[32m    Updating\x1b[0m serde v1.0.0 -> v1.0.1\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.entries[0].name(), "serde");
}

/// An OSC-8-wrapped update line parses, and no escape reaches the provider JSON.
#[test]
fn osc8_wrapped_update_line_parses_with_no_escape_in_json() {
    let stderr =
        "    \x1b]8;;https://crates.io/crates/serde\x07Updating serde v1.0.0 -> v1.0.1\x1b]8;;\x07\n"
            .as_bytes();
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.entries[0].name(), "serde");
    let json = serde_json::to_string(&result).expect("serialize");
    assert!(!json.contains('\u{1b}'), "no ESC may reach the provider JSON: {json}");
}

/// An `ESC` that survives stripping, or a NUL, is never published in a name or version.
#[test]
fn control_characters_never_reach_the_serialized_json() {
    for stderr in [
        // Bare ESC (followed by a space, so it introduces nothing).
        "    Updating evil\u{1b} v1.0.0 -> v2.0.0\n",
        // Truncated CSI at end of the version token.
        "      Adding new-crate v0.1.0\u{1b}[3\n",
        // NUL inside the crate name.
        "    Removing old\u{0}crate v0.2.0\n",
    ] {
        let logged = capture_warn(|| {
            let result = parse_update_output(stderr.as_bytes());
            assert!(
                result.entries.is_empty(),
                "control-carrying line must produce no entry: {stderr:?}"
            );
            let json = serde_json::to_string(&result).expect("serialize");
            assert!(
                !json.contains('\u{1b}') && !json.contains('\u{0}'),
                "no control byte may reach the provider JSON: {json}"
            );
        });
        assert!(
            logged.contains("WARN"),
            "a rejected line must be logged, not dropped silently: {stderr:?}"
        );
    }
}

#[test]
fn parse_malformed_updating_line_missing_arrow() {
    let stderr = b"    Updating serde v1.0.0\n";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "incomplete update line should be skipped");
}

#[test]
fn parse_malformed_adding_line_missing_version() {
    let stderr = b"      Adding new-crate\n";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "adding line without version should be skipped");
}

#[test]
fn parse_malformed_removing_line_missing_version() {
    let stderr = b"    Removing old-crate\n";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "removing line without version should be skipped");
}

#[test]
fn parse_adding_line_with_trailing_annotation_does_not_glue_into_version() {
    // A trailing annotation must not be absorbed into the version.
    let stderr = b"      Adding new-crate v0.1.0 (locked)\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    let entry = &result.entries[0];
    assert_eq!(entry.name(), "new-crate");
    assert_eq!(entry.to(), Some("0.1.0"));
    assert!(entry.from().is_none());
}

#[test]
fn parse_removing_line_with_trailing_annotation_does_not_glue_into_version() {
    let stderr = b"    Removing old-crate v0.1.0 (yanked)\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    let entry = &result.entries[0];
    assert_eq!(entry.name(), "old-crate");
    assert_eq!(entry.from(), Some("0.1.0"));
    assert!(entry.to().is_none());
}

/// The version position is validated: `(locked)`, `latest`, `???` and a bare `v` (which
/// would publish `Some("")`) are all rejected.
#[test]
fn non_version_shaped_token_is_never_published_as_a_version() {
    for (stderr, why) in [
        ("      Adding foo v\n", "a bare `v` must not become an empty version"),
        (
            "      Adding new-crate (locked) v0.1.0\n",
            "an annotation in the version position must not become the version",
        ),
        ("    Updating serde v1.0.0 -> latest\n", "`latest` is not a version"),
        ("    Removing old-crate ???\n", "`???` is not a version"),
    ] {
        let result = parse_update_output(stderr.as_bytes());
        assert!(result.entries.is_empty(), "{why}: got {:?}", result.entries);
    }
}

/// A rejected version still warns, though `Adding foo v` has no `v<digit>` token.
#[test]
fn non_version_shaped_token_reaches_a_warn() {
    for stderr in [
        "      Adding foo v\n",
        "      Adding new-crate (locked) v0.1.0\n",
        "    Updating serde v1.0.0 -> latest\n",
    ] {
        let logged = capture_warn(|| {
            let result = parse_update_output(stderr.as_bytes());
            assert!(result.entries.is_empty(), "expected empty: {:?}", result.entries);
        });
        assert!(
            logged.contains("WARN"),
            "a rejected version must be logged: {stderr:?}; got {logged:?}"
        );
    }
}

/// Real non-action `Updating` lines (git repositories, index progress) stay silent.
#[test]
fn non_action_updating_lines_stay_silent() {
    let logged = capture_warn(|| {
        let stderr = b"\
    Updating crates.io index
    Updating git repository `https://github.com/owner/repo`
";
        let result = parse_update_output(stderr);
        assert!(result.entries.is_empty(), "expected empty: {:?}", result.entries);
    });
    assert!(logged.trim().is_empty(), "non-action Updating lines must not warn; got {logged:?}");
}

#[test]
fn parse_multiple_updates_same_crate() {
    let stderr = b"\
    Updating serde v1.0.0 -> v1.0.1
    Updating serde_derive v1.0.0 -> v1.0.1
    Updating serde_json v1.0.0 -> v1.0.1
";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 3);
    assert_eq!(result.update_count, 3);
    assert_eq!(result.add_count, 0);
    assert_eq!(result.remove_count, 0);
}

#[test]
fn parse_skips_note_lines() {
    let stderr = b"\
note: pass `--verbose` to see more
    Updating serde v1.0.0 -> v1.0.1
";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
}

#[test]
fn parse_skips_blank_lines() {
    let stderr = b"\n\n    Updating serde v1.0.0 -> v1.0.1\n\n";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
}

#[test]
fn strip_ansi_no_escape_codes() {
    let input = "plain text";
    assert_eq!(strip_ansi_preserving_raw(input), "plain text");
}

#[test]
fn strip_ansi_multiple_consecutive_codes() {
    let input = "\x1b[1m\x1b[32m\x1b[4mtext\x1b[0m";
    assert_eq!(strip_ansi_preserving_raw(input), "text");
}

#[test]
fn strip_ansi_at_boundaries() {
    let input = "\x1b[31mhello\x1b[0m";
    assert_eq!(strip_ansi_preserving_raw(input), "hello");
}

#[test]
fn strip_v_prefix_empty_string() {
    assert_eq!(strip_v_prefix(""), "");
}

#[test]
fn strip_v_prefix_just_v() {
    assert_eq!(strip_v_prefix("v"), "");
}

#[test]
fn parse_updating_line_with_various_index_names() {
    // "Updating github.com index" should also be skipped
    let stderr = b"    Updating github.com index\n";
    let result = parse_update_output(stderr);
    assert!(result.entries.is_empty(), "expected empty: {:?}", result.entries);
}

/// A crate whose name contains `index` (`indexer`, `reindex`) is a real update, not noise.
#[test]
fn parse_update_for_crate_name_containing_index_is_not_dropped() {
    let stderr = b"\
    Updating crates.io index
    Updating indexer v1.0.0 -> v1.0.1
    Updating index-map v0.4.0 -> v0.5.0
    Updating reindex v2.0.0 -> v2.0.1
";
    let result = parse_update_output(stderr);
    assert_eq!(
        result.entries.len(),
        3,
        "all three crates whose names contain 'index' must be parsed"
    );
    assert_eq!(result.update_count, 3);
    let names: Vec<&str> = result.entries.iter().map(UpdateEntry::name).collect();
    assert_eq!(names, vec!["indexer", "index-map", "reindex"]);
    // Sanity-check the index-noise line is still filtered (no entry with that shape).
    assert!(!result.entries.iter().any(|e| e.name() == "crates.io"));
}

/// Alternate-registry index-progress lines (parenthesised suffix) are noise.
#[test]
fn parse_skips_alternate_registry_index_progress_line() {
    let stderr = b"    Updating crates.io index (sparse+https://index.crates.io/)\n";
    let result = parse_update_output(stderr);
    assert!(
        result.entries.is_empty(),
        "alternate-registry index-progress line must remain filtered"
    );
}

/// The 2-token `Updating crates.io` progress form is noise and does not warn as drift.
#[test]
fn parse_skips_two_token_updating_registry_form_no_warn() {
    let logged = capture_warn(|| {
        let stderr = b"    Updating crates.io\n";
        let result = parse_update_output(stderr);
        assert!(
            result.entries.is_empty(),
            "2-token Updating <registry> must be filtered as index-progress noise"
        );
    });
    assert!(
        !logged.contains("possible format drift"),
        "2-token Updating <registry> must not trigger a format-drift warn; got {logged:?}"
    );
}

#[test]
fn update_action_serialization() {
    let update = serde_json::to_value(UpdateAction::Update).unwrap();
    assert_eq!(update, "update");
    let downgrade = serde_json::to_value(UpdateAction::Downgrade).unwrap();
    assert_eq!(downgrade, "downgrade");
    let add = serde_json::to_value(UpdateAction::Add).unwrap();
    assert_eq!(add, "add");
    let remove = serde_json::to_value(UpdateAction::Remove).unwrap();
    assert_eq!(remove, "remove");
}

#[test]
fn update_action_deserialization() {
    let update: UpdateAction = serde_json::from_str("\"update\"").unwrap();
    assert_eq!(update, UpdateAction::Update);
    let downgrade: UpdateAction = serde_json::from_str("\"downgrade\"").unwrap();
    assert_eq!(downgrade, UpdateAction::Downgrade);
    let add: UpdateAction = serde_json::from_str("\"add\"").unwrap();
    assert_eq!(add, UpdateAction::Add);
    let remove: UpdateAction = serde_json::from_str("\"remove\"").unwrap();
    assert_eq!(remove, UpdateAction::Remove);
}

/// A cached payload lacking `downgrade_count` still deserializes.
#[test]
fn cargo_update_result_deserialization() {
    let json = serde_json::json!({
        "entries": [
            {"action": "update", "name": "serde", "from": "1.0.0", "to": "1.0.1"}
        ],
        "update_count": 1,
        "add_count": 0,
        "remove_count": 0
    });
    let result: CargoUpdateResult = serde_json::from_value(json).unwrap();
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.entries[0].action(), UpdateAction::Update);
    assert_eq!(result.update_count, 1);
    assert_eq!(result.downgrade_count, 0);
}

/// Every variant serializes to the JSON shape the about page caches, and round-trips.
#[test]
fn update_entry_serde_per_action() {
    let cases = [
        (
            UpdateEntry::Update { name: "serde".into(), from: "1.0.0".into(), to: "1.0.1".into() },
            serde_json::json!({"action": "update", "name": "serde", "from": "1.0.0", "to": "1.0.1"}),
        ),
        (
            UpdateEntry::Downgrade {
                name: "serde".into(),
                from: "1.0.220".into(),
                to: "1.0.219".into(),
            },
            serde_json::json!({"action": "downgrade", "name": "serde", "from": "1.0.220", "to": "1.0.219"}),
        ),
        (
            UpdateEntry::Add { name: "new-crate".into(), to: "0.1.0".into() },
            serde_json::json!({"action": "add", "name": "new-crate", "to": "0.1.0"}),
        ),
        (
            UpdateEntry::Remove { name: "old-crate".into(), from: "0.2.0".into() },
            serde_json::json!({"action": "remove", "name": "old-crate", "from": "0.2.0"}),
        ),
    ];
    for (entry, json) in cases {
        assert_eq!(serde_json::to_value(&entry).unwrap(), json);
        let back: UpdateEntry = serde_json::from_value(json).unwrap();
        assert_eq!(back, entry);
    }
}

/// A cached payload whose action and versions disagree fails or normalizes, never invalid.
#[test]
fn update_entry_rejects_or_normalizes_mismatched_presence() {
    // A version the action requires is missing or null: fails.
    assert!(serde_json::from_value::<UpdateEntry>(serde_json::json!({
        "action": "update", "name": "serde", "from": "1.0.0", "to": null
    }))
    .is_err());
    assert!(serde_json::from_value::<UpdateEntry>(serde_json::json!({
        "action": "update", "name": "serde", "from": "1.0.0"
    }))
    .is_err());
    assert!(serde_json::from_value::<UpdateEntry>(serde_json::json!({
        "action": "add", "name": "new-crate", "from": "1.0.0", "to": null
    }))
    .is_err());
    assert!(serde_json::from_value::<UpdateEntry>(serde_json::json!({
        "action": "remove", "name": "old-crate", "from": null, "to": "0.2.0"
    }))
    .is_err());

    // A version foreign to the action is ignored.
    let normalized: UpdateEntry = serde_json::from_value(serde_json::json!({
        "action": "add", "name": "new-crate", "from": "1.0.0", "to": "0.1.0"
    }))
    .unwrap();
    assert_eq!(normalized, UpdateEntry::Add { name: "new-crate".into(), to: "0.1.0".into() });
    assert_eq!(normalized.from(), None);
}

/// Build an `Output` with a raw wait status, so the provider runs without spawning cargo.
#[cfg(unix)]
fn output_with(raw_status: i32, stdout: &[u8], stderr: &[u8]) -> Output {
    use std::os::unix::process::ExitStatusExt;
    Output {
        status: std::process::ExitStatus::from_raw(raw_status),
        stdout: stdout.to_vec(),
        stderr: stderr.to_vec(),
    }
}

/// The non-zero-exit error Debug-formats the stderr tail so C0 bytes from a poisoned crate
/// cannot forge log records; driven through the production `interpret_output`.
#[cfg(unix)]
#[test]
fn non_zero_exit_stderr_tail_debug_escapes_control_bytes() {
    let stderr_bytes = b"warn: ok\nerror: \x1b[31mhi\x1b[0m\x00bye\n";
    let output = output_with(101 << 8, b"", stderr_bytes);

    let err = interpret_output(&output).expect_err("non-zero exit must be an error");
    let rendered = format!("{err:#}");

    assert!(rendered.contains("101"), "exit status must reach the operator: {rendered}");
    assert!(!rendered.contains('\u{1b}'), "ANSI ESC must not survive in: {rendered:?}");
    assert!(!rendered.contains('\u{0}'), "NUL must not survive in: {rendered:?}");
    assert!(
        !rendered.contains('\n'),
        "embedded stderr newlines must be Debug-escaped: {rendered:?}"
    );
    assert!(rendered.contains("hi"), "expected stderr context preserved: {rendered}");
}

/// A non-zero exit must never be reported as "no updates available".
#[cfg(unix)]
#[test]
fn non_zero_exit_never_reports_an_empty_result() {
    let output = output_with(1 << 8, b"", b"error: could not lock Cargo.lock\n");
    assert!(
        interpret_output(&output).is_err(),
        "a failed invocation must not deserialize as an empty result"
    );
}

/// The dry-run report is on stderr; the stdout here would parse to a different answer.
#[cfg(unix)]
#[test]
fn success_branch_parses_stderr_not_stdout() {
    let output = output_with(
        0,
        b"    Updating wrong-stream v9.9.9 -> v9.9.10\n",
        b"    Updating serde v1.0.0 -> v1.0.1\n      Adding new-dep v0.5.0\n",
    );

    let json = interpret_output(&output).expect("success path must produce JSON");
    assert_eq!(json["update_count"], 1);
    assert_eq!(json["add_count"], 1);
    assert_eq!(json["remove_count"], 0);
    assert_eq!(json["downgrade_count"], 0);
    let entries = json["entries"].as_array().expect("entries array");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["name"], "serde");
    assert_eq!(entries[0]["action"], "update");
    assert_eq!(entries[0]["from"], "1.0.0");
    assert_eq!(entries[0]["to"], "1.0.1");
    assert_eq!(entries[1]["name"], "new-dep");
    assert_eq!(entries[1]["action"], "add");
}

/// A `RunError` is wrapped with `.context`, keeping its source chain.
#[test]
fn provide_wraps_run_error_with_context_preserving_source_chain() {
    use ops_core::subprocess::RunError;
    use std::error::Error as _;
    use std::io;

    let underlying = RunError::Io(io::Error::new(io::ErrorKind::NotFound, "no cargo"));
    let mapped = map_run_error(underlying);

    assert!(
        format!("{mapped:#}").contains("cargo update --dry-run failed"),
        "expected context message in display; got {mapped:#}"
    );

    let mut source: Option<&(dyn std::error::Error + 'static)> = mapped.source();
    let mut found_run_error = false;
    while let Some(cause) = source {
        if cause.downcast_ref::<RunError>().is_some() {
            found_run_error = true;
            break;
        }
        source = cause.source();
    }
    assert!(
        found_run_error,
        "the error chain must still contain the original RunError; got {mapped:?}"
    );
}

/// Pins argv, working directory, timeout and label without spawning cargo.
#[test]
fn cargo_update_invocation_is_pinned() {
    let dir = Path::new("/tmp/some-workspace");
    let invocation = cargo_update_invocation(dir);
    assert_eq!(invocation.args, ["update", "--dry-run"]);
    assert_eq!(invocation.working_dir, dir);
    assert_eq!(invocation.timeout, Duration::from_secs(120));
    assert_eq!(invocation.label, "cargo update --dry-run");
    assert_eq!(CARGO_UPDATE_TIMEOUT, Duration::from_secs(120));
}

#[test]
fn schema_has_expected_fields() {
    use ops_extension::DataProvider;
    let schema = CargoUpdateProvider.schema();
    assert_eq!(schema.fields.len(), 5);
    let field_names: Vec<&str> = schema.fields.iter().map(|f| f.name).collect();
    assert!(field_names.contains(&"entries"));
    assert!(field_names.contains(&"update_count"));
    assert!(field_names.contains(&"downgrade_count"));
    assert!(field_names.contains(&"add_count"));
    assert!(field_names.contains(&"remove_count"));
}

#[test]
fn parse_only_adds() {
    let stderr = b"\
      Adding dep-a v0.1.0
      Adding dep-b v0.2.0
      Adding dep-c v0.3.0
";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 3);
    assert_eq!(result.add_count, 3);
    assert_eq!(result.update_count, 0);
    assert_eq!(result.remove_count, 0);
}

#[test]
fn parse_only_removes() {
    let stderr = b"\
    Removing dep-a v0.1.0
    Removing dep-b v0.2.0
";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 2);
    assert_eq!(result.remove_count, 2);
    assert_eq!(result.update_count, 0);
    assert_eq!(result.add_count, 0);
}

#[test]
fn parse_ignores_unknown_lines() {
    let stderr = b"\
    Compiling something
    Finished something
    Updating serde v1.0.0 -> v1.0.1
";
    let result = parse_update_output(stderr);
    assert_eq!(result.entries.len(), 1);
    assert_eq!(result.entries[0].name(), "serde");
}

/// `strip_ansi` round-trips non-ASCII UTF-8; byte-wise `as char` casts would corrupt it.
#[test]
fn strip_ansi_round_trips_non_ascii() {
    let input = "café — naïve résumé 日本語";
    assert_eq!(strip_ansi_preserving_raw(input), input);
}

/// ANSI sequences are removed even next to non-ASCII text.
#[test]
fn strip_ansi_removes_csi_around_unicode() {
    let input = "\x1b[31mcafé\x1b[0m";
    assert_eq!(strip_ansi_preserving_raw(input), "café");
}

/// A non-ASCII char after a CSI is never taken for its final byte.
#[test]
fn strip_ansi_csi_termination_is_byte_safe() {
    // ESC [ 1 ; 31 m  followed by a non-ASCII char.
    let input = "\x1b[1;31m日本語";
    assert_eq!(strip_ansi_preserving_raw(input), "日本語");
}

/// A CSI truncated at EOF keeps its bytes and the text before it rather than swallowing
/// everything to EOF.
#[test]
fn strip_ansi_truncated_csi_preserves_leading_text() {
    let input = "foo\x1b[3";
    let out = strip_ansi_preserving_raw(input);
    assert!(
        out.contains("foo"),
        "strip_ansi must not silently swallow `foo` on truncated CSI; got {out:?}"
    );
    assert_eq!(out, "foo\x1b[3");
}

/// Text after an orphan `\x1b[` survives: the scan is capped at 64 bytes.
#[test]
fn strip_ansi_truncated_csi_does_not_swallow_trailing_text() {
    // `\x1b[` with parameter bytes only (no final 0x40..=0x7E), then EOF.
    let input = "\x1b[123";
    let out = strip_ansi_preserving_raw(input);
    // `123` are valid CSI parameter bytes; only the cap stops them being consumed.
    assert!(
        out.contains('1') && out.contains('2') && out.contains('3'),
        "strip_ansi must not silently drop CSI-parameter-shaped trailing bytes on EOF; got {out:?}"
    );
}

/// A truncated OSC is bounded the same way.
#[test]
fn strip_ansi_truncated_osc_preserves_trailing_text() {
    let input = "foo\x1b]8;;https://example.com";
    let out = strip_ansi_preserving_raw(input);
    assert!(
        out.contains("foo") && out.contains("example.com"),
        "truncated OSC must not swallow text; got {out:?}"
    );
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    /// Text with no escape introducer (7-bit or C1), so the strip must be the identity.
    fn escape_free_text() -> impl Strategy<Value = String> {
        any::<String>().prop_filter("must contain no escape introducer", |s| {
            !s.chars().any(|c| {
                matches!(
                    c,
                    '\u{1b}' | '\u{90}' | '\u{98}' | '\u{9b}' | '\u{9d}' | '\u{9e}' | '\u{9f}'
                )
            })
        })
    }

    /// A complete, well-formed CSI sequence.
    fn csi_sequence() -> impl Strategy<Value = String> {
        "[0-9;]{0,6}".prop_map(|params| format!("\u{1b}[{params}m"))
    }

    fn crate_name() -> impl Strategy<Value = String> {
        "[a-z][a-z0-9_-]{0,12}"
    }

    fn version() -> impl Strategy<Value = String> {
        "[0-9]{1,3}\\.[0-9]{1,3}\\.[0-9]{1,3}"
    }

    proptest! {
        /// Arbitrary bytes never panic the parser and always terminate.
        #[test]
        fn parse_update_output_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..1024)) {
            let result = parse_update_output(&bytes);
            // Counts must describe `entries`; `saturating_add` is for the arithmetic lint.
            let total = result
                .update_count
                .saturating_add(result.downgrade_count)
                .saturating_add(result.add_count)
                .saturating_add(result.remove_count);
            prop_assert_eq!(result.entries.len(), total);
        }

        /// The counts agree with `entries` for real line shapes too.
        #[test]
        fn counts_match_entries_for_line_shaped_input(
            lines in proptest::collection::vec(
                prop_oneof![
                    (crate_name(), version(), version())
                        .prop_map(|(n, a, b)| format!("    Updating {n} v{a} -> v{b}")),
                    (crate_name(), version(), version())
                        .prop_map(|(n, a, b)| format!(" Downgrading {n} v{a} -> v{b}")),
                    (crate_name(), version()).prop_map(|(n, v)| format!("      Adding {n} v{v}")),
                    (crate_name(), version()).prop_map(|(n, v)| format!("    Removing {n} v{v}")),
                    Just("    Updating crates.io index".to_string()),
                    Just("    Locking 3 packages".to_string()),
                    Just("warning: something".to_string()),
                ],
                0..12,
            ),
        ) {
            let stderr = lines.join("\n");
            let result = parse_update_output(stderr.as_bytes());
            // `saturating_add` is for the arithmetic lint; the counts are line counts.
            let total = result
                .update_count
                .saturating_add(result.downgrade_count)
                .saturating_add(result.add_count)
                .saturating_add(result.remove_count);
            prop_assert_eq!(result.entries.len(), total);
        }

        /// `strip_ansi` is the identity on escape-free input, non-ASCII included.
        #[test]
        fn strip_ansi_is_identity_without_escapes(s in escape_free_text()) {
            let out = strip_ansi_preserving_raw(&s);
            prop_assert_eq!(out.as_ref(), s.as_str());
        }

        /// Visible text interleaved with complete CSI sequences comes back exactly.
        #[test]
        fn strip_ansi_removes_every_complete_csi(
            chunks in proptest::collection::vec(
                ("[a-zA-Z0-9 ._-]{0,12}", csi_sequence()),
                0..8,
            ),
        ) {
            let mut input = String::new();
            let mut expected = String::new();
            for (text, csi) in &chunks {
                input.push_str(text);
                input.push_str(csi);
                expected.push_str(text);
            }
            let out = strip_ansi_preserving_raw(&input);
            prop_assert_eq!(out.as_ref(), expected.as_str());
            prop_assert!(!out.contains('\x1b'));
        }

        /// Rendering a cargo-shaped line and re-parsing it yields the entry it described.
        #[test]
        fn rendered_action_lines_round_trip(
            name in crate_name(),
            from in version(),
            to in version(),
            verb_index in 0usize..4,
        ) {
            let (line, expected) = match verb_index {
                0 => (
                    format!("    Updating {name} v{from} -> v{to}"),
                    UpdateEntry::Update { name, from, to },
                ),
                1 => (
                    format!(" Downgrading {name} v{from} -> v{to}"),
                    UpdateEntry::Downgrade { name, from, to },
                ),
                2 => (
                    format!("      Adding {name} v{to}"),
                    UpdateEntry::Add { name, to },
                ),
                _ => (
                    format!("    Removing {name} v{from}"),
                    UpdateEntry::Remove { name, from },
                ),
            };
            let result = parse_update_output(line.as_bytes());
            prop_assert_eq!(result.entries.len(), 1);
            prop_assert_eq!(&result.entries[0], &expected);
        }
    }
}

/// Cargo's `(available: vX)` note on an `Updating` line is healthy output, not drift.
#[test]
fn available_annotation_parses_without_warn() {
    let logged = capture_warn(|| {
        let result =
            parse_update_output(b"    Updating comfy-table v7.1.4 -> v7.2.2 (available: v8.0.1)\n");
        assert_eq!(result.update_count, 1);
        let entry = &result.entries[0];
        assert_eq!(entry.name(), "comfy-table");
        assert_eq!(entry.from(), Some("7.1.4"));
        assert_eq!(entry.to(), Some("7.2.2"));
    });
    assert!(
        !logged.contains("unexpected trailing tokens"),
        "the standard (available: vX) annotation must not warn; got {logged:?}"
    );

    // Any other annotation is still drift and still warns.
    let logged = capture_warn(|| {
        let result = parse_update_output(b"    Updating serde v1.0.0 -> v1.0.1 (yanked)\n");
        assert_eq!(result.update_count, 1);
    });
    assert!(
        logged.contains("unexpected trailing tokens"),
        "an unknown annotation must still warn; got {logged:?}"
    );
}

/// Every note shape cargo appends parses without the drift warn, on `Adding` and `Updating`.
#[test]
fn cargo_annotation_shapes_parse_without_warn() {
    let updating = [
        "    Updating jiff v0.2.35 -> v0.2.46 (available: v1.0.1, requires Rust 1.85)\n",
        "    Updating jiff v0.2.35 -> v0.2.46 (requires Rust 1.85)\n",
        "    Updating jiff v0.2.35 -> v0.2.46 (available: v1.0.1, published 3 days ago)\n",
        "    Updating jiff v0.2.35 -> v0.2.46 (available: v1.0.1, requires Rust 1.85, published 3 days ago)\n",
        "    Updating jiff v0.2.35 -> v0.2.46 (published 2 days ago, minimum age 7 days)\n",
    ];
    for line in updating {
        let logged = capture_warn(|| {
            let result = parse_update_output(line.as_bytes());
            assert_eq!(result.entries.len(), 1, "{line:?}");
            let entry = &result.entries[0];
            assert_eq!(entry.name(), "jiff");
            assert_eq!(entry.from(), Some("0.2.35"));
            assert_eq!(entry.to(), Some("0.2.46"));
        });
        assert!(
            !logged.contains("unexpected trailing tokens"),
            "cargo note on {line:?} must not warn; got {logged:?}"
        );
    }

    let adding = [
        "      Adding foo v0.1.0 (available: v0.2.0)\n",
        "      Adding foo v0.1.0 (available: v0.2.0, requires Rust 1.85)\n",
        "      Adding foo v0.1.0 (requires Rust 1.85)\n",
    ];
    for line in adding {
        let logged = capture_warn(|| {
            let result = parse_update_output(line.as_bytes());
            assert_eq!(result.entries.len(), 1, "{line:?}");
            let entry = &result.entries[0];
            assert_eq!(entry.name(), "foo");
            assert_eq!(entry.to(), Some("0.1.0"));
            assert!(entry.from().is_none());
        });
        assert!(
            !logged.contains("unexpected trailing tokens"),
            "cargo note on {line:?} must not warn; got {logged:?}"
        );
    }
}

/// Near misses of cargo's note shapes are still format drift and still warn.
#[test]
fn malformed_cargo_annotation_still_warns() {
    let lines = [
        "    Updating serde v1.0.0 -> v1.0.1 (available: v2.0.0, frobnicated)\n",
        "    Updating serde v1.0.0 -> v1.0.1 (available: latest)\n",
        "    Updating serde v1.0.0 -> v1.0.1 (requires Rust 1.85) extra\n",
        "    Updating serde v1.0.0 -> v1.0.1 (requires Rust)\n",
        "    Updating serde v1.0.0 -> v1.0.1 (available: v2.0.0, requires Rust 1.85, requires Rust 1.86)\n",
        "      Adding foo v0.1.0 (published 3 days ago\n",
    ];
    for line in lines {
        let logged = capture_warn(|| {
            let result = parse_update_output(line.as_bytes());
            assert_eq!(result.entries.len(), 1, "{line:?}");
        });
        assert!(
            logged.contains("unexpected trailing tokens"),
            "malformed note on {line:?} must warn; got {logged:?}"
        );
    }
}
