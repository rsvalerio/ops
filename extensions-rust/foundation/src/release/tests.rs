use super::*;
use indexmap::IndexMap;

const PACKAGE: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n";

fn project(manifest: &str) -> tempfile::TempDir {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    std::fs::write(dir.path().join(MANIFEST), manifest).expect("manifest");
    dir
}

fn put(dir: &tempfile::TempDir, rel: &str, text: &str) {
    let path = dir.path().join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent dir");
    }
    std::fs::write(path, text).expect("write");
}

fn read(dir: &tempfile::TempDir, rel: &str) -> String {
    std::fs::read_to_string(dir.path().join(rel)).expect("read")
}

fn generated(dir: &tempfile::TempDir) {
    put(dir, dist_cli::RELEASE_YML, "name: Release\n");
}

fn rules(dir: &tempfile::TempDir) -> Vec<Drift> {
    collect(dir.path(), false).expect("rules")
}

fn at<'a>(drift: &'a [Drift], location: &str) -> Vec<&'a str> {
    drift.iter().filter(|d| d.location == location).map(|d| d.message.as_str()).collect()
}

fn released() -> tempfile::TempDir {
    let dir = project(&format!("{PACKAGE}\n[profile.dist]\ninherits = \"release\"\n"));
    put(&dir, COG, "pre_bump_hooks = [\"cargo set-version {{version}}\"]\npost_bump_hooks = []\n");
    put(&dir, DIST, "[dist]\ncargo-dist-version = \"0.31.0\"\n");
    dir
}

#[test]
fn every_release_template_parses_and_each_workflow_calls_forge() {
    for file in &RELEASE_FILES {
        template_value(file.template).unwrap_or_else(|e| panic!("{}: {e:#}", file.path));
    }
    let profile = template_value(PROFILE_TEMPLATE).expect("profile template");
    assert_eq!(
        get_value(&profile, &["profile", "dist", "inherits"]).and_then(Value::as_str),
        Some("release")
    );
    for workflow in &WORKFLOWS {
        assert!(
            workflow.template.contains(&format!("uses: {}@v1", workflow.calls)),
            "{} calls {}",
            workflow.path,
            workflow.calls
        );
    }
}

#[test]
fn the_dist_template_grants_every_known_publish_wrapper_its_permissions() {
    let dist = template_value(RELEASE_FILES[0].template).expect("dist template");
    let permissions = get_value(&dist, &["dist", "github-custom-job-permissions"])
        .expect("[dist.github-custom-job-permissions]");
    for job in ["publish-homebrew", "publish-deb-dist", "publish-ghcr"] {
        assert_eq!(
            permissions.get(job).and_then(|p| p.get("contents")).and_then(Value::as_str),
            Some("read"),
            "{job}"
        );
    }
}

