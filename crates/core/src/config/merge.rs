//! Configuration merge logic: overlay application and field-level merging.

use indexmap::IndexMap;

use super::{Config, ConfigOverlay, OutputConfig, OutputConfigOverlay};

pub(super) fn merge_field<T>(base: &mut T, overlay: Option<T>) {
    if let Some(v) = overlay {
        *base = v;
    }
}

/// Merge overlay entries into base, last write wins; collisions are logged at debug level.
pub(super) fn merge_indexmap<K: Eq + std::hash::Hash + std::fmt::Debug, V>(
    base: &mut IndexMap<K, V>,
    overlay: Option<IndexMap<K, V>>,
) {
    if let Some(items) = overlay {
        // Scan for collisions only when debug is on: key formatting is pure overhead otherwise.
        // Keys are Debug-formatted first so a Display-rendering subscriber sees them escaped.
        if tracing::event_enabled!(tracing::Level::DEBUG) {
            let mut replaced: Option<Vec<String>> = None;
            for k in items.keys() {
                if base.contains_key(k) {
                    replaced.get_or_insert_with(Vec::new).push(format!("{k:?}"));
                }
            }
            if let Some(replaced) = replaced {
                tracing::debug!(
                    keys = ?replaced,
                    "config overlay shadows base entries (last-write-wins)"
                );
            }
        }
        base.extend(items);
    }
}

/// Merge `[extend.<target>]` overlay entries into base.
///
/// List fields (`commands`, `args`, matrix) concatenate in layer order rather than replace, so a
/// lower layer's appends survive; `help` / `category` replace.
fn merge_extend(
    base: &mut IndexMap<String, super::extend::ExtendEntry>,
    overlay: Option<IndexMap<String, super::extend::ExtendEntry>>,
) {
    if let Some(items) = overlay {
        for (target, entry) in items {
            let base_entry = base.entry(target).or_default();
            // Name this layer's appends in an existing `help` override, so a later
            // command-only layer cannot hide behind an earlier `help` (`apply_to_spec`
            // skips its auto-suffix when `help` is set).
            if entry.help.is_none() && !entry.commands.is_empty() {
                if let Some(help) = &mut base_entry.help {
                    help.push_str("; then ");
                    help.push_str(&entry.commands.join(", "));
                }
            }
            base_entry.commands.extend(entry.commands);
            base_entry.args.extend(entry.args);
            base_entry.matrix.append(&entry.matrix);
            if entry.help.is_some() {
                base_entry.help = entry.help;
            }
            if entry.category.is_some() {
                base_entry.category = entry.category;
            }
        }
    }
}

fn merge_output(base: &mut OutputConfig, overlay: OutputConfigOverlay) {
    let OutputConfigOverlay {
        theme,
        columns,
        show_error_detail,
        stderr_tail_lines,
        category_order,
    } = overlay;
    merge_field(&mut base.theme, theme);
    merge_field(&mut base.columns, columns);
    merge_field(&mut base.show_error_detail, show_error_detail);
    merge_field(&mut base.stderr_tail_lines, stderr_tail_lines);
    merge_field(&mut base.category_order, category_order);
}

/// Overwrite `dst` with a clone of the field when the overlay section and its field are both set.
fn copy_optional_field<T: Clone>(dst: &mut Option<T>, src: Option<&Option<T>>) {
    if let Some(Some(v)) = src {
        *dst = Some(v.clone());
    }
}

