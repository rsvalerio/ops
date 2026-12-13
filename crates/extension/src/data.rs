//! Data provider surface: the [`DataProvider`] trait, the [`DataRegistry`],
//! and the schema descriptor types providers publish.

use crate::context::Context;
use crate::error::DataProviderError;
use indexmap::IndexMap;
use ops_core::project_identity::AboutFieldDef;

/// Describes a field provided by a data provider.
///
/// Fields are `&'static str`: descriptors are a provider's compile-time schema
/// identity. For runtime-generated text, do not `Box::leak`; match over a closed
/// set of static descriptions, or migrate the type to `Cow<'static, str>`.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DataField {
    pub name: &'static str,
    pub type_name: &'static str,
    pub description: &'static str,
}

impl DataField {
    /// Construct a [`DataField`]; prefer it to a struct literal, as the type is
    /// `#[non_exhaustive]`.
    #[must_use]
    pub const fn new(
        name: &'static str,
        type_name: &'static str,
        description: &'static str,
    ) -> Self {
        Self { name, type_name, description }
    }
}

/// Schema for a data provider, describing what data it provides.
///
/// `description` is `&'static str` for the same reason as on [`DataField`].
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct DataProviderSchema {
    pub description: &'static str,
    pub fields: Vec<DataField>,
}

impl DataProviderSchema {
    /// Construct a [`DataProviderSchema`].
    #[must_use]
    pub const fn new(description: &'static str, fields: Vec<DataField>) -> Self {
        Self { description, fields }
    }
}

/// Trait for data providers that supply JSON data to extensions.
///
/// No `Debug` supertrait: providers often hold handles and credentials whose
/// derived `Debug` must not reach a log; the registry names them by key instead.
///
/// `provide` stays synchronous: the walkers are syscall-bound, and a worker thread
/// blocked in `readdir` on a wedged mount cannot be cancelled, only leaked. The
/// residual stall is bounded by per-entry [`Context::check_deadline`] polls and
/// reported by [`DataRegistry::provide`].
pub trait DataProvider: Send + Sync {
    /// Returns the unique name this provider is registered and queried under.
    fn name(&self) -> &'static str;

    /// Provides data, potentially using context for caching or configuration.
    ///
    /// # Errors
    ///
    /// - [`DataProviderError::ComputationFailed`] for command/IO/SQL failures.
    /// - [`DataProviderError::Serialization`] when building the JSON value fails.
    /// - [`DataProviderError::Cycle`] from a composed provider; propagate it so the
    ///   cycle surfaces at the originating call site.
    /// - [`DataProviderError::TimedOut`] when the dispatch outlives the budget.
    ///
    /// Nothing can interrupt this call, so work that scales with the tree must call
    /// [`Context::check_deadline`] once per unit and propagate the error with `?`.
    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError>;

    /// Returns a schema describing what data this provider exposes; empty by default.
    fn schema(&self) -> DataProviderSchema {
        DataProviderSchema::default()
    }

    /// Returns the about-card fields this provider supports; empty by default.
    fn about_fields(&self) -> Vec<AboutFieldDef> {
        vec![]
    }
}

/// Registry of provider name → `DataProvider`.
///
/// Iterates in registration order, keeping warning and CLI output reproducible.
#[derive(Default)]
pub struct DataRegistry {
    providers: IndexMap<String, Box<dyn DataProvider>>,
    /// Names rejected by [`DataRegistry::register`] as duplicates, drained by
    /// [`DataRegistry::take_duplicate_inserts`] so the CLI can warn about each.
    duplicate_inserts: Vec<String>,
}

