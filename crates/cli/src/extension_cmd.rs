//! `cargo ops extension` - extension management commands.

use std::io::Write;

use ops_core::style;
use ops_core::table::{Cell, Color, OpsTable};
use ops_core::text::capitalize;
use ops_extension::{CommandRegistry, DataProviderSchema};

use crate::registry::{build_data_registry_from, collect_compiled_extensions};
use crate::tty::SelectOption;

fn format_list(items: &[String]) -> String {
    if items.is_empty() {
        "-".to_string()
    } else {
        items.join(", ")
    }
}

/// Run `ops extension list`.
pub fn run_extension_list(config: &ops_core::config::Config) -> anyhow::Result<()> {
    run_extension_list_to(config, &mut std::io::stdout())
}

fn run_extension_list_to(
    config: &ops_core::config::Config,
    w: &mut dyn Write,
) -> anyhow::Result<()> {
    let cwd = crate::cwd()?;

    let compiled = collect_compiled_extensions(config, &cwd);

    if compiled.is_empty() {
        writeln!(w, "No extensions compiled in.")?;
        return Ok(());
    }

    let mut generic: Vec<(&str, &dyn ops_extension::Extension)> = Vec::new();
    let mut by_stack: indexmap::IndexMap<
        ops_core::stack::Stack,
        Vec<(&str, &dyn ops_extension::Extension)>,
    > = indexmap::IndexMap::new();

    for (config_name, ext) in &compiled {
        let entry = (*config_name, ext.as_ref());
        match ext.stack() {
            None => generic.push(entry),
            Some(s) => by_stack.entry(s).or_default().push(entry),
        }
    }

    if !generic.is_empty() {
        writeln!(w, "Generic extensions:")?;
        write_extension_table(w, &generic)?;
    }

    for (stack, exts) in &by_stack {
        if !generic.is_empty() || by_stack.len() > 1 {
            writeln!(w)?;
        }
        writeln!(w, "{} extensions:", capitalize(stack.as_str()))?;
        write_extension_table(w, exts)?;
    }

    Ok(())
}

/// Description column width in extension/provider tables.
const DESC_TRUNCATION_WIDTH: u16 = 40;
const PROVIDER_DESC_TRUNCATION_WIDTH: u16 = 50;

// Callers pass header literals containing "Description"; a miss is an editing mistake.
#[allow(clippy::expect_used)]
fn description_col(headers: &[&str]) -> usize {
    headers.iter().position(|&h| h == "Description").expect("Description header must exist")
}

fn write_extension_table(
    w: &mut dyn Write,
    exts: &[(&str, &dyn ops_extension::Extension)],
) -> anyhow::Result<()> {
    let headers = ["Name", "Shortname", "Types", "Commands", "Data Provider", "Description"];
    let desc_col = description_col(&headers);

    let mut table = OpsTable::new();
    table.set_header(headers.to_vec());

    // Computed once per extension: the summary can run `register_commands` (I/O).
    // The dedupe set is per handler call, not per process.
    let mut warned: SelfShadowWarnedSet = SelfShadowWarnedSet::new();
    let summaries: Vec<(Vec<String>, Vec<String>)> = exts
        .iter()
        .map(|(_, ext)| {
            audit_command_self_shadow(*ext, &mut warned);
            extension_summary(*ext)
        })
        .collect();

    for ((config_name, ext), summary) in exts.iter().zip(summaries.iter()) {
        table.add_row(build_extension_row(&table, config_name, *ext, summary));
    }

    table.set_max_width(desc_col, DESC_TRUNCATION_WIDTH);

    writeln!(w, "{table}")?;
    Ok(())
}

/// Self-shadow warnings already emitted in one CLI handler invocation.
pub type SelfShadowWarnedSet = std::collections::HashSet<(String, String)>;

/// Prefer the static `command_names()` so list/show do not re-run
/// `register_commands`, which can perform I/O.
fn extension_summary(ext: &dyn ops_extension::Extension) -> (Vec<String>, Vec<String>) {
    let info = ext.info();
    let mut types = Vec::new();
    if info.types.is_datasource() {
        types.push("DATASOURCE".to_string());
    }
    if info.types.is_command() {
        types.push("COMMAND".to_string());
    }
    let commands: Vec<String> = if info.command_names.is_empty() {
        let mut cmd_registry = CommandRegistry::new();
        ext.register_commands(&mut cmd_registry);
        cmd_registry.keys().map(std::string::ToString::to_string).collect()
    } else {
        info.command_names.iter().map(|s| (*s).to_string()).collect()
    };
    (types, commands)
}

