use super::*;

const WORKSPACE: &str =
    "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nrust-version = \"1.85\"\n";

fn workspace() -> tempfile::TempDir {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    std::fs::write(dir.path().join("Cargo.toml"), WORKSPACE).expect("root manifest");
    for name in ["a", "b"] {
        let member = dir.path().join("crates").join(name);
        std::fs::create_dir_all(&member).expect("member dir");
        std::fs::write(
            member.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
        )
        .expect("member manifest");
    }
    dir
}

fn read(dir: &tempfile::TempDir, rel: &str) -> String {
    std::fs::read_to_string(dir.path().join(rel)).expect("read")
}

fn no_waivers() -> IndexMap<String, String> {
    IndexMap::new()
}

/// The drift outside the `.ops.toml` house gates.
fn without_gates(drift: Vec<Drift>) -> Vec<Drift> {
    drift.into_iter().filter(|d| !gates::is_gate_location(&d.location)).collect()
}

#[test]
fn every_template_parses() {
    for file in &FILES {
        template_value(file.template).unwrap_or_else(|e| panic!("{}: {e:#}", file.path));
    }
    let lints = template_value(LINTS_TEMPLATE).expect("lints template");
    assert!(lints.get("lints").and_then(|l| l.get("clippy")).is_some());
}

#[test]
fn the_lints_template_polices_unsafe_code_at_a_warn_floor() {
    let lints = template_value(LINTS_TEMPLATE).expect("lints template");
    let level = lints
        .get("lints")
        .and_then(|l| l.get("rust"))
        .and_then(|r| r.get("unsafe_code"))
        .and_then(Value::as_str);
    assert_eq!(level, Some("warn"));
}

#[test]
fn scaffold_then_check_is_clean() {
    let dir = workspace();
    let written = scaffold(dir.path(), false).expect("scaffold");
    let targets: Vec<(&str, &Outcome)> =
        written.iter().map(|w| (w.target.as_str(), &w.outcome)).collect();
    assert_eq!(
        targets,
        vec![
            ("clippy.toml", &Outcome::Created),
            ("deny.toml", &Outcome::Created),
            ("rustfmt.toml", &Outcome::Created),
            (".config/nextest.toml", &Outcome::Created),
            ("mise.toml", &Outcome::Created),
            ("Cargo.toml:workspace.lints", &Outcome::Added),
            ("crates/a/Cargo.toml:lints", &Outcome::Added),
            ("crates/b/Cargo.toml:lints", &Outcome::Added),
            (".github/workflows/ci.yml", &Outcome::Created),
            (".ops.toml:lint_actions.allow", &Outcome::Created),
            (".gitignore", &Outcome::Created),
        ]
    );
    let report = check(dir.path(), &no_waivers(), &[]).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);

    let manifest = read(&dir, "Cargo.toml");
    assert!(manifest.starts_with(WORKSPACE), "existing content kept: {manifest}");
    assert!(manifest.contains("[workspace.lints.clippy]"));
    assert!(!manifest.contains("\n[lints."), "headers rewritten for a workspace");
    assert!(read(&dir, "crates/a/Cargo.toml").ends_with("\n\n[lints]\nworkspace = true\n"));
}

/// Before these gates became stack defaults, the scaffold wrote them into `.ops.toml`.
#[test]
fn gates_an_older_scaffold_wrote_and_their_waivers_pass() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    let ops_toml = read(&dir, ".ops.toml")
        + "\n[cargo]\nlocked = true\n\n[commands.release-lint]\nprogram = \"cargo\"\nargs = [\"clippy\", \"--release\"]\n\n[extend.qa]\ncommands = [\"release-lint\"]\n";
    std::fs::write(dir.path().join(".ops.toml"), ops_toml).expect("write");
    let waiver = ".ops.toml:commands.msrv-install".to_owned();
    let waivers = IndexMap::from([(waiver.clone(), "no toolchain download".to_owned())]);
    let report = check(dir.path(), &waivers, &[]).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
    assert_eq!(report.unused_waivers, [waiver]);
}

#[test]
fn clippy_msrv_follows_rust_version_and_is_not_baseline() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    assert!(read(&dir, "clippy.toml").contains("\nmsrv = \"1.85\"\n"));
    let edited = read(&dir, "clippy.toml").replace("msrv = \"1.85\"", "msrv = \"1.90\"");
    std::fs::write(dir.path().join("clippy.toml"), edited).expect("write");
    assert!(
        check(dir.path(), &no_waivers(), &[]).expect("check").drift.is_empty(),
        "expected empty: {:?}",
        check(dir.path(), &no_waivers(), &[]).expect("check").drift
    );
}