#[test]
fn the_cog_template_satisfies_its_own_hook_rules() {
    let cog = template_value(COG_BASELINE.template).expect("cog template");
    let mut out = Vec::new();
    check_set_version_hook(&cog, &mut out);
    check_push_hooks(&cog, &mut out);
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn scaffold_then_check_is_clean() {
    let dir = project(PACKAGE);
    let written = scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    let targets: Vec<(&str, &Outcome)> =
        written.iter().map(|w| (w.target.as_str(), &w.outcome)).collect();
    assert_eq!(
        targets,
        vec![
            ("dist-workspace.toml", &Outcome::Created),
            (".github/workflows/bump.yml", &Outcome::Created),
            (".github/workflows/publish-deb-dist.yml", &Outcome::Created),
            (".github/dist-build-setup.yml", &Outcome::Created),
            ("Cargo.toml:profile.dist", &Outcome::Added),
            (".ops.toml:lint_actions.allow", &Outcome::Created),
            (".ops.toml:commands.foundation-release", &Outcome::Added),
            (".ops.toml:extend.qa.commands", &Outcome::Added),
            (".ops.toml:bump", &Outcome::Added),
        ]
    );
    let mut drift = collect(dir.path(), true).expect("check");
    crate::gates::check(dir.path(), crate::gates::Scope::Release, &mut drift).expect("gates");
    assert!(drift.is_empty(), "{drift:?}");
    assert!(read(&dir, MANIFEST).starts_with(PACKAGE), "existing content kept");
    assert!(read(&dir, OPS_TOML).starts_with("[lint_actions]\nallow = [\"rsvalerio/forge/\"]\n"));
}

#[test]
fn the_forge_allow_entry_exempts_every_wrapper_call() {
    for workflow in &WORKFLOWS {
        assert!(
            ops_core::config::LintActionsSection::prefix_allows(
                FORGE_LINT_ALLOW,
                &format!("{}@v1", workflow.calls)
            ),
            "{}",
            workflow.calls
        );
    }
}

#[test]
fn the_forge_allow_entry_is_merged_into_an_existing_ops_toml() {
    let dir = project(PACKAGE);
    let existing =
        "# keep me\n[output]\ntheme = \"compact\"\n\n[lint_actions]\nallow = [\"my-org/\"]\n";
    put(&dir, OPS_TOML, existing);
    let written = scaffold_release(dir.path(), true, None).expect("scaffold --force");
    let allow = written.iter().find(|w| w.target == LINT_ALLOW_LOCATION).expect("allow entry");
    assert_eq!(allow.outcome, Outcome::Added);
    let text = read(&dir, OPS_TOML);
    assert!(text.starts_with("# keep me\n[output]\ntheme = \"compact\"\n"), "{text}");
    assert!(text.contains("allow = [\"my-org/\", \"rsvalerio/forge/\"]"), "{text}");

    let again = scaffold_release(dir.path(), true, None).expect("scaffold --force again");
    assert!(again.iter().all(|w| w.target != LINT_ALLOW_LOCATION), "{again:?}");
    assert_eq!(read(&dir, OPS_TOML), text, "no duplicate entry");
}

#[test]
fn an_entry_that_already_exempts_forge_is_left_alone() {
    let dir = project(PACKAGE);
    put(&dir, OPS_TOML, "[lint_actions]\nallow = [\"rsvalerio\"]\n");
    let written = scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    assert!(written.iter().all(|w| w.target != LINT_ALLOW_LOCATION), "{written:?}");
    assert!(read(&dir, OPS_TOML).starts_with("[lint_actions]\nallow = [\"rsvalerio\"]\n"));
}

#[test]
fn an_ops_toml_the_merge_cannot_handle_fails_before_any_write() {
    for bad in ["[lint_actions]\nallow = \"rsvalerio/forge/\"\n", "lint_actions = 1\n", "[broken\n"]
    {
        let dir = project(PACKAGE);
        put(&dir, OPS_TOML, bad);
        let err = scaffold_release(dir.path(), false, None).expect_err(bad);
        assert!(!dir.path().join(DIST).exists(), "{bad}: {err:#}");
        assert_eq!(read(&dir, OPS_TOML), bad);
        assert_eq!(read(&dir, MANIFEST), PACKAGE);
    }
}

#[test]
fn a_second_scaffold_keeps_everything_and_force_replaces_it() {
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    put(&dir, DIST, "[dist]\n");
    let manifest = read(&dir, MANIFEST).replace("lto = \"thin\"", "lto = \"fat\"");
    put(&dir, MANIFEST, &manifest);

    let kept = scaffold_release(dir.path(), false, None).expect("scaffold");

    generated(&dir);
    assert!(kept.iter().all(|w| w.outcome == Outcome::Kept), "{kept:?}");
    assert_eq!(read(&dir, DIST), "[dist]\n");

    let forced = scaffold_release(dir.path(), true, None).expect("scaffold --force");
    let kept: Vec<&str> = forced
        .iter()
        .filter(|w| w.outcome != Outcome::Replaced)
        .map(|w| w.target.as_str())
        .collect();
    assert_eq!(kept, [BUMP_LOCATION], "[bump] is the repo's own: {forced:?}");
    assert_eq!(read(&dir, DIST), RELEASE_FILES[0].template);
    let manifest = read(&dir, MANIFEST);
    assert_eq!(manifest.matches("[profile.dist]").count(), 1, "{manifest}");
    assert!(manifest.contains("lto = \"thin\""), "{manifest}");
    let drift = collect(dir.path(), true).expect("check");
    assert!(drift.is_empty(), "{drift:?}");
}

#[test]
fn check_reports_baseline_drift_and_missing_files() {
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    put(&dir, COG, &COG_BASELINE.template.replace("tag_prefix = \"v\"", "tag_prefix = \"rel-\""));
    let dist = read(&dir, DIST)
        .replace("\"aarch64-unknown-linux-gnu\", ", "")
        .replace("installers = [\"shell\"]", "installers = [\"shell\", \"homebrew\"]")
        .replace("cargo-dist-version = \"0.31.0\"", "cargo-dist-version = \"0.30.1\"");
    put(&dir, DIST, &dist);
    std::fs::remove_file(dir.path().join(WORKFLOWS[0].path)).expect("rm bump.yml");
    put(&dir, WORKFLOWS[1].path, "name: Publish .deb\njobs: {}\n");

    let drift = collect(dir.path(), true).expect("check");
    let locations: Vec<&str> = drift.iter().map(|d| d.location.as_str()).collect();
    assert_eq!(
        locations,
        vec![
            "cog.toml:tag_prefix",
            "dist-workspace.toml:dist.targets",
            ".github/workflows/bump.yml",
            ".github/workflows/publish-deb-dist.yml",
        ],
        "added installers and the repo's own dist version are not drift: {drift:?}"
    );
    assert!(drift[1].message.contains("aarch64-unknown-linux-gnu"), "{drift:?}");
    assert!(drift[2].message.contains("ops init --rust --release"), "{drift:?}");
    assert!(drift[3].message.contains("publish-deb-dist.yml"), "{drift:?}");
}

/// dist derives the `custom-publish-deb-dist` job and its workflow from `publish-jobs`.
#[test]
fn the_deb_wrapper_and_its_publish_job_carry_forges_name() {
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    assert!(dir.path().join(".github/workflows/publish-deb-dist.yml").is_file());
    assert!(!dir.path().join(".github/workflows/publish-deb.yml").exists());
    let dist = template_value(&read(&dir, DIST)).expect("dist-workspace.toml");
    let jobs: Vec<&str> = get_value(&dist, &["dist", "publish-jobs"])
        .and_then(Value::as_array)
        .expect("publish-jobs")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(jobs, vec!["./publish-deb-dist"]);
}

#[test]
fn a_wrapper_under_its_old_name_is_drift_that_says_to_rename_it() {
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    let (new, old) = (WORKFLOWS[1].path, ".github/workflows/publish-deb.yml");
    std::fs::rename(dir.path().join(new), dir.path().join(old)).expect("rename");
    put(&dir, DIST, &read(&dir, DIST).replace("\"./publish-deb-dist\"", "\"./publish-deb\""));

    let drift = collect(dir.path(), true).expect("check");
    assert_eq!(
        at(&drift, "dist-workspace.toml:dist.publish-jobs"),
        vec!["missing items \"./publish-deb-dist\""]
    );
    let messages = at(&drift, new);
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains(old) && messages[0].contains("rename it"), "{messages:?}");
    assert_eq!(drift.len(), 2, "{drift:?}");

    // A publish-deb.yml that does not call forge is the repo's own package build.
    put(&dir, old, "jobs:\n  deb:\n    runs-on: ubuntu-24.04\n");
    let drift = collect(dir.path(), true).expect("check");
    assert_eq!(at(&drift, new), vec![format!("missing; {SCAFFOLD_HINT}")]);
}

