//! Per-invocation provider state: the [`Context`] shared with every provider dispatch.

use crate::data::DataRegistry;
#[cfg(feature = "sqlite")]
use crate::db_handle::SqliteHandle;
use crate::deadline::{configured_provider_budget, Clock, Deadline};
use crate::error::DataProviderError;
use ops_core::config::Config;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Per-invocation context shared with data providers.
///
/// Every field is private: providers receive `&mut Context`, so a public field
/// would let one provider change what its siblings observe later in the same
/// traversal. Cache writes go only through [`Context::get_or_provide`].
#[non_exhaustive]
pub struct Context {
    config: Arc<Config>,
    data_cache: HashMap<String, Arc<serde_json::Value>>,
    /// Keys whose providers are executing, so a provider re-requesting its own
    /// key fails with `DataProviderError::Cycle` instead of overflowing the stack.
    in_flight: HashSet<String>,
    /// Shared as an `Arc` so the runner's `query_data` path avoids deep clones.
    working_directory: Arc<PathBuf>,
    /// When true, data providers should re-collect data instead of using cached/persisted results.
    refresh: bool,
    /// Budget for a dispatch started on this context; `None` means unbounded.
    provider_budget: Option<Duration>,
    /// Deadline of the outermost dispatch in flight, installed and cleared by
    /// [`DataRegistry::provide`].
    deadline: Option<Deadline>,
    /// Where deadline installation reads "now".
    clock: Clock,
    /// Request arguments set by [`Context::with_arg`].
    args: BTreeMap<String, String>,
    #[cfg(feature = "sqlite")]
    db: Option<Arc<dyn SqliteHandle>>,
}

impl Context {
    /// Creates a context from an owned cwd path.
    #[must_use]
    pub fn new(config: Arc<Config>, working_directory: PathBuf) -> Self {
        Self::from_cwd_arc(config, Arc::new(working_directory))
    }

    /// Creates a context sharing an existing cwd allocation.
    #[must_use]
    pub fn from_cwd_arc(config: Arc<Config>, working_directory: Arc<PathBuf>) -> Self {
        let provider_budget = configured_provider_budget(&config);
        Self {
            config,
            data_cache: HashMap::new(),
            in_flight: HashSet::new(),
            working_directory,
            refresh: false,
            provider_budget,
            deadline: None,
            clock: Clock::System,
            args: BTreeMap::new(),
            #[cfg(feature = "sqlite")]
            db: None,
        }
    }

    /// The configuration this invocation was started with.
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Shares the config allocation beyond the borrow of `&Context`.
    #[must_use]
    pub const fn config_arc(&self) -> &Arc<Config> {
        &self.config
    }

    /// The directory paths in this invocation resolve against.
    #[must_use]
    pub fn working_directory(&self) -> &std::path::Path {
        self.working_directory.as_path()
    }

    /// Share the cwd allocation without deep-cloning the inner [`PathBuf`].
    #[must_use]
    pub const fn working_directory_arc(&self) -> &Arc<PathBuf> {
        &self.working_directory
    }

    /// Whether providers should re-collect instead of serving cached results.
    #[must_use]
    pub const fn is_refreshing(&self) -> bool {
        self.refresh
    }

    /// The database handle the sqlite extension attached, if any.
    #[cfg(feature = "sqlite")]
    #[must_use]
    pub fn db(&self) -> Option<&Arc<dyn SqliteHandle>> {
        self.db.as_ref()
    }

    /// Attach (or replace) the database handle.
    ///
    /// Unlike the other fields this is provider-assigned: the sqlite extension
    /// opens it lazily so sibling providers reuse one connection.
    #[cfg(feature = "sqlite")]
    pub fn attach_db(&mut self, db: Arc<dyn SqliteHandle>) {
        self.db = Some(db);
    }

    /// Mark `key` as executing; [`DataProviderError::Cycle`] if it already is.
    pub(crate) fn enter_provider(&mut self, key: &str) -> Result<(), DataProviderError> {
        if self.in_flight.insert(key.to_string()) {
            Ok(())
        } else {
            Err(DataProviderError::Cycle { key: key.to_string() })
        }
    }

    /// Clear the marker from [`Context::enter_provider`]. Runs in the dispatch
    /// Drop guard, so a failed or panicking provider does not poison the key.
    pub(crate) fn exit_provider(&mut self, key: &str) {
        self.in_flight.remove(key);
    }

    /// Read-only access to the data cache.
    #[must_use]
    pub fn cached(&self, key: &str) -> Option<&Arc<serde_json::Value>> {
        self.data_cache.get(key)
    }

    /// Create a context for testing with default config.
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn test_context(working_directory: PathBuf) -> Self {
        Self::new(Arc::new(Config::empty()), working_directory)
    }

    /// Create a context with refresh mode enabled (forces data re-collection).
    #[must_use]
    pub const fn with_refresh(mut self) -> Self {
        self.refresh = true;
        self
    }

    /// Attach a request argument providers read through [`Context::arg`].
    ///
    /// Drops every cached result: results are keyed by provider name alone, so
    /// a value computed before the argument was set must not answer it.
    #[must_use]
    pub fn with_arg(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.data_cache.clear();
        self.args.insert(key.into(), value.into());
        self
    }