#[test]
fn a_non_numeric_rust_version_is_not_rendered() {
    assert!(is_plain_version("1.85"));
    assert!(is_plain_version("1.85.0"));
    assert!(!is_plain_version("1.85\"\nx = \"y"));
    assert!(!is_plain_version("1..85"));
    assert!(!is_plain_version(""));
}

#[test]
fn scaffold_keeps_local_edits_without_force() {
    let dir = workspace();
    std::fs::write(dir.path().join("deny.toml"), "# mine\n").expect("seed");
    let written = scaffold(dir.path(), false).expect("scaffold");
    assert_eq!(written[1].outcome, Outcome::Kept);
    assert_eq!(read(&dir, "deny.toml"), "# mine\n");

    let again = scaffold(dir.path(), false).expect("second scaffold");
    assert!(again.iter().all(|w| w.outcome == Outcome::Kept), "{again:?}");
    assert_eq!(read(&dir, "Cargo.toml").matches("[workspace.lints.clippy]").count(), 1);
}

#[test]
fn force_replaces_files_and_the_lint_table() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::write(dir.path().join("deny.toml"), "# mine\n").expect("seed");
    let manifest = read(&dir, "Cargo.toml").replace("panic = \"warn\"", "panic = \"allow\"");
    std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("edit");

    let written = scaffold(dir.path(), true).expect("force scaffold");
    assert_eq!(written[1].outcome, Outcome::Replaced);
    assert_eq!(written[5].outcome, Outcome::Replaced);
    assert!(read(&dir, "deny.toml").contains("[licenses]"));
    let manifest = read(&dir, "Cargo.toml");
    assert_eq!(manifest.matches("[workspace.lints.clippy]").count(), 1);
    assert!(manifest.contains("\npanic = \"warn\""));
    assert!(
        check(dir.path(), &no_waivers(), &[]).expect("check").drift.is_empty(),
        "expected empty: {:?}",
        check(dir.path(), &no_waivers(), &[]).expect("check").drift
    );
}

#[test]
fn check_reports_drift_with_locations() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::remove_file(dir.path().join("rustfmt.toml")).expect("rm");
    let clippy = read(&dir, "clippy.toml")
        .replace("cognitive-complexity-threshold = 25", "cognitive-complexity-threshold = 30");
    std::fs::write(dir.path().join("clippy.toml"), clippy).expect("edit");
    std::fs::write(dir.path().join("crates/b/Cargo.toml"), "[package]\nname = \"b\"\n")
        .expect("edit");

    let report = check(dir.path(), &no_waivers(), &[]).expect("check");
    let locations: Vec<&str> = report.drift.iter().map(|d| d.location.as_str()).collect();
    assert_eq!(
        locations,
        vec![
            "clippy.toml:cognitive-complexity-threshold",
            "rustfmt.toml",
            "crates/b/Cargo.toml:lints.workspace",
        ]
    );
}

#[test]
fn additions_are_not_drift_and_stricter_lints_pass() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    let deny = read(&dir, "deny.toml")
        .replace("yanked = \"warn\"", "yanked = \"warn\"\nignore = [\"RUSTSEC-2020-0163\"]");
    std::fs::write(dir.path().join("deny.toml"), deny).expect("edit");
    let manifest = read(&dir, "Cargo.toml").replace("= \"warn\"", "= \"deny\"");
    std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("edit");
    assert!(
        check(dir.path(), &no_waivers(), &[]).expect("check").drift.is_empty(),
        "expected empty: {:?}",
        check(dir.path(), &no_waivers(), &[]).expect("check").drift
    );
}

