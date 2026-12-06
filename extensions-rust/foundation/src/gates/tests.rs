use super::*;

fn locations(drift: &[Drift]) -> Vec<&str> {
    drift.iter().map(|d| d.location.as_str()).collect()
}

fn check_text(text: &str, release: bool) -> Vec<Drift> {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join(OPS_TOML), text).expect("write");
    let mut out = Vec::new();
    check(dir.path(), release, &mut out).expect("check");
    out
}

#[test]
fn an_empty_file_gets_every_gate_but_the_release_one() {
    let (text, written) = merge("", false, false).expect("merge");
    assert!(written.iter().all(|w| w.outcome == Outcome::Added), "{written:?}");
    assert!(text.contains("[cargo]\nlocked = true"), "{text}");
    for name in ["release-lint", "default-features", "msrv-install"] {
        assert!(text.contains(&format!("[commands.{name}]")), "{name}: {text}");
    }
    assert!(!text.contains("foundation-release"), "{text}");
    assert!(text.contains("# Pin every cargo gate"), "comments are kept: {text}");
    assert!(check_text(&text, false).is_empty(), "{:?}", check_text(&text, false));
}

#[test]
fn the_release_half_adds_its_command_and_extend_entry() {
    let (text, _) = merge("", false, false).expect("merge");
    let (text, written) = merge(&text, false, true).expect("merge");
    assert_eq!(
        written.iter().map(|w| w.target.as_str()).collect::<Vec<_>>(),
        [".ops.toml:commands.foundation-release", ".ops.toml:extend.qa.commands"]
    );
    assert!(text.contains("\"msrv-install\", \"foundation-release\""), "{text}");
    assert!(check_text(&text, true).is_empty(), "{:?}", check_text(&text, true));
    let (again, written) = merge(&text, false, true).expect("merge");
    assert_eq!(again, text);
    assert!(written.iter().all(|w| w.outcome == Outcome::Kept), "{written:?}");
}

#[test]
fn the_release_half_alone_writes_only_its_own_name() {
    let (text, _) = merge("", false, true).expect("merge");
    let doc: toml::Table = toml::from_str(&text).expect("parses");
    assert_eq!(doc["extend"]["qa"]["commands"].as_array().map(Vec::len), Some(1), "{text}");
    assert!(check_text(&text, true).is_empty(), "{:?}", check_text(&text, true));
}

#[test]
fn existing_settings_are_kept_and_extend_is_only_added_to() {
    let before = "[cargo]\nworkspaces = [\".\"]\n\n[commands.release-lint]\nprogram = \"cargo\"\nargs = [\"clippy\"]\n\n[extend.qa]\ncommands = [\"test-ignored\"]\n";
    let (text, written) = merge(before, false, false).expect("merge");
    let outcome =
        |target: &str| written.iter().find(|w| w.target == target).map(|w| w.outcome.clone());
    assert_eq!(outcome(".ops.toml:cargo.locked"), Some(Outcome::Added));
    assert_eq!(outcome(".ops.toml:commands.release-lint"), Some(Outcome::Kept));
    let doc: toml::Table = toml::from_str(&text).expect("parses");
    assert_eq!(doc["commands"]["release-lint"]["args"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        doc["extend"]["qa"]["commands"].as_array().expect("array")[0].as_str(),
        Some("test-ignored")
    );
    assert_eq!(
        locations(&check_text(&text, false)),
        [".ops.toml:commands.release-lint.args"],
        "the kept command differs from the template"
    );
}

#[test]
fn force_replaces_a_command_and_a_false_locked() {
    let before = "[cargo]\nlocked = false\n\n[commands.release-lint]\nprogram = \"cargo\"\nargs = [\"clippy\"]\naliases = [\"rl\"]\n";
    let (text, _) = merge(before, false, false).expect("merge");
    assert!(text.contains("locked = false"), "kept without force: {text}");
    let (text, written) = merge(before, true, false).expect("merge");
    assert!(written.iter().any(|w| w.outcome == Outcome::Replaced), "{written:?}");
    assert!(check_text(&text, false).is_empty(), "{:?}", check_text(&text, false));
    assert!(text.contains("aliases = [\"rl\"]"), "keys the template lacks stay: {text}");
}

#[test]
fn each_missing_gate_is_its_own_location() {
    assert_eq!(
        locations(&check_text("", false)),
        [
            ".ops.toml:cargo.locked",
            ".ops.toml:commands.release-lint",
            ".ops.toml:extend.qa.commands.release-lint",
            ".ops.toml:commands.default-features",
            ".ops.toml:extend.qa.commands.default-features",
            ".ops.toml:commands.msrv-install",
            ".ops.toml:extend.qa.commands.msrv-install",
        ]
    );
    assert_eq!(
        locations(&check_text("", true)),
        [
            ".ops.toml:commands.foundation-release",
            ".ops.toml:extend.qa.commands.foundation-release"
        ]
    );
}

#[test]
fn a_redeclared_qa_that_names_the_gate_counts() {
    let (text, _) = merge("", false, false).expect("merge");
    let text = text.replace("[extend.qa]", "[commands.qa]");
    assert!(check_text(&text, false).is_empty(), "{:?}", check_text(&text, false));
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
    assert!(merge("cargo = 1\n", false, false).is_err());
    assert!(merge("not toml [", false, false).is_err());
}
