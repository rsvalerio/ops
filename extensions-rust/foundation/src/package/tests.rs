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
    for path in
        ["main/src/main.rs", "multi/src/bin/tool.rs", "lib/src/lib.rs", "lib/src/bin/data.txt"]
    {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, "").expect("write");
    }
    let found = |at: &str, lines: &str| {
        let mut package = member(&format!("[package]\nname = \"app\"\n{lines}"));
        package.path = format!("{at}/Cargo.toml");
        has_binary(dir.path(), &package).expect("read")
    };
    assert!(found("main", ""));
    assert!(found("multi", ""));
    assert!(!found("lib", ""), "a src/bin with no target in it");
    assert!(found("lib", "[[bin]]\nname = \"x\"\n"));
    assert!(!found("main", "autobins = false\n"));
    assert!(!found("multi", "autobins = false\n"));
}

#[cfg(unix)]
#[test]
fn a_src_bin_outside_the_repo_names_no_binary() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    let outside = ops_core::test_utils::canonical_tempdir().expect("outside");
    std::fs::write(outside.path().join("evil.rs"), "").expect("write");
    std::fs::create_dir_all(dir.path().join("crates/app/src")).expect("mkdir");
    std::os::unix::fs::symlink(outside.path(), dir.path().join("crates/app/src/bin"))
        .expect("symlink");
    let package = member("[package]\nname = \"app\"\n");
    assert!(package.service_binary(dir.path()).is_err());
    assert!(has_binary(dir.path(), &package).is_err());

    let bin = dir.path().join("crates/app/src/bin");
    std::fs::remove_file(&bin).expect("rm");
    std::fs::create_dir(&bin).expect("mkdir");
    std::os::unix::fs::symlink(outside.path().join("evil.rs"), bin.join("tool.rs"))
        .expect("symlink");
    assert!(has_binary(dir.path(), &package).is_err());
}

#[test]
fn the_service_binary_is_the_target_cargo_builds() {
    let cases: [(&str, &[&str], Option<&str>); 9] = [
        ("", &["src/main.rs"], Some("app")),
        ("", &["src/bin/appd.rs"], Some("appd")),
        ("", &["src/bin/appd/main.rs"], Some("appd")),
        ("", &["src/bin/appd.rs", "src/bin/fixtures.rs/data.txt"], Some("appd")),
        ("", &["src/main.rs", "src/bin/tool.rs"], Some("app")),
        ("", &["src/bin/one.rs", "src/bin/two.rs"], None),
        ("", &["src/lib.rs"], None),
        ("autobins = false\n", &["src/main.rs"], None),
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
fn a_member_manifest_outside_the_repo_is_refused_and_a_missing_one_is_unresolved() {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    let outside = ops_core::test_utils::canonical_tempdir().expect("outside");
    std::fs::write(outside.path().join(MANIFEST), "[package]\nname = \"x\"\n").expect("write");
    let root = |members: &str| {
        let text = format!("[workspace]\nmembers = [{members}]\n");
        std::fs::write(dir.path().join(MANIFEST), text).expect("write");
    };
    root("\"crates/app-*\"");
    assert!(matches!(shipped(dir.path()).expect("read"), Shipped::Unresolved(_)));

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

#[test]
fn a_root_that_opts_out_gives_way_only_to_a_released_member() {
    for (member, expected) in [("", "crates/app/Cargo.toml"), ("publish = false\n", MANIFEST)] {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join("crates/app/src")).expect("mkdir");
        std::fs::write(dir.path().join("crates/app/src/main.rs"), "").expect("write");
        let member = format!("[package]\nname = \"app\"\n{member}");
        std::fs::write(dir.path().join("crates/app/Cargo.toml"), member).expect("write");
        let root = "[workspace]\nmembers = [\"crates/app\"]\n\n[package]\nname = \"top\"\n\
                    metadata.dist.dist = false\n";
        std::fs::write(dir.path().join(MANIFEST), root).expect("write");
        let shipped = shipped(dir.path()).expect("read");
        assert_eq!(shipped.package().map(|p| p.path.as_str()), Some(expected));
    }
}