#[test]
fn waivers_cover_files_and_tables_and_stale_ones_are_reported() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::remove_file(dir.path().join("rustfmt.toml")).expect("rm");
    let manifest = read(&dir, "Cargo.toml").replace("todo = \"warn\"\n", "");
    std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("edit");

    let waivers: IndexMap<String, String> = [
        ("rustfmt.toml", "keeps rustfmt defaults"),
        ("Cargo.toml:workspace.lints.clippy", "own clippy policy"),
        ("deny.toml:graph", "nothing drifts here"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let report = check(dir.path(), &waivers, &[]).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
    assert_eq!(report.waived.len(), 2);
    assert_eq!(report.unused_waivers, vec!["deny.toml:graph".to_owned()]);
}

#[test]
fn waiver_prefix_matching_respects_segment_boundaries() {
    assert!(waiver_covers("rustfmt.toml", "rustfmt.toml"));
    assert!(waiver_covers("rustfmt.toml", "rustfmt.toml:max_width"));
    assert!(waiver_covers("Cargo.toml:workspace.lints", "Cargo.toml:workspace.lints.clippy.panic"));
    assert!(!waiver_covers("clippy.toml:allow", "clippy.toml:allow-unwrap-in-tests"));
    assert!(!waiver_covers("Cargo.toml", "crates/a/Cargo.toml:lints.workspace"));
}

#[test]
fn a_file_name_dot_is_not_a_waiver_boundary() {
    for waiver in ["Cargo", "deny", "clippy", ".config/nextest", ""] {
        for location in [
            "Cargo.toml:workspace.lints.clippy.panic",
            "deny.toml",
            "clippy.toml:allow-unwrap-in-tests",
            ".config/nextest.toml",
            ".ops.toml:cargo.workspaces.fuzz",
        ] {
            assert!(!waiver_covers(waiver, location), "{waiver:?} covers {location:?}");
        }
    }
    assert!(!waiver_covers("Cargo.toml:", "Cargo.toml:workspace.lints"));
    assert!(waiver_covers(".config/nextest.toml", ".config/nextest.toml:profile.ci"));
}

#[test]
fn a_dotted_workspace_dir_is_one_segment() {
    let dir = workspace();
    let tools = dir.path().join("tools.x");
    std::fs::create_dir_all(&tools).expect("tools dir");
    std::fs::write(tools.join("Cargo.toml"), "[package]\nname = \"t\"\n[workspace]\n")
        .expect("tools manifest");
    let location = ".ops.toml:cargo.workspaces.\"tools.x\"";
    let report = check(dir.path(), &no_waivers(), &[]).expect("check");
    assert_eq!(workspace_drift(&report).first().map(|(l, _)| *l), Some(location));
    assert!(!waiver_covers(".ops.toml:cargo.workspaces.tools", location));
    let waivers = IndexMap::from([(location.to_owned(), "held back".to_owned())]);
    let report = check(dir.path(), &waivers, &[]).expect("check");
    assert!(workspace_drift(&report).is_empty(), "expected empty: {:?}", workspace_drift(&report));
    assert!(report.unused_waivers.is_empty(), "expected empty: {:?}", report.unused_waivers);
}

#[test]
fn single_package_gets_lints_directly() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"solo\"\nversion = \"0.1.0\"\nrust-version = \"1.80\"\n",
    )
    .expect("manifest");
    let written = scaffold(dir.path(), false).expect("scaffold");
    assert!(written.iter().any(|w| w.target == "Cargo.toml:lints"), "{written:?}");
    let manifest = read(&dir, "Cargo.toml");
    assert!(manifest.contains("\n[lints.clippy]\n"));
    assert!(read(&dir, "clippy.toml").contains("msrv = \"1.80\""));
    assert!(
        check(dir.path(), &no_waivers(), &[]).expect("check").drift.is_empty(),
        "expected empty: {:?}",
        check(dir.path(), &no_waivers(), &[]).expect("check").drift
    );
}

#[test]
fn a_root_that_is_also_a_package_opts_itself_in() {
    let dir = workspace();
    let root = format!("[package]\nname = \"root\"\nversion = \"0.1.0\"\n\n{WORKSPACE}");
    std::fs::write(dir.path().join("Cargo.toml"), root).expect("manifest");
    scaffold(dir.path(), false).expect("scaffold");
    let manifest = read(&dir, "Cargo.toml");
    assert!(manifest.contains("\n[lints]\nworkspace = true\n"), "{manifest}");
    assert!(
        check(dir.path(), &no_waivers(), &[]).expect("check").drift.is_empty(),
        "expected empty: {:?}",
        check(dir.path(), &no_waivers(), &[]).expect("check").drift
    );
}

#[test]
fn a_root_package_that_lists_itself_is_one_member() {
    let dir = workspace();
    let root = "[package]\nname = \"root\"\nversion = \"0.1.0\"\n\n\
                [workspace]\nmembers = [\"./\", \"crates/*\"]\n";
    std::fs::write(dir.path().join("Cargo.toml"), root).expect("manifest");
    let text = read(&dir, "Cargo.toml");
    let members = workspace_members(dir.path(), &text, true).expect("members");
    let roots = members.iter().filter(|m| *m == ops_about_rust::ROOT_MEMBER).count();
    assert_eq!(roots, 1, "{members:?}");
    assert_eq!(members.len(), 3, "{members:?}");
}

#[test]
fn missing_manifest_is_an_error() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    let err = scaffold(dir.path(), false).expect_err("no Cargo.toml");
    assert!(format!("{err:#}").contains("Cargo.toml"));
}

#[cfg(unix)]
#[test]
fn a_symlinked_config_dir_is_refused() {
    let dir = workspace();
    let outside = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    std::os::unix::fs::symlink(outside.path(), dir.path().join(".config")).expect("symlink");
    let err = scaffold(dir.path(), false).expect_err("symlinked .config");
    assert!(format!("{err:#}").contains("symlink"));
    assert!(!outside.path().join("nextest.toml").exists());
}