    /// A request argument set by [`Context::with_arg`], if any.
    #[must_use]
    pub fn arg(&self, key: &str) -> Option<&str> {
        self.args.get(key).map(String::as_str)
    }

    /// Override the dispatch budget, or pass `None` to remove the bound.
    ///
    /// Builder-only: a provider widening its own budget mid-traversal would
    /// grant itself the exemption the bound exists to deny.
    #[must_use]
    pub const fn with_provider_budget(mut self, budget: Option<Duration>) -> Self {
        self.provider_budget = budget;
        self
    }

    /// Measure dispatch budgets against `clock` instead of the wall clock, so
    /// tests advance time with [`crate::ManualClock::advance`] instead of sleeping.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn with_clock(mut self, clock: crate::ManualClock) -> Self {
        self.clock = Clock::Manual(clock);
        self
    }

    /// The deadline of the dispatch currently in flight, if any.
    ///
    /// Use it to size an inner timeout (a subprocess, a database statement) so it
    /// cannot outlive the outer budget.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        self.deadline.as_ref().map(Deadline::expires_at)
    }

    /// A detached `Send + Sync` copy of the in-flight deadline, for work that
    /// cannot borrow `&Context` (free walker functions, worker threads).
    #[must_use]
    pub fn deadline_handle(&self) -> Option<Deadline> {
        self.deadline.clone()
    }

    /// The dispatch budget, or `None` when unbounded.
    #[must_use]
    pub const fn provider_budget(&self) -> Option<Duration> {
        self.provider_budget
    }

    /// The cooperative cancellation point providers must honour.
    ///
    /// Dispatch is synchronous and cannot be preempted, so a provider whose work
    /// scales with the tree polls this once per unit of work and propagates with `?`.
    ///
    /// # Errors
    ///
    /// [`DataProviderError::TimedOut`] once the deadline has passed.
    pub fn check_deadline(&self) -> Result<(), DataProviderError> {
        self.deadline.as_ref().map_or(Ok(()), Deadline::check)
    }

    /// Install the deadline for `provider` if this is the outermost dispatch.
    ///
    /// Nested dispatches inherit it, so composing providers cannot multiply the
    /// budget; only the installer clears it via [`Context::clear_deadline_if_owned`].
    pub(crate) fn begin_deadline(&mut self, provider: &str) -> bool {
        if self.deadline.is_some() {
            return false;
        }
        let Some(budget) = self.provider_budget else {
            return false;
        };
        // A budget that overflows the clock means no bound; don't panic or wrap.
        let Some(expires_at) = self.clock.now().checked_add(budget) else {
            return false;
        };
        self.deadline = Some(Deadline::from_parts(
            provider.to_string(),
            budget,
            expires_at,
            self.clock.clone(),
        ));
        true
    }

    /// Counterpart to [`Context::begin_deadline`]; a no-op unless this call
    /// installed the deadline.
    pub(crate) fn clear_deadline_if_owned(&mut self, owned: bool) {
        if owned {
            self.deadline = None;
        }
    }

    /// The `TimedOut` error if the in-flight deadline has passed, enforcing the
    /// bound on providers that never poll [`Context::check_deadline`].
    pub(crate) fn overrun(&self) -> Option<DataProviderError> {
        self.check_deadline().err()
    }

    /// Get cached value or compute via provider and cache.
    ///
    /// Re-entrant requests surface as [`DataProviderError::Cycle`] (guarded in
    /// [`DataRegistry::provide`]). When refreshing, the cache is bypassed and
    /// overwritten, since it spans repeat queries on the runner's context.
    ///
    /// # Errors
    ///
    /// Whatever the provider returns; a cache hit cannot fail.
    pub fn get_or_provide(
        &mut self,
        key: &str,
        registry: &DataRegistry,
    ) -> Result<Arc<serde_json::Value>, DataProviderError> {
        if !self.refresh {
            if let Some(v) = self.data_cache.get(key) {
                return Ok(Arc::clone(v));
            }
        }
        let value = registry.provide(key, self)?;
        let v = Arc::new(value);
        self.data_cache.insert(key.to_string(), Arc::clone(&v));
        Ok(v)
    }

    /// Drop every cached provider result, so a newly registered
    /// [`DataRegistry`] never serves values from the previous one.
    ///
    /// In-flight markers stay: clearing them while a dispatch is on the stack
    /// would turn a [`DataProviderError::Cycle`] back into unbounded recursion.
    pub fn clear_provider_results(&mut self) {
        self.data_cache.clear();
    }
}

/// Prints cache and in-flight keys only, sorted for determinism; cached values
/// are arbitrary provider output with no place in a panic message.
// `config` is omitted: a large, invariant tree that would dominate the output.
#[allow(clippy::missing_fields_in_debug)]
impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut cached: Vec<&str> = self.data_cache.keys().map(String::as_str).collect();
        cached.sort_unstable();
        let mut in_flight: Vec<&str> = self.in_flight.iter().map(String::as_str).collect();
        in_flight.sort_unstable();
        let mut s = f.debug_struct("Context");
        s.field("working_directory", &self.working_directory)
            .field("refresh", &self.refresh)
            .field("arg_keys", &self.args.keys().collect::<Vec<_>>())
            .field("cached_keys", &cached)
            .field("in_flight", &in_flight);
        #[cfg(feature = "sqlite")]
        s.field("db", &self.db.is_some());
        s.finish()
    }
}
