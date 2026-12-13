//! SQL security validation functions for path and identifier safety.
//!
//! Identifiers are interpolated, so [`quoted_ident`] validates them; paths are
//! only ever bound, so the path checks are semantic, not injection defence.

use std::path::Path;
use thiserror::Error;

/// A path or identifier failed shared SQL-validation.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SqlError {
    /// The path contains a control character.
    #[error("invalid character in path: {0:?}")]
    InvalidPathChar(char),
    /// The path contains a parent-directory (`..`) component.
    #[error("path traversal not allowed: {}", .0.display())]
    PathTraversalNotAllowed(std::path::PathBuf),
    /// The identifier does not match the `[a-zA-Z_][a-zA-Z0-9_]*` shape.
    #[error("invalid SQL identifier: {0:?}")]
    InvalidIdentifier(String),
    /// The path is not valid UTF-8.
    #[error("path is not valid UTF-8: {0:?}")]
    InvalidUtf8Path(std::ffi::OsString),
    /// The path is the empty string.
    #[error("path is empty")]
    EmptyPath,
}

/// Validate that a string is a safe SQL identifier (`[a-zA-Z_][a-zA-Z0-9_]*`).
///
/// # Errors
///
/// [`SqlError::InvalidIdentifier`] if `name` is empty, starts with anything
/// other than an ASCII letter or `_`, or contains a character outside
/// `[A-Za-z0-9_]`.
pub fn validate_identifier(name: &str) -> Result<(), SqlError> {
    if is_valid_identifier_const(name) {
        Ok(())
    } else {
        Err(SqlError::InvalidIdentifier(name.to_string()))
    }
}

/// Const-validated wrapper for SQL identifiers: an invalid literal is a build
/// error, and the quoted form is safe to interpolate.
#[derive(Debug, Clone, Copy)]
pub struct TableName(&'static str);

impl TableName {
    /// Const-validating constructor.
    ///
    /// # Panics
    ///
    /// If `s` is not a valid SQL identifier (a compile error in `const`).
    #[must_use]
    pub const fn from_static(s: &'static str) -> Self {
        assert!(
            is_valid_identifier_const(s),
            "TableName::from_static requires a valid SQL identifier ([A-Za-z_][A-Za-z0-9_]*)"
        );
        Self(s)
    }

    /// Recover the validated identifier text (e.g. for diagnostics).
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        self.0
    }

    /// Render the double-quoted SQL form.
    #[must_use]
    pub fn quoted(&self) -> String {
        format!("\"{}\"", self.0)
    }
}

/// The identifier rule, `[A-Za-z_][A-Za-z0-9_]*`; every identifier check in
/// the crate goes through it so they cannot drift apart.
pub(super) const fn is_valid_identifier_const(s: &str) -> bool {
    match s.as_bytes() {
        [first, rest @ ..] => {
            (first.is_ascii_alphabetic() || *first == b'_') && is_identifier_tail(rest)
        }
        [] => false,
    }
}

/// `true` when every byte is `[A-Za-z0-9_]` (vacuously for an empty slice).
pub(super) const fn is_identifier_tail(mut bytes: &[u8]) -> bool {
    while let [b, tail @ ..] = bytes {
        if !(b.is_ascii_alphanumeric() || *b == b'_') {
            return false;
        }
        bytes = tail;
    }
    true
}

/// Validate `name` and return a double-quoted SQL identifier in one step.
///
/// # Errors
///
/// [`SqlError::InvalidIdentifier`] if `name` fails `validate_identifier`.
pub fn quoted_ident(name: &str) -> Result<String, SqlError> {
    validate_identifier(name)?;
    Ok(format!("\"{name}\""))
}

/// Validate a path-like string that is passed to SQL as a bound parameter.
///
/// Semantic check, not an allowlist: only the empty string and control
/// characters (which corrupt logs and prefix matches) are rejected.
///
/// # Errors
///
/// [`SqlError::EmptyPath`] if `path` is empty, or
/// [`SqlError::InvalidPathChar`] if it contains a control character.
pub fn validate_path_chars(path: &str) -> Result<(), SqlError> {
    if path.is_empty() {
        return Err(SqlError::EmptyPath);
    }
    path.chars().find(|ch| ch.is_control()).map_or(Ok(()), |ch| Err(SqlError::InvalidPathChar(ch)))
}