#[cfg(unix)]
#[test]
fn a_member_dir_symlinked_out_of_the_repo_is_left_alone() {
    let dir = workspace();
    let outside = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    let manifest = "[package]\nname = \"elsewhere\"\nversion = \"0.1.0\"\n";
    std::fs::write(outside.path().join("Cargo.toml"), manifest).expect("outside manifest");
    std::os::unix::fs::symlink(outside.path(), dir.path().join("crates").join("x"))
        .expect("symlink");
    let root = WORKSPACE.replace("[\"crates/*\"]", "[\"crates/a\", \"crates/x\"]");
    std::fs::write(dir.path().join("Cargo.toml"), root).expect("literal members");
    let written = scaffold(dir.path(), false).expect("scaffold");
    assert!(written.iter().all(|w| !w.target.starts_with("crates/x")), "{written:?}");
    assert_eq!(std::fs::read_to_string(outside.path().join("Cargo.toml")).expect("read"), manifest);
}

#[cfg(unix)]
#[test]
fn a_member_manifest_symlinked_out_of_the_repo_is_refused() {
    let dir = workspace();
    let outside = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    let manifest = "[package]\nname = \"elsewhere\"\nversion = \"0.1.0\"\n";
    let target = outside.path().join("Cargo.toml");
    std::fs::write(&target, manifest).expect("outside manifest");
    let member = dir.path().join("crates/a/Cargo.toml");
    std::fs::remove_file(&member).expect("rm member manifest");
    std::os::unix::fs::symlink(&target, &member).expect("symlink");
    let err = scaffold(dir.path(), false).expect_err("member manifest outside the repo");
    assert!(format!("{err:#}").contains("outside the repo"), "{err:#}");
    assert_eq!(std::fs::read_to_string(&target).expect("read"), manifest);
    assert!(!dir.path().join("clippy.toml").exists(), "refused before any write");
}

#[cfg(unix)]
#[test]
fn a_member_symlinked_inside_the_repo_is_written() {
    let dir = workspace();
    std::fs::rename(dir.path().join("crates/b"), dir.path().join("b-real")).expect("move");
    std::os::unix::fs::symlink(dir.path().join("b-real"), dir.path().join("crates/b"))
        .expect("symlink");
    scaffold(dir.path(), false).expect("scaffold");
    assert!(read(&dir, "b-real/Cargo.toml").contains("[lints]\nworkspace = true\n"));
}

fn mise_template() -> Value {
    let file =
        FILES.iter().find(|f| f.path == "mise.toml").expect("mise.toml is a foundation file");
    template_value(file.template).expect("mise template")
}

#[test]
fn mise_template_pins_rust_components_and_a_check_only_ops() {
    let mise = mise_template();
    let tools = mise.get("tools").expect("[tools]");
    let rust = tools.get("rust").expect("rust pin");
    assert_eq!(rust.get("components").and_then(Value::as_str), Some("rustfmt,clippy"));
    let ops = tools.get("ops").and_then(Value::as_str).expect("ops pin");
    let parts: Vec<u64> = ops.split('.').map(|p| p.parse().expect("numeric ops pin")).collect();
    assert!(parts >= vec![0, 77, 0], "ops {ops} predates check-only verify");
    for tool in [
        "cargo-deny",
        "cargo-machete",
        "cargo-nextest",
        "cargo-edit",
        "trivy",
        "aqua:taiki-e/cargo-llvm-cov",
    ] {
        assert!(tools.get(tool).is_some(), "{tool} is pinned");
    }
    for alias in ["ops", "cargo-nextest", "cargo-machete", "cargo-edit"] {
        assert!(mise.get("tool_alias").and_then(|a| a.get(alias)).is_some(), "{alias} is aliased");
    }
}

#[test]
fn ops_own_mise_toml_matches_the_template() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mise.toml");
    let text = std::fs::read_to_string(&path).expect("ops's mise.toml");
    let actual = Value::Table(toml::from_str(&text).expect("ops's mise.toml parses"));
    let mut expected = mise_template();
    let mut drift = Vec::new();
    // Compared with the template's own floor: this repo can only pin the release that raises it
    // once that release is out.
    let floor = expected["tools"].as_table_mut().and_then(|tools| tools.remove("ops"));
    let version = |v: &Value| v.as_str().and_then(|v| v.parse::<OpsVersion>().ok());
    let pin = version(&actual["tools"]["ops"]).expect("ops's mise.toml pins a release of ops");
    assert!(pin >= floor.as_ref().and_then(version).expect("floor"), "{pin}");
    compare::compare(&expected, Some(&actual), "mise.toml", Rule::Exact, &mut drift);
    assert!(drift.is_empty(), "{drift:?}");
}

