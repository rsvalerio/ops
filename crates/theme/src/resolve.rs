//! Theme resolution: name → [`ConfigurableTheme`] lookup and listing.

use indexmap::IndexMap;

use crate::configurable::ConfigurableTheme;
use crate::ThemeConfig;

/// Error type for theme resolution failures.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum ThemeError {
    #[error("Theme not found: {0}")]
    NotFound(String),
}

/// Resolve a theme name to a concrete [`ConfigurableTheme`].
///
/// Emits the `running_template_overhead` diagnostic here; the constructor does no I/O.
///
/// # Errors
///
/// [`ThemeError::NotFound`] if `themes` has no entry named `name`.
pub fn resolve_theme(
    name: &str,
    themes: &IndexMap<String, ThemeConfig>,
) -> Result<ConfigurableTheme, ThemeError> {
    let theme = themes
        .get(name)
        .map(|tc| ConfigurableTheme::new(tc.clone()))
        .ok_or_else(|| ThemeError::NotFound(name.to_string()))?;
    warn_on_template_overhead(&theme);
    Ok(theme)
}

fn warn_on_template_overhead(theme: &ConfigurableTheme) {
    if let Some(message) = theme.template_overhead_diagnostic() {
        ops_core::ui::warn(message);
    }
}

/// Owning sibling of [`resolve_theme`]: take the named entry out of `themes`
/// via `IndexMap::swap_remove`, avoiding the per-call `ThemeConfig::clone`.
///
/// # Errors
///
/// [`ThemeError::NotFound`] if `themes` has no entry named `name`.
pub fn resolve_theme_owned(
    name: &str,
    themes: &mut IndexMap<String, ThemeConfig>,
) -> Result<ConfigurableTheme, ThemeError> {
    let theme = themes
        .swap_remove(name)
        .map(ConfigurableTheme::new)
        .ok_or_else(|| ThemeError::NotFound(name.to_string()))?;
    warn_on_template_overhead(&theme);
    Ok(theme)
}

/// List all available theme names.
#[must_use]
pub fn list_theme_names(themes: &IndexMap<String, ThemeConfig>) -> Vec<String> {
    themes.keys().cloned().collect()
}
