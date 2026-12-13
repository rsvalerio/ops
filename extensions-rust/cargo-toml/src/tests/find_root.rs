use super::*;
use crate::workspace_root::content_declares_workspace;
use std::fs;
use std::path::Path;

/// `?` formatting keeps a hostile CWD path from forging log records.
#[test]
fn manifest_declares_workspace_path_debug_escapes_control_characters() {
    let p = Path::new("a\nb\u{1b}[31mc/Cargo.toml");
    let rendered = format!("{:?}", p.display());
    assert!(!rendered.contains('\n'));
    assert!(!rendered.contains('\u{1b}'));
    assert!(rendered.contains("\\n"));
}

#[test]
fn find_root_in_current_dir() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let cargo_toml = temp_dir.path().join("Cargo.toml");
    fs::write(&cargo_toml, "[package]\nname = \"test\"\n").expect("write cargo toml");

    let root = find_workspace_root(temp_dir.path()).expect("should find");
    assert_eq!(root, fs::canonicalize(temp_dir.path()).unwrap());
}

#[test]
fn find_root_in_parent() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let cargo_toml = temp_dir.path().join("Cargo.toml");
    fs::write(&cargo_toml, "[package]\nname = \"test\"\n").expect("write cargo toml");

    let subdir = temp_dir.path().join("crates").join("sub");
    fs::create_dir_all(&subdir).expect("create subdir");

    let root = find_workspace_root(&subdir).expect("should find");
    assert_eq!(root, fs::canonicalize(temp_dir.path()).unwrap());
}

#[cfg(unix)]
#[test]
fn find_root_terminates_on_symlink_loop() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let a = temp_dir.path().join("a");
    let b = temp_dir.path().join("b");
    std::os::unix::fs::symlink(&b, &a).unwrap();
    std::os::unix::fs::symlink(&a, &b).unwrap();

    // ELOOP from canonicalize: an I/O error naming the start, not an endless walk.
    let err = find_workspace_root(&a).unwrap_err();
    match &err {
        FindWorkspaceRootError::CanonicalizeFailed { path, source } => {
            assert_eq!(path, &a);
            assert_ne!(source.kind(), std::io::ErrorKind::NotFound, "{source:?}");
        }
        other => panic!("expected CanonicalizeFailed, got: {other:?}"),
    }
    assert!(!err.is_not_found());
}

/// Returning the member gave empty units/coverage for `ops about` in `crates/foo`.
#[test]
fn find_root_prefers_workspace_over_member() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let root = temp_dir.path();
    fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/foo\"]\n")
        .expect("write workspace");

    let member = root.join("crates").join("foo");
    fs::create_dir_all(&member).expect("create member dir");
    fs::write(member.join("Cargo.toml"), "[package]\nname = \"foo\"\nversion = \"0.1.0\"\n")
        .expect("write member");

    let found = find_workspace_root(&member).expect("should find workspace root");
    assert_eq!(found, fs::canonicalize(root).unwrap());
}

#[test]
fn find_root_returns_innermost_workspace_when_workspaces_are_nested() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let outer = temp_dir.path();
    fs::write(outer.join("Cargo.toml"), "[workspace]\nmembers = [\"inner\"]\n")
        .expect("write outer workspace");

    let inner = outer.join("inner");
    fs::create_dir_all(&inner).expect("create inner dir");
    fs::write(inner.join("Cargo.toml"), "[workspace]\nmembers = []\n")
        .expect("write inner workspace");

    let leaf = inner.join("crates").join("leaf");
    fs::create_dir_all(&leaf).expect("create leaf dir");
    fs::write(leaf.join("Cargo.toml"), "[package]\nname = \"leaf\"\nversion = \"0.1.0\"\n")
        .expect("write leaf member");

    let found = find_workspace_root(&leaf).expect("should find workspace root");
    assert_eq!(
        found,
        fs::canonicalize(inner).unwrap(),
        "the nearest [workspace] ancestor (inner) must win over the outer one"
    );
}

#[test]
fn find_root_falls_back_to_nearest_when_no_workspace_in_chain() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let root = temp_dir.path();
    fs::write(root.join("Cargo.toml"), "[package]\nname = \"loner\"\nversion = \"0.1.0\"\n")
        .expect("write package");

    let sub = root.join("src");
    fs::create_dir_all(&sub).expect("create src");

    let found = find_workspace_root(&sub).expect("should find package root");
    assert_eq!(found, fs::canonicalize(root).unwrap());
}