#[test]
fn mise_pin_drift_is_reported_and_tool_additions_are_not() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    let mise = read(&dir, "mise.toml")
        .replace("trivy = \"0.77.0\"", "trivy = \"0.69.0\"")
        .replace("cargo-deny = \"0.22.3\"\n", "")
        + "cocogitto = \"7.0.0\"\n";
    std::fs::write(dir.path().join("mise.toml"), mise).expect("edit");

    let report = check(dir.path(), &no_waivers(), &[]).expect("check");
    assert_eq!(
        report.drift,
        vec![
            Drift::new("mise.toml:tools.cargo-deny", "missing"),
            Drift::new("mise.toml:tools.trivy", "expected \"0.77.0\", found \"0.69.0\""),
        ]
    );

    let waivers: IndexMap<String, String> = [
        ("mise.toml:tools.trivy", "held back until the scanner fix ships"),
        ("mise.toml:tools.cargo-deny", "installed by the distro"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let report = check(dir.path(), &waivers, &[]).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
    assert_eq!(report.waived.len(), 2);
    assert!(report.unused_waivers.is_empty(), "expected empty: {:?}", report.unused_waivers);
}

#[test]
fn a_missing_mise_toml_is_drift_and_scaffold_writes_it() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::remove_file(dir.path().join("mise.toml")).expect("rm");
    let report = check(dir.path(), &no_waivers(), &[]).expect("check");
    assert_eq!(report.drift, vec![Drift::new("mise.toml", "missing")]);

    let written = scaffold(dir.path(), false).expect("rescaffold");
    let mise = written.iter().find(|w| w.target == "mise.toml").expect("mise.toml target");
    assert_eq!(mise.outcome, Outcome::Created);
    assert!(
        check(dir.path(), &no_waivers(), &[]).expect("check").drift.is_empty(),
        "expected empty: {:?}",
        check(dir.path(), &no_waivers(), &[]).expect("check").drift
    );
}

fn check_with_ops_pin(pin: &str) -> Vec<Drift> {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    let mise = read(&dir, "mise.toml");
    let running = format!("ops = \"{}\"", env!("CARGO_PKG_VERSION"));
    assert!(mise.contains(&running), "the scaffold pins the running ops: {mise}");
    let edited = mise.replace(&running, &format!("ops = {pin}"));
    std::fs::write(dir.path().join("mise.toml"), edited).expect("edit");
    // The scaffolded `[lint_actions]` needs ops 0.75.0; only the floor is under test.
    std::fs::remove_file(dir.path().join(".ops.toml")).expect("rm .ops.toml");
    without_gates(check(dir.path(), &no_waivers(), &[]).expect("check").drift)
}

#[test]
fn the_ops_pin_is_a_floor_so_the_running_ops_passes_unwaived() {
    for pin in [
        format!("\"{}\"", env!("CARGO_PKG_VERSION")),
        "\"1.0.0\"".to_owned(),
        // The config check and the floor check both accept a leading `v`.
        "\"v1.0.0\"".to_owned(),
        "{ version = \"1.0.0\" }".to_owned(),
    ] {
        let drift = check_with_ops_pin(&pin);
        assert!(drift.is_empty(), "{pin}: {drift:?}");
    }
}

#[test]
fn a_config_field_newer_than_the_ops_pin_is_drift_and_waivable() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::write(dir.path().join(".ops.toml"), "[commands.a]\nprogram = \"x\"\nraw = true\n")
        .expect("write");
    let running = format!("ops = \"{}\"", env!("CARGO_PKG_VERSION"));
    let mise = read(&dir, "mise.toml").replace(&running, "ops = \"0.77.0\"");
    std::fs::write(dir.path().join("mise.toml"), mise).expect("edit");
    let location = ".ops.toml:commands.a.raw";
    let report = check(dir.path(), &no_waivers(), &[]).expect("check");
    let drift = without_gates(report.drift);
    assert_eq!(drift.len(), 2, "{drift:?}");
    assert_eq!(drift[0].location, "mise.toml:tools.ops", "below the floor: {drift:?}");
    assert_eq!(drift[1], Drift::new(location, "needs ops 0.85.0, but mise.toml pins 0.77.0"));

    let waivers = IndexMap::from([
        (location.to_owned(), "held back".to_owned()),
        ("mise.toml:tools.ops".to_owned(), "held back".to_owned()),
    ]);
    let report = check(dir.path(), &waivers, &[]).expect("check");
    let drift = without_gates(report.drift);
    assert!(drift.is_empty(), "{drift:?}");
}

