//! Shared `about` subpage scaffolding: warm-up + load-with-default helpers.

use serde::de::DeserializeOwned;

use ops_extension::{Context, DataProviderError, DataRegistry};

/// Build the [`Context`] an `about` subpage runs its providers against.
///
/// `Config::empty()` because subpages only read data providers and must render
/// in a directory with no (or an unparsable) `.ops.toml`.
///
/// # Errors
///
/// If the process's current directory cannot be determined.
pub fn subpage_context(subpage: &str) -> anyhow::Result<Context> {
    use anyhow::Context as _;

    let cwd = std::env::current_dir()
        .with_context(|| format!("about/{subpage}: could not determine the current directory"))?;
    let config = std::sync::Arc::new(ops_core::config::Config::empty());
    Ok(Context::new(config, cwd))
}

/// Warm a sequence of provider names, swallowing only `NotFound` (provider not
/// registered for this stack); real failures are logged at `warn`.
pub fn warm_providers(
    ctx: &mut Context,
    registry: &DataRegistry,
    providers: &[&str],
    subpage: &str,
) {
    for provider in providers {
        match ctx.get_or_provide(provider, registry) {
            Ok(_) | Err(DataProviderError::NotFound(_)) => {}
            Err(e) => tracing::warn!(
                subpage,
                provider,
                error = ?e,
                "about: provider warm-up failed"
            ),
        }
    }
}

/// Fetch a typed payload, or `T::default()` when the provider is not registered.
///
/// # Errors
///
/// If the provider fails with anything other than `NotFound`, or if its payload
/// does not deserialize into `T`.
pub fn load_or_default<T>(
    ctx: &mut Context,
    registry: &DataRegistry,
    provider: &str,
) -> anyhow::Result<T>
where
    T: DeserializeOwned + Default,
{
    match ctx.get_or_provide(provider, registry) {
        Ok(value) => deserialize_payload(provider, value.as_ref()),
        Err(DataProviderError::NotFound(_)) => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}

/// Deserialize a provider payload into `T`, naming the provider, the target
/// type and the failing field path (via `serde_path_to_error`) when it does not fit.
///
/// # Errors
///
/// If `value` does not deserialize into `T`.
pub fn deserialize_payload<T>(provider: &str, value: &serde_json::Value) -> anyhow::Result<T>
where
    T: DeserializeOwned,
{
    serde_path_to_error::deserialize(value).map_err(|e| {
        let path = e.path().to_string();
        let target = std::any::type_name::<T>();
        // `Path`'s Display renders the root as "."; spell that out rather
        // than emitting a message that trails off in a bare dot.
        let at = if path == "." { "<root>" } else { path.as_str() };
        anyhow::Error::new(e.into_inner())
            .context(format!("provider `{provider}` payload did not match {target} (at `{at}`)"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_extension::DataProvider;
    use std::sync::Arc;

    struct FailingProvider(&'static str);
    impl DataProvider for FailingProvider {
        fn name(&self) -> &'static str {
            self.0
        }
        fn provide(&self, _ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
            Err(DataProviderError::computation_failed("boom"))
        }
    }

    fn test_ctx() -> Context {
        let config = Arc::new(ops_core::config::Config::empty());
        Context::new(config, std::path::PathBuf::from("/tmp"))
    }

    #[test]
    fn subpage_context_uses_the_cwd_and_an_empty_config() {
        let ctx = subpage_context("units").expect("cwd is readable in the test harness");
        assert_eq!(ctx.working_directory(), std::env::current_dir().unwrap().as_path());
        let empty = ops_core::config::Config::empty();
        assert_eq!(
            ctx.config().commands.len(),
            empty.commands.len(),
            "subpages run against an empty config, not the loaded project config"
        );
    }

    #[test]
    fn warm_providers_swallows_real_failures_without_panic() {
        let mut registry = DataRegistry::new();
        let _ = registry.register("flaky", Box::new(FailingProvider("flaky")));

        let mut ctx = test_ctx();
        warm_providers(&mut ctx, &registry, &["flaky", "absent"], "test");
    }

    #[test]
    fn load_or_default_propagates_real_failures() {
        let mut registry = DataRegistry::new();
        let _ = registry.register("flaky", Box::new(FailingProvider("flaky")));

        let mut ctx = test_ctx();
        let result: anyhow::Result<Vec<u8>> = load_or_default(&mut ctx, &registry, "flaky");
        assert!(result.is_err(), "real failure should propagate");
    }

    /// A provider whose payload has a nested field of the wrong JSON type.
    struct DriftedProvider(&'static str);
    impl DataProvider for DriftedProvider {
        fn name(&self) -> &'static str {
            self.0
        }
        fn provide(&self, _ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
            Ok(serde_json::json!({
                "units": [
                    { "name": "alpha", "lines_percent": 91.5 },
                    { "name": "beta", "lines_percent": "not-a-number" },
                ]
            }))
        }
    }

    #[derive(Debug, Default, serde::Deserialize)]
    struct UnitCoverageStub {
        #[allow(dead_code)]
        name: String,
        #[allow(dead_code)]
        lines_percent: f64,
    }

    #[derive(Debug, Default, serde::Deserialize)]
    struct CoverageStub {
        #[allow(dead_code)]
        units: Vec<UnitCoverageStub>,
    }

    #[test]
    fn load_or_default_error_names_provider_and_field_path() {
        let mut registry = DataRegistry::new();
        let _ =
            registry.register("project_coverage", Box::new(DriftedProvider("project_coverage")));

        let mut ctx = test_ctx();
        let err = load_or_default::<CoverageStub>(&mut ctx, &registry, "project_coverage")
            .expect_err("a drifted payload must not deserialize");
        let rendered = format!("{err:#}");

        assert!(
            rendered.contains("project_coverage"),
            "error must name the provider; got {rendered}"
        );
        assert!(
            rendered.contains("CoverageStub"),
            "error must name the target type; got {rendered}"
        );
        assert!(
            rendered.contains("units[1].lines_percent"),
            "error must report the failing field path; got {rendered}"
        );
        // The underlying serde message is preserved, not replaced.
        assert!(
            rendered.contains("invalid type"),
            "error must keep the serde cause; got {rendered}"
        );
    }

    #[test]
    fn deserialize_payload_labels_a_root_level_mismatch() {
        let err = deserialize_payload::<CoverageStub>("project_coverage", &serde_json::json!(7))
            .expect_err("an integer is not a CoverageStub");
        let rendered = format!("{err:#}");
        assert!(rendered.contains("`<root>`"), "root mismatch must be labelled; got {rendered}");
        assert!(rendered.contains("project_coverage"), "got {rendered}");
    }

    #[test]
    fn load_or_default_returns_default_for_unregistered_provider() {
        let registry = DataRegistry::new();
        let mut ctx = test_ctx();
        let result: Vec<u8> = load_or_default(&mut ctx, &registry, "absent").expect("ok");
        assert!(result.is_empty(), "expected empty: {result:?}");
    }
}