#[cfg(unix)]
#[test]
fn find_root_resolves_symlinked_parent_in_start_path() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let real_root = temp_dir.path().join("real");
    let real_member = real_root.join("crates").join("foo");
    fs::create_dir_all(&real_member).expect("create real member");
    fs::write(real_root.join("Cargo.toml"), "[workspace]\nmembers = [\"crates/foo\"]\n")
        .expect("write workspace");
    fs::write(real_member.join("Cargo.toml"), "[package]\nname = \"foo\"\nversion = \"0.1.0\"\n")
        .expect("write member");

    let alias = temp_dir.path().join("alias_crates");
    std::os::unix::fs::symlink(real_root.join("crates"), &alias).expect("create symlink");
    let symlinked_member = alias.join("foo");

    let found = find_workspace_root(&symlinked_member).expect("should find workspace root");
    assert_eq!(found, fs::canonicalize(&real_root).unwrap());
}

/// Uses the injectable depth so the test need not build a 64-deep tree.
#[test]
fn find_root_respects_injected_depth_bound() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let root = temp_dir.path();
    let leaf = root.join("a").join("b");
    fs::create_dir_all(&leaf).unwrap();
    fs::write(root.join("Cargo.toml"), "[package]\nname = \"top\"\n").unwrap();

    let bounded = find_workspace_root_with_depth(&leaf, 1);
    assert!(
        matches!(bounded, Err(FindWorkspaceRootError::NotFound { depth: 1, .. })),
        "depth=1 must NotFound before reaching grandparent, got: {bounded:?}"
    );

    let unbounded = find_workspace_root_with_depth(&leaf, 4).expect("depth=4 reaches root");
    assert_eq!(unbounded, fs::canonicalize(root).unwrap());
}

#[test]
fn find_root_not_found() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");

    let result = find_workspace_root(temp_dir.path());
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("no Cargo.toml found"));
}

#[test]
fn find_root_typed_not_found_variant() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let err = find_workspace_root(temp_dir.path()).unwrap_err();
    assert!(matches!(err, FindWorkspaceRootError::NotFound { .. }));
    assert!(err.is_not_found());
}

/// A vanished `start` (transient cwd unlink) must let About fall back gracefully.
#[test]
fn find_root_canonicalize_notfound_routes_to_not_found_variant() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let missing = temp_dir.path().join("does-not-exist");
    let err = find_workspace_root(&missing).unwrap_err();
    assert!(
        matches!(err, FindWorkspaceRootError::NotFound { .. }),
        "expected NotFound, got: {err:?}"
    );
    assert!(err.is_not_found());
}

/// Pins the documented trade-off: the lenient walk canonicalises once up front
/// and so follows a symlinked ancestor into the attacker tree.
#[cfg(unix)]
#[test]
fn find_root_lenient_follows_symlinked_ancestor_into_attacker_tree() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let real_root = fs::canonicalize(tmp.path()).expect("canonicalize tempdir");

    let attacker = real_root.join("attacker");
    fs::create_dir(&attacker).unwrap();
    fs::write(attacker.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
    fs::create_dir(attacker.join("leaf")).unwrap();

    let symlink_at = real_root.join("inner_link");
    std::os::unix::fs::symlink(&attacker, &symlink_at).unwrap();
    let leaf_via_symlink = symlink_at.join("leaf");

    let lenient =
        find_workspace_root(&leaf_via_symlink).expect("lenient should find a workspace root");
    assert_eq!(
        lenient,
        fs::canonicalize(&attacker).unwrap(),
        "lenient walk must follow symlink into attacker tree"
    );
}

#[cfg(unix)]
#[test]
fn find_root_strict_accepts_on_chain_canonical_ancestor() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let real_root = fs::canonicalize(tmp.path()).expect("canonicalize");

    let legit = real_root.join("legit");
    let leaf = legit.join("leaf");
    fs::create_dir_all(&leaf).unwrap();
    fs::write(leaf.join("Cargo.toml"), "[package]\nname = \"leaf\"\nversion = \"0.1.0\"\n")
        .unwrap();

    let strict = find_workspace_root_strict(&leaf).expect("strict must find legit leaf manifest");
    assert_eq!(strict, leaf);

    let lenient = find_workspace_root(&leaf).expect("lenient must find legit leaf manifest");
    assert_eq!(lenient, leaf);
}

