//! Tests for `interpret_upgrade_output`'s exit-code and drift contract.

use super::*;

#[test]
fn interpret_upgrade_output_errs_on_exit_one() {
    let stderr = b"error: failed to update registry: connection timed out\n";
    let result = interpret_upgrade_output(Some(1), b"", stderr);
    let err = result.expect_err("non-zero exit must surface");
    let msg = err.to_string();
    assert!(msg.contains("status 1"), "expected exit-1 in error: {msg}");
    assert!(msg.contains("connection timed out"), "stderr tail must be preserved: {msg}");
}

/// Exit 101 is a cargo or subtool panic.
#[test]
fn interpret_upgrade_output_errs_on_exit_one_oh_one() {
    let stderr = b"thread 'main' panicked at 'assertion failed: ...'\n";
    let result = interpret_upgrade_output(Some(101), b"", stderr);
    let err = result.expect_err("panic exit must surface");
    let msg = err.to_string();
    assert!(msg.contains("status 101"), "expected exit-101 in error: {msg}");
    assert!(msg.contains("panicked"), "stderr tail must be preserved: {msg}");
}

#[test]
fn interpret_upgrade_output_errs_on_signal_kill() {
    let result = interpret_upgrade_output(None, b"", b"");
    let err = result.expect_err("None exit must surface");
    assert!(err.to_string().contains("signal"), "error must name signal-kill case, got: {err}");
}

#[test]
fn interpret_upgrade_output_parses_on_clean_exit() {
    let stdout = b"name   old req compatible latest  new req note\n\
                   ====   ======= ========== ======  ======= ====\n\
                   serde  1.0.100 1.0.228    1.0.228 1.0.228\n";
    let result = interpret_upgrade_output(Some(0), stdout, b"").expect("clean exit must parse");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].name, "serde");
}

/// A renamed header with a real separator would still align rows; it must fail closed.
#[test]
fn interpret_upgrade_output_bails_on_unrecognised_header_with_separator() {
    let stdout = b"Package Current Req Available Latest  Pinned Note\n\
                   ======= =========== ========= ======  ====== ====\n\
                   serde   1.0.100     1.0.228   1.0.228 1.0.228\n";

    let (logged, result) = crate::test_support::capture_tracing(tracing::Level::WARN, || {
        interpret_upgrade_output(Some(0), stdout, b"")
    });

    let err = result
        .expect_err("renamed header with separator must bail, not silently parse as authoritative");
    let msg = err.to_string();
    assert!(
        msg.contains("header") && (msg.contains("not recognised") || msg.contains("drift")),
        "error must call out header-drift; got: {msg}"
    );
    assert!(
        logged.contains("no recognised header line"),
        "expected a header-drift warn; got: {logged}"
    );
}

/// Re-arming `columns` to `None` here would drop every following row.
#[test]
fn parse_upgrade_table_repeat_header_keeps_columns() {
    let stdout = "\
name   old req compatible latest  new req
====   ======= ========== ======  =======
serde  1.0.100 1.0.228    1.0.228 1.0.228
name   old req compatible latest  new req
tokio  1.35.0  1.38.0     1.38.0  1.38.0
";
    let entries = parse_upgrade_table(stdout);
    assert_eq!(entries.len(), 2, "second header must not drop subsequent rows; got: {entries:?}");
    assert_eq!(entries[0].name, "serde");
    assert_eq!(entries[1].name, "tokio");
}

#[test]
fn interpret_upgrade_output_bails_on_row_shape_drift() {
    // Every body row fills only 3 columns.
    let stdout = b"name   old req compatible latest  new req\n\
                   ====   ======= ========== ======  =======\n\
                   serde  1.0.100 1.0.228\n\
                   tokio  1.35.0  1.38.0\n";

    let result = interpret_upgrade_output(Some(0), stdout, b"");
    let err = result.expect_err("row-shape drift must bail, not silently parse as authoritative");
    let msg = err.to_string();
    assert!(
        msg.contains("row-shape") || msg.contains("body row"),
        "error must call out row-shape drift; got: {msg}"
    );
}

