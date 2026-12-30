//! The workspace's manifests, read without cargo: which files a new version goes into, and
//! whether the crates share one version that ops can set.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use anyhow::Context as _;
use globset::GlobBuilder;
use semver::{Op, Version, VersionReq};
use toml::{Table, Value};

use crate::error::BumpError;
use crate::files;

const MANIFEST: &str = "Cargo.toml";
const DEPENDENCY_TABLES: [&str; 5] = [
    "dependencies",
    "dev-dependencies",
    "dev_dependencies",
    "build-dependencies",
    "build_dependencies",
];

/// The manifests and the lockfile a bump writes, relative to `root`.
///
/// # Errors
///
/// A manifest cannot be read, or the workspace has a shape a bump does not handle.
pub fn files_to_write(root: &Path) -> Result<BTreeSet<PathBuf>, BumpError> {
    let Some(top) = read_manifest(root, Path::new(""))? else {
        return Err(BumpError::refused("no Cargo.toml at the root of the repository"));
    };
    let members = members(root, &top)?;
    let mut written = BTreeSet::new();
    let mut versions: Vec<(PathBuf, Version)> = Vec::new();

    let shared = top
        .get("workspace")
        .and_then(|workspace| workspace.get("package")?.get("version"))
        .and_then(Value::as_str);
    if shared.is_some() {
        written.insert(PathBuf::from(MANIFEST));
    }
    for (dir, manifest) in &members {
        let file = dir.join(MANIFEST);
        let version = manifest.get("package").and_then(|package| package.get("version"));
        match (version, shared) {
            (Some(Value::String(version)), _) => {
                versions.push((file.clone(), parse_version(&file, version)?));
                written.insert(file);
            }
            // The shared version counts only once a crate inherits it.
            (Some(inherited), Some(shared)) if inherits(inherited) => {
                let top = PathBuf::from(MANIFEST);
                let version = parse_version(&top, shared)?;
                versions.push((top, version));
            }
            _ => {
                return Err(BumpError::refused(format!("{} has no version", file.display())));
            }
        }
    }
    let Some((first_file, first)) = versions.first() else {
        return Err(BumpError::refused("the workspace has no crates"));
    };
    if let Some((file, version)) = versions.iter().find(|(_, version)| version != first) {
        return Err(BumpError::refused(format!(
            "the crates do not share one version: {} has {first} and {} has {version}",
            first_file.display(),
            file.display()
        )));
    }

    let workspace_dependencies = workspace_dependencies(&top)
        .into_iter()
        .flatten()
        .map(|(name, dependency)| (PathBuf::new(), name.as_str(), dependency));
    let own_dependencies = members.iter().flat_map(|(dir, manifest)| {
        dependencies(manifest).map(|(name, dependency)| (dir.clone(), name, dependency))
    });
    for (dir, name, dependency) in workspace_dependencies.chain(own_dependencies) {
        let on_member = path_of(&dir, dependency).is_some_and(|path| members.contains_key(&path));
        let requirement = dependency.get("version").and_then(Value::as_str);
        if let (true, Some(requirement)) = (on_member, requirement) {
            let file = dir.join(MANIFEST);
            check_requirement(&file, name, requirement)?;
            written.insert(file);
        }
    }
    let lockfile = PathBuf::from("Cargo.lock");
    if files::check_path(root, &lockfile)? {
        written.insert(lockfile);
    }
    Ok(written)
}

/// The manifests of the workspace's crates by directory, as cargo finds them: the root package,
/// `members` less `exclude`, and the path dependencies of those inside the workspace.
fn members(root: &Path, top: &Table) -> Result<BTreeMap<PathBuf, Table>, BumpError> {
    let mut found = BTreeMap::new();
    if top.contains_key("package") {
        found.insert(PathBuf::new(), top.clone());
    }
    let Some(workspace) = top.get("workspace") else {
        return Ok(found);
    };
    let globs = strings(workspace, "members");
    let excluded = strings(workspace, "exclude");
    // Cargo compares both lists as plain paths here, so only a literal member beats an exclude.
    let is_excluded = |dir: &Path| {
        let under = |list: &[&str]| {
            list.iter().any(|path| {
                normalize(Path::new(""), Path::new(path)).is_some_and(|path| dir.starts_with(path))
            })
        };
        under(&excluded) && !under(&globs)
    };
    let mut queue = Vec::new();
    for glob in &globs {
        queue.extend(expand(root, glob)?);
    }
    let shared = workspace_dependencies(top);
    let path_dependencies = |dir: &Path, manifest: &Table| -> Vec<PathBuf> {
        dependencies(manifest)
            .filter_map(|(name, dependency)| {
                if inherits(dependency) {
                    path_of(Path::new(""), shared?.get(name)?)
                } else {
                    path_of(dir, dependency)
                }
            })
            .collect()
    };
    queue.extend(path_dependencies(Path::new(""), top));
    while let Some(dir) = queue.pop() {
        if found.contains_key(&dir) || is_excluded(&dir) || dir.as_os_str().is_empty() {
            continue;
        }
        let Some(manifest) = read_manifest(root, &dir)? else {
            return Err(BumpError::refused(format!(
                "the workspace names {}, which has no Cargo.toml",
                dir.display()
            )));
        };
        queue.extend(path_dependencies(&dir, &manifest));
        found.insert(dir, manifest);
    }
    Ok(found)
}

