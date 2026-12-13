//! Error types for the extension framework.

use std::sync::Arc;

/// Cloneable wrapper for error sources, preserving the full error chain.
#[derive(Debug, Clone)]
pub struct SharedError(Inner);

/// `anyhow::Error` is kept as itself: its `Box<dyn Error>` conversion boxes
/// anyhow's `ErrorImpl<E>` wrapper, so `downcast_ref::<E>()` would miss.
/// `AsRef<dyn Error>` yields the original `E`, keeping it downcastable.
#[derive(Debug, Clone)]
enum Inner {
    Std(Arc<dyn std::error::Error + Send + Sync>),
    Anyhow(Arc<anyhow::Error>),
}

impl SharedError {
    /// Wrap a concrete error. Use [`SharedError::from`] for an `anyhow::Error`.
    pub(crate) fn new(err: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self(Inner::Std(Arc::new(err)))
    }

    /// Whether two handles share one allocation, i.e. `Clone` did not rewrap.
    #[cfg(test)]
    pub(crate) fn shares_allocation_with(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Inner::Std(a), Inner::Std(b)) => Arc::ptr_eq(a, b),
            (Inner::Anyhow(a), Inner::Anyhow(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// The wrapped error erased to `&dyn Error`: the first link of the chain.
    fn as_error(&self) -> &(dyn std::error::Error + 'static) {
        match &self.0 {
            Inner::Std(e) => &**e,
            Inner::Anyhow(e) => e.as_ref().as_ref(),
        }
    }
}

impl std::fmt::Display for SharedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // anyhow already renders its chain under `{:#}`; walking it again
        // would print its first link twice.
        if let Inner::Anyhow(err) = &self.0 {
            return if f.alternate() { write!(f, "{err:#}") } else { write!(f, "{err}") };
        }
        let inner = self.as_error();
        std::fmt::Display::fmt(inner, f)?;
        // `{:#}` walks the source chain so the root cause reaches logs;
        // thiserror's nested `{0}` does not propagate the alternate flag.
        if f.alternate() {
            let mut source = inner.source();
            while let Some(err) = source {
                write!(f, ": {err}")?;
                source = err.source();
            }
        }
        Ok(())
    }
}

impl std::error::Error for SharedError {
    /// Yields the wrapped error itself, not its source, so typed-error
    /// classification via `source()` + `downcast_ref` can find it.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.as_error())
    }
}

impl From<anyhow::Error> for SharedError {
    fn from(err: anyhow::Error) -> Self {
        // Not `Box<dyn Error>`: that hides `E` from downcasts. See `Inner`.
        Self(Inner::Anyhow(Arc::new(err)))
    }
}

impl From<serde_json::Error> for SharedError {
    fn from(err: serde_json::Error) -> Self {
        Self::new(err)
    }
}