/// A symlink inside `start` is resolved before any candidate is inspected, so
/// strict behaves like lenient here; pinned so nobody mistakes it for a defence.
#[cfg(unix)]
#[test]
fn find_root_strict_also_follows_symlink_inside_the_start_path() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let real_root = fs::canonicalize(tmp.path()).expect("canonicalize tempdir");

    let attacker = real_root.join("attacker");
    fs::create_dir(&attacker).unwrap();
    fs::write(attacker.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
    fs::create_dir(attacker.join("leaf")).unwrap();

    let symlink_at = real_root.join("inner_link");
    std::os::unix::fs::symlink(&attacker, &symlink_at).unwrap();
    let leaf_via_symlink = symlink_at.join("leaf");

    let canonical_attacker = fs::canonicalize(&attacker).unwrap();
    let strict = find_workspace_root_strict(&leaf_via_symlink).expect("strict finds a root");
    let lenient = find_workspace_root(&leaf_via_symlink).expect("lenient finds a root");
    assert_eq!(strict, canonical_attacker);
    assert_eq!(
        strict, lenient,
        "strict and lenient must agree when the symlink is inside the caller's start path"
    );
}

/// The strict walk's reachable defence: every directory is canonical but
/// `legit/Cargo.toml` symlinks to the attacker's `[workspace]` manifest.
#[cfg(unix)]
#[test]
fn find_root_strict_rejects_symlinked_manifest_that_lenient_accepts() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let real_root = fs::canonicalize(tmp.path()).expect("canonicalize tempdir");

    let attacker = real_root.join("attacker");
    fs::create_dir(&attacker).unwrap();
    let planted = attacker.join("Cargo.toml");
    fs::write(&planted, "[workspace]\nmembers = []\n").unwrap();

    let legit = real_root.join("legit");
    let leaf = legit.join("leaf");
    fs::create_dir_all(&leaf).unwrap();
    std::os::unix::fs::symlink(&planted, legit.join("Cargo.toml")).unwrap();

    let lenient = find_workspace_root(&leaf).expect("lenient returns the symlink-manifested dir");
    assert_eq!(
        lenient, legit,
        "lenient walk cannot read the symlinked manifest (reads refuse symlinks), so it records this directory as its first-seen fallback and returns it"
    );

    let err = find_workspace_root_strict(&leaf)
        .expect_err("strict must refuse a manifest that resolves outside its own directory");
    assert!(
        matches!(err, FindWorkspaceRootError::NotFound { .. }),
        "expected NotFound after the planted manifest is skipped, got: {err:?}"
    );
}

/// The off-chain `Skip` arm is unreachable on a quiescent filesystem, so it is
/// driven through the injected canonicalizer.
#[test]
fn strict_candidate_action_skips_off_chain_canonical_parent() {
    let start_canonical = Path::new("/real/legit/leaf");
    let lexical_parent = Path::new("/real/legit");
    let cargo_toml = lexical_parent.join("Cargo.toml");

    // The ancestor was swapped for a symlink after `start` was canonicalized.
    let action = crate::workspace_root::strict_candidate_action(
        lexical_parent,
        &cargo_toml,
        start_canonical,
        &|_| Ok(PathBuf::from("/attacker/tree")),
    );

    assert_eq!(
        action,
        crate::workspace_root::CandidateAction::Skip,
        "an off-chain canonical parent must be rejected, not recorded as a fallback root"
    );
}

/// Likewise unreachable on a quiescent filesystem: `walk_ancestors` already
/// canonicalized the start.
#[test]
fn strict_candidate_action_skips_ancestor_that_fails_to_canonicalize() {
    let start_canonical = Path::new("/real/legit/leaf");
    let lexical_parent = Path::new("/real/legit");
    let cargo_toml = lexical_parent.join("Cargo.toml");

    let action = crate::workspace_root::strict_candidate_action(
        lexical_parent,
        &cargo_toml,
        start_canonical,
        &|_| Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied")),
    );

    assert_eq!(
        action,
        crate::workspace_root::CandidateAction::Skip,
        "a candidate whose parent cannot be canonicalized must be skipped"
    );
}

/// Guards the two `Skip` tests against an unconditional `Skip`.
#[test]
fn strict_candidate_action_accepts_on_chain_parent() {
    use crate::workspace_root::{strict_candidate_action, CandidateAction};

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = fs::canonicalize(tmp.path()).expect("canonicalize");
    let leaf = root.join("leaf");
    fs::create_dir(&leaf).unwrap();

    let ws_manifest = root.join("Cargo.toml");
    fs::write(&ws_manifest, "[workspace]\nmembers = []\n").unwrap();
    assert_eq!(
        strict_candidate_action(&root, &ws_manifest, &leaf, &|p| fs::canonicalize(p)),
        CandidateAction::AcceptWorkspace(root.clone())
    );

    let pkg_manifest = leaf.join("Cargo.toml");
    fs::write(&pkg_manifest, "[package]\nname = \"leaf\"\n").unwrap();
    assert_eq!(
        strict_candidate_action(&leaf, &pkg_manifest, &leaf, &|p| fs::canonicalize(p)),
        CandidateAction::RecordFirst(leaf.clone())
    );
}

