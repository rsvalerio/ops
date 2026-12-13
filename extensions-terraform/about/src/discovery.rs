//! Filesystem discovery for the terraform about provider: which `.tf` files

use std::path::{Path, PathBuf};

use crate::hcl_scan::extract_required_version;

/// Well-known `.tf` filenames probed before the directory walk.
const CANDIDATE_FILES: [&str; 4] = ["versions.tf", "main.tf", "terraform.tf", "version.tf"];

/// Scan `.tf` files for `required_version` in a `terraform` block; the first match wins.
pub fn find_required_version(root: &Path) -> Option<String> {
    for candidate in CANDIDATE_FILES {
        let path = root.join(candidate);
        if let Some(content) = ops_about::manifest_io::read_optional_text(&path, root, candidate) {
            if let Some(v) = extract_required_version(&content, candidate) {
                return Some(v);
            }
        }
    }
    for path in fallback_tf_paths(root) {
        let kind = path
            .file_name()
            .map_or_else(|| "<unnamed>.tf".to_string(), |n| n.to_string_lossy().into_owned());
        if let Some(content) = ops_about::manifest_io::read_optional_text(&path, root, &kind) {
            if let Some(v) = extract_required_version(&content, &kind) {
                return Some(v);
            }
        }
    }
    None
}

/// `.tf` files for the fallback walk, sorted so the winner is reproducible across
/// filesystems; files the named-candidate loop already read are skipped.
fn fallback_tf_paths(root: &Path) -> Vec<PathBuf> {
    let Some(entries) = read_dir_logged(root, "workspace root") else {
        return Vec::new();
    };
    let mut tf_paths: Vec<PathBuf> = entries
        .map(|entry| entry.path())
        .filter(|p| has_tf_extension(p))
        .filter(|p| !is_named_candidate(p))
        .collect();
    tf_paths.sort();
    tf_paths
}

/// `read_dir` under the IO policy: missing is silent `None`, other failures (and
/// unreadable entries, which are skipped) warn. `what` names the directory's role.
fn read_dir_logged<'a>(
    dir: &'a Path,
    what: &'static str,
) -> Option<impl Iterator<Item = std::fs::DirEntry> + 'a> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            tracing::warn!(
                dir = ?dir.display(),
                error = %e,
                "failed to enumerate {what}"
            );
            return None;
        }
    };
    Some(entries.filter_map(move |res| match res {
        Ok(entry) => Some(entry),
        Err(e) => {
            tracing::warn!(
                dir = ?dir.display(),
                error = %e,
                "failed to read directory entry in {what}"
            );
            None
        }
    }))
}

/// ASCII-case-insensitive, so `Custom.TF` on case-preserving filesystems is found.
fn has_tf_extension(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("tf"))
}

fn is_named_candidate(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| CANDIDATE_FILES.contains(&n))
}

/// Count `modules/*/` children holding any `.tf` / `.tf.json` file (terraform's own
/// definition; `main.tf` is only a convention). `None` when there are none.
pub fn count_local_modules(root: &Path) -> Option<usize> {
    let modules_dir = root.join("modules");
    let count = read_dir_logged(&modules_dir, "modules directory")?.filter(is_module_dir).count();
    (count > 0).then_some(count)
}

/// Symlinks are followed: vendored-and-linked modules are a normal layout, and only
/// names are listed under the target, so no new capability is granted.
fn is_module_dir(entry: &std::fs::DirEntry) -> bool {
    match std::fs::metadata(entry.path()) {
        Ok(m) if !m.is_dir() => return false,
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return false,
        Err(e) => {
            // An unreadable entry is an IO failure, not evidence it is not a module.
            tracing::warn!(
                entry = ?entry.path().display(),
                error = %e,
                "failed to stat entry under modules/"
            );
            return false;
        }
    }
    contains_terraform_source(&entry.path())
}

fn contains_terraform_source(dir: &Path) -> bool {
    read_dir_logged(dir, "module directory").is_some_and(|mut entries| {
        entries.any(|entry| is_terraform_source_name(&entry.file_name()))
    })
}