#[test]
fn a_commented_out_forge_call_does_not_count() {
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    let bump = read(&dir, WORKFLOWS[0].path)
        .replace("    uses: rsvalerio/forge", "    # uses: rsvalerio/forge");
    put(&dir, WORKFLOWS[0].path, &bump);
    let drift = collect(dir.path(), true).expect("check");
    assert_eq!(at(&drift, WORKFLOWS[0].path).len(), 1, "{drift:?}");
}

#[test]
fn template_mode_requires_a_set_version_hook() {
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    put(&dir, COG, &COG_BASELINE.template.replace("\"cargo set-version {{version}}\",", ""));
    let drift = collect(dir.path(), true).expect("check");
    let messages = at(&drift, "cog.toml:pre_bump_hooks");
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("cargo set-version"), "{messages:?}");
}

#[test]
fn a_missing_dist_profile_fails_and_names_the_fix() {
    let dir = released();
    put(&dir, MANIFEST, PACKAGE);
    let drift = rules(&dir);
    let messages = at(&drift, "Cargo.toml:profile.dist");
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("inherits = \"release\""), "{messages:?}");

    put(&dir, MANIFEST, &format!("{PACKAGE}\n[profile.dist]\ninherits = \"dev\"\n"));
    let drift = rules(&dir);
    assert_eq!(
        at(&drift, "Cargo.toml:profile.dist.inherits"),
        vec!["expected \"release\", found \"dev\""]
    );
}

#[test]
fn ops_bump_is_the_engine_only_where_there_is_no_cog_toml() {
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    assert!(!dir.path().join(COG).exists());
    let drift = collect(dir.path(), true).expect("check");
    assert!(drift.is_empty(), "{drift:?}");

    let ops = read(&dir, OPS_TOML);
    put(&dir, OPS_TOML, &ops.replace("[bump]\n", ""));
    let drift = collect(dir.path(), true).expect("check");
    assert_eq!(at(&drift, BUMP_LOCATION).len(), 1, "{drift:?}");
    assert_eq!(drift.len(), 1, "{drift:?}");

    // cocogitto's own rules apply, with or without a [bump].
    for ops in [ops.replace("[bump]\n", ""), ops] {
        put(&dir, OPS_TOML, &ops);
        put(&dir, COG, COG_BASELINE.template);
        let drift = collect(dir.path(), true).expect("check");
        assert!(drift.is_empty(), "{drift:?}");
        put(&dir, COG, "pre_bump_hooks = []\n");
        let drift = collect(dir.path(), true).expect("check");
        assert_eq!(at(&drift, "cog.toml:pre_bump_hooks").len(), 1, "{drift:?}");
    }
}

#[test]
fn a_set_version_hook_carried_over_from_cog_is_drift_in_bump() {
    let dir = project(PACKAGE);
    assert!(!has_release_config(dir.path()));
    put(
        &dir,
        OPS_TOML,
        "[bump]\npre_hooks = [\"cargo set-version {{version}}\", \"cargo xtask docs\"]\n",
    );
    assert!(has_release_config(dir.path()));
    let drift = rules(&dir);
    assert_eq!(at(&drift, ".ops.toml:bump.pre_hooks").len(), 1, "{drift:?}");
    assert_eq!(drift.len(), 1, "{drift:?}");
    put(&dir, COG, "");
    assert!(rules(&dir).is_empty(), "cog releases the repo: {:?}", rules(&dir));
}