/// A silent pass on a mise location only the pin lookup reads would hide
/// the very fields this check exists to flag.
#[test]
fn a_broken_mise_location_is_drift_not_a_silent_pass() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::write(dir.path().join(".ops.toml"), "[commands.a]\nprogram = \"x\"\nraw = true\n")
        .expect("write");
    std::fs::write(dir.path().join(".mise.toml"), "not = = toml").expect("write");
    let drift = without_gates(check(dir.path(), &no_waivers(), &[]).expect("check").drift);
    assert_eq!(drift.len(), 1, "{drift:?}");
    assert_eq!(drift[0].location, "mise.toml");
    assert!(drift[0].message.contains(".mise.toml"), "{drift:?}");
}

#[test]
fn a_forced_scaffold_writes_nothing_over_a_config_that_does_not_parse() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::write(dir.path().join("deny.toml"), "# mine\n").expect("write");
    std::fs::create_dir(dir.path().join(".ops.d")).expect("mkdir");
    std::fs::write(dir.path().join(".ops.d/a.toml"), "not = = toml").expect("write");
    scaffold(dir.path(), true).expect_err("the fragment does not parse");
    assert_eq!(read(&dir, "deny.toml"), "# mine\n");
}

#[test]
fn a_forced_scaffold_repairs_locking_and_the_allow_list_together_or_not_at_all() {
    let dir = workspace();
    let config = dir.path().join(".ops.toml");
    let refused = "lint_actions = { allow = [] }\n[cargo]\nlocked = false\n";
    std::fs::write(&config, refused).expect("write");
    scaffold(dir.path(), true).expect_err("an inline table cannot take the entry");
    assert_eq!(read(&dir, ".ops.toml"), refused);

    std::fs::write(&config, "[cargo]\nlocked = false\n").expect("write");
    scaffold(dir.path(), true).expect("scaffold");
    let text = read(&dir, ".ops.toml");
    assert!(text.contains("locked = true") && text.contains("rsvalerio/forge/"), "{text}");
}

#[test]
fn a_config_that_does_not_parse_is_drift_against_the_pin_not_an_error() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::write(dir.path().join(".ops.toml"), "not = = toml").expect("write");
    let report = check(dir.path(), &no_waivers(), &[]).expect("check");
    assert_eq!(report.drift.len(), 1, "{:?}", report.drift);
    assert_eq!(report.drift[0].location, ".ops.toml");
}

#[test]
fn the_floor_moves_to_the_release_that_made_the_gates_defaults() {
    let v = |text: &str| text.parse::<OpsVersion>().expect("version");
    assert_eq!(ops_floor(v("0.102.0"), v("0.110.0")), v("0.102.0"));
    assert_eq!(ops_floor(v("0.102.0"), v("0.111.0")), v("0.111.0"));
    assert_eq!(ops_floor(v("0.112.0"), v("0.113.0")), v("0.112.0"));
}

#[test]
fn a_pin_older_than_the_release_scopes_is_drift() {
    let drift = release_pin_drift(OpsVersion::new(0, 113, 0)).expect("drift");
    assert_eq!(drift.location, "mise.toml:tools.ops");
    assert!(drift.message.contains("\"0.114.0\" or later"), "{drift:?}");
    assert!(release_pin_drift(RELEASE_SCOPES_SINCE).is_none());
}

#[test]
fn an_ops_pin_below_the_floor_or_unversioned_is_drift() {
    let template = mise_template()["tools"]["ops"].as_str().expect("floor").parse().expect("floor");
    let floor = ops_floor(template, env!("CARGO_PKG_VERSION").parse().expect("running version"));
    for pin in [
        "\"0.101.9\"",
        "\"0.77.0\"",
        "\"0.9.0\"",
        "\"latest\"",
        "77",
        "\"77\"",
        "\"1.0\"",
        "\"1.0.0.0\"",
    ] {
        assert_eq!(
            check_with_ops_pin(pin),
            vec![Drift::new(
                "mise.toml:tools.ops",
                format!(
                    "expected \"{floor}\" or later, found {pin}: an older ops does not run every \
                     gate of the foundation"
                )
            )],
            "{pin}"
        );
    }
}

#[test]
fn the_scaffold_pins_the_running_ops_which_meets_the_floor() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    let mise: toml::Table = toml::from_str(&read(&dir, "mise.toml")).expect("mise.toml parses");
    assert_eq!(mise["tools"]["ops"].as_str(), Some(env!("CARGO_PKG_VERSION")));
    assert_eq!(mise["tool_alias"]["ops"].as_str(), Some("github:rsvalerio/ops"), "alias kept");
    let floor = mise_template()["tools"]["ops"].as_str().map(str::parse::<OpsVersion>);
    let running = env!("CARGO_PKG_VERSION").parse::<OpsVersion>().expect("running version");
    assert!(floor.expect("floor").expect("floor parses") <= running, "the floor is released");
}