/// The directories a `members` entry names, one path segment at a time.
fn expand(root: &Path, pattern: &str) -> Result<Vec<PathBuf>, BumpError> {
    let unsupported = || {
        BumpError::refused(format!("ops bump does not support the workspace member {pattern:?}"))
    };
    if !pattern.contains(['*', '?', '[']) {
        return normalize(Path::new(""), Path::new(pattern))
            .map(|dir| vec![dir])
            .ok_or_else(unsupported);
    }
    if pattern.starts_with('/') {
        return Err(unsupported());
    }
    let mut dirs = vec![PathBuf::new()];
    let is_file = |dir: &PathBuf| {
        // Asks what a symlink points to, as cargo does, but opens nothing behind it.
        std::fs::metadata(root.join(dir)).is_ok_and(|entry| entry.is_file())
    };
    for segment in pattern.split('/') {
        // Only a directory matches what comes before a slash, a trailing one included.
        dirs.retain(|dir| !is_file(dir));
        if matches!(segment, "" | ".") {
            continue;
        }
        if segment == ".." || segment.contains("**") {
            return Err(unsupported());
        }
        if !segment.contains(['*', '?', '[']) {
            let mut existing = Vec::new();
            for dir in dirs {
                let dir = dir.join(segment);
                if files::metadata(root, &dir)?.is_some() {
                    existing.push(dir);
                }
            }
            dirs = existing;
            continue;
        }
        // Cargo takes braces and backslashes literally, and `globset` does not.
        if segment.contains(['{', '\\']) {
            return Err(unsupported());
        }
        let glob = GlobBuilder::new(segment).build().map_err(|_| unsupported())?.compile_matcher();
        let mut matched = Vec::new();
        for dir in &dirs {
            if !files::metadata(root, dir)?.is_some_and(|meta| meta.is_dir()) {
                continue;
            }
            let parent = root.join(dir);
            let reading = || format!("reading {}", parent.display());
            for entry in std::fs::read_dir(&parent).with_context(reading)? {
                let name = entry.with_context(reading)?.file_name();
                if glob.is_match(&name) {
                    matched.push(dir.join(name));
                }
            }
        }
        dirs = matched;
    }
    if dirs.is_empty() {
        return Err(BumpError::refused(format!(
            "the workspace member {pattern:?} matches nothing"
        )));
    }
    // Like cargo, a glob passes over files, such as a `.DS_Store`, but they do count as a match. A
    // symlinked directory stays, to be refused.
    dirs.retain(|dir| !is_file(dir));
    Ok(dirs)
}

fn read_manifest(root: &Path, dir: &Path) -> Result<Option<Table>, BumpError> {
    let file = dir.join(MANIFEST);
    let Some(text) = files::read(root, &file)? else {
        return Ok(None);
    };
    text.parse()
        .map(Some)
        .map_err(|err| BumpError::refused(format!("{} does not parse: {err}", file.display())))
}

fn parse_version(file: &Path, version: &str) -> Result<Version, BumpError> {
    Version::parse(version).map_err(|err| {
        BumpError::refused(format!("{} has the version {version:?}: {err}", file.display()))
    })
}

/// Refuse a requirement that a new version cannot simply be written into, at the precision it
/// has: going to 1.0.0, `0.4` becomes `1.0` and `0` becomes `1`.
fn check_requirement(file: &Path, name: &str, requirement: &str) -> Result<(), BumpError> {
    let single = VersionReq::parse(requirement).is_ok_and(|parsed| match &*parsed.comparators {
        [] => true,
        // An exclusive bound would shut out the very version it is set to.
        [only] => !matches!(only.op, Op::Less | Op::Greater),
        _ => false,
    });
    if single {
        return Ok(());
    }
    Err(BumpError::refused(format!(
        "{} requires {name} {requirement:?}, which ops bump cannot move to a new version",
        file.display()
    )))
}

/// Every dependency `manifest` declares for itself, those of its targets included.
fn dependencies(manifest: &Table) -> impl Iterator<Item = (&str, &Value)> {
    let targets = manifest.get("target").and_then(Value::as_table).into_iter().flatten();
    std::iter::once(manifest)
        .chain(targets.filter_map(|(_, target)| target.as_table()))
        .flat_map(|table| DEPENDENCY_TABLES.iter().filter_map(|name| table.get(*name)?.as_table()))
        .flatten()
        .map(|(name, dependency)| (name.as_str(), dependency))
}

fn workspace_dependencies(top: &Table) -> Option<&Table> {
    top.get("workspace")?.get("dependencies")?.as_table()
}

fn inherits(value: &Value) -> bool {
    value.get("workspace").and_then(Value::as_bool) == Some(true)
}

fn strings<'a>(table: &'a Value, key: &str) -> Vec<&'a str> {
    let list = table.get(key).and_then(Value::as_array);
    list.into_iter().flatten().filter_map(Value::as_str).collect()
}

/// The directory a dependency of the crate in `dir` points to, when it is in the workspace.
fn path_of(dir: &Path, dependency: &Value) -> Option<PathBuf> {
    normalize(dir, Path::new(dependency.get("path")?.as_str()?))
}

/// `path` as seen from `dir`, without dots; `None` when it leaves the root.
fn normalize(dir: &Path, path: &Path) -> Option<PathBuf> {
    let mut normal = dir.to_path_buf();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(name) => normal.push(name),
            Component::ParentDir => {
                if !normal.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(normal)
}

#[cfg(test)]
mod tests;
