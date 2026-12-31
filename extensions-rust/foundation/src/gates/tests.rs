use super::*;

fn locations(drift: &[Drift]) -> Vec<&str> {
    drift.iter().map(|d| d.location.as_str()).collect()
}

fn check_text(text: &str, scope: Scope) -> Vec<Drift> {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join(OPS_TOML), text).expect("write");
    let mut out = Vec::new();
    check(dir.path(), scope, &mut out).expect("check");
    out
}

#[test]
fn only_a_locked_that_is_not_true_is_drift() {
    for (text, expected) in [
        ("", 0),
        ("[cargo]\nlocked = true\n", 0),
        ("[cargo]\nworkspaces = [\".\"]\n", 0),
        ("[cargo]\nlocked = false\n", 1),
    ] {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::write(dir.path().join(OPS_TOML), text).expect("write");
        let mut drift = Vec::new();
        check_locked(dir.path(), &mut drift).expect("check");
        assert_eq!(locations(&drift), vec![LOCKED_LOCATION; expected], "{text}");
    }
}

#[test]
fn a_fragment_that_turns_locking_off_is_drift() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    std::fs::write(dir.path().join(OPS_TOML), "[cargo]\nlocked = true\n").expect("write");
    std::fs::create_dir(dir.path().join(".ops.d")).expect("mkdir");
    std::fs::write(dir.path().join(".ops.d/a.toml"), "[cargo]\nlocked = false\n").expect("write");
    let mut drift = Vec::new();
    check_locked(dir.path(), &mut drift).expect("check");
    assert_eq!(locations(&drift), [LOCKED_LOCATION]);
    assert!(drift[0].message.contains(".ops.d"), "{drift:?}");

    let written = repair_locked(dir.path()).expect("repair").expect("something to repair");
    assert_eq!(written.target, ".ops.d/a.toml:cargo.locked");
    let mut drift = Vec::new();
    check_locked(dir.path(), &mut drift).expect("check");
    assert!(drift.is_empty(), "{drift:?}");
}

#[test]
fn a_forced_scaffold_turns_locking_back_on_and_keeps_the_rest() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    let path = dir.path().join(OPS_TOML);
    std::fs::write(&path, "# why\n[cargo]\nlocked = false\nworkspaces = [\"fuzz\"]\n")
        .expect("write");
    let written = repair_locked(dir.path()).expect("repair").expect("something to repair");
    assert_eq!(written.target, LOCKED_LOCATION);
    let text = std::fs::read_to_string(&path).expect("read");
    assert_eq!(text, "# why\n[cargo]\nlocked = true\nworkspaces = [\"fuzz\"]\n");
    assert!(repair_locked(dir.path()).expect("repair").is_none(), "nothing left to repair");
}

#[test]
fn the_release_half_adds_its_command_and_extend_entry() {
    let before = "[extend.qa]\ncommands = [\"test-ignored\"]\n";
    let (text, written) = merge(before, false, Scope::Release).expect("merge");
    assert_eq!(
        written.iter().map(|w| w.target.as_str()).collect::<Vec<_>>(),
        [".ops.toml:commands.foundation-release", ".ops.toml:extend.qa.commands"]
    );
    assert!(text.contains("[\"test-ignored\", \"foundation-release\"]"), "{text}");
    assert!(text.contains("# A superset of the builtin"), "comments are kept: {text}");
    assert!(
        check_text(&text, Scope::Release).is_empty(),
        "{:?}",
        check_text(&text, Scope::Release)
    );
    let (again, written) = merge(&text, false, Scope::Release).expect("merge");
    assert_eq!(again, text);
    assert!(written.iter().all(|w| w.outcome == Outcome::Kept), "{written:?}");
}

#[test]
fn the_release_half_alone_writes_only_its_own_name() {
    let (text, _) = merge("", false, Scope::Release).expect("merge");
    let doc: toml::Table = toml::from_str(&text).expect("parses");
    assert_eq!(doc["extend"]["qa"]["commands"].as_array().map(Vec::len), Some(1), "{text}");
    assert!(
        check_text(&text, Scope::Release).is_empty(),
        "{:?}",
        check_text(&text, Scope::Release)
    );
}

#[test]
fn a_changed_command_is_kept_until_forced() {
    let before = "[commands.foundation-release]\nprogram = \"cargo\"\nargs = [\"clippy\"]\naliases = [\"fr\"]\n";
    let (kept, _) = merge(before, false, Scope::Release).expect("merge");
    assert_eq!(
        locations(&check_text(&kept, Scope::Release)),
        [
            ".ops.toml:commands.foundation-release.args",
            ".ops.toml:commands.foundation-release.args",
            ".ops.toml:commands.foundation-release.program"
        ]
    );
    let (text, written) = merge(before, true, Scope::Release).expect("merge");
    assert!(written.iter().any(|w| w.outcome == Outcome::Replaced), "{written:?}");
    assert!(
        check_text(&text, Scope::Release).is_empty(),
        "{:?}",
        check_text(&text, Scope::Release)
    );
    assert!(text.contains("aliases = [\"fr\"]"), "keys the template lacks stay: {text}");
}

