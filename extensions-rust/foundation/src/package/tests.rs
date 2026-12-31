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
        ("metadata.dist.dist = false", false, true),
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

#[test]
fn the_service_binary_is_the_target_cargo_builds() {
    let cases: [(&str, &[&str], Option<&str>); 6] = [
        ("", &["src/main.rs"], Some("app")),
        ("", &["src/bin/appd.rs"], Some("appd")),
        ("", &["src/bin/appd/main.rs"], Some("appd")),
        ("", &["src/main.rs", "src/bin/tool.rs"], Some("app")),
        ("", &["src/bin/one.rs", "src/bin/two.rs"], None),
        ("[[bin]]\nname = \"appd\"\npath = \"src/main.rs\"\n", &["src/main.rs"], Some("appd")),
    ];
    for (lines, files, expected) in cases {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        for path in files {
            let path = dir.path().join("crates/app").join(path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(path, "").expect("write");
        }
        let package = member(&format!("[package]\nname = \"app\"\n{lines}"));
        assert_eq!(package.service_binary(dir.path()).ok().as_deref(), expected, "{files:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_member_manifest_outside_the_repo_is_refused_and_a_missing_one_skipped() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    let outside = ops_core::test_utils::canonical_tempdir().expect("outside");
    std::fs::write(outside.path().join(MANIFEST), "[package]\nname = \"x\"\n").expect("write");
    let root = |members: &str| {
        let text = format!("[workspace]\nmembers = [{members}]\n");
        std::fs::write(dir.path().join(MANIFEST), text).expect("write");
    };
    root("\"crates/app-*\"");
    assert!(matches!(shipped(dir.path()).expect("skipped"), Shipped::Nothing));

    std::fs::create_dir_all(dir.path().join("crates/app")).expect("mkdir");
    std::os::unix::fs::symlink(
        outside.path().join(MANIFEST),
        dir.path().join("crates/app/Cargo.toml"),
    )
    .expect("symlink");
    root("\"crates/app\"");
    let err = shipped(dir.path()).expect_err("refused");
    assert!(format!("{err:#}").contains("outside the repo"), "{err:#}");
}
