use super::*;

fn member(manifest: &str) -> Package {
    parse("crates/app/Cargo.toml".to_owned(), manifest.to_owned()).expect("parse")
}

#[test]
fn dist_releases_what_is_published_unless_told_otherwise() {
    for (lines, released, needs_opt_in) in [
        ("", true, false),
        ("publish = false", false, true),
        ("publish = []", false, true),
        ("publish = [\"corp\"]", true, false),
        ("publish = false\nmetadata.dist.dist = true", true, false),
        ("metadata.dist.dist = false", false, false),
    ] {
        let package = member(&format!("[package]\nname = \"app\"\n{lines}\n"));
        assert_eq!(package.released(), released, "{lines}");
        assert_eq!(package.needs_opt_in(), needs_opt_in, "{lines}");
    }
}

#[test]
fn a_binary_is_declared_or_found_where_cargo_finds_it() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    for path in ["main/src/main.rs", "multi/src/bin/tool.rs", "lib/src/lib.rs"] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, "").expect("write");
    }
    let none = member("[package]\nname = \"app\"\n").manifest;
    let declared = member("[package]\nname = \"app\"\n[[bin]]\nname = \"x\"\n").manifest;
    assert!(has_binary(dir.path(), "main", &none));
    assert!(has_binary(dir.path(), "multi", &none));
    assert!(!has_binary(dir.path(), "lib", &none));
    assert!(has_binary(dir.path(), "lib", &declared));
}
