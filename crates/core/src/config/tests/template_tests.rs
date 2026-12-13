use super::*;

#[test]
fn default_ops_file_exists_and_deserializes() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/.default.ops.toml");
    assert!(
        path.exists(),
        "src/.default.ops.toml must exist in the repo (base config; stack commands in .default.<stack>.ops.toml)"
    );
    let c: Config = toml::from_str(default_ops_toml()).expect("default config must deserialize");
    assert_eq!(c.output.theme, "classic");
    // The AUTO sentinel keeps deserialisation terminal-independent.
    assert_eq!(c.output.columns, 0);
    assert!(c.output.resolve_columns() > 0);
    assert!(c.output.show_error_detail);
    assert_eq!(c.output.stderr_tail_lines, 5);
    // Commands come from the stack defaults, not the base file.
    assert!(
        c.commands.is_empty(),
        "default config should have no commands; stack defaults are loaded separately"
    );
}

#[test]
fn init_template_with_rust_stack_includes_commands() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        crate::test_utils::canonical_root(&dir).join("Cargo.toml"),
        "[package]\nname = \"x\"\nversion = \"0.1.0\"\n",
    )
    .expect("write Cargo.toml");
    let sections = InitSections::from_flags(true, true, true);
    let content = init_template(&crate::test_utils::canonical_root(&dir), &sections)
        .expect("init_template must succeed");
    assert!(
        content.contains("[commands.build]"),
        "Rust stack init template must include [commands.build]"
    );
    assert!(
        content.contains("[commands.clippy]"),
        "Rust stack init template must include [commands.clippy]"
    );
    assert!(
        content.contains("[commands.verify]"),
        "Rust stack init template must include [commands.verify]"
    );
    assert!(
        content.contains("stack = \"rust\""),
        "Rust stack init template must set stack = \"rust\""
    );
}

#[test]
fn init_template_without_stack_omits_stack_commands() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sections = InitSections::from_flags(true, true, true);
    let content = init_template(&crate::test_utils::canonical_root(&dir), &sections)
        .expect("init_template must succeed");
    assert!(content.contains("[output]"), "init template must include base [output]");
    let config: Config = toml::from_str(&content).expect("init template must deserialize");
    assert!(config.commands.is_empty(), "init without detected stack should have no commands");
}

/// The auto probe is memoised: SIGWINCH within one `ops <cmd>` is not observed.
#[test]
fn resolve_columns_memoises_auto_probe() {
    let cfg = OutputConfig {
        theme: String::new(),
        columns: AUTO_COLUMNS,
        show_error_detail: false,
        stderr_tail_lines: 0,
        category_order: Vec::new(),
    };
    let first = cfg.resolve_columns();
    for _ in 0..16 {
        assert_eq!(cfg.resolve_columns(), first);
    }
}

#[test]
fn resolve_columns_pinned_value_is_not_cached() {
    let cfg = OutputConfig {
        theme: String::new(),
        columns: 137,
        show_error_detail: false,
        stderr_tail_lines: 0,
        category_order: Vec::new(),
    };
    assert_eq!(cfg.resolve_columns(), 137);
}

#[test]
fn init_template_always_includes_backlog() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sections = InitSections::from_flags(false, false, false);
    let content = init_template(&crate::test_utils::canonical_root(&dir), &sections)
        .expect("init_template must succeed");
    assert!(content.contains("[backlog]"), "template must include [backlog], got:\n{content}");
    assert!(content.contains("default_status = \"Triage\""));
    assert!(content.contains("backlog_directory = \".backlog\""));
}
