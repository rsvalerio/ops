//! The error type shared by [`crate::json`] and [`crate::yaml`].

use std::fmt;
use std::str::Utf8Error;

/// A validator-imposed bound was exceeded.
///
/// The input may be well-formed: the bound keeps a tiny input from amplifying
/// into unbounded memory use during validation.
#[derive(Debug, Clone, Copy)]
pub struct LimitExceeded {
    /// What was bounded, e.g. `"nesting depth"`.
    pub what: &'static str,
    /// The bound that was exceeded.
    pub limit: u64,
}

impl fmt::Display for LimitExceeded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "input exceeds the {} limit of {}", self.what, self.limit)
    }
}

impl std::error::Error for LimitExceeded {}

/// Typed parse error for [`crate::json::check_json`] and
/// [`crate::yaml::check_yaml`].
#[derive(Debug)]
pub enum CheckError {
    /// File bytes were not valid UTF-8.
    InvalidUtf8(Utf8Error),
    /// Underlying parser rejected the input, or a [`LimitExceeded`] bound was
    /// hit. Type-erased rather than stringified so `source()` stays walkable.
    Parse(Box<dyn std::error::Error + Send + Sync + 'static>),
}

impl CheckError {
    pub(crate) fn parse<E>(err: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Parse(Box::new(err))
    }
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8(e) => write!(f, "invalid UTF-8: {e}"),
            // Delegates so a printer walking the error chain does not print
            // the parser's message twice.
            Self::Parse(e) => fmt::Display::fmt(e, f),
        }
    }
}

impl std::error::Error for CheckError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidUtf8(e) => Some(e),
            Self::Parse(e) => Some(&**e),
        }
    }
}