/// EACCES surfaces as `CanonicalizeFailed` or `NotFound` depending on the
/// kernel, so either typed variant passes. The guard skips as root.
#[cfg(unix)]
#[test]
fn find_root_canonicalize_perm_denied_returns_typed_error() {
    let temp_dir = tempfile::tempdir().expect("create temp dir");
    let locked = temp_dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    let inside = locked.join("inner");
    fs::create_dir(&inside).unwrap();

    let Some(_guard) = PermGuard::deny_all(&locked, |_| fs::canonicalize(&inside).map(|_| ()))
    else {
        skip_no_dac_enforcement("find_root_canonicalize_perm_denied_returns_typed_error");
        return;
    };

    let err = find_workspace_root(&inside).unwrap_err();
    assert!(
        matches!(
            err,
            FindWorkspaceRootError::CanonicalizeFailed { .. }
                | FindWorkspaceRootError::NotFound { .. }
        ),
        "expected typed FindWorkspaceRootError, got: {err:?}"
    );
}

#[test]
fn content_declares_workspace_subtable() {
    let content = "[workspace.metadata]\nfoo = \"bar\"\n";
    assert!(content_declares_workspace(content));
}

#[test]
fn content_declares_workspace_ignores_string_value() {
    let content = r#"
[package]
name = "fake"
description = """
This package has a [workspace] reference in a string.
"""
version = "0.1.0"
"#;
    assert!(!content_declares_workspace(content));
}

#[test]
fn content_declares_workspace_ignores_literal_multiline_string() {
    let content = "[package]\nname = 'x'\ndoc = '''\n[workspace]\n'''\nversion = \"1.0\"\n";
    assert!(!content_declares_workspace(content));
}

/// An odd number of triple quotes in a comment opens no string.
#[test]
fn content_declares_workspace_ignores_triple_quotes_in_comments() {
    for content in [
        "# see \"\"\"docs\n[workspace]\n",
        "# see '''docs\n[workspace]\n",
        "[package]\nname = \"x\" # \"\"\"\n[workspace]\n",
        "[package]\na = 1 # '''\n[workspace]\n",
        "[package]\nname = 'x' # \"\"\" and ''' and \"\"\"\n[workspace]\n",
    ] {
        assert!(content_declares_workspace(content), "should detect workspace in: {content:?}");
    }
}

/// Inside a single-line string `#` is not a comment and `"""` is not an opener.
#[test]
fn content_declares_workspace_tracks_single_line_strings() {
    for content in [
        "[package]\ndescription = \"a # b\"\n[workspace]\n",
        "[package]\ndescription = \"say \\\"\\\"\\\" twice\"\n[workspace]\n",
        "[package]\ndescription = \"it's\" # it's '''\n[workspace]\n",
    ] {
        assert!(content_declares_workspace(content), "should detect workspace in: {content:?}");
    }
    let content = "[package]\na = [\"#\", \"\"\"\n[workspace]\n\"\"\"]\n";
    assert!(!content_declares_workspace(content), "{content:?}");
}

#[test]
fn content_declares_workspace_tracks_multiline_string_state_across_lines() {
    for content in [
        "[package]\na = \"\"\"x\"\"\" # done\n[workspace]\n",
        "[package]\na = \"\"\"\nx\n\"\"\" # '''\n[workspace]\n",
    ] {
        assert!(content_declares_workspace(content), "should detect workspace in: {content:?}");
    }
    for content in [
        "[package]\na = \"\"\"\nx \\\"\"\"\n[workspace]\n\"\"\"\n",
        "[package]\na = [\"\"\"x\"\"\", \"\"\"\n[workspace]\n\"\"\"]\n",
    ] {
        assert!(
            !content_declares_workspace(content),
            "should not detect workspace in: {content:?}"
        );
    }
}

#[test]
fn content_declares_workspace_detects_bare_workspace() {
    let content = "[workspace]\nmembers = [\"crates/*\"]\n";
    assert!(content_declares_workspace(content));
}

/// Missing this made the walk climb past the real root into attacker-plantable
/// ancestors.
#[test]
fn content_declares_workspace_accepts_trailing_comment() {
    for content in [
        "[workspace] # the workspace root\nmembers = []\n",
        "[workspace]# no space before the comment\n",
        "[workspace.package]   # shared metadata\nversion = \"1.0.0\"\n",
        "  [workspace]\t# indented header with a tab-separated comment\n",
    ] {
        assert!(content_declares_workspace(content), "should detect workspace in: {content:?}");
    }
}

