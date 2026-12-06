use super::*;
use crate::{check, scaffold};
use indexmap::IndexMap;

const PACKAGE: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\n";

fn project() -> tempfile::TempDir {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    std::fs::write(dir.path().join("Cargo.toml"), PACKAGE).expect("manifest");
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

fn drift_at(dir: &tempfile::TempDir) -> Vec<String> {
    let mut out = Vec::new();
    super::check(dir.path(), &mut out).expect("check");
    out.into_iter().map(|d| d.message).collect()
}

#[test]
fn the_template_calls_rust_ci_and_matches_the_wrapper_shape() {
    let t = CI_WORKFLOW.template;
    assert_eq!(call_refs(t, CI_WORKFLOW.calls), vec![FORGE_REF], "{t}");
    for line in [
        "    branches: [main]\n    paths-ignore: [\".backlog/**\"]\n  pull_request:",
        "permissions:\n  contents: read\n",
        "concurrency:\n  group: ${{ github.workflow }}-${{ github.ref }}\n",
    ] {
        assert!(t.contains(line), "{line:?} in {t}");
    }
    assert!(ops_core::config::LintActionsSection::prefix_allows(
        "rsvalerio/forge/",
        &format!("{}@v1", CI_WORKFLOW.calls)
    ));
}

#[test]
fn scaffold_writes_ci_and_the_allow_entry_then_keeps_them() {
    let dir = project();
    let written = scaffold(dir.path(), false).expect("scaffold");
    let tail: Vec<(&str, &Outcome)> = written
        .iter()
        .filter(|w| w.target == CI_WORKFLOW.path || w.target == LINT_ALLOW_LOCATION)
        .map(|w| (w.target.as_str(), &w.outcome))
        .collect();
    assert_eq!(
        tail,
        vec![(CI_WORKFLOW.path, &Outcome::Created), (LINT_ALLOW_LOCATION, &Outcome::Created)]
    );
    assert_eq!(read(&dir, CI_WORKFLOW.path), CI_WORKFLOW.template);
    assert!(read(&dir, ".ops.toml").starts_with("[lint_actions]\nallow = [\"rsvalerio/forge/\"]\n"));
    assert_eq!(drift_at(&dir), Vec::<String>::new());

    let again = scaffold(dir.path(), false).expect("second scaffold");
    assert!(again.iter().all(|w| w.target != LINT_ALLOW_LOCATION), "{again:?}");
    assert!(again.iter().all(|w| w.outcome == Outcome::Kept), "{again:?}");
}

#[test]
fn an_existing_ci_yml_is_kept_unless_forced() {
    let dir = project();
    let mine = "name: CI\non: push\njobs:\n  rust:\n    uses: rsvalerio/forge/.github/workflows/rust-ci.yml@v1\n  extra:\n    runs-on: ubuntu-latest\n    steps: []\n";
    put(&dir, CI_WORKFLOW.path, mine);
    let written = scaffold(dir.path(), false).expect("scaffold");
    assert!(written.iter().any(|w| w.target == CI_WORKFLOW.path && w.outcome == Outcome::Kept));
    assert_eq!(read(&dir, CI_WORKFLOW.path), mine);
    assert_eq!(drift_at(&dir), Vec::<String>::new(), "jobs the repo adds are its own");

    let forced = scaffold(dir.path(), true).expect("scaffold --force");
    assert!(forced.iter().any(|w| w.target == CI_WORKFLOW.path && w.outcome == Outcome::Replaced));
    assert_eq!(read(&dir, CI_WORKFLOW.path), CI_WORKFLOW.template);
}

#[test]
fn a_ci_yml_that_does_not_call_rust_ci_is_drift_and_waivable() {
    let dir = project();
    scaffold(dir.path(), false).expect("scaffold");
    put(
        &dir,
        CI_WORKFLOW.path,
        "jobs:\n  rust:\n    # uses: rsvalerio/forge/.github/workflows/rust-ci.yml@v1\n    runs-on: x\n",
    );
    let messages = drift_at(&dir);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("does not call forge's"), "{messages:?}");
    assert!(messages[0].contains("ops init --rust --force"), "{messages:?}");

    let report = check(dir.path(), &IndexMap::new(), &[]).expect("check");
    assert_eq!(report.drift.len(), 1, "{:?}", report.drift);
    assert_eq!(report.drift[0].location, CI_WORKFLOW.path);

    let waivers = IndexMap::from([(
        CI_WORKFLOW.path.to_owned(),
        "runs its gates on its own runners".to_owned(),
    )]);
    let report = check(dir.path(), &waivers, &[]).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
    assert_eq!(report.waived.len(), 1);
    assert!(report.unused_waivers.is_empty(), "{:?}", report.unused_waivers);
}

#[test]
fn rust_ci_at_any_ref_but_v1_is_drift() {
    let dir = project();
    scaffold(dir.path(), false).expect("scaffold");
    for pinned in ["v1.4.0", "0123456789abcdef0123456789abcdef01234567", "v10", "main"] {
        put(
            &dir,
            CI_WORKFLOW.path,
            &format!("jobs:\n  rust:\n    uses: {}@{pinned} # pinned\n", CI_WORKFLOW.calls),
        );
        let messages = drift_at(&dir);
        assert_eq!(messages.len(), 1, "{pinned}: {messages:?}");
        assert!(messages[0].contains(&format!("at @{pinned}, not @v1")), "{messages:?}");
    }
    put(
        &dir,
        CI_WORKFLOW.path,
        &format!("jobs:\n  rust:\n    uses: \"{}@v1\"\n", CI_WORKFLOW.calls),
    );
    assert_eq!(drift_at(&dir), Vec::<String>::new(), "a quoted @v1 passes");
}

#[test]
fn a_missing_ci_yml_is_drift_naming_the_scaffold() {
    let dir = project();
    assert_eq!(drift_at(&dir), vec!["missing; `ops init --rust` writes it".to_owned()]);
}

#[test]
fn the_allow_entry_is_merged_and_an_existing_one_is_left_alone() {
    let dir = project();
    put(&dir, ".ops.toml", "# keep me\n[lint_actions]\nallow = [\"my-org/\"]\n");
    scaffold(dir.path(), false).expect("scaffold");
    assert!(read(&dir, ".ops.toml")
        .starts_with("# keep me\n[lint_actions]\nallow = [\"my-org/\", \"rsvalerio/forge/\"]\n"));

    let dir = project();
    put(&dir, ".ops.toml", "[lint_actions]\nallow = [\"rsvalerio\"]\n");
    let written = scaffold(dir.path(), false).expect("scaffold");
    assert!(written.iter().all(|w| w.target != LINT_ALLOW_LOCATION), "{written:?}");
    assert!(read(&dir, ".ops.toml").starts_with("[lint_actions]\nallow = [\"rsvalerio\"]\n"));
}

#[test]
fn an_ops_toml_the_merge_cannot_handle_fails_before_any_write() {
    let dir = project();
    put(&dir, ".ops.toml", "[broken\n");
    scaffold(dir.path(), false).expect_err("broken .ops.toml");
    assert!(!dir.path().join("clippy.toml").exists());
    assert!(!dir.path().join(CI_WORKFLOW.path).exists());
    assert_eq!(read(&dir, "Cargo.toml"), PACKAGE);
}

#[test]
fn ops_own_ci_yml_calls_rust_ci() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = Vec::new();
    super::check(&root, &mut out).expect("ops's ci.yml");
    assert!(out.is_empty(), "{out:?}");
}
