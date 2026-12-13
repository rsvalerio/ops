//! Shared test helpers for the about extensions; the tracing-capture harness
//! lives in `ops_core::test_utils`.

/// Assert `value`'s `Debug` rendering escapes control characters: no raw newline
/// or ANSI ESC, and the escaped `\n` is present.
///
/// # Panics
///
/// If the rendering leaks a raw newline or ANSI escape.
pub fn assert_debug_escapes_control_chars<T: std::fmt::Debug>(value: T) {
    let rendered = format!("{value:?}");
    assert_rendered_escapes_control_chars(&rendered);
    assert!(rendered.contains("\\n"), "expected escaped newline in Debug rendering: {rendered}");
}

/// The rendered-string half of [`assert_debug_escapes_control_chars`], for captured
/// `tracing` records (trim the record's trailing newline first).
///
/// # Panics
///
/// If `rendered` carries a raw newline or a raw ANSI `ESC`.
pub fn assert_rendered_escapes_control_chars(rendered: &str) {
    assert!(!rendered.contains('\n'), "raw newline leaked into rendered output: {rendered}");
    assert!(!rendered.contains('\u{1b}'), "raw ANSI ESC leaked into rendered output: {rendered}");
}

/// Write `content` to `path`, creating any missing parent directories.
///
/// # Panics
///
/// If the parent directories cannot be created or the file cannot be written.
pub fn write_file(path: &std::path::Path, content: &str) {
    // Library code where `unwrap`/`expect`/`panic!` are banned, so failures go
    // through `assert!`.
    if let Some(parent) = path.parent() {
        let created = std::fs::create_dir_all(parent);
        assert!(created.is_ok(), "create fixture dir {}: {:?}", parent.display(), created.err());
    }
    let written = std::fs::write(path, content);
    assert!(written.is_ok(), "write fixture file {}: {:?}", path.display(), written.err());
}
