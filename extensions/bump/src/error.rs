//! Why a bump does not go ahead.

use std::fmt;

/// A refusal is the repository's to fix; a failure is git's or the file system's.
#[derive(Debug)]
pub enum BumpError {
    /// The config, the arguments or the repository's state do not allow a release.
    Refused(String),
    /// `git` or a file read failed.
    Failed(anyhow::Error),
}

impl BumpError {
    pub(crate) fn refused(reason: impl Into<String>) -> Self {
        Self::Refused(reason.into())
    }
}

impl fmt::Display for BumpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(reason) => f.write_str(reason),
            Self::Failed(err) => write!(f, "{err:#}"),
        }
    }
}

impl std::error::Error for BumpError {}

impl From<anyhow::Error> for BumpError {
    fn from(err: anyhow::Error) -> Self {
        Self::Failed(err)
    }
}