/// Merge overlay into base; only explicitly-set values overwrite.
///
/// Destructures the overlay so a new overlay field fails to compile until handled here.
pub fn merge_config(base: &mut Config, overlay: ConfigOverlay) {
    let ConfigOverlay {
        output,
        commands,
        extend,
        skip,
        data,
        themes,
        extensions,
        about,
        backlog,
        foundation,
        lint_actions,
        bump,
        cargo,
        stack,
    } = overlay;

    if let Some(output_overlay) = output {
        merge_output(&mut base.output, output_overlay);
    }
    merge_indexmap(&mut base.commands, commands);
    merge_extend(&mut base.extend, extend);
    for (target, steps) in skip.into_iter().flatten() {
        merge_indexmap(base.skip.entry(target).or_default(), Some(steps));
    }
    copy_optional_field(&mut base.data.path, data.as_ref().map(|d| &d.path));
    merge_indexmap(&mut base.themes, themes);
    copy_optional_field(&mut base.extensions.enabled, extensions.as_ref().map(|e| &e.enabled));
    copy_optional_field(&mut base.about.fields, about.as_ref().map(|a| &a.fields));
    // `[backlog]` merges per key, like data/about.
    if let Some(backlog) = backlog.as_ref() {
        copy_optional_field(&mut base.backlog.default_status, Some(&backlog.default_status));
        copy_optional_field(&mut base.backlog.statuses, Some(&backlog.statuses));
        copy_optional_field(&mut base.backlog.zero_padded_ids, Some(&backlog.zero_padded_ids));
        copy_optional_field(&mut base.backlog.task_prefix, Some(&backlog.task_prefix));
        copy_optional_field(&mut base.backlog.backlog_directory, Some(&backlog.backlog_directory));
    }
    merge_indexmap(&mut base.foundation.waivers, foundation.map(|f| f.waivers));
    for prefix in lint_actions.into_iter().flat_map(|l| l.allow) {
        if !base.lint_actions.allow.contains(&prefix) {
            base.lint_actions.allow.push(prefix);
        }
    }
    if let Some(bump) = bump {
        copy_optional_field(&mut base.bump.tag_prefix, Some(&bump.tag_prefix));
        copy_optional_field(&mut base.bump.branches, Some(&bump.branches));
        copy_optional_field(&mut base.bump.changelog, Some(&bump.changelog));
        copy_optional_field(&mut base.bump.skip_ci, Some(&bump.skip_ci));
        copy_optional_field(&mut base.bump.pre_hooks, Some(&bump.pre_hooks));
        merge_indexmap(&mut base.bump.authors, Some(bump.authors));
        merge_indexmap(&mut base.bump.types, Some(bump.types));
    }
    if let Some(cargo) = cargo.as_ref() {
        copy_optional_field(&mut base.cargo.locked, Some(&cargo.locked));
        copy_optional_field(&mut base.cargo.workspaces, Some(&cargo.workspaces));
        copy_optional_field(&mut base.cargo.lint_exemptions, Some(&cargo.lint_exemptions));
        copy_optional_field(&mut base.cargo.feature_sets, Some(&cargo.feature_sets));
    }
    if let Some(s) = stack {
        base.stack = Some(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn merge_field_some_overwrites_base() {
        let mut base = "original".to_string();
        merge_field(&mut base, Some("overlay".to_string()));
        assert_eq!(base, "overlay");
    }

    #[test]
    fn merge_field_none_preserves_base() {
        let mut base = "original".to_string();
        merge_field::<String>(&mut base, None);
        assert_eq!(base, "original");
    }

    #[test]
    fn merge_field_bool() {
        let mut base = true;
        merge_field(&mut base, Some(false));
        assert!(!base);

        merge_field(&mut base, None);
        assert!(!base);
    }

    #[test]
    fn merge_indexmap_inserts_new_keys() {
        let mut base = IndexMap::new();
        base.insert("a", 1);
        let overlay = IndexMap::from([("b", 2)]);
        merge_indexmap(&mut base, Some(overlay));
        assert_eq!(base.len(), 2);
        assert_eq!(base["b"], 2);
    }

    #[test]
    fn merge_indexmap_overwrites_existing_keys() {
        let mut base = IndexMap::from([("a", 1)]);
        let overlay = IndexMap::from([("a", 99)]);
        merge_indexmap(&mut base, Some(overlay));
        assert_eq!(base["a"], 99);
    }

    #[test]
    fn merge_indexmap_emits_debug_on_collision() {
        // Only the data outcome is checked; the debug event is a side effect.
        let mut base = IndexMap::from([("cmd-a", 1), ("cmd-b", 2)]);
        let overlay = IndexMap::from([("cmd-a", 10), ("cmd-c", 3)]);
        merge_indexmap(&mut base, Some(overlay));
        assert_eq!(base["cmd-a"], 10, "overlay should win on collision");
        assert_eq!(base["cmd-b"], 2, "non-collided base key preserved");
        assert_eq!(base["cmd-c"], 3, "new overlay key inserted");
    }

    /// A config key with embedded control characters must not forge a log line.
    #[test]
    #[serial_test::serial]
    fn merge_indexmap_collision_log_escapes_control_characters_in_keys() {
        let injected = "foo\n2026-01-01T00:00:00Z ERROR forged log line".to_string();
        let (logged, ()) = crate::test_utils::capture_tracing(tracing::Level::DEBUG, || {
            let mut base: IndexMap<String, i32> = IndexMap::new();
            base.insert(injected.clone(), 1);
            let overlay = IndexMap::from([(injected.clone(), 99)]);
            merge_indexmap(&mut base, Some(overlay));
        });

        assert!(
            logged.contains("config overlay shadows base entries"),
            "expected debug log, got: {logged}"
        );
        // Escaping turns the embedded \n into the two characters `\n`.
        for line in logged.lines() {
            assert!(
                !line.starts_with("2026-01-01"),
                "control-char in key forged a log line: {logged}"
            );
        }
        assert!(logged.contains("\\n"), "expected escaped \\n in captured output: {logged}");
    }

    #[test]
    fn merge_indexmap_none_preserves_base() {
        let mut base = IndexMap::from([("a", 1)]);
        merge_indexmap::<&str, i32>(&mut base, None);
        assert_eq!(base.len(), 1);
        assert_eq!(base["a"], 1);
    }

    #[test]
    fn merge_output_partial_overlay() {
        let mut base = OutputConfig::default();
        let overlay = OutputConfigOverlay {
            theme: Some("compact".to_string()),
            columns: None,
            show_error_detail: Some(false),
            stderr_tail_lines: None,
            category_order: None,
        };
        merge_output(&mut base, overlay);
        assert_eq!(base.theme, "compact");
        assert!(!base.show_error_detail);
        // Unchanged fields
        assert_eq!(base.stderr_tail_lines, 5);
    }

    #[test]
    fn merge_output_all_none_preserves_base() {
        let mut base = OutputConfig {
            theme: "custom".to_string(),
            columns: 120,
            show_error_detail: false,
            stderr_tail_lines: 10,
            category_order: vec!["dev".to_string()],
        };
        let overlay = OutputConfigOverlay::default();
        let expected_theme = base.theme.clone();
        merge_output(&mut base, overlay);
        assert_eq!(base.theme, expected_theme);
        assert_eq!(base.columns, 120);
        assert!(!base.show_error_detail);
        assert_eq!(base.stderr_tail_lines, 10);
        assert_eq!(base.category_order, vec!["dev"]);
    }

    #[test]
    fn merge_config_stack_override() {
        let mut base = Config::default();
        assert!(base.stack.is_none());
        let overlay = ConfigOverlay { stack: Some("rust".to_string()), ..Default::default() };
        merge_config(&mut base, overlay);
        assert_eq!(base.stack.as_deref(), Some("rust"));
    }

    #[test]
    fn merge_config_empty_overlay_preserves_base() {
        let mut base = Config { stack: Some("java".to_string()), ..Config::default() };
        let overlay = ConfigOverlay::default();
        merge_config(&mut base, overlay);
        assert_eq!(base.stack.as_deref(), Some("java"));
    }

    #[test]
    fn merge_config_data_path_override() {
        let mut base = Config::default();
        let overlay = ConfigOverlay {
            data: Some(super::super::DataConfigOverlay {
                path: Some(PathBuf::from("/custom/data.db")),
            }),
            ..Default::default()
        };
        merge_config(&mut base, overlay);
        assert_eq!(base.data.path.as_deref(), Some(Path::new("/custom/data.db")));
    }

    #[test]
    fn merge_config_extensions_enabled_override() {
        let mut base = Config::default();
        assert!(base.extensions.enabled.is_none());
        let overlay = ConfigOverlay {
            extensions: Some(super::super::ExtensionConfigOverlay {
                enabled: Some(vec!["about".to_string()]),
            }),
            ..Default::default()
        };
        merge_config(&mut base, overlay);
        assert_eq!(base.extensions.enabled.as_deref(), Some(vec!["about".to_string()].as_slice()));
    }

    #[test]
    fn merge_config_about_fields_override() {
        let mut base = Config::default();
        let overlay = ConfigOverlay {
            about: Some(super::super::AboutConfigOverlay {
                fields: Some(vec!["project".to_string(), "codebase".to_string()]),
            }),
            ..Default::default()
        };
        merge_config(&mut base, overlay);
        assert_eq!(base.about.fields, Some(vec!["project".to_string(), "codebase".to_string()]));
    }

    /// `[foundation.waivers]` merges per key: a later layer never drops an earlier waiver.
    #[test]
    fn merge_config_foundation_waivers_merge_per_key() {
        let mut base = Config::default();
        let layer: ConfigOverlay = toml::from_str(
            "[foundation.waivers]\n\"rustfmt.toml\" = \"a\"\n\"deny.toml\" = \"b\"\n",
        )
        .expect("parse layer");
        merge_config(&mut base, layer);
        let layer: ConfigOverlay =
            toml::from_str("[foundation.waivers]\n\"deny.toml\" = \"c\"\n").expect("parse layer");
        merge_config(&mut base, layer);
        assert_eq!(base.foundation.waivers.get("rustfmt.toml").map(String::as_str), Some("a"));
        assert_eq!(base.foundation.waivers.get("deny.toml").map(String::as_str), Some("c"));
    }

    /// `[lint_actions] allow` accumulates across layers without duplicates.
    #[test]
    fn merge_config_lint_actions_allow_accumulates() {
        let mut base = Config::default();
        for layer in [
            "[lint_actions]\nallow = [\"a/\", \"b/\"]\n",
            "[lint_actions]\nallow = [\"b/\", \"c/\"]\n",
        ] {
            let layer: ConfigOverlay = toml::from_str(layer).expect("parse layer");
            merge_config(&mut base, layer);
        }
        assert_eq!(base.lint_actions.allow, ["a/", "b/", "c/"]);
    }

    /// `[bump.types]` merges per key, and only a title or `false` is a value.
    #[test]
    fn merge_config_bump_types_merge_per_key() {
        use super::super::BumpType;
        let mut base = Config::default();
        assert_eq!(base.bump.tag_prefix(), "v");
        for layer in [
            "[bump]\ntag_prefix = \"\"\n[bump.types]\ndoc = \"Docs\"\nwip = \"WIP\"\n",
            "[bump.types]\nwip = false\n",
        ] {
            merge_config(&mut base, toml::from_str(layer).expect("parse layer"));
        }
        assert_eq!(base.bump.tag_prefix(), "");
        assert_eq!(base.bump.types.get("doc"), Some(&BumpType::Titled("Docs".to_owned())));
        assert_eq!(base.bump.types.get("wip"), Some(&BumpType::Hidden));
        for bad in ["[bump.types]\nwip = true\n", "[bump.types]\nwip = 1\n", "[bump]\nx = 1\n"] {
            assert!(toml::from_str::<ConfigOverlay>(bad).is_err(), "{bad}");
        }
    }

    /// A later layer replaces the branch list, and leaves alone what it does not name.
    #[test]
    fn merge_config_bump_branches_and_changelog() {
        let mut base = Config::default();
        assert_eq!(base.bump.branches(), ["main"]);
        assert_eq!(base.bump.changelog(), "CHANGELOG.md");
        for layer in [
            "[bump]\nbranches = [\"a\", \"b\"]\nchangelog = \"docs/LOG.md\"\n",
            "[bump]\nbranches = [\"release/*\"]\n",
        ] {
            merge_config(&mut base, toml::from_str(layer).expect("parse layer"));
        }
        assert_eq!(base.bump.branches(), ["release/*"]);
        assert_eq!(base.bump.changelog(), "docs/LOG.md");
    }

    /// Hooks are one list, which a later layer replaces; authors merge per name.
    #[test]
    fn merge_config_bump_hooks_marker_and_authors() {
        let mut base = Config::default();
        assert_eq!(base.bump.pre_hooks(), [""; 0]);
        assert_eq!(base.bump.skip_ci(), "[skip ci]");
        for layer in [
            "[bump]\npre_hooks = [\"a\", \"b\"]\nskip_ci = \"[ci skip]\"\nauthors = { A = \"a\" }\n",
            "[bump]\npre_hooks = [\"c\"]\nauthors = { B = \"b\" }\n",
        ] {
            merge_config(&mut base, toml::from_str(layer).expect("parse layer"));
        }
        assert_eq!(base.bump.pre_hooks(), ["c"]);
        assert_eq!(base.bump.skip_ci(), "[ci skip]");
        assert_eq!(base.bump.authors.len(), 2);
    }

    #[test]
    fn merge_config_commands_overlay() {
        use super::super::{CommandSpec, ExecCommandSpec};
        let mut base = Config::default();
        base.commands.insert(
            "existing".to_string(),
            CommandSpec::Exec(ExecCommandSpec {
                program: "echo".to_string(),
                ..Default::default()
            }),
        );
        let mut overlay_cmds = IndexMap::new();
        overlay_cmds.insert(
            "new_cmd".to_string(),
            CommandSpec::Exec(ExecCommandSpec {
                program: "cargo".to_string(),
                args: vec!["test".to_string()],
                ..Default::default()
            }),
        );
        let overlay = ConfigOverlay { commands: Some(overlay_cmds), ..Default::default() };
        merge_config(&mut base, overlay);
        assert!(base.commands.contains_key("existing"));
        assert!(base.commands.contains_key("new_cmd"));
    }

    /// `[extend]` concatenates instead of following [`merge_indexmap`]'s replace-on-collision rule.
    #[test]
    fn merge_config_skip_keeps_earlier_layers_steps() {
        let mut base = Config::empty();
        for layer in ["[skip.qa]\na = \"1\"\nb = \"1\"\n", "[skip.qa]\nb = \"2\"\n"] {
            merge_config(&mut base, toml::from_str(layer).unwrap());
        }
        let steps: Vec<(&str, &str)> =
            base.skip["qa"].iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(steps, [("a", "1"), ("b", "2")]);
    }

    #[test]
    fn merge_config_extend_concatenates_per_target() {
        use super::super::extend::ExtendEntry;
        let mut base = Config::default();
        base.extend.insert(
            "verify".to_string(),
            ExtendEntry { commands: vec!["from-base".to_string()], ..ExtendEntry::default() },
        );
        let overlay = ConfigOverlay {
            extend: Some(IndexMap::from([
                (
                    "verify".to_string(),
                    ExtendEntry {
                        commands: vec!["from-overlay".to_string()],
                        ..ExtendEntry::default()
                    },
                ),
                (
                    "qa".to_string(),
                    ExtendEntry {
                        commands: vec!["new-target".to_string()],
                        ..ExtendEntry::default()
                    },
                ),
            ])),
            ..Default::default()
        };
        merge_config(&mut base, overlay);
        assert_eq!(
            base.extend.get("verify").map_or_default(|e| e.commands.clone()),
            vec!["from-base".to_string(), "from-overlay".to_string()],
            "same-target entries must concatenate in layer order"
        );
        assert_eq!(
            base.extend.get("qa").map_or_default(|e| e.commands.clone()),
            vec!["new-target".to_string()],
            "new targets must be inserted"
        );
    }

    #[test]
    fn merge_config_extend_help_and_category_last_layer_wins() {
        use super::super::extend::ExtendEntry;
        let mut base = Config::default();
        base.extend.insert(
            "verify".to_string(),
            ExtendEntry {
                commands: vec!["from-base".to_string()],
                help: Some("base help".to_string()),
                category: Some("Base Cat".to_string()),
                ..ExtendEntry::default()
            },
        );
        let overlay = ConfigOverlay {
            extend: Some(IndexMap::from([(
                "verify".to_string(),
                ExtendEntry {
                    commands: vec!["from-overlay".to_string()],
                    help: Some("overlay help".to_string()),
                    ..ExtendEntry::default()
                },
            )])),
            ..Default::default()
        };
        merge_config(&mut base, overlay);
        let entry = base.extend.get("verify").expect("merged entry");
        assert_eq!(
            entry.commands,
            vec!["from-base".to_string(), "from-overlay".to_string()],
            "lists still concatenate"
        );
        assert_eq!(entry.help.as_deref(), Some("overlay help"), "the last layer's help wins");
        assert_eq!(
            entry.category.as_deref(),
            Some("Base Cat"),
            "a layer that sets no category keeps the earlier value"
        );
    }

    #[test]
    fn merge_config_extend_args_concatenate_per_target() {
        use super::super::extend::ExtendEntry;
        let mut base = Config::default();
        base.extend.insert(
            "clippy".to_string(),
            ExtendEntry { args: vec!["--locked".to_string()], ..ExtendEntry::default() },
        );
        let overlay = ConfigOverlay {
            extend: Some(IndexMap::from([(
                "clippy".to_string(),
                ExtendEntry { args: vec!["--verbose".to_string()], ..ExtendEntry::default() },
            )])),
            ..Default::default()
        };
        merge_config(&mut base, overlay);
        assert_eq!(
            base.extend.get("clippy").map_or_default(|e| e.args.clone()),
            vec!["--locked".to_string(), "--verbose".to_string()],
            "same-target args must concatenate in layer order"
        );
    }
}