/// Emit one `tracing::warn!` per self-shadowing `(extension, command)` pair,
/// deduplicated against `warned`.
fn audit_command_self_shadow(ext: &dyn ops_extension::Extension, warned: &mut SelfShadowWarnedSet) {
    let info = ext.info();
    if !info.command_names.is_empty() {
        return;
    }
    let mut cmd_registry = CommandRegistry::new();
    ext.register_commands(&mut cmd_registry);
    for dup in cmd_registry.take_duplicate_inserts() {
        let key = (ext.name().to_string(), dup.to_string());
        if warned.insert(key) {
            tracing::warn!(
                command = %dup,
                extension = ext.name(),
                "extension registered the same command id more than once; the later registration shadows the earlier within this extension"
            );
        }
    }
}

/// Build a table row for a single extension.
fn build_extension_row(
    table: &OpsTable,
    config_name: &str,
    ext: &dyn ops_extension::Extension,
    summary: &(Vec<String>, Vec<String>),
) -> Vec<Cell> {
    let info = ext.info();
    let (types, commands) = summary;

    let data_provider = info.data_provider_name.map_or_default(std::string::ToString::to_string);

    // Registry-supplied text: build every cell via `OpsTable`'s sanitising constructors.
    let data_cell = if table.is_tty() && !data_provider.is_empty() {
        OpsTable::text_cell(&data_provider).fg(Color::Green)
    } else {
        OpsTable::text_cell(&data_provider)
    };

    vec![
        table.cell(config_name, Color::Cyan),
        OpsTable::text_cell(info.shortname),
        OpsTable::text_cell(&format_list(types)),
        OpsTable::text_cell(&format_list(commands)),
        data_cell,
        table.cell(info.description, Color::DarkGrey),
    ]
}

/// Run `ops extension show [name]`; no name opens the interactive picker.
pub fn run_extension_show(
    config: &ops_core::config::Config,
    name: Option<&str>,
) -> anyhow::Result<()> {
    run_extension_show_to(&mut std::io::stdout(), config, name, crate::tty::is_prompt_tty)
}

fn run_extension_show_to<F>(
    w: &mut dyn Write,
    config: &ops_core::config::Config,
    name: Option<&str>,
    is_tty: F,
) -> anyhow::Result<()>
where
    F: FnOnce() -> bool,
{
    let cwd = crate::cwd()?;
    // Walk the registry once; the schema path reuses `compiled`.
    let compiled = collect_compiled_extensions(config, &cwd);

    // Report "no extensions compiled in" before the TTY check so it shows
    // whatever stdout is.
    let resolved_name: String = if let Some(n) = name {
        n.to_string()
    } else {
        if compiled.is_empty() {
            anyhow::bail!("no extensions compiled in");
        }
        if !is_tty() {
            anyhow::bail!("extension show requires an interactive terminal (or pass a name)");
        }

        let options: Vec<SelectOption> = compiled
            .iter()
            .map(|(config_name, ext)| SelectOption {
                name: (*config_name).to_string(),
                description: ext.info().description.to_string(),
            })
            .collect();

        let selected = crate::prompt::require_answer(
            inquire::Select::new("Select an extension:", options).prompt(),
            "extension show",
        )?;
        selected.name
    };

    let resolved_idx = compiled
        .iter()
        .position(|(config_name, _)| *config_name == resolved_name.as_str())
        .ok_or_else(|| {
            // Registry slot order is link-time-dependent; sort for stable messages.
            let mut available: Vec<&str> = compiled.iter().map(|(n, _)| *n).collect();
            available.sort_unstable();
            anyhow::anyhow!(
                "extension not found: {}. Available: {}",
                resolved_name,
                available.join(", ")
            )
        })?;

    print_extension_details(w, resolved_idx, compiled, config, &cwd)
}