#[test]
fn content_declares_workspace_accepts_quoted_key() {
    for content in [
        "[\"workspace\"]\nmembers = []\n",
        "[ \"workspace\" ]\nmembers = []\n",
        "['workspace']\nmembers = []\n",
        "[ 'workspace' . package ] # shared\nversion = \"1.0.0\"\n",
        "[\"workspace\".package]\nversion = \"1.0.0\"\n",
    ] {
        assert!(content_declares_workspace(content), "should detect workspace in: {content:?}");
    }
}

#[test]
fn content_declares_workspace_rejects_non_headers() {
    for content in [
        "# [workspace]\n[package]\nname = \"x\"\n",
        "[package]\nname = \"x\"\ndesc = \"\"\"\n[workspace]\n\"\"\"\n",
        "[package]\nname = 'x'\ndoc = '''\n[workspace]\n'''\n",
        "[workspaces]\nmembers = []\n",
        "[[workspace]]\n",
        "[\"workspace-ish\"]\n",
        "[workspace\nmembers = []\n",
        // A row of a multi-line array that reads like a header.
        "[package]\nx = [\n  [\"workspace\"]\n]\n",
    ] {
        assert!(
            !content_declares_workspace(content),
            "should NOT detect workspace in: {content:?}"
        );
    }
}

/// Cargo accepts the workspace table as an inline or dotted root-table key.
#[test]
fn content_declares_workspace_accepts_root_table_keys() {
    for content in [
        "workspace = { members = [\"crates/*\"] }\n",
        "workspace.members = [\"crates/*\"]\nworkspace.resolver = \"2\"\n",
        "# leading comment\n\nworkspace . resolver = \"2\"\n[package]\nname = \"x\"\n",
        "\"workspace\".members = []\n",
        "'workspace' = { resolver = \"2\" }\n",
        "matrix = [\n  [1, 2],\n]\nworkspace.members = []\n",
        "matrix = [\n  [1, 2]\n]\nworkspace.members = []\n",
        "package.metadata.matrix = [\n  [1, 2],\n  [3, 4]\n]\nworkspace = { members = [] }\n",
        "names = [\n  \"]\", # ]]\n  ['[']\n]\nworkspace.members = []\n",
    ] {
        assert!(content_declares_workspace(content), "should detect workspace in: {content:?}");
    }
}

#[test]
fn content_declares_workspace_rejects_workspace_keys_inside_other_tables() {
    for content in [
        "[package]\nname = \"x\"\nworkspace.members = []\n",
        "[dependencies]\nworkspace.path = \"../workspace\"\n",
        "[package]\nworkspace = { members = [] }\n",
        "[[bin]]\nname = \"x\"\nworkspace.members = []\n",
        "workspace = \"../root\"\n",
        "workspaces.members = []\nworkspace-x = { a = 1 }\n",
        "doc = \"\"\"\nworkspace.members = []\n\"\"\"\n",
    ] {
        assert!(
            !content_declares_workspace(content),
            "should NOT detect workspace in: {content:?}"
        );
    }
}

#[test]
fn find_root_selects_inline_declared_workspace_over_ancestor() {
    for root_manifest in [
        "workspace = { members = [\"crates/foo\"] }\n",
        "workspace.members = [\"crates/foo\"]\nworkspace.resolver = \"2\"\n",
    ] {
        let tmp = tempfile::tempdir().expect("tempdir");
        let ancestor = fs::canonicalize(tmp.path()).expect("canonicalize tempdir");
        fs::write(ancestor.join("Cargo.toml"), "[workspace]\nmembers = [\"real\"]\n")
            .expect("write ancestor workspace");

        let real = ancestor.join("real");
        let member = real.join("crates").join("foo");
        fs::create_dir_all(&member).expect("create member dir");
        fs::write(real.join("Cargo.toml"), root_manifest).expect("write inline workspace");
        fs::write(member.join("Cargo.toml"), "[package]\nname = \"foo\"\nversion = \"0.1.0\"\n")
            .expect("write member");

        let lenient = find_workspace_root(&member).expect("lenient walk");
        assert_eq!(lenient, real, "lenient walk climbed past {root_manifest:?}");
        let strict = find_workspace_root_strict(&member).expect("strict walk");
        assert_eq!(strict, real, "strict walk climbed past {root_manifest:?}");
    }
}
