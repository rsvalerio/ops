use super::*;
use ops_core::test_utils::canonical_tempdir;
use tempfile::TempDir;

fn workspace(files: &[(&str, &str)]) -> TempDir {
    let dir = canonical_tempdir().expect("tempdir");
    for (name, content) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
        std::fs::write(path, content).expect("write");
    }
    dir
}

fn read_files(root: &Path) -> Result<BTreeSet<PathBuf>, BumpError> {
    read(root).map(|workspace| workspace.files())
}

fn written(files: &[(&str, &str)]) -> Vec<String> {
    let dir = workspace(files);
    let written = read_files(dir.path()).expect("files");
    written.iter().map(|file| file.to_string_lossy().replace('\\', "/")).collect()
}

#[track_caller]
fn assert_refused(files: &[(&str, &str)], reason: &str) {
    match read_files(workspace(files).path()) {
        Err(BumpError::Refused(message)) => {
            assert!(message.contains(reason), "{message:?} does not mention {reason:?}");
        }
        other => panic!("expected a refusal about {reason:?}, got {other:?}"),
    }
}

const OWN: &str = "[package]\nname = \"x\"\nversion = \"0.4.0\"\n";
const INHERITED: &str = "[package]\nname = \"x\"\nversion.workspace = true\n";
const SHARED: &str =
    "[workspace]\nmembers = [\"crates/*\"]\n[workspace.package]\nversion = \"0.4.0\"\n";

#[test]
fn a_shared_version_is_written_once_and_an_own_one_per_crate() {
    assert_eq!(written(&[("Cargo.toml", OWN), ("Cargo.lock", "")]), ["Cargo.lock", "Cargo.toml"]);
    let files = [
        ("Cargo.toml", SHARED),
        ("crates/a/Cargo.toml", INHERITED),
        ("crates/b/Cargo.toml", OWN),
        ("crates/README.md", ""),
        ("fuzz/Cargo.toml", "not a manifest"),
    ];
    assert_eq!(written(&files), ["Cargo.toml", "crates/b/Cargo.toml"]);
}

#[test]
fn member_globs_match_what_cargo_matches() {
    let root = |members: &str| format!("{OWN}[workspace]\nmembers = [{members:?}]\n");
    let top = root("crate-*");
    let files = [("Cargo.toml", top.as_str()), ("crate-a/Cargo.toml", OWN), ("src/x", "")];
    assert_eq!(written(&files), ["Cargo.toml", "crate-a/Cargo.toml"]);
    let inner = root("groups/*/client");
    let files = [
        ("Cargo.toml", inner.as_str()),
        ("groups/a/client/Cargo.toml", OWN),
        ("groups/b/README.md", ""),
        ("groups/README.md", ""),
    ];
    assert_eq!(written(&files), ["Cargo.toml", "groups/a/client/Cargo.toml"]);
    let braces = root("{x}/*");
    let files = [("Cargo.toml", braces.as_str()), ("{x}/a/Cargo.toml", OWN)];
    assert_eq!(written(&files), ["Cargo.toml", "{x}/a/Cargo.toml"]);
    let only_files = root("crates/*");
    assert_eq!(written(&[("Cargo.toml", &only_files), ("crates/README.md", "")]), ["Cargo.toml"]);
    let slash = root("crates/*/");
    assert_refused(&[("Cargo.toml", &slash), ("crates/README.md", "")], "matches nothing");
}

#[test]
fn path_dependencies_are_members_unless_excluded() {
    let root = "[workspace]\nmembers = [\"a\"]\nexclude = [\"out\"]\n\
                [workspace.dependencies]\nd = { path = \"d\" }\n";
    let a = format!(
        "{OWN}[dependencies]\nd.workspace = true\n[target.'cfg(unix)'.dev-dependencies]\n\
         b = {{ path = \"../b\", version = \"0.4\" }}\nout = {{ path = \"../out\" }}\n\
         far = {{ path = \"../../far\" }}\n"
    );
    let files = [
        ("Cargo.toml", root),
        ("a/Cargo.toml", a.as_str()),
        ("b/Cargo.toml", OWN),
        ("d/Cargo.toml", OWN),
        ("out/Cargo.toml", "[package]\nname = \"out\"\nversion = \"9.0.0\"\n"),
    ];
    assert_eq!(written(&files), ["a/Cargo.toml", "b/Cargo.toml", "d/Cargo.toml"]);
}

#[test]
fn a_versioned_requirement_on_a_member_puts_its_manifest_on_the_list() {
    let root = format!("{SHARED}[workspace.dependencies]\na = {{ path = \"crates/a\" }}\n");
    let b = format!("{INHERITED}[dependencies]\na = {{ path = \"../a\", version = \"=0.4.0\" }}\n");
    let files = [
        ("Cargo.toml", root.as_str()),
        ("crates/a/Cargo.toml", INHERITED),
        ("crates/b/Cargo.toml", &b),
    ];
    assert_eq!(written(&files), ["Cargo.toml", "crates/b/Cargo.toml"]);
}

