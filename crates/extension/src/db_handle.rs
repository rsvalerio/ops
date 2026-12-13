//! Feature-gated erasure trait for the `Sqlite` handle.

/// Erasure trait for the `Sqlite` handle so that extension.rs does not depend
/// on sqlite types.
///
/// # Downcast contract
///
/// The only concrete type stored behind `Arc<dyn SqliteHandle>` is `ops_sqlite::Sqlite`.
///
/// **Reborrow as `&dyn SqliteHandle` first.** The blanket impl also covers
/// `Arc<dyn SqliteHandle>`, so with this trait in scope `as_any()` on an `Arc`
/// receiver resolves for the pointer and every downcast silently returns `None`.
/// Whether it misresolves depends on the module's imports, so do not rely on them:
///
/// ```text
/// let erased: &dyn SqliteHandle = handle.as_ref();
/// let db: Option<&ops_sqlite::Sqlite> = erased
///     .as_any()
///     .downcast_ref::<ops_sqlite::Sqlite>();
/// ```
///
/// Prefer `ops_sqlite::get_db`, which performs the reborrow and downcast.
///
/// The blanket impl supplies the only `as_any` body, so no implementer can
/// return a wrong reference that breaks every downcast.
#[cfg(feature = "sqlite")]
pub trait SqliteHandle: std::any::Any + Send + Sync {
    /// Return the handle as `&dyn Any` so callers can downcast to the concrete type.
    fn as_any(&self) -> &dyn std::any::Any;
}

#[cfg(feature = "sqlite")]
impl<T: std::any::Any + Send + Sync> SqliteHandle for T {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