fn is_terraform_source_name(name: &std::ffi::OsStr) -> bool {
    let path = Path::new(name);
    if has_tf_extension(path) {
        return true;
    }
    // `Path` exposes only the last extension, so the `.tf` half is read off the stem.
    let is_json =
        path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json"));
    is_json && path.file_stem().is_some_and(|stem| has_tf_extension(Path::new(stem)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_about::test_support::write_file as write;
    use ops_core::test_utils::capture_warn;

    #[test]
    fn find_required_version_fallback_is_deterministic() {
        let dir = tempfile::tempdir().unwrap();
        // Outside the named-candidate list, so the read_dir fallback runs.
        write(
            &dir.path().join("a-providers.tf"),
            "terraform {\n  required_version = \"~> 1.5\"\n}\n",
        );
        write(
            &dir.path().join("z-extras.tf"),
            "terraform {\n  required_version = \">= 99.0\"\n}\n",
        );
        let v = find_required_version(dir.path());
        assert_eq!(
            v,
            Some("~> 1.5".to_string()),
            "alphabetically-first .tf file with a constraint must win"
        );
    }

    #[test]
    fn find_required_version_fallback_matches_uppercase_extension() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("Custom.TF"), "terraform {\n  required_version = \"~> 1.7\"\n}\n");
        let v = find_required_version(dir.path());
        assert_eq!(
            v,
            Some("~> 1.7".to_string()),
            "uppercase .TF extension must be matched case-insensitively"
        );
    }

    #[test]
    fn find_required_version_warns_when_versions_tf_is_a_directory() {
        let dir = tempfile::tempdir().unwrap();
        // A directory fails read_to_string with a non-NotFound error.
        std::fs::create_dir(dir.path().join("versions.tf")).unwrap();

        let mut found = None;
        let logs = capture_warn(|| found = find_required_version(dir.path()));
        assert!(found.is_none(), "no required_version should be returned");
        assert!(
            logs.contains("failed to read manifest") && logs.contains("versions.tf"),
            "warn should name versions.tf and the read failure, got: {logs}"
        );
    }

    #[test]
    fn count_local_modules_warns_when_modules_is_a_file() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("modules"), "not a directory\n");

        let mut count = Some(0);
        let logs = capture_warn(|| count = count_local_modules(dir.path()));
        assert!(count.is_none(), "a failed enumeration reports no modules");
        assert!(
            logs.contains("failed to enumerate modules directory"),
            "warn should name the enumeration failure, got: {logs}"
        );
    }

    #[test]
    fn extract_required_version_control_char_warn_names_the_file() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("versions.tf"),
            "terraform {\n  required_version = \"1.0\u{1b}[2J\u{1b}[31mCOMPROMISED\"\n}\n",
        );

        let logs = capture_warn(|| {
            let found = find_required_version(dir.path());
            assert!(found.is_none(), "the control-char value must be dropped");
        });

        assert!(logs.contains("required_version"), "expected the drop breadcrumb, got: {logs}");
        assert!(
            logs.contains("versions.tf"),
            "the warn must name the offending .tf file, got: {logs}"
        );
    }

    #[test]
    fn extract_required_version_unbalanced_brace_warn_names_the_file() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("weird.tf"), "}\n\"unbalanced from the start\"\n");

        let logs = capture_warn(|| {
            let found = find_required_version(dir.path());
            assert!(found.is_none());
        });

        assert!(
            logs.contains("unbalanced closing brace"),
            "expected the brace breadcrumb, got: {logs}"
        );
        assert!(
            logs.contains("weird.tf"),
            "the warn must name the offending .tf file, got: {logs}"
        );
    }

    #[test]
    fn fallback_tf_paths_skips_named_candidates() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["main.tf", "versions.tf", "terraform.tf", "version.tf"] {
            write(&dir.path().join(name), "");
        }
        write(&dir.path().join("extra.tf"), "");
        let paths = fallback_tf_paths(dir.path());
        assert_eq!(paths, vec![dir.path().join("extra.tf")]);
    }

    #[test]
    fn count_local_modules_missing_dir_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(count_local_modules(dir.path()), None);
    }

    #[test]
    fn count_local_modules_counts_module_dirs() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("modules").join("a").join("main.tf"), "");
        write(&dir.path().join("modules").join("b").join("main.tf"), "");
        std::fs::create_dir_all(dir.path().join("modules").join("empty")).unwrap();
        write(&dir.path().join("modules").join("stray.txt"), "x");
        assert_eq!(count_local_modules(dir.path()), Some(2));
    }

    #[test]
    fn count_local_modules_counts_modules_without_main_tf() {
        let dir = tempfile::tempdir().unwrap();
        let modules = dir.path().join("modules");
        write(&modules.join("network").join("network.tf"), "");
        write(&modules.join("vpc").join("variables.tf"), "");
        write(&modules.join("vpc").join("outputs.tf"), "");
        write(&modules.join("json").join("main.tf.json"), "{}");
        write(&modules.join("shouty").join("MAIN.TF"), "");
        write(&modules.join("docs").join("README.md"), "");
        std::fs::create_dir_all(modules.join("empty")).unwrap();
        assert_eq!(count_local_modules(dir.path()), Some(4));
    }

    #[cfg(unix)]
    #[test]
    fn count_local_modules_follows_symlinked_module_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let modules = dir.path().join("modules");
        write(&modules.join("real").join("main.tf"), "");

        let vendored = dir.path().join("vendored").join("shared");
        write(&vendored.join("main.tf"), "");
        std::os::unix::fs::symlink(&vendored, modules.join("linked")).unwrap();

        let empty = dir.path().join("vendored").join("no-sources");
        std::fs::create_dir_all(&empty).unwrap();
        std::os::unix::fs::symlink(&empty, modules.join("linked-empty")).unwrap();

        std::os::unix::fs::symlink(
            dir.path().join("vendored").join("missing"),
            modules.join("dangling"),
        )
        .unwrap();

        assert_eq!(count_local_modules(dir.path()), Some(2));
    }
}
