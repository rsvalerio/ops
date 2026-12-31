use super::*;
use serde_json::Value;

/// Releases that cocogitto wrote into ops's own changelog, with the commits they were made from.
const RELEASES: &str = include_str!("releases.json");

/// The `[commit_types]` and `authors` those releases were made with.
const CONFIG: &str = r#"
authors = { "Rodrigo Valeri" = "rsvalerio" }
[types]
feat = "🚀 Features"
fix = "🐛 Bug Fixes"
doc = "📚 Documentation"
docs = "📚 Documentation"
perf = "⚡ Performance"
refactor = "🚜 Refactoring"
style = "🎨 Styling"
test = "🧪 Testing"
build = "🔧 Build System"
ci = "🔄 CI/CD"
chore = "⚙️ Miscellaneous"
"#;

fn config(toml: &str) -> BumpSection {
    toml::from_str(toml).expect("bump section")
}

fn repository() -> Repository {
    Repository { owner: "rsvalerio".to_owned(), name: "ops".to_owned() }
}

fn text(value: &Value) -> String {
    value.as_str().expect("a string").to_owned()
}

fn raw_commit(value: &Value) -> RawCommit {
    RawCommit {
        hash: text(&value["hash"]),
        is_merge: value["is_merge"] == true,
        author: text(&value["author"]),
        committed: value["committed"].as_i64().expect("a date"),
        message: text(&value["message"]),
    }
}

/// v0.36.2 holds the one commit the two parsers disagree on: only cocogitto takes a body that
/// quotes `BREAKING CHANGE:` for a breaking one.
#[test]
fn past_releases_render_as_cocogitto_wrote_them() {
    let releases: Value = serde_json::from_str(RELEASES).expect("json");
    for release in releases.as_array().expect("releases") {
        let tag = text(&release["tag"]);
        let commits: Vec<_> =
            release["commits"].as_array().expect("commits").iter().map(raw_commit).collect();
        let mut expected = text(&release["section"]);
        if tag == "v0.36.2" {
            assert_eq!(expected.matches(BREAKING).count(), 1);
            expected = expected.replace(BREAKING, "");
        }
        let section = section(&tag, &repository(), &commits, &config(CONFIG)).expect("section");
        assert_eq!(section, expected, "{tag}");
    }
}

fn lines(config: &BumpSection, messages: &[&str]) -> Vec<String> {
    let commits: Vec<_> = messages
        .iter()
        .map(|message| RawCommit {
            hash: "0123456789".to_owned(),
            is_merge: false,
            author: "Ann".to_owned(),
            committed: 0,
            message: (*message).to_owned(),
        })
        .collect();
    let section = section("v1.0.0", &repository(), &commits, config).expect("section");
    let short = |line: &str| line.split(" - (").next().unwrap_or_default().to_owned();
    section.lines().skip(1).map(short).collect()
}

#[test]
fn custom_types_come_first_and_hidden_ones_only_when_breaking() {
    let config = config("[types]\nwip = \"WIP\"\nhid = false\nstyle = false\n");
    let messages =
        ["fix: b", "feat: a", "hid: gone", "style: gone", "hid!: c", "wip: d", "nope: x"];
    let badge = format!("- {BREAKING}c");
    let expected =
        ["#### hid", &badge, "#### WIP", "- d", "#### Features", "- a", "#### Bug Fixes", "- b"];
    assert_eq!(lines(&config, &messages), expected);
}

#[test]
fn a_shared_title_takes_the_place_of_its_newest_type() {
    let config = config("[types]\nstyle = \"Changes\"\nfeat = \"Changes\"\n");
    let changes_first = ["#### Changes", "- a", "- b", "#### Bug Fixes", "- c"];
    assert_eq!(lines(&config, &["feat: a", "style: b", "fix: c"]), changes_first);
    let changes_last = ["#### Bug Fixes", "- c", "#### Changes", "- b", "- a"];
    assert_eq!(lines(&config, &["style: b", "feat: a", "fix: c"]), changes_last);
}

#[test]
fn a_section_goes_below_the_first_separator() {
    let first = insert(None, "ONE\n").expect("created");
    assert!(first.starts_with("# Changelog\n") && first.contains("\n\n- - -\nONE\n\n- - -\n\n"));
    assert!(first.ends_with("cocogitto).\n"));
    let second = insert(Some(&first), "TWO\n").expect("inserted");
    assert_eq!(second, first.replace("- - -\nONE", "- - -\nTWO\n\n- - -\n\nONE"));
    let crlf = insert(Some("x\r\n- - -\r\ny\r\n"), "ONE\n").expect("inserted");
    assert_eq!(crlf, "x\r\n- - -\r\nONE\n\n- - -\n\ny\r\n");
    let unended = insert(Some("x\n- - -"), "ONE\n").expect("inserted");
    assert_eq!(unended, "x\n- - -\nONE\n\n- - -\n\n");
    insert(Some("# Changelog\n"), "ONE\n").expect_err("no separator");
}