#[test]
fn a_bump_table_the_repo_wrote_is_kept() {
    let dir = project(PACKAGE);
    let ops = "[bump]\ntag_prefix = \"rel-\"\n";
    put(&dir, OPS_TOML, ops);
    let written = scaffold_release(dir.path(), true, None).expect("scaffold --force");
    let bump = written.iter().find(|w| w.target == BUMP_LOCATION).expect("bump");
    assert_eq!(bump.outcome, Outcome::Kept);
    assert!(read(&dir, OPS_TOML).starts_with(ops));
}

/// A virtual workspace of `(member, manifest lines, has a binary)`.
fn virtual_workspace(members: &[(&str, &str, bool)]) -> tempfile::TempDir {
    let dir = project(
        "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\npublish = false\n\
         description = \"Shared\"\n",
    );
    for (name, lines, binary) in members {
        put(
            &dir,
            &format!("crates/{name}/Cargo.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{lines}"),
        );
        put(&dir, &format!("crates/{name}/src/{}.rs", if *binary { "main" } else { "lib" }), "");
    }
    dir
}

const INHERITS: &str = "publish.workspace = true\ndescription.workspace = true\n";

#[test]
fn in_a_virtual_workspace_the_member_with_the_binary_is_the_one_released() {
    let dir = virtual_workspace(&[("core", INHERITS, false), ("app", INHERITS, true)]);
    let location = "crates/app/Cargo.toml:package.metadata.dist.dist";
    put(&dir, DIST, "[dist]\n");
    assert_eq!(at(&rules(&dir), location).len(), 1, "{:?}", rules(&dir));

    let written = scaffold_release(dir.path(), false, None).expect("scaffold");
    assert!(
        written.iter().any(|w| w.target == location && w.outcome == Outcome::Added),
        "{written:?}"
    );
    let app = read(&dir, "crates/app/Cargo.toml");
    assert!(app.ends_with("[package.metadata.dist]\ndist = true\n"), "{app}");
    assert!(read(&dir, MANIFEST).contains("[profile.dist]"));
    assert!(!read(&dir, MANIFEST).contains("metadata"));
    let deb = read(&dir, WORKFLOWS[1].path);
    assert!(deb.contains("      description: \"Shared\"\n"), "inherited: {deb}");
    let none: [&str; 0] = [];
    assert_eq!(at(&rules(&dir), location), none);
}

#[test]
fn several_unreleased_binaries_are_drift_that_names_them_and_one_opt_in_settles_it() {
    let dir = virtual_workspace(&[("app", INHERITS, true), ("tool", INHERITS, true)]);
    put(&dir, DIST, "[dist]\n");
    let drift = rules(&dir);
    let messages = at(&drift, "Cargo.toml:package.metadata.dist.dist");
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("crates/app/Cargo.toml, crates/tool/Cargo.toml"), "{messages:?}");

    let opted = format!("{INHERITS}\n[package.metadata.dist]\ndist = true\n");
    let dir = virtual_workspace(&[("app", &opted, true), ("tool", INHERITS, true)]);
    put(&dir, DIST, "[dist]\n");
    let none: [&str; 0] = [];
    assert_eq!(at(&rules(&dir), "Cargo.toml:package.metadata.dist.dist"), none);
}

#[test]
fn an_apt_repository_and_its_owner_are_passed_to_forge() {
    let apt: AptRepository = "valycorp/apt".parse().expect("valid");
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, Some(&apt)).expect("scaffold");
    let deb = read(&dir, WORKFLOWS[1].path);
    assert!(
        deb.contains("      apt-repository: \"valycorp/apt\"\n      owner: \"valycorp\"\n"),
        "{deb}"
    );
    for bad in ["", "apt", "/apt", "valycorp/", "a/b/c", "a/..", "a b/c", "a/b\nc"] {
        assert!(bad.parse::<AptRepository>().is_err(), "{bad:?}");
    }
}

#[test]
fn without_dist_the_profile_is_not_required() {
    let dir = released();
    std::fs::remove_file(dir.path().join(DIST)).expect("rm dist");
    put(&dir, MANIFEST, PACKAGE);
    assert!(rules(&dir).is_empty(), "{:?}", rules(&dir));
}

#[test]
fn a_cargo_hook_under_a_config_rustc_wrapper_fails_unless_it_clears_it() {
    let dir = released();
    assert!(rules(&dir).is_empty(), "no wrapper configured");

    put(&dir, CARGO_CONFIG, "[build]\nrustc-wrapper = \"sccache\"\n");
    let drift = rules(&dir);
    let messages = at(&drift, "cog.toml:pre_bump_hooks");
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("sccache"), "{messages:?}");
    assert!(messages[0].contains("env RUSTC_WRAPPER="), "{messages:?}");

    for cleared in [
        "env RUSTC_WRAPPER= cargo set-version {{version}}",
        "RUSTC_WRAPPER='' cargo set-version {{version}}",
    ] {
        put(&dir, COG, &format!("pre_bump_hooks = [\"{cleared}\"]\n"));
        assert!(
            at(&rules(&dir), "cog.toml:pre_bump_hooks").is_empty(),
            "{cleared}: {:?}",
            rules(&dir)
        );
    }
    put(&dir, COG, "pre_bump_hooks = [\"env -u RUSTC_WRAPPER cargo set-version {{version}}\"]\n");
    assert_eq!(at(&rules(&dir), "cog.toml:pre_bump_hooks").len(), 1, "unsetting is not clearing");

    put(&dir, COG, "pre_bump_hooks = [\"./scripts/prepare.sh\"]\n");
    assert!(
        at(&rules(&dir), "cog.toml:pre_bump_hooks").is_empty(),
        "a hook that runs no cargo is fine"
    );
}