fn print_extension_details(
    w: &mut dyn Write,
    ext_idx: usize,
    compiled: Vec<(&'static str, Box<dyn ops_extension::Extension>)>,
    config: &ops_core::config::Config,
    cwd: &std::path::Path,
) -> anyhow::Result<()> {
    let table = OpsTable::new();
    let is_tty = table.is_tty();

    let (name, info, types, commands) = {
        let (config_name, boxed) = compiled
            .get(ext_idx)
            .ok_or_else(|| anyhow::anyhow!("extension index {ext_idx} is out of range"))?;
        let ext = boxed.as_ref();
        let mut warned: SelfShadowWarnedSet = SelfShadowWarnedSet::new();
        audit_command_self_shadow(ext, &mut warned);
        let summary = extension_summary(ext);
        (*config_name, ext.info(), summary.0, summary.1)
    };

    let data_provider =
        info.data_provider_name.map_or_else(|| "-".to_string(), std::string::ToString::to_string);

    write_object_header(w, "EXTENSION", name, info.description, is_tty)?;
    writeln!(w, "  Shortname:     {}", info.shortname)?;
    writeln!(w, "  Types:         {}", format_list(&types))?;
    writeln!(w, "  Commands:      {}", format_list(&commands))?;
    writeln!(w, "  Data provider: {data_provider}")?;

    if let Some(provider_name) = info.data_provider_name {
        match build_data_registry_from(compiled, config, cwd) {
            Ok(registry) => {
                if let Some(provider) = registry.get(provider_name) {
                    writeln!(w)?;
                    print_provider_info(w, provider_name, &provider.schema())?;
                }
            }
            Err(e) => {
                writeln!(w, "\nschema unavailable for provider '{provider_name}': {e:#}")?;
            }
        }
    }
    Ok(())
}

/// Shared "KIND: name\ndescription\n" preamble.
fn write_object_header(
    w: &mut dyn Write,
    kind: &str,
    name: &str,
    description: &str,
    is_tty: bool,
) -> anyhow::Result<()> {
    writeln!(w, "{kind}: {}", style::cyan_gated(name, is_tty))?;
    writeln!(w, "{description}")?;
    writeln!(w)?;
    Ok(())
}

fn print_provider_info(
    w: &mut dyn Write,
    name: &str,
    schema: &DataProviderSchema,
) -> anyhow::Result<()> {
    let table = OpsTable::new();
    write_object_header(w, "PROVIDER", name, schema.description, table.is_tty())?;

    if schema.fields.is_empty() {
        writeln!(w, "No fields documented.")?;
        return Ok(());
    }

    let provider_headers = ["Field", "Type", "Description"];
    let desc_col = description_col(&provider_headers);

    let mut table = OpsTable::new();
    table.set_header(provider_headers.to_vec());

    for field in &schema.fields {
        let row = vec![
            table.cell(field.name, Color::Yellow),
            table.cell(field.type_name, Color::DarkGrey),
            table.cell(field.description, Color::White),
        ];
        table.add_row(row);
    }

    table.set_max_width(desc_col, PROVIDER_DESC_TRUNCATION_WIDTH);

    writeln!(w, "{table}")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_extension_list_outputs_extensions() {
        let (_dir, _guard) = crate::test_utils::with_temp_config("");

        let config = ops_core::config::load_config_or_default("test");
        let mut buf = Vec::new();
        run_extension_list_to(&config, &mut buf).expect("should succeed");
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("Name") || output.contains("extensions"),
            "should produce meaningful output: {output}"
        );
    }

    #[test]
    fn run_extension_show_unknown_returns_error() {
        let (_dir, _guard) = crate::test_utils::with_temp_config("");

        let config = ops_core::config::load_config_or_default("test");
        let result = run_extension_show(&config, Some("nonexistent"));
        assert!(result.is_err(), "run_extension_show should error for unknown extension");
        let err = result.unwrap_err().to_string();
        assert!(err.contains("nonexistent"), "error should mention the name");
    }

    #[test]
    #[cfg(feature = "stack-rust")]
    fn run_extension_show_deps_succeeds() {
        let (_dir, _guard) = crate::test_utils::with_temp_config("");

        let config = ops_core::config::load_config_or_default("test");
        let result = run_extension_show(&config, Some("deps"));
        assert!(
            result.is_ok(),
            "run_extension_show should succeed for 'deps' (requires stack-rust)"
        );
    }

    #[test]
    fn run_extension_show_no_tty_returns_error() {
        let (_dir, _guard) = crate::test_utils::with_temp_config("");

        let config = ops_core::config::load_config_or_default("test");
        let mut buf = Vec::new();
        let result = run_extension_show_to(&mut buf, &config, None, || false);
        assert!(result.is_err(), "run_extension_show should fail without TTY when no name given");
        assert!(result.unwrap_err().to_string().contains("interactive terminal"));
    }

    #[test]
    fn run_extension_show_no_extensions_wins_over_no_tty() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r"
[extensions]
enabled = []
",
        );
        let config = ops_core::config::load_config_or_default("test");
        let mut buf = Vec::new();
        let result = run_extension_show_to(&mut buf, &config, None, || false);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        let compiled_count = collect_compiled_extensions(&config, &crate::cwd().unwrap()).len();
        if compiled_count == 0 {
            assert!(
                err.contains("no extensions compiled in"),
                "no-extensions diagnosis must win, got: {err}"
            );
        } else {
            assert!(
                err.contains("interactive terminal"),
                "with extensions present, TTY error is the correct one, got: {err}"
            );
        }
    }

    #[test]
    #[cfg(feature = "stack-rust")]
    fn run_extension_show_to_writes_extension_header_to_buffer() {
        let (_dir, _guard) = crate::test_utils::with_temp_config("");
        let config = ops_core::config::load_config_or_default("test");
        let mut buf = Vec::new();
        run_extension_show_to(&mut buf, &config, Some("deps"), || false)
            .expect("show should succeed for compiled-in extension");
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("EXTENSION:") && output.contains("deps"),
            "captured buffer must contain the EXTENSION header, got: {output}"
        );
        assert!(
            output.contains("Shortname:"),
            "captured buffer must contain a field row, got: {output}"
        );
    }

    #[test]
    fn print_provider_info_with_fields() {
        let schema = DataProviderSchema::new(
            "Test provider",
            vec![
                ops_extension::DataField::new("field_a", "String", "First field"),
                ops_extension::DataField::new("field_b", "Vec<u32>", "Second field"),
            ],
        );
        let mut buf = Vec::new();
        print_provider_info(&mut buf, "test_provider", &schema).expect("should succeed");
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("test_provider") || output.contains("PROVIDER"));
        assert!(output.contains("Test provider"));
        assert!(output.contains("field_a"));
        assert!(output.contains("field_b"));
    }

    #[test]
    fn print_provider_info_empty_fields() {
        let schema = DataProviderSchema::new("Empty provider", vec![]);
        let mut buf = Vec::new();
        print_provider_info(&mut buf, "empty", &schema).expect("should succeed");
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("No fields documented"));
    }

    #[cfg(feature = "stack-rust")]
    #[test]
    fn extension_summary_returns_types_and_commands() {
        let config = ops_core::config::Config::empty();
        let cwd = std::path::Path::new(".");
        let compiled = collect_compiled_extensions(&config, cwd);
        if let Some((_, ext)) = compiled.first() {
            let (types, _commands) = extension_summary(ext.as_ref());
            assert!(!types.is_empty(), "extension should have at least one type");
        }
    }

    #[test]
    fn run_extension_list_with_no_extensions() {
        let (_dir, _guard) = crate::test_utils::with_temp_config(
            r"
[extensions]
enabled = []
",
        );
        let config = ops_core::config::load_config_or_default("test");
        let mut buf = Vec::new();
        let result = run_extension_list_to(&config, &mut buf);
        assert!(result.is_ok());
    }

    #[test]
    fn print_extension_details_surfaces_registry_build_error() {
        let config = ops_core::config::Config {
            extensions: ops_core::config::ExtensionConfig {
                enabled: Some(vec![
                    "git".to_string(),
                    "definitely-not-a-real-extension-xyz".to_string(),
                ]),
            },
            ..ops_core::config::Config::empty()
        };
        let cwd = std::path::PathBuf::from(".");
        let compiled = collect_compiled_extensions(&config, &cwd);
        let idx = compiled
            .iter()
            .position(|(n, _)| *n == "git")
            .expect("git extension must be compiled in");
        let mut buf = Vec::new();
        print_extension_details(&mut buf, idx, compiled, &config, &cwd)
            .expect("should not propagate");
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("schema unavailable"),
            "expected user-visible schema note, got: {output}"
        );
        assert!(
            output.contains("definitely-not-a-real-extension-xyz"),
            "expected error cause in output, got: {output}"
        );
    }

    #[test]
    fn print_extension_details_registry_error_emits_only_to_writer() {
        let config = ops_core::config::Config {
            extensions: ops_core::config::ExtensionConfig {
                enabled: Some(vec![
                    "git".to_string(),
                    "definitely-not-a-real-extension-xyz".to_string(),
                ]),
            },
            ..ops_core::config::Config::empty()
        };
        let cwd = std::path::PathBuf::from(".");
        let compiled = collect_compiled_extensions(&config, &cwd);
        let Some(idx) = compiled.iter().position(|(n, _)| *n == "git") else {
            return; // stack-rust not compiled in; nothing to assert
        };
        let mut buf = Vec::new();
        let logs = crate::test_utils::capture_warnings(|| {
            print_extension_details(&mut buf, idx, compiled, &config, &cwd)
                .expect("should not propagate");
        });
        assert!(
            !logs.contains("could not build data registry for schema display"),
            "tracing channel must not duplicate the writer message, got: {logs}"
        );
    }

    #[test]
    fn extension_summary_warns_on_self_shadow() {
        use ops_core::config::{CommandSpec, ExecCommandSpec};
        use ops_extension::{CommandRegistry, Extension};

        struct DoubleRegisterExt;
        impl Extension for DoubleRegisterExt {
            fn name(&self) -> &'static str {
                "double_register_summary"
            }
            fn register_commands(&self, registry: &mut CommandRegistry) {
                registry.insert(
                    "lint".into(),
                    CommandSpec::Exec(ExecCommandSpec::new("first", Vec::<String>::new())),
                );
                registry.insert(
                    "lint".into(),
                    CommandSpec::Exec(ExecCommandSpec::new("second", Vec::<String>::new())),
                );
            }
        }

        let ext = DoubleRegisterExt;
        let captured = crate::test_utils::capture_warnings(|| {
            let mut warned: SelfShadowWarnedSet = SelfShadowWarnedSet::new();
            audit_command_self_shadow(&ext, &mut warned);
            let (_, commands) = extension_summary(&ext);
            assert_eq!(commands, vec!["lint".to_string()]);
        });
        assert!(
            captured.contains("double_register_summary") && captured.contains("lint"),
            "self-shadow warning must name extension and command id, got: {captured}"
        );
    }

    #[test]
    fn extension_summary_warn_is_dedup_per_cli_invocation() {
        use ops_core::config::{CommandSpec, ExecCommandSpec};
        use ops_extension::{CommandRegistry, Extension};

        struct DupExt;
        impl Extension for DupExt {
            fn name(&self) -> &'static str {
                "dedupe_warn_ext"
            }
            fn register_commands(&self, registry: &mut CommandRegistry) {
                registry.insert(
                    "lint".into(),
                    CommandSpec::Exec(ExecCommandSpec::new("first", Vec::<String>::new())),
                );
                registry.insert(
                    "lint".into(),
                    CommandSpec::Exec(ExecCommandSpec::new("second", Vec::<String>::new())),
                );
            }
        }

        fn run_one_invocation_and_count_warns(ext: &DupExt) -> usize {
            crate::test_utils::capture_warnings(|| {
                let mut warned: SelfShadowWarnedSet = SelfShadowWarnedSet::new();
                audit_command_self_shadow(ext, &mut warned);
                audit_command_self_shadow(ext, &mut warned);
                audit_command_self_shadow(ext, &mut warned);
            })
            .matches("dedupe_warn_ext")
            .count()
        }

        let ext = DupExt;
        assert_eq!(
            run_one_invocation_and_count_warns(&ext),
            1,
            "self-shadow warning must be emitted exactly once per CLI invocation"
        );
        // A fresh warned-set fires the warn again, exactly once.
        assert_eq!(
            run_one_invocation_and_count_warns(&ext),
            1,
            "two distinct invocations must dedupe independently"
        );
    }

    #[test]
    fn format_list_empty_returns_dash() {
        let items: Vec<String> = vec![];
        assert_eq!(format_list(&items), "-");
    }

    #[test]
    fn format_list_single_item() {
        let items = vec!["DATASOURCE".to_string()];
        assert_eq!(format_list(&items), "DATASOURCE");
    }

    #[test]
    fn format_list_multiple_items() {
        let items = vec!["DATASOURCE".to_string(), "COMMAND".to_string()];
        assert_eq!(format_list(&items), "DATASOURCE, COMMAND");
    }

    /// A picker cancel must reach `main` as the cancellation error (exit 130).
    #[test]
    fn extension_show_cancel_exits_130_without_an_error_frame() {
        for err in
            [inquire::InquireError::OperationCanceled, inquire::InquireError::OperationInterrupted]
        {
            let err = crate::prompt::require_answer(
                Err::<crate::tty::SelectOption, _>(err),
                "extension show",
            )
            .expect_err("a cancelled prompt must not yield an answer");
            assert_eq!(crate::extract_exit_code_override(&err), Some(crate::SIGINT_EXIT));
            assert_eq!(
                crate::prompt::cancellation_of(&err).map(ToString::to_string),
                Some("extension show cancelled".to_string()),
            );
        }
    }
}
