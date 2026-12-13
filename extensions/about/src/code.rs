//! Stack-agnostic `about code` subpage: language statistics table.

use std::io::Write;

use ops_core::project_identity::LanguageStat;
use ops_core::table::{Cell, OpsTable};
use ops_core::text::format_number;
use ops_extension::provider_names::{SQLITE, TOKEI};
use ops_extension::{Context, DataRegistry};

use crate::providers::warm_providers;

/// This project's per-language LOC statistics, via the shared canonical query.
pub fn query_language_stats(
    ctx: &mut Context,
    data_registry: &DataRegistry,
) -> Option<Vec<LanguageStat>> {
    warm_providers(ctx, data_registry, &[SQLITE, TOKEI], "code");

    let db = ops_sqlite::get_db(ctx)?;
    match ops_sqlite::sql::query_project_languages(db) {
        Ok(stats) if stats.is_empty() => None,
        Ok(stats) => Some(stats),
        Err(e) => {
            tracing::warn!(error = ?e, "language_stats: query_project_languages failed");
            None
        }
    }
}

/// Formats the per-language lines-of-code table; empty when `stats` is `None` or empty.
#[must_use = "render the returned table lines; recomputing them re-reads the stats"]
pub fn format_language_stats_section(stats: Option<&[LanguageStat]>) -> Vec<String> {
    let stats = match stats {
        Some(s) if !s.is_empty() => s,
        _ => return vec![],
    };

    let mut table = OpsTable::new();
    table.set_header(vec!["Language", "Lines of Code", "Files"]);

    for stat in stats {
        let loc_str = format!("{} ({:.1}%)", format_number(stat.loc), stat.loc_pct);
        let files_str = format!("{} ({:.1}%)", format_number(stat.files), stat.files_pct);
        table.add_row(vec![
            // Language names come from tooling output, so they are sanitised.
            OpsTable::text_cell(&stat.name),
            Cell::new(&loc_str),
            Cell::new(&files_str),
        ]);
    }

    let mut lines = vec![String::new()];
    lines.extend(table.to_string().lines().map(|l| format!("    {l}")));
    lines
}

/// Render `ops about code`: the per-language code breakdown, to stdout.
///
/// # Errors
///
/// If the current directory cannot be determined, a required data provider
/// fails, or writing the rendered output fails.
pub fn run_about_code(data_registry: &DataRegistry) -> anyhow::Result<()> {
    run_about_code_with(data_registry, &mut std::io::stdout())
}

/// Render the code breakdown to `writer`.
///
/// # Errors
///
/// If the current directory cannot be determined, a required data provider
/// fails, or writing the rendered output fails.
pub fn run_about_code_with(
    data_registry: &DataRegistry,
    writer: &mut dyn Write,
) -> anyhow::Result<()> {
    let mut ctx = crate::providers::subpage_context("code")?;

    let stats = query_language_stats(&mut ctx, data_registry);
    let lines = format_language_stats_section(stats.as_deref());
    writeln!(writer, "{}", lines.join("\n"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No worded empty state: a single bare newline, pinned so a message is a visible change.
    #[test]
    fn run_about_code_with_emits_nothing_but_a_newline_for_an_empty_registry() {
        let registry = DataRegistry::new();
        let mut out: Vec<u8> = Vec::new();
        run_about_code_with(&registry, &mut out).expect("runner must succeed");
        assert_eq!(String::from_utf8(out).unwrap(), "\n");
    }

    #[test]
    fn format_language_stats_section_empty() {
        assert!(
            format_language_stats_section(None).is_empty(),
            "expected empty: {:?}",
            format_language_stats_section(None)
        );
        assert!(
            format_language_stats_section(Some(&[])).is_empty(),
            "expected empty: {:?}",
            format_language_stats_section(Some(&[]))
        );
    }

    #[test]
    fn format_language_stats_section_with_data() {
        let stats = vec![
            LanguageStat::new("Rust", 8000, 40, 97.6, 88.9),
            LanguageStat::new("TOML", 200, 5, 2.4, 11.1),
        ];
        let output = format_language_stats_section(Some(&stats)).join("\n");
        assert!(output.contains("Rust"));
        assert!(output.contains("TOML"));
    }

    #[test]
    fn format_language_stats_section_single_language_shows_100_percent() {
        let stats = vec![LanguageStat::new("Rust", 5000, 25, 100.0, 100.0)];
        let output = format_language_stats_section(Some(&stats)).join("\n");
        assert!(output.contains("100.0%"));
    }

    #[test]
    fn query_language_stats_returns_none_when_db_lock_poisoned() {
        use ops_core::config::Config;
        use ops_extension::{Context, DataRegistry};
        use std::sync::Arc;

        let db = Arc::new(ops_sqlite::Sqlite::open_in_memory().expect("db"));
        ops_sqlite::init_schema(&db).expect("init_schema");

        // Poison the inner Mutex by panicking inside a guard.
        let poisoner = Arc::clone(&db);
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.lock().expect("lock");
            panic!("intentional poison");
        })
        .join();

        // Lock now poisoned — query path should log + return None.
        let config = Arc::new(Config::empty());
        let mut ctx = Context::new(config, std::path::PathBuf::from("/tmp"));
        ctx.attach_db(db);

        let registry = DataRegistry::new();
        assert!(query_language_stats(&mut ctx, &registry).is_none());
    }

    #[test]
    fn format_language_stats_section_percentages_add_up() {
        let stats = vec![
            LanguageStat::new("Rust", 750, 10, 75.0, 66.6),
            LanguageStat::new("TOML", 250, 5, 25.0, 33.3),
        ];
        let output = format_language_stats_section(Some(&stats)).join("\n");
        assert!(output.contains("75.0%"));
        assert!(output.contains("25.0%"));
    }

    #[test]
    fn format_language_stats_section_uses_stored_pct_after_filter() {
        // Pcts were computed over 10_000 LOC / 100 files; the stored 60%/30%
        // must win over a recompute over the slice (80%/20%).
        let stats = vec![
            LanguageStat::new("Rust", 6000, 60, 60.0, 60.0),
            LanguageStat::new("TOML", 1500, 30, 15.0, 30.0),
        ];
        let output = format_language_stats_section(Some(&stats)).join("\n");
        assert!(output.contains("60.0%"), "stored loc_pct expected: {output}");
        assert!(output.contains("15.0%"), "stored loc_pct expected: {output}");
        assert!(output.contains("30.0%"), "files_pct expected: {output}");
        assert!(
            !output.contains("80.0%"),
            "renderer must not recompute pct from truncated slice: {output}"
        );
    }
}