#[test]
fn a_missing_gate_and_a_qa_that_skips_it_are_separate_locations() {
    assert_eq!(
        locations(&check_text("", Scope::Release)),
        [
            ".ops.toml:commands.foundation-release",
            ".ops.toml:extend.qa.commands.foundation-release"
        ]
    );
}

#[test]
fn a_redeclared_qa_that_names_the_gate_counts() {
    let (text, _) = merge("", false, Scope::Release).expect("merge");
    let text = text.replace("[extend.qa]", "[commands.qa]");
    assert!(
        check_text(&text, Scope::Release).is_empty(),
        "{:?}",
        check_text(&text, Scope::Release)
    );
}

const SERVICE_ARGS: &str = "args = [\"init\", \"--rust\", \"--service\", \"--check\"]";
const RELEASE_ARGS: &str = "args = [\"init\", \"--rust\", \"--release\", \"--check\"]";

#[test]
fn the_service_half_checks_with_service() {
    let (text, written) = merge("", false, Scope::Service).expect("merge");
    assert!(written.iter().all(|w| w.outcome == Outcome::Added), "{written:?}");
    assert!(text.contains(SERVICE_ARGS), "{text}");
    assert!(!text.contains(RELEASE_ARGS), "{text}");
    assert!(text.contains("`ops init --rust --service --check`"), "the help follows: {text}");
    assert!(
        check_text(&text, Scope::Service).is_empty(),
        "{:?}",
        check_text(&text, Scope::Service)
    );
    assert!(
        check_text(&text, Scope::Release).is_empty(),
        "the service check covers the release config: {:?}",
        check_text(&text, Scope::Release)
    );
}

#[test]
fn a_release_gate_in_a_service_repo_is_drift_and_the_service_scaffold_widens_it() {
    let (text, _) = merge("", false, Scope::Release).expect("merge");
    assert!(text.contains(RELEASE_ARGS), "{text}");
    let drift = check_text(&text, Scope::Service);
    let mut drifted = locations(&drift);
    drifted.dedup();
    assert_eq!(drifted, [".ops.toml:commands.foundation-release.args"]);
    let (widened, written) = merge(&text, false, Scope::Service).expect("merge");
    assert_eq!(
        written.iter().map(|w| (w.target.as_str(), w.outcome.clone())).collect::<Vec<_>>(),
        [(".ops.toml:commands.foundation-release", Outcome::Replaced)]
    );
    assert!(widened.contains(SERVICE_ARGS), "{widened}");
    assert!(widened.contains("`ops init --rust --service --check`"), "help follows: {widened}");
    let drift = check_text(&widened, Scope::Service);
    assert!(drift.is_empty(), "{drift:?}");
}

#[test]
fn the_service_scaffold_keeps_a_release_gate_the_repo_changed() {
    let before = "[commands.foundation-release]\nprogram = \"ops\"\nargs = [\"init\", \"--rust\", \"--release\", \"--check\", \"-v\"]\n\n[extend.qa]\ncommands = [\"foundation-release\"]\n";
    let (text, written) = merge(before, false, Scope::Service).expect("merge");
    assert_eq!(text, before);
    assert!(written.iter().all(|w| w.outcome == Outcome::Kept), "{written:?}");
}

#[test]
fn release_locations_are_the_release_gates() {
    assert!(is_release_location(".ops.toml:commands.foundation-release"));
    assert!(is_release_location(".ops.toml:commands.foundation-release.args"));
    assert!(is_release_location(".ops.toml:extend.qa.commands.foundation-release"));
    assert!(!is_release_location(".ops.toml:commands.release-lint"));
    assert!(!is_release_location(".ops.toml:commands.foundation-release-x"));
}

#[test]
fn a_toml_the_merge_cannot_take_is_an_error() {
    assert!(merge("commands = 1\n", false, Scope::Release).is_err());
    assert!(merge("not toml [", false, Scope::Release).is_err());
}

#[test]
fn a_container_scaffold_widens_both_narrower_gates_and_neither_covers_it() {
    let args = "args = [\"init\", \"--rust\", \"--service\", \"--container\", \"--check\"]";
    for narrow in [Scope::Release, Scope::Service] {
        let (text, _) = merge("", false, narrow).expect("merge");
        assert!(!check_text(&text, Scope::Container).is_empty(), "{text}");
        let (widened, _) = merge(&text, false, Scope::Container).expect("merge");
        assert!(widened.contains(args), "{widened}");
        assert!(
            widened.contains("`ops init --rust --service --container --check`"),
            "help follows: {widened}"
        );
        for scope in Scope::ALL {
            let drift = check_text(&widened, scope);
            assert!(drift.is_empty(), "{scope:?}: {drift:?}");
        }
        // A narrower scaffold never takes the image's check away.
        assert_eq!(merge(&widened, false, narrow).expect("merge").0, widened);
    }
}