#[test]
fn a_cargo_dist_version_that_differs_from_the_mise_pin_fails() {
    let dir = released();
    assert!(rules(&dir).is_empty(), "no mise.toml, nothing to compare");

    put(&dir, MISE, "[tools]\n\"aqua:axodotdev/cargo-dist\" = \"0.30.0\"\n");
    let drift = rules(&dir);
    let messages = at(&drift, "dist-workspace.toml:dist.cargo-dist-version");
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("0.30.0") && messages[0].contains("0.31.0"), "{messages:?}");
    assert!(messages[0].contains("set both to one version"), "{messages:?}");

    put(&dir, MISE, "[tool_alias]\ndist = \"github:axodotdev/cargo-dist\"\n[tools]\ndist = { version = \"v0.31.0\" }\n");
    assert!(rules(&dir).is_empty(), "{:?}", rules(&dir));

    put(&dir, MISE, "[tools]\ncargo-deny = \"0.22.0\"\n");
    let drift = rules(&dir);
    let messages = at(&drift, "dist-workspace.toml:dist.cargo-dist-version");
    assert_eq!(messages.len(), 1, "a missing pin is drift: {drift:?}");
    assert!(
        messages[0].contains("pins no cargo-dist")
            && messages[0].contains("\"github:axodotdev/cargo-dist\" = \"0.31.0\""),
        "{messages:?}"
    );
}

#[test]
fn the_scaffold_pins_cargo_dist_in_mise_at_the_dist_version() {
    let dir = project(PACKAGE);
    put(&dir, MISE, "# keep me\n[tools]\ncargo-deny = \"0.22.0\"\n");
    let written = scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    let pin = written
        .iter()
        .find(|w| w.target == "mise.toml:tools.github:axodotdev/cargo-dist")
        .expect("pin target");
    assert_eq!(pin.outcome, Outcome::Added);
    let dist = template_value(RELEASE_FILES[0].template).expect("dist template");
    let want = get_value(&dist, &["dist", "cargo-dist-version"]).and_then(Value::as_str);
    let mise = read(&dir, MISE);
    assert!(mise.starts_with("# keep me\n[tools]\ncargo-deny = \"0.22.0\"\n"), "{mise}");
    let mise: toml::Table = toml::from_str(&mise).expect("mise parses");
    assert_eq!(mise["tools"]["github:axodotdev/cargo-dist"].as_str(), want);
    assert!(rules(&dir).is_empty(), "{:?}", rules(&dir));

    let again = scaffold_release(dir.path(), true, None).expect("scaffold --force");
    let pin = again.iter().find(|w| w.target.starts_with("mise.toml:")).expect("pin target");
    assert_eq!(pin.outcome, Outcome::Kept, "an existing pin is never rewritten");
}

#[test]
fn a_push_post_bump_hook_fails() {
    let dir = released();
    put(
        &dir,
        COG,
        "pre_bump_hooks = []\npost_bump_hooks = [\"git push\", \"git push origin v{{version}}\", \"echo done\"]\n",
    );
    let drift = rules(&dir);
    let messages = at(&drift, "cog.toml:post_bump_hooks");
    assert_eq!(messages.len(), 2, "{drift:?}");
    assert!(messages.iter().all(|m| m.contains("remove the hook")), "{messages:?}");
}

#[test]
fn an_unpublished_root_package_needs_dist_metadata() {
    for publish in ["publish = false", "publish = []"] {
        let dir = released();
        put(
            &dir,
            MANIFEST,
            &format!("{PACKAGE}{publish}\n\n[profile.dist]\ninherits = \"release\"\n"),
        );
        let drift = rules(&dir);
        let messages = at(&drift, "Cargo.toml:package.metadata.dist.dist");
        assert_eq!(messages.len(), 1, "{publish}: {drift:?}");
        assert!(messages[0].contains("dist = true"), "{messages:?}");

        let written = scaffold_release(dir.path(), false, None).expect("scaffold");

        generated(&dir);
        assert!(written
            .iter()
            .any(|w| w.target == "Cargo.toml:package.metadata.dist.dist"
                && w.outcome == Outcome::Added));
        assert!(rules(&dir).is_empty(), "{publish}: {:?}", rules(&dir));
    }
}