/// Error type for data provider operations.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum DataProviderError {
    /// The requested provider name is not registered in the `DataRegistry`.
    ///
    /// Warm-up callers expect this for providers outside the active stack and
    /// ignore it silently.
    #[error("data provider not found: {0}")]
    NotFound(String),
    /// A registered provider's `provide(...)` failed; the source chain is preserved.
    ///
    /// The message interpolates its own source as `{0:#}` because thiserror's
    /// plain `{0}` drops the alternate flag, losing the root cause in logs;
    /// the cost is a repeated chain under anyhow's `{:?}`.
    #[error("data computation failed: {0:#}")]
    ComputationFailed(#[source] SharedError),
    /// A computation failure described only by a message.
    ///
    /// Has no source: a synthetic carrier error (e.g. `io::Error`) would be
    /// mistaken by downcasting callers for a real I/O failure.
    #[error("data computation failed: {0}")]
    ComputationMessage(String),
    /// A JSON value could not be built or parsed into the expected shape.
    ///
    /// Uses `{0:#}` for the same reason as [`DataProviderError::ComputationFailed`].
    #[error("data serialization error: {0:#}")]
    Serialization(#[source] SharedError),
    /// A dispatched provider ran past the wall-clock budget carried by the
    /// [`crate::Context`].
    ///
    /// The budget covers the whole traversal from the outermost provider, not
    /// each level; dispatch converts an over-budget return even if it never polled.
    #[error("data provider timed out: {provider} exceeded its {budget:?} budget")]
    TimedOut {
        /// The provider that owned the budget that was exceeded.
        provider: String,
        /// The wall-clock budget it was given.
        budget: std::time::Duration,
    },
    /// [`crate::Context::get_or_provide`] saw a re-entrant request for a key
    /// still in flight; circular providers would otherwise overflow the stack.
    #[error("data provider cycle detected: {key}")]
    Cycle {
        /// The key whose provider re-entered itself transitively.
        key: String,
    },
}

impl DataProviderError {
    /// Creates a `NotFound` error naming the unregistered provider.
    #[must_use]
    pub fn not_found(name: &str) -> Self {
        Self::NotFound(name.to_string())
    }

    /// Create a computation failure from a string message.
    ///
    /// Prefer [`DataProviderError::computation_error`] when a real source
    /// error is available.
    #[must_use]
    pub fn computation_failed(msg: impl Into<String>) -> Self {
        Self::ComputationMessage(msg.into())
    }

    /// Create a computation failure from a source error, preserving the error chain.
    pub fn computation_error(err: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::ComputationFailed(SharedError::new(err))
    }
}

/// Unwraps a `DataProviderError` that travelled inside an `anyhow::Error`,
/// so a typed variant such as [`DataProviderError::TimedOut`] survives.
///
/// `downcast` searches the whole cause chain, so any `.context(..)` added to
/// a `DataProviderError` is dropped here; don't add context to one.
impl From<anyhow::Error> for DataProviderError {
    fn from(err: anyhow::Error) -> Self {
        match err.downcast::<Self>() {
            Ok(typed) => typed,
            Err(other) => Self::ComputationFailed(SharedError::from(other)),
        }
    }
}

impl From<serde_json::Error> for DataProviderError {
    fn from(err: serde_json::Error) -> Self {
        Self::Serialization(SharedError::from(err))
    }
}

/// Tests needing private access; the rest live in `tests/public_api.rs`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_error_display_shows_inner_message() {
        let inner = std::io::Error::other("disk full");
        let shared = SharedError::new(inner);
        assert_eq!(shared.to_string(), "disk full");
    }

    #[test]
    fn shared_error_source_chain_preserved() {
        use std::error::Error;
        #[derive(Debug)]
        struct Outer(std::io::Error);
        impl std::fmt::Display for Outer {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "outer")
            }
        }
        impl std::error::Error for Outer {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }
        let outer = Outer(std::io::Error::other("root cause"));
        let shared = SharedError::new(outer);

        // The first link is the wrapped error itself, not its source.
        let first = shared.source().expect("the wrapped error is the first link");
        assert_eq!(first.to_string(), "outer");
        assert!(
            first.downcast_ref::<Outer>().is_some(),
            "the wrapped error must be downcastable through the chain"
        );

        // …and the rest of the chain still follows from there.
        let root = first.source().expect("the wrapped error's own source");
        assert!(root.to_string().contains("root cause"), "got: {root}");
    }

    #[test]
    fn shared_error_alternate_display_matches_plain_when_no_sources() {
        let shared = SharedError::new(std::io::Error::other("disk full"));
        assert_eq!(shared.to_string(), "disk full");
        assert_eq!(format!("{shared:#}"), "disk full");
    }

    /// `{:#}` prints each link once although `source()` yields the wrapped error.
    #[test]
    fn source_fix_leaves_the_alternate_display_unchanged() {
        #[derive(Debug)]
        struct Layered(std::io::Error);
        impl std::fmt::Display for Layered {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("outer context")
            }
        }
        impl std::error::Error for Layered {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }

        let shared = SharedError::new(Layered(std::io::Error::other("root cause")));
        assert_eq!(format!("{shared}"), "outer context");
        assert_eq!(format!("{shared:#}"), "outer context: root cause");

        let e = DataProviderError::ComputationFailed(shared);
        assert_eq!(e.to_string(), "data computation failed: outer context: root cause");
    }

    #[test]
    fn data_provider_error_is_clone() {
        #[derive(Debug)]
        struct WithSource(std::io::Error);
        impl std::fmt::Display for WithSource {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("outer")
            }
        }
        impl std::error::Error for WithSource {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }

        let err = DataProviderError::computation_error(WithSource(std::io::Error::other("inner")));
        let cloned = err.clone();

        assert_eq!(err.to_string(), cloned.to_string());
        assert!(matches!(cloned, DataProviderError::ComputationFailed(_)));
        assert!(std::error::Error::source(&cloned).is_some());

        // Clone reuses the inner Arc rather than rewrapping the error.
        let (
            DataProviderError::ComputationFailed(orig),
            DataProviderError::ComputationFailed(copy),
        ) = (&err, &cloned)
        else {
            panic!("expected ComputationFailed variants");
        };
        assert!(orig.shares_allocation_with(copy));
    }
}
