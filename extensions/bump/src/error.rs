//! Why a bump does not go ahead.

use std::fmt;

/// A refusal comes before the first write; after a hook's or another failure the bump is undone.
#[derive(Debug)]
pub enum BumpError {
    /// The config, the arguments or the repository's state do not allow a release.
    Refused(String),
    /// A `pre_hooks` command failed.
    Hook(String),
    /// `git`, or reading or writing a file, failed.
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
            Self::Refused(reason) | Self::Hook(reason) => f.write_str(reason),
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