#[test]
fn an_inherited_publish_false_counts_and_an_existing_metadata_table_is_extended() {
    let manifest =
        "[workspace]\n[workspace.package]\npublish = false\n\n[package]\nname = \"app\"\n\
                    version = \"0.1.0\"\npublish.workspace = true\n\n[package.metadata.dist]\n\
                    formula = \"app\"\n";
    let dir = released();
    put(&dir, MANIFEST, manifest);
    assert_eq!(at(&rules(&dir), "Cargo.toml:package.metadata.dist.dist").len(), 1);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    let text = read(&dir, MANIFEST);
    assert_eq!(text.matches("[package.metadata.dist]").count(), 1, "{text}");
    assert!(rules(&dir).is_empty(), "{:?}", rules(&dir));
}

#[test]
fn a_published_root_or_a_workspace_root_needs_no_metadata() {
    let dir = released();
    assert!(rules(&dir).is_empty(), "{:?}", rules(&dir));
    put(&dir, MANIFEST, "[workspace]\nmembers = []\n\n[profile.dist]\ninherits = \"release\"\n");
    assert!(rules(&dir).is_empty(), "{:?}", rules(&dir));
}

#[test]
fn no_release_config_means_nothing_to_check() {
    let dir = project(PACKAGE);
    assert!(!has_release_config(dir.path()));
    assert!(rules(&dir).is_empty(), "{:?}", rules(&dir));
    put(&dir, COG, "");
    assert!(has_release_config(dir.path()));
}

#[test]
fn a_broken_release_file_is_drift_not_an_error() {
    let dir = released();
    put(&dir, COG, "pre_bump_hooks = [\n");
    let drift = rules(&dir);
    assert_eq!(drift.len(), 1, "{drift:?}");
    assert_eq!(drift[0].location, "cog.toml");
    assert!(drift[0].message.starts_with("does not parse"), "{drift:?}");
}

#[test]
fn release_locations_are_scoped_for_unused_waivers() {
    for key in [
        "cog.toml",
        "dist-workspace.toml:dist.targets",
        ".github/workflows/bump.yml",
        ".cargo/config.toml",
        "Cargo.toml:profile.dist",
        "Cargo.toml:package.metadata.dist.dist",
        "crates/app/Cargo.toml:package.metadata.dist.dist",
        ".ops.toml:bump.pre_hooks",
    ] {
        assert!(is_release_location(key), "{key}");
    }
    for key in [
        "Cargo.toml",
        "Cargo.toml:workspace.lints",
        "clippy.toml",
        "Cargo.toml:profile",
        "crates/app/Cargo.toml:lints",
    ] {
        assert!(!is_release_location(key), "{key}");
    }
}

#[test]
fn the_release_check_applies_waivers_and_reports_only_its_own_unused_ones() {
    let dir = released();
    put(&dir, COG, "post_bump_hooks = [\"git push\"]\n");
    let waivers = IndexMap::from([
        ("cog.toml:post_bump_hooks".to_owned(), "pushes by hand".to_owned()),
        ("cog.toml:changelog".to_owned(), "stale".to_owned()),
        ("clippy.toml".to_owned(), "the gate check's own".to_owned()),
    ]);
    let report = crate::check_release(dir.path(), &waivers).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
    assert_eq!(report.waived.len(), 1);
    assert_eq!(report.unused_waivers, vec!["cog.toml:changelog".to_owned()]);

    let gates = crate::check(dir.path(), &waivers, &[]).expect("gate check");
    assert!(
        !gates.unused_waivers.iter().any(|w| is_release_location(w)),
        "{:?}",
        gates.unused_waivers
    );
}

#[test]
fn the_release_check_keeps_waivers_only_the_template_check_uses() {
    let dir = released();
    let deb = WORKFLOWS[1].path;
    put(&dir, deb, "jobs:\n  deb:\n    uses: ./.github/workflows/own-deb.yml\n");
    let waivers = IndexMap::from([
        (deb.to_owned(), "a service .deb forge cannot build yet".to_owned()),
        ("cog.toml:from_latest_tag".to_owned(), "changelog spans every tag".to_owned()),
        ("cog.toml:changelog".to_owned(), "stale".to_owned()),
    ]);

    let report = crate::check_release(dir.path(), &waivers).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
    assert!(report.waived.is_empty(), "{:?}", report.waived);
    assert_eq!(report.unused_waivers, vec!["cog.toml:changelog".to_owned()]);

    let full = crate::check_with_release(dir.path(), &waivers, &[], None).expect("template check");
    for key in [deb, "cog.toml:from_latest_tag"] {
        assert!(full.waived.iter().any(|(d, _)| d.location == key), "{key}: {:?}", full.waived);
    }
}

#[test]
fn publish_deb_gets_the_package_metadata_quoted() {
    let manifest = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\
                    description = \"Says \\\"hi\\\"\\nand: more\"\nauthors = [\"Ann <ann@x.io>\"]\n\
                    repository = \"https://github.com/o/app\"\n";
    let dir = project(manifest);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    generated(&dir);
    let deb = read(&dir, WORKFLOWS[1].path);
    assert!(deb.contains("      description: \"Says \\\"hi\\\"and: more\"\n"), "{deb}");
    assert!(deb.contains("      maintainer: \"Ann <ann@x.io>\"\n"), "{deb}");
    assert!(deb.contains("      homepage: \"https://github.com/o/app\"\n"), "{deb}");
    assert!(!deb.contains("ops:package-metadata"), "{deb}");

    let bare = project(PACKAGE);
    scaffold_release(bare.path(), false, None).expect("scaffold");
    let deb = read(&bare, WORKFLOWS[1].path);
    assert!(!deb.contains("description:") && !deb.contains("ops:package-metadata"), "{deb}");
}