#[test]
fn shapes_a_bump_does_not_handle_are_refused() {
    let other = "[package]\nname = \"x\"\nversion = \"0.5.0\"\n";
    let bare = "[package]\nname = \"x\"\n";
    assert_refused(&[], "no Cargo.toml");
    assert_refused(&[("Cargo.toml", "[")], "does not parse");
    assert_refused(&[("Cargo.toml", "[workspace]\n")], "no crates");
    let empty = "[workspace.package]\nversion = \"0.4.0\"\n";
    assert_refused(&[("Cargo.toml", empty)], "no crates");
    assert_refused(&[("Cargo.toml", SHARED)], "matches nothing");
    let stray = [("Cargo.toml", SHARED), ("crates/a/Cargo.toml", INHERITED), ("crates/b/x", "")];
    assert_refused(&stray, "names crates/b, which has no Cargo.toml");
    assert_refused(&[("Cargo.toml", bare)], "has no version");
    let split = [
        ("Cargo.toml", SHARED),
        ("crates/a/Cargo.toml", INHERITED),
        ("crates/b/Cargo.toml", other),
    ];
    assert_refused(&split, "do not share");
    for (members, reason) in [
        ("missing", "has no Cargo.toml"),
        ("../x", "does not support"),
        ("/x/*", "does not support"),
        ("crates/**", "does not support"),
        ("crates/{a,b}*", "does not support"),
    ] {
        let root = format!("[workspace]\nmembers = [{members:?}]\n");
        assert_refused(&[("Cargo.toml", &root)], reason);
    }
}

#[test]
fn a_shared_version_no_crate_inherits_is_not_compared() {
    let own = "[package]\nname = \"x\"\nversion = \"0.9.0\"\n";
    let files = [("Cargo.toml", SHARED), ("crates/a/Cargo.toml", own)];
    assert_eq!(written(&files), ["Cargo.toml", "crates/a/Cargo.toml"]);
}

#[cfg(unix)]
#[test]
fn a_symlinked_file_beside_the_crates_is_passed_over() {
    let dir =
        workspace(&[("Cargo.toml", SHARED), ("README.md", ""), ("crates/a/Cargo.toml", INHERITED)]);
    let link = dir.path().join("crates/README.md");
    std::os::unix::fs::symlink("../README.md", link).expect("symlink");
    assert_eq!(read_files(dir.path()).expect("files").len(), 1);
}

#[cfg(unix)]
#[test]
fn a_glob_does_not_look_behind_a_symlink() {
    let outside = workspace(&[("a/x", "")]);
    let dir = workspace(&[("Cargo.toml", SHARED)]);
    std::os::unix::fs::symlink(outside.path(), dir.path().join("crates")).expect("symlink");
    let err = read_files(dir.path()).expect_err("refused");
    assert!(err.to_string().contains("crates goes through a symlink"), "{err}");
}

#[cfg(unix)]
#[test]
fn a_symlinked_member_is_refused() {
    let dir = workspace(&[("Cargo.toml", SHARED), ("real/Cargo.toml", INHERITED)]);
    std::fs::create_dir(dir.path().join("crates")).expect("dir");
    std::os::unix::fs::symlink("../real", dir.path().join("crates/a")).expect("symlink");
    let err = read_files(dir.path()).expect_err("refused");
    assert!(err.to_string().contains("goes through a symlink"), "{err}");
}

#[test]
fn a_new_version_goes_into_versions_requirements_and_the_lockfile() {
    let top = "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\n\
               version = \"0.4.0\" # shared\n\n[workspace.dependencies]\n\
               a = { path = \"crates/a\", version = \"0.4\" }\nserde = \"0.4.0\"\n";
    let a = "[package]\nname = \"a\"\nversion.workspace = true\n";
    let b = "[package]\nname = 'b'\nversion = '0.4.0'\n\n[target.'cfg(unix)'.dependencies.a]\n\
             path = \"../a\"\nversion = \"=0.4.0\"\n";
    let lock = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"0.4.0\"\n\n[[package]]\n\
                name = \"b\"\nversion = \"0.4.0\"\ndependencies = [\n \"a\",\n]\n\n[[package]]\n\
                name = \"serde\"\nversion = \"0.4.0\"\nsource = \"registry+x\"\n";
    let dir = workspace(&[
        ("Cargo.toml", top),
        ("Cargo.lock", lock),
        ("crates/a/Cargo.toml", a),
        ("crates/b/Cargo.toml", b),
    ]);
    let read = read(dir.path()).expect("workspace");
    let edited = read.with_version(dir.path(), &Version::new(0, 5, 0)).expect("edited");
    let expected = [
        (
            "Cargo.toml",
            top.replace("\"0.4.0\" # shared", "\"0.5.0\" # shared").replace("\"0.4\"", "\"0.5\""),
        ),
        ("crates/b/Cargo.toml", b.replace("0.4.0", "0.5.0")),
        ("Cargo.lock", lock.replacen("0.4.0", "0.5.0", 2)),
    ];
    let expected: Vec<_> =
        expected.into_iter().map(|(file, text)| (PathBuf::from(file), text)).collect();
    assert_eq!(edited, expected);
}