#[test]
fn a_malformed_foundation_file_is_drift_naming_the_line_and_column() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::write(dir.path().join("deny.toml"), "[graph]\nall-features = true\nbroken = = 1\n")
        .expect("edit");

    let drift = check(dir.path(), &no_waivers(), &[]).expect("check").drift;
    let [only] = drift.as_slice() else {
        panic!("expected one drift, got {drift:?}");
    };
    assert_eq!(only.location, "deny.toml");
    assert!(only.message.starts_with("does not parse at line 3, column 10: "), "{}", only.message);
    assert!(!only.message.contains('\n'), "{}", only.message);
}

#[test]
fn a_malformed_member_manifest_is_its_own_drift_and_a_scaffold_error() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::write(dir.path().join("crates/b/Cargo.toml"), "[package]\nname = \"b\n")
        .expect("edit");

    let drift = check(dir.path(), &no_waivers(), &[]).expect("check").drift;
    let [only] = drift.as_slice() else {
        panic!("expected one drift, got {drift:?}");
    };
    assert_eq!(only.location, "crates/b/Cargo.toml");
    assert!(only.message.starts_with("does not parse at line 2, column "), "{}", only.message);
    assert!(!only.message.contains("workspace = true"), "{}", only.message);

    let err = scaffold(dir.path(), false).expect_err("malformed member");
    let chain = format!("{err:#}");
    assert!(chain.contains("parsing crates/b/Cargo.toml"), "{chain}");
    assert!(chain.contains("line 2"), "{chain}");
}

#[test]
fn unresolvable_workspace_members_fail_check_and_scaffold() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    let manifest = read(&dir, "Cargo.toml").replace("[\"crates/*\"]", "\"crates/*\"");
    std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("edit");
    std::fs::write(dir.path().join("crates/b/Cargo.toml"), "[package]\nname = \"b\"\n")
        .expect("edit");

    let err = check(dir.path(), &no_waivers(), &[])
        .expect_err("check must not pass clean on unresolvable members");
    let chain = format!("{err:#}");
    assert!(chain.contains("Cargo.toml"), "{chain}");
    assert!(chain.contains("workspace members"), "{chain}");
    assert!(chain.contains("TOML parse error"), "{chain}");

    let err =
        scaffold(dir.path(), false).expect_err("scaffold must not silently skip member opt-ins");
    let chain = format!("{err:#}");
    assert!(chain.contains("Cargo.toml"), "{chain}");
    assert!(chain.contains("workspace members"), "{chain}");
    assert!(chain.contains("TOML parse error"), "{chain}");
}

#[test]
fn an_unreadable_foundation_file_is_an_error_naming_the_file() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    std::fs::remove_file(dir.path().join("deny.toml")).expect("rm");
    std::fs::create_dir(dir.path().join("deny.toml")).expect("park a dir on the file name");

    let err = check(dir.path(), &no_waivers(), &[]).expect_err("a directory is not readable");
    assert!(format!("{err:#}").starts_with("reading deny.toml: "), "{err:#}");
}

#[test]
fn force_replaces_the_lint_table_of_a_single_package() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"solo\"\nversion = \"0.1.0\"\n",
    )
    .expect("manifest");
    scaffold(dir.path(), false).expect("scaffold");
    let manifest = read(&dir, "Cargo.toml").replace("panic = \"warn\"", "panic = \"allow\"");
    std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("edit");
    let drift = check(dir.path(), &no_waivers(), &[]).expect("check").drift;
    assert_eq!(
        drift.iter().map(|d| d.location.as_str()).collect::<Vec<_>>(),
        vec!["Cargo.toml:lints.clippy.panic"]
    );

    let written = scaffold(dir.path(), true).expect("force scaffold");
    assert_eq!(
        written.iter().find(|w| w.target == "Cargo.toml:lints"),
        Some(&Written { target: "Cargo.toml:lints".to_owned(), outcome: Outcome::Replaced })
    );
    let manifest = read(&dir, "Cargo.toml");
    assert_eq!(manifest.matches("[lints.clippy]").count(), 1);
    assert!(manifest.starts_with("[package]\nname = \"solo\"\n"), "{manifest}");
    assert!(
        check(dir.path(), &no_waivers(), &[]).expect("check").drift.is_empty(),
        "expected empty: {:?}",
        check(dir.path(), &no_waivers(), &[]).expect("check").drift
    );
}

fn nested_fuzz(dir: &tempfile::TempDir) {
    let fuzz = dir.path().join("fuzz");
    std::fs::create_dir_all(&fuzz).expect("fuzz dir");
    std::fs::write(
        fuzz.join("Cargo.toml"),
        "[package]\nname = \"f\"\n[workspace]\nmembers = [\".\"]\n",
    )
    .expect("fuzz manifest");
}