#[test]
fn a_symlinked_workflows_dir_is_refused() {
    let dir = project(PACKAGE);
    let outside = ops_core::test_utils::canonical_tempdir().expect("outside");
    std::fs::create_dir(dir.path().join(".github")).expect(".github");
    std::os::unix::fs::symlink(outside.path(), dir.path().join(".github/workflows"))
        .expect("symlink");
    let err = scaffold_release(dir.path(), false, None).expect_err("refused");
    assert!(format!("{err:#}").contains("symlink"), "{err:#}");
}

/// ops's own release.yml predates the dist-config scaffold; its .ops.toml waives that.
#[test]
fn ops_own_release_config_passes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ops_toml = std::fs::read_to_string(root.join(OPS_TOML)).expect(".ops.toml");
    let table: toml::Table = toml::from_str(&ops_toml).expect("parse .ops.toml");
    let waivers: Vec<&str> = table
        .get("foundation")
        .and_then(|f| f.get("waivers"))
        .and_then(Value::as_table)
        .map_or_else(Vec::new, |w| w.keys().map(String::as_str).collect());
    let drift: Vec<Drift> = collect(&root, true)
        .expect("ops's release config")
        .into_iter()
        .filter(|d| !waivers.iter().any(|w| crate::waiver_covers(w, &d.location)))
        .collect();
    assert!(drift.is_empty(), "{drift:?}");
}

#[test]
fn a_rustc_wrapper_in_cargo_config_fails_the_release_rules() {
    let dir = released();
    put(&dir, CARGO_CONFIG, "[build]\nrustc-wrapper = \"sccache\"\n");
    let drift = rules(&dir);
    let messages = at(&drift, ".cargo/config.toml:build.rustc-wrapper");
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("mise.toml [env]"), "{messages:?}");
    put(&dir, CARGO_CONFIG, "[build]\nrustc-wrapper = \"\"\n");
    assert!(rules(&dir).is_empty(), "{:?}", rules(&dir));
    // Without dist-workspace.toml there is no dist release to break.
    std::fs::remove_file(dir.path().join(DIST)).expect("rm dist");
    put(&dir, CARGO_CONFIG, "[build]\nrustc-wrapper = \"sccache\"\n");
    let none: [&str; 0] = [];
    assert_eq!(at(&rules(&dir), ".cargo/config.toml:build.rustc-wrapper"), none);
}

#[test]
fn allow_dirty_ci_and_missing_generated_files_are_drift() {
    let dir = project(PACKAGE);
    scaffold_release(dir.path(), false, None).expect("scaffold");
    let drift = collect(dir.path(), true).expect("check");
    assert_eq!(
        at(&drift, dist_cli::RELEASE_YML),
        vec!["missing; `dist generate --mode=ci` writes it"]
    );
    generated(&dir);
    std::fs::remove_file(dir.path().join(BUILD_SETUP.path)).expect("rm setup");
    put(
        &dir,
        DIST,
        &format!(
            "{}\n",
            read(&dir, DIST).replace(
                "dispatch-releases = true",
                "dispatch-releases = true\nallow-dirty = [\"ci\"]"
            )
        ),
    );
    let drift = collect(dir.path(), true).expect("check");
    let locations: Vec<&str> = drift.iter().map(|d| d.location.as_str()).collect();
    assert_eq!(
        locations,
        vec![BUILD_SETUP.path, "dist-workspace.toml:dist.allow-dirty"],
        "{drift:?}"
    );
    // The action pins are the repo's to move.
    put(
        &dir,
        DIST,
        &read(&dir, DIST).replace(
            "3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1",
            "0000000000000000000000000000000000000000 # v7.1.0",
        ),
    );
    assert_eq!(collect(dir.path(), true).expect("check").len(), 2);
}

#[test]
fn the_dist_template_points_at_the_build_setup_file() {
    let dist = template_value(RELEASE_FILES[0].template).expect("dist template");
    let setup = get_value(&dist, &["dist", "github-build-setup"]).and_then(Value::as_str);
    assert_eq!(setup, Some("../dist-build-setup.yml"));
    assert_eq!(
        Path::new(".github/workflows").join(setup.unwrap_or_default()).components().count(),
        4
    );
    assert!(BUILD_SETUP.path.ends_with("dist-build-setup.yml"));
    assert!(get_value(&dist, &["dist", "allow-dirty"]).is_none());
}

#[test]
fn forges_bump_without_an_engine_is_drift_to_the_static_check_too() {
    let dir = released();
    std::fs::remove_file(dir.path().join(COG)).expect("rm cog.toml");
    assert!(rules(&dir).is_empty(), "a repo that bumps its own way: {:?}", rules(&dir));
    put(&dir, WORKFLOWS[0].path, WORKFLOWS[0].template);
    assert_eq!(at(&rules(&dir), BUMP_LOCATION).len(), 1, "{:?}", rules(&dir));
}

