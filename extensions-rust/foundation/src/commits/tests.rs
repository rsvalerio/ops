use super::*;
use ops_core::test_utils::canonical_tempdir;

const MISE_TOML: &str = "[tools]\nops = \"0.108.0\"\n";

fn project() -> tempfile::TempDir {
    let dir = canonical_tempdir().expect("tempdir");
    std::fs::write(dir.path().join(MISE), MISE_TOML).expect("mise.toml");
    dir
}

fn scaffolded() -> tempfile::TempDir {
    let dir = project();
    scaffold_commits(dir.path(), false, None).expect("scaffold");
    dir
}

fn text(dir: &tempfile::TempDir, rel: &str) -> String {
    std::fs::read_to_string(dir.path().join(rel)).expect("read")
}

fn drift(dir: &tempfile::TempDir) -> Vec<String> {
    let report = check_commits(dir.path(), &IndexMap::new()).expect("check");
    report.drift.into_iter().map(|d| d.location).collect()
}

/// Replace `from` in `rel`, which must hold it.
fn change(dir: &tempfile::TempDir, rel: &str, from: &str, to: &str) {
    let before = text(dir, rel);
    assert!(before.contains(from), "{rel} has no {from:?}: {before}");
    std::fs::write(dir.path().join(rel), before.replace(from, to)).expect("write");
}

#[test]
fn a_scaffold_passes_its_check_and_a_second_one_keeps_it() {
    let dir = scaffolded();
    assert_eq!(drift(&dir), Vec::<String>::new());
    let ops_toml = text(&dir, OPS_TOML);
    assert!(ops_toml.contains("rsvalerio/forge/"), "{ops_toml}");
    assert!(ops_toml.ends_with('\n') && !ops_toml.ends_with("\n\n"), "{ops_toml:?}");
    assert_eq!(text(&dir, MISE), format!("{MISE_TOML}gitleaks = \"{GITLEAKS_VERSION}\"\n"));

    let again = scaffold_commits(dir.path(), false, None).expect("scaffold");
    assert!(again.iter().all(|w| w.outcome == Outcome::Kept), "{again:?}");
    assert_eq!(text(&dir, OPS_TOML), ops_toml);
}

#[test]
fn existing_files_commands_and_pins_are_kept_unless_forced() {
    let dir = project();
    std::fs::write(
        dir.path().join(OPS_TOML),
        "[commands.commits]\nprogram = \"cog\"\nargs = [\"check\"]\n",
    )
    .expect(".ops.toml");
    std::fs::write(dir.path().join(MISE), "[tools]\n\"aqua:gitleaks/gitleaks\" = \"8.20.0\"\n")
        .expect("mise.toml");
    std::fs::create_dir(dir.path().join(".githooks")).expect("dir");
    std::fs::write(dir.path().join(".githooks/pre-commit"), "#!/bin/sh\n").expect("hook");

    scaffold_commits(dir.path(), false, None).expect("scaffold");
    assert_eq!(text(&dir, ".githooks/pre-commit"), "#!/bin/sh\n");
    assert!(text(&dir, OPS_TOML).contains("\"cog\""));
    assert!(!text(&dir, MISE).contains(GITLEAKS_VERSION));
    let found = drift(&dir);
    for location in [
        ".githooks/pre-commit:gitleaks",
        ".githooks/pre-commit:forward",
        ".ops.toml:commands.commits.program",
    ] {
        assert!(found.iter().any(|l| l == location), "{location}: {found:?}");
    }

    scaffold_commits(dir.path(), true, None).expect("scaffold --force");
    assert_eq!(drift(&dir), Vec::<String>::new());
    assert!(!text(&dir, MISE).contains(GITLEAKS_VERSION), "the repo's own pin stays");
}

#[test]
fn a_config_that_does_not_parse_writes_nothing() {
    for rel in [OPS_TOML, MISE] {
        let dir = project();
        std::fs::write(dir.path().join(rel), "not = = toml").expect("write");
        scaffold_commits(dir.path(), false, None).expect_err(rel);
        assert!(!dir.path().join(".githooks").exists(), "{rel}");
    }
}

#[test]
fn each_way_to_lose_a_check_is_drift() {
    let wrapper = COMMITS_WORKFLOW.path;
    for (rel, from, to, location) in [
        (".githooks/commit-msg", "ops lint-commits", "true #", ".githooks/commit-msg:lint-commits"),
        (
            ".githooks/pre-commit",
            "mise exec -- gitleaks",
            "# gitleaks",
            ".githooks/pre-commit:gitleaks",
        ),
        (".githooks/pre-push", "--git-common-dir", "--git-dir", ".githooks/pre-push:forward"),
        (wrapper, ", edited]", "]", ".github/workflows/commits.yml:edited"),
        (wrapper, "uses:", "# uses:", wrapper),
        (OPS_TOML, "[commands.hooks]", "[commands.other]", ".ops.toml:commands.hooks"),
        (OPS_TOML, "\"--redact\", ", "", ".ops.toml:commands.secrets.args"),
        (
            OPS_TOML,
            "program = \"mise\"",
            "program = \"gitleaks\"",
            ".ops.toml:commands.secrets.program",
        ),
        (MISE, "0.108.0", "0.107.0", ".githooks/commit-msg:ops"),
        (MISE, "gitleaks", "other", "mise.toml:tools.gitleaks"),
    ] {
        let dir = scaffolded();
        change(&dir, rel, from, to);
        assert_eq!(drift(&dir), [location], "{rel}: {from:?} to {to:?}");
        assert!(is_commits_location(location), "{location}");
    }
}

#[test]
fn every_missing_file_is_drift() {
    for rel in SCRIPTS.iter().map(|s| s.path).chain([COMMITS_WORKFLOW.path]) {
        let dir = scaffolded();
        std::fs::remove_file(dir.path().join(rel)).expect("rm");
        assert_eq!(drift(&dir), [rel]);
    }
}

#[test]
fn a_waiver_is_this_checks_to_judge_and_no_other() {
    let dir = scaffolded();
    std::fs::remove_file(dir.path().join(".githooks/pre-push")).expect("rm");
    let waivers = IndexMap::from([
        (".githooks/pre-push".to_owned(), "nobody pushes".to_owned()),
        (".ops.toml:commands.secrets".to_owned(), "stale".to_owned()),
        ("clippy.toml".to_owned(), "the foundation's".to_owned()),
    ]);
    let report = check_commits(dir.path(), &waivers).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
    assert_eq!(report.waived.len(), 1);
    assert_eq!(report.unused_waivers, [".ops.toml:commands.secrets"]);

    std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"p\"\n").expect("manifest");
    let foundation = crate::check(dir.path(), &waivers, &[]).expect("check");
    assert!(foundation.unused_waivers.is_empty(), "{:?}", foundation.unused_waivers);
}

#[cfg(unix)]
mod hooks;