/// Reject a path that contains a parent-directory (`..`) component.
///
/// # Errors
///
/// [`SqlError::PathTraversalNotAllowed`] if any component of `path` is `..`.
pub fn validate_no_traversal(path: &Path) -> Result<(), SqlError> {
    for component in path.components() {
        if matches!(component, std::path::Component::ParentDir) {
            return Err(SqlError::PathTraversalNotAllowed(path.to_path_buf()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn validate_path_chars_accepts_safe() {
        assert!(validate_path_chars("/home/user/file.json").is_ok());
        assert!(validate_path_chars("./data-1_file.txt").is_ok());
    }

    #[test]
    fn validate_path_chars_accepts_spaces() {
        assert!(validate_path_chars("/home/my user/project dir/file.json").is_ok());
    }

    #[test]
    fn validate_path_chars_accepts_punctuation_legal_in_paths() {
        for path in [
            "/home/u/My Project (old)",
            "/home/u/proj+x",
            "/home/u/@scope/ws",
            "/home/u/a;b$c`d|e<f>g",
            "C:\\Users\\file.json",
            "/tmp/foo:bar",
        ] {
            assert!(
                validate_path_chars(path).is_ok(),
                "{path:?} is a legal path and must be accepted"
            );
        }
    }

    #[test]
    fn validate_path_chars_accepts_non_ascii() {
        assert!(validate_path_chars("/home/用户/file").is_ok());
        assert!(validate_path_chars("/home/José/проект").is_ok());
    }

    #[test]
    fn validate_no_traversal_accepts_normal_path() {
        assert!(validate_no_traversal(&PathBuf::from("/home/user/data.json")).is_ok());
        assert!(validate_no_traversal(&PathBuf::from("./data/file.json")).is_ok());
    }

    #[test]
    fn validate_no_traversal_rejects_parent_dir() {
        let path = PathBuf::from("../../../etc/passwd");
        let err = validate_no_traversal(&path);
        assert!(matches!(err, Err(SqlError::PathTraversalNotAllowed(_))));
    }

    #[test]
    fn validate_no_traversal_rejects_mixed_traversal() {
        let path = PathBuf::from("/home/../etc/passwd");
        let err = validate_no_traversal(&path);
        assert!(matches!(err, Err(SqlError::PathTraversalNotAllowed(_))));
    }

    #[test]
    fn validate_identifier_accepts_simple_name() {
        assert!(validate_identifier("tokei_files").is_ok());
        assert!(validate_identifier("CrateDeps").is_ok());
        assert!(validate_identifier("_private").is_ok());
        assert!(validate_identifier("t").is_ok());
    }

    #[test]
    fn validate_identifier_rejects_empty() {
        assert!(matches!(validate_identifier(""), Err(SqlError::InvalidIdentifier(_))));
    }

    #[test]
    fn validate_identifier_rejects_leading_digit() {
        assert!(matches!(validate_identifier("1table"), Err(SqlError::InvalidIdentifier(_))));
    }

    #[test]
    fn validate_identifier_rejects_sql_injection_semicolon() {
        assert!(validate_identifier("table; DROP TABLE users").is_err());
    }

    #[test]
    fn validate_identifier_rejects_sql_comment_injection() {
        assert!(validate_identifier("table--comment").is_err());
    }

    #[test]
    fn validate_identifier_rejects_union_injection() {
        assert!(validate_identifier("t UNION SELECT * FROM secrets").is_err());
    }

    #[test]
    fn validate_identifier_rejects_quotes() {
        assert!(validate_identifier("table'name").is_err());
        assert!(validate_identifier("table\"name").is_err());
    }

    #[test]
    fn validate_identifier_rejects_dot() {
        assert!(validate_identifier("schema.table").is_err());
    }

    #[test]
    fn validate_identifier_rejects_parentheses() {
        assert!(validate_identifier("name()").is_err());
    }

    #[test]
    fn validate_identifier_rejects_unicode_lookalike() {
        // Cyrillic 'а' (U+0430) looks like Latin 'a' but is not ASCII
        assert!(validate_identifier("\u{0430}table").is_err());
    }

    #[test]
    fn validate_path_chars_rejects_null_byte() {
        assert!(validate_path_chars("path\0file").is_err());
    }

    #[test]
    fn validate_path_chars_rejects_control_chars() {
        assert!(validate_path_chars("path\x01file").is_err());
        assert!(validate_path_chars("path\x1Ffile").is_err());
        assert!(validate_path_chars("path\x7Ffile").is_err());
    }

    /// C1 controls (U+0080–U+009F) are control characters too.
    #[test]
    fn validate_path_chars_rejects_c1_control_chars() {
        assert!(matches!(
            validate_path_chars("path\u{85}file"),
            Err(SqlError::InvalidPathChar('\u{85}'))
        ));
    }

    #[test]
    fn validate_path_chars_empty_is_rejected() {
        assert!(matches!(validate_path_chars(""), Err(SqlError::EmptyPath)));
    }
}