/// An all-or-nothing check would miss most rows failing while one parses.
#[test]
fn interpret_upgrade_output_bails_on_partial_row_loss() {
    let stdout = b"name   old req compatible latest  new req\n\
                   ====   ======= ========== ======  =======\n\
                   serde  1.0.100 1.0.228    1.0.228 1.0.228\n\
                   bad-a  1.0.0   1.0.1\n\
                   bad-b  2.0.0   2.0.1\n\
                   bad-c  3.0.0   3.0.1\n";

    let result = interpret_upgrade_output(Some(0), stdout, b"");
    let err = result.expect_err("partial row loss must bail, not return the survivor");
    let msg = err.to_string();
    assert!(
        msg.contains("4 body row(s)") && msg.contains("1 filled") && msg.contains("3 dropped"),
        "error must report the seen/parsed counts; got: {msg}"
    );
}

/// One dropped row among four or more is forward drift (a footer that never filled
/// five columns).
#[test]
fn interpret_upgrade_output_tolerates_one_dropped_row_among_many() {
    let stdout = b"name   old req compatible latest  new req\n\
                   ====   ======= ========== ======  =======\n\
                   serde  1.0.100 1.0.228    1.0.228 1.0.228\n\
                   anyio  1.0.0   1.0.1\n\
                   tokio  1.35.0  1.38.0     1.38.0  1.38.0\n\
                   clap   3.0.0   3.2.25     4.6.0   3.2.25\n";

    let result = interpret_upgrade_output(Some(0), stdout, b"")
        .expect("1-in-4 dropped rows must stay tolerated");
    assert_eq!(result.len(), 3);
}

/// Preamble lines before the header must not feed `body_lines`.
#[test]
fn interpret_upgrade_output_preamble_does_not_inflate_body_lines() {
    let stdout = b"Updating crates.io index\n\
                   Some other preamble line\n\
                   name   old req compatible latest  new req\n\
                   ====   ======= ========== ======  =======\n";
    let result = interpret_upgrade_output(Some(0), stdout, b"")
        .expect("preamble + header + separator + zero body rows must be Ok");
    assert!(result.is_empty(), "expected empty: {result:?}");
}

/// The other drift checks are gated on `saw_separator`, so this is the only guard here.
#[test]
fn interpret_upgrade_output_bails_on_missing_separator() {
    // e.g. cargo-edit switching to a box-drawing table.
    let stdout = b"name   old req compatible latest  new req\n\
                   serde  1.0.100 1.0.228    1.0.228 1.0.228\n\
                   tokio  1.35.0  1.38.0     1.38.0  1.38.0\n";

    let (logged, result) = crate::test_support::capture_tracing(tracing::Level::WARN, || {
        interpret_upgrade_output(Some(0), stdout, b"")
    });

    let err = result.expect_err("missing separator must bail, not score as `no upgrades`");
    let msg = err.to_string();
    assert!(msg.contains("separator"), "error must name the missing-separator case; got: {msg}");
    assert!(
        !msg.contains("header line was not recognised") && !msg.contains("5 fixed columns"),
        "missing-separator message must not read as header or row-shape drift; got: {msg}"
    );
    assert!(
        logged.contains("no `====` separator"),
        "expected the separator-drift warn to survive; got: {logged}"
    );
}

/// Empty output is "no upgrades", not drift.
#[test]
fn interpret_upgrade_output_empty_stdout_is_not_separator_drift() {
    let result =
        interpret_upgrade_output(Some(0), b"", b"").expect("empty stdout must stay Ok([])");
    assert!(result.is_empty(), "expected empty: {result:?}");
}

/// The stderr tail is Debug-escaped so ANSI or newlines cannot forge log records.
#[test]
fn interpret_upgrade_output_unrecognised_exit_debug_escapes_stderr_tail() {
    let stderr = b"warn\nerror: \x1b[31mhi\x1b[0m\nbye\n";
    let result = interpret_upgrade_output(Some(7), b"", stderr);
    let err = result.expect_err("unrecognised exit must surface");
    let msg = err.to_string();
    assert!(!msg.contains('\u{1b}'), "ANSI ESC must not survive in: {msg:?}");
    assert!(
        msg.contains("\\n") || !msg.contains('\n'),
        "stderr newlines must be escaped or stripped: {msg:?}"
    );
}