fn workspace_drift(report: &Report) -> Vec<(&str, &str)> {
    report
        .drift
        .iter()
        .filter(|d| d.location.starts_with(".ops.toml:cargo.workspaces"))
        .map(|d| (d.location.as_str(), d.message.as_str()))
        .collect()
}

#[test]
fn a_nested_workspace_missing_from_the_list_is_drift() {
    let dir = workspace();
    nested_fuzz(&dir);
    for configured in [vec![], vec![".".to_string()]] {
        let report = check(dir.path(), &no_waivers(), &configured).expect("check");
        assert_eq!(
            workspace_drift(&report),
            [(
                ".ops.toml:cargo.workspaces.fuzz",
                "'fuzz' is a cargo workspace (own [workspace]) missing from [cargo] workspaces, \
                 so the Rust built-ins skip it"
            )],
            "{configured:?}"
        );
    }
    let listed = [".".to_string(), "./fuzz/".to_string()];
    let report = check(dir.path(), &no_waivers(), &listed).expect("check");
    assert!(workspace_drift(&report).is_empty(), "expected empty: {:?}", workspace_drift(&report));
}

#[test]
fn a_listed_directory_that_is_no_workspace_is_drift() {
    let dir = workspace();
    let listed = [".".to_string(), "gone".to_string(), "crates/a".to_string()];
    let report = check(dir.path(), &no_waivers(), &listed).expect("check");
    assert_eq!(
        workspace_drift(&report),
        [
            (".ops.toml:cargo.workspaces.gone", "lists 'gone', which has no Cargo.toml"),
            (
                ".ops.toml:cargo.workspaces.crates/a",
                "lists 'crates/a', which is not a separate cargo workspace"
            ),
        ]
    );
}

#[test]
fn leaving_a_nested_workspace_out_is_a_waiver() {
    let dir = workspace();
    nested_fuzz(&dir);
    let waivers = IndexMap::from([(
        ".ops.toml:cargo.workspaces.fuzz".to_string(),
        "fuzz targets build on nightly only".to_string(),
    )]);
    let report = check(dir.path(), &waivers, &[]).expect("check");
    assert!(workspace_drift(&report).is_empty(), "expected empty: {:?}", workspace_drift(&report));
    assert_eq!(report.waived.len(), 1);
}

fn workspace_location(dir: &str) -> String {
    format!("{WORKSPACES_LOCATION}.{}", compare::key_segment(dir))
}

#[test]
fn a_quote_in_a_directory_name_does_not_widen_a_waiver() {
    let waiver = workspace_location("tools.x");
    let other = workspace_location("tools.x\".extra");
    assert!(waiver_covers(&waiver, &waiver));
    assert!(!waiver_covers(&waiver, &other), "{waiver} must not cover {other}");
    assert!(waiver_covers(&other, &other));
}

#[test]
fn quotes_and_backslashes_are_escaped_and_split_as_one_segment() {
    assert_eq!(compare::key_segment("plain"), "plain");
    assert_eq!(compare::key_segment("a.b"), "\"a.b\"");
    assert_eq!(compare::key_segment("a\"b"), "\"a\\\"b\"");
    assert_eq!(compare::key_segment("a\\b"), "\"a\\\\b\"");
    let path = format!("x.{}.y", compare::key_segment("tools.x\".extra"));
    assert_eq!(compare::key_segments(&path), ["x", "\"tools.x\\\".extra\"", "y"]);
    let path = format!("x.{}.y", compare::key_segment("end\\"));
    assert_eq!(compare::key_segments(&path), ["x", "\"end\\\\\"", "y"]);
}

#[test]
fn the_release_gate_is_out_of_the_plain_check_and_its_waiver_out_of_scope() {
    let dir = workspace();
    scaffold(dir.path(), false).expect("scaffold");
    let text = read(&dir, ".ops.toml");
    assert!(!text.contains("foundation-release"), "{text}");
    let waivers = IndexMap::from([(
        ".ops.toml:commands.foundation-release".to_owned(),
        "no release config".to_owned(),
    )]);
    let report = check(dir.path(), &waivers, &[]).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
    assert!(report.unused_waivers.is_empty(), "{:?}", report.unused_waivers);

    let report = check_with_release(dir.path(), &no_waivers(), &[], None).expect("check");
    let gates: Vec<&str> = report
        .drift
        .iter()
        .map(|d| d.location.as_str())
        .filter(|l| gates::is_gate_location(l))
        .collect();
    assert_eq!(
        gates,
        [
            ".ops.toml:commands.foundation-release",
            ".ops.toml:extend.qa.commands.foundation-release"
        ]
    );
}
