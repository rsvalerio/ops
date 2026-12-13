//! The `running_template_overhead` mis-budget diagnostic as an
//! observable value.

use super::*;

/// `ConfigurableTheme::new` does no I/O, so the mis-budget warning is a value the test reads.
#[test]
fn a_misbudgeted_theme_reports_its_diagnostic_as_a_value() {
    // The leading two spaces of `running_template` plus the widest tick glyph exceed 0 columns.
    let mut config: ThemeConfig = toml::from_str(MINIMAL_THEME_TOML).unwrap();
    config.running_template_overhead = 0;

    let theme = ConfigurableTheme::new(config);

    let diagnostic = theme
        .template_overhead_diagnostic()
        .expect("an overhead below the template's literal width must diagnose");
    assert!(
        diagnostic.contains("running_template_overhead is 0"),
        "diagnostic must name the configured value: {diagnostic}"
    );
    assert!(
        diagnostic.contains("columns"),
        "diagnostic must state the occupied lower bound: {diagnostic}"
    );
}

#[test]
fn a_well_budgeted_theme_diagnoses_nothing() {
    let config: ThemeConfig = toml::from_str(MINIMAL_THEME_TOML).unwrap();
    let theme = ConfigurableTheme::new(config);
    assert!(
        theme.template_overhead_diagnostic().is_none(),
        "the shared minimal fixture is well-budgeted; a diagnostic here would warn on every run"
    );
}