impl DataRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a data provider under `name`.
    ///
    /// First write wins, so a later extension cannot shadow a trusted built-in
    /// (`identity`, `metadata`); [`crate::CommandRegistry::insert`] is last-write-wins
    /// because overriding commands is the feature there. A rejected name is recorded
    /// for [`take_duplicate_inserts`](Self::take_duplicate_inserts).
    ///
    /// Returns `None` when the provider was installed, or `Some(provider)` handing
    /// back the rejected value.
    #[must_use = "a returned provider was rejected as a duplicate and is about to be dropped; \
                  bind it with `let _ = …` to accept that, or keep it"]
    pub fn register(
        &mut self,
        name: impl Into<String>,
        provider: Box<dyn DataProvider>,
    ) -> Option<Box<dyn DataProvider>> {
        let name = name.into();
        match self.providers.entry(name) {
            indexmap::map::Entry::Occupied(occupied) => {
                // `name` may come from external data: Debug-format it so newlines
                // and ANSI sequences cannot forge log entries.
                tracing::debug!(
                    provider_name = ?occupied.key(),
                    dropped_provider_reports_name = %provider.name(),
                    "DataRegistry::register rejecting duplicate provider (first-write-wins); the incoming Box<dyn DataProvider> is returned to the caller"
                );
                self.duplicate_inserts.push(occupied.key().clone());
                Some(provider)
            }
            indexmap::map::Entry::Vacant(vacant) => {
                vacant.insert(provider);
                None
            }
        }
    }

    /// Drain provider names rejected as duplicates since the last drain.
    pub fn take_duplicate_inserts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.duplicate_inserts)
    }

    /// Returns the provider registered under `name`, without dispatching it.
    pub fn get(&self, name: &str) -> Option<&dyn DataProvider> {
        self.providers.get(name).map(std::convert::AsRef::as_ref)
    }

    /// Returns the registered provider names in sorted order.
    pub fn provider_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.providers.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// Returns every registered provider's schema, sorted by provider name.
    #[must_use]
    pub fn schemas(&self) -> Vec<(&str, DataProviderSchema)> {
        let mut result: Vec<_> =
            self.providers.iter().map(|(name, p)| (name.as_str(), p.schema())).collect();
        result.sort_by_key(|(name, _)| *name);
        result
    }

    /// Returns about-card field declarations from the named provider.
    pub fn about_fields(&self, provider_name: &str) -> Vec<AboutFieldDef> {
        self.get(provider_name).map_or_default(DataProvider::about_fields)
    }

    /// Dispatch to the provider registered under `name`.
    ///
    /// The re-entrancy guard and the wall-clock bound live here, the one point both
    /// public entry points cross, so neither can be bypassed. The bound is
    /// cooperative: providers poll [`Context::check_deadline`], and an `Ok` produced
    /// past the deadline becomes [`DataProviderError::TimedOut`] so the overrun stays
    /// visible.
    ///
    /// # Errors
    ///
    /// [`DataProviderError::NotFound`] if `name` is unregistered,
    /// [`DataProviderError::Cycle`] if `name` is already executing on `ctx`, the
    /// provider's own error, or [`DataProviderError::TimedOut`] for a late success.
    pub fn provide(
        &self,
        name: &str,
        ctx: &mut Context,
    ) -> Result<serde_json::Value, DataProviderError> {
        let provider =
            self.providers.get(name).ok_or_else(|| DataProviderError::not_found(name))?;
        ctx.enter_provider(name)?;
        let owns_deadline = ctx.begin_deadline(name);
        // Teardown lives in the guard's Drop so a panicking provider still runs it.
        let dispatch = DispatchGuard { ctx, name, owns_deadline };
        let result = provider.provide(&mut *dispatch.ctx);
        // Read the overrun before the guard drops the deadline.
        let overrun = dispatch.ctx.overrun();
        drop(dispatch);
        match (result, overrun) {
            // A provider error is the specific reason and wins over the overrun.
            (Err(err), _) => Err(err),
            (Ok(_), Some(timed_out)) => Err(timed_out),
            (Ok(value), None) => Ok(value),
        }
    }
}

/// Unwind-safe teardown for one provider dispatch: a panicking provider must not
/// leak the in-flight marker (a phantom [`DataProviderError::Cycle`] later) or
/// strand a deadline this dispatch owned.
struct DispatchGuard<'a> {
    ctx: &'a mut Context,
    name: &'a str,
    owns_deadline: bool,
}

impl Drop for DispatchGuard<'_> {
    fn drop(&mut self) {
        self.ctx.clear_deadline_if_owned(self.owns_deadline);
        self.ctx.exit_provider(self.name);
    }
}

/// Hand-written because `Box<dyn DataProvider>` is not `Debug`.
impl std::fmt::Debug for DataRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataRegistry")
            .field("providers", &self.providers.keys())
            .field("duplicate_inserts", &self.duplicate_inserts)
            .finish()
    }
}

impl IntoIterator for DataRegistry {
    type Item = (String, Box<dyn DataProvider>);
    type IntoIter = indexmap::map::IntoIter<String, Box<dyn DataProvider>>;
    /// Yields entries in registration order.
    fn into_iter(self) -> Self::IntoIter {
        self.providers.into_iter()
    }
}