#[test]
fn a_bump_that_is_not_a_table_is_drift_and_stops_the_scaffold() {
    let dir = project(PACKAGE);
    put(&dir, OPS_TOML, "bump = false\n");
    let drift = collect(dir.path(), false).expect("check");
    assert_eq!(at(&drift, BUMP_LOCATION), vec![INVALID_BUMP]);
    let err = scaffold_release(dir.path(), true, None).expect_err("refused");
    assert!(format!("{err:#}").contains(INVALID_BUMP), "{err:#}");
    assert!(!dir.path().join(DIST).exists());
}

#[test]
fn inline_package_metadata_takes_the_dist_key() {
    for metadata in ["{ custom = true }", "{ dist = { formula = \"app\" } }"] {
        let dir = project(&format!("{PACKAGE}publish = false\nmetadata = {metadata}\n"));
        scaffold_release(dir.path(), false, None).expect("scaffold");
        let manifest: toml::Table = toml::from_str(&read(&dir, MANIFEST)).expect("still parses");
        assert_eq!(manifest["package"]["metadata"]["dist"]["dist"].as_bool(), Some(true));
    }
}

#[cfg(unix)]
#[test]
fn config_that_resolves_outside_the_repo_is_not_read() {
    let outside = ops_core::test_utils::canonical_tempdir().expect("outside");
    std::fs::write(outside.path().join("x"), "[bump]\n").expect("write");
    for rel in [OPS_TOML, DIST, COG] {
        let dir = project(PACKAGE);
        std::os::unix::fs::symlink(outside.path().join("x"), dir.path().join(rel))
            .expect("symlink");
        assert!(has_release_config(dir.path()), "{rel}: not skipped as nothing to check");
        let err = collect(dir.path(), false).expect_err(rel);
        assert!(format!("{err:#}").contains("outside the repo"), "{rel}: {err:#}");
    }
}

/// Every config the crate reads goes through the guard, the root manifest included.
#[cfg(unix)]
#[test]
fn the_foundation_reads_nothing_outside_the_repo() {
    let outside = ops_core::test_utils::canonical_tempdir().expect("outside");
    for rel in [MANIFEST, OPS_TOML, MISE, "clippy.toml", ".gitignore", ".github/workflows/ci.yml"] {
        let dir = project(PACKAGE);
        crate::scaffold(dir.path(), false).expect("scaffold");
        let path = dir.path().join(rel);
        let target = outside.path().join("x");
        std::fs::rename(&path, &target).expect("move");
        std::os::unix::fs::symlink(&target, &path).expect("symlink");
        let result = if rel == ".gitignore" {
            crate::scaffold(dir.path(), false).map(drop)
        } else {
            crate::check_with_release(dir.path(), &IndexMap::new(), &[], None).map(drop)
        };
        let err = result.expect_err(rel);
        assert!(format!("{err:#}").contains("outside the repo"), "{rel}: {err:#}");
    }
}

#[test]
fn ops_toml_is_read_under_its_own_size_limit() {
    let dir = project(PACKAGE);
    put(&dir, OPS_TOML, &format!("[bump]\n# {}\n", "x".repeat(300 * 1024)));
    let err = collect(dir.path(), false).expect_err("over the limit ops loads it with");
    assert!(format!("{err:#}").contains("exceeds"), "{err:#}");
}

/// The scaffold fits exactly up to the limit, with every edit it makes counted.
#[test]
fn a_scaffold_that_would_grow_ops_toml_past_the_limit_writes_nothing() {
    let cap = usize::try_from(ops_core::config::ops_toml_max_bytes()).expect("cap");
    // The comment has no newline at its end, so each block added brings its own.
    let config = |filler: usize| {
        let dir = project(PACKAGE);
        put(
            &dir,
            OPS_TOML,
            &format!("[commands.foundation-release]\nprogram = \"x\"\n# {}", "x".repeat(filler)),
        );
        dir
    };
    for force in [false, true] {
        let size = |filler: usize| {
            let dir = config(filler);
            crate::scaffold(dir.path(), force).expect("foundation");
            scaffold_release(dir.path(), force, None).expect("release");
            std::fs::read_to_string(dir.path().join(OPS_TOML)).expect("read").len()
        };
        let filler = cap - size(0);
        assert_eq!(size(filler), cap, "force: {force}");

        let dir = config(filler + 1);
        let before = std::fs::read_to_string(dir.path().join(OPS_TOML)).expect("read");
        let err = plan_release_scaffold(dir.path(), force).expect_err("one byte over");
        assert!(format!("{err:#}").contains("past the"), "{err:#}");
        assert!(scaffold_release(dir.path(), force, None).is_err());
        assert_eq!(std::fs::read_to_string(dir.path().join(OPS_TOML)).expect("read"), before);
        assert!(!dir.path().join(DIST).exists());
    }
}
