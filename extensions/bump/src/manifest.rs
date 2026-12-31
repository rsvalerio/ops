//! The workspace's manifests, read without cargo: which files a new version goes into, and
//! whether the crates share one version that ops can set.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use anyhow::Context as _;
use globset::GlobBuilder;
use semver::Version;
use toml::{Table, Value};

use crate::error::BumpError;
use crate::files;
use crate::rewrite::{self, Change, move_requirement};

const MANIFEST: &str = "Cargo.toml";
const LOCKFILE: &str = "Cargo.lock";
const DEPENDENCY_TABLES: [&str; 5] = [
    "dependencies",
    "dev-dependencies",
    "dev_dependencies",
    "build-dependencies",
    "build_dependencies",
];

/// Where the crates' shared version is written.
#[derive(Debug)]
pub struct Workspace {
    /// The version the crates have now.
    pub version: Version,
    /// The strings to change by manifest, relative to the root.
    places: BTreeMap<PathBuf, Vec<Place>>,
    /// The names of the crates, when there is a lockfile.
    locked: Option<Vec<String>>,
}

/// A version, or a requirement on a crate of the workspace.
#[derive(Debug)]
struct Place {
    keys: Vec<String>,
    old: String,
    is_requirement: bool,
}

impl Workspace {
    /// The manifests and the lockfile a bump writes, relative to the root.
    pub fn files(&self) -> BTreeSet<PathBuf> {
        let lockfile = self.locked.as_ref().map(|_| PathBuf::from(LOCKFILE));
        self.places.keys().cloned().chain(lockfile).collect()
    }

    /// Those files' contents with `version` in them.
    ///
    /// # Errors
    ///
    /// A file cannot be read, or does not take the version.
    pub fn with_version(
        &self,
        root: &Path,
        version: &Version,
    ) -> Result<Vec<(PathBuf, String)>, BumpError> {
        let text_of = |file: &Path| -> Result<String, BumpError> {
            files::read(root, file)?
                .ok_or_else(|| BumpError::refused(format!("{} is gone", file.display())))
        };
        let refused = |file: &Path, err: &anyhow::Error| {
            BumpError::refused(format!("cannot set the version in {}: {err:#}", file.display()))
        };
        let mut edited = Vec::new();
        for (file, places) in &self.places {
            let mut changes = Vec::new();
            for Place { keys, old, is_requirement } in places {
                let new = if *is_requirement {
                    move_requirement(old, version).ok_or_else(|| {
                        BumpError::refused(format!(
                            "{} has the requirement {old:?}, which cannot move to {version}",
                            file.display()
                        ))
                    })?
                } else {
                    version.to_string()
                };
                changes.push(Change { keys: keys.clone(), old: old.clone(), new });
            }
            let text = rewrite::apply(&text_of(file)?, &changes).map_err(|e| refused(file, &e))?;
            edited.push((file.clone(), text));
        }
        if let Some(names) = &self.locked {
            let file = PathBuf::from(LOCKFILE);
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let text = rewrite::apply_to_lockfile(&text_of(&file)?, &names, &self.version, version)
                .map_err(|e| refused(&file, &e))?;
            edited.push((file, text));
        }
        Ok(edited)
    }
}

/// Read the workspace at `root`.
///
/// # Errors
///
/// A manifest cannot be read, or the workspace has a shape a bump does not handle.
pub fn read(root: &Path) -> Result<Workspace, BumpError> {
    let Some(top) = read_manifest(root, Path::new(""))? else {
        return Err(BumpError::refused("no Cargo.toml at the root of the repository"));
    };
    let members = members(root, &top)?;
    let mut places: BTreeMap<PathBuf, Vec<Place>> = BTreeMap::new();
    let mut add = |file: PathBuf, keys: &[&str], old: &str, is_requirement: bool| {
        let keys = keys.iter().map(|key| (*key).to_owned()).collect();
        let place = Place { keys, old: old.to_owned(), is_requirement };
        places.entry(file).or_default().push(place);
    };
    let mut versions: Vec<(PathBuf, Version)> = Vec::new();

    let shared = top
        .get("workspace")
        .and_then(|workspace| workspace.get("package")?.get("version"))
        .and_then(Value::as_str);
    if let Some(shared) = shared {
        add(PathBuf::from(MANIFEST), &["workspace", "package", "version"], shared, false);
    }
    for (dir, manifest) in &members {
        let file = dir.join(MANIFEST);
        let version = manifest.get("package").and_then(|package| package.get("version"));
        match (version, shared) {
            (Some(Value::String(version)), _) => {
                versions.push((file.clone(), parse_version(&file, version)?));
                add(file, &["package", "version"], version, false);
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

    let workspace_dependencies =
        workspace_dependencies(&top).into_iter().flatten().map(|(name, dependency)| {
            (PathBuf::new(), vec!["workspace", "dependencies", name.as_str()], dependency)
        });
    let own_dependencies = members.iter().flat_map(|(dir, manifest)| {
        dependencies(manifest).map(|(keys, dependency)| (dir.clone(), keys, dependency))
    });
    for (dir, mut keys, dependency) in workspace_dependencies.chain(own_dependencies) {
        let on_member = path_of(&dir, dependency).is_some_and(|path| members.contains_key(&path));
        let requirement = dependency.get("version").and_then(Value::as_str);
        if let (true, Some(requirement)) = (on_member, requirement) {
            let file = dir.join(MANIFEST);
            if move_requirement(requirement, first).is_none() {
                return Err(BumpError::refused(format!(
                    "{} requires {} {requirement:?}, which ops bump cannot move to a new version",
                    file.display(),
                    keys.last().unwrap_or(&"a crate")
                )));
            }
            keys.push("version");
            add(file, &keys, requirement, true);
        }
    }
    let names = members
        .values()
        .filter_map(|manifest| manifest.get("package")?.get("name")?.as_str())
        .map(str::to_owned);
    let locked = files::check_path(root, Path::new(LOCKFILE))?.then(|| names.collect());
    Ok(Workspace { version: first.clone(), places, locked })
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
            .filter_map(|(keys, dependency)| {
                if inherits(dependency) {
                    path_of(Path::new(""), shared?.get(*keys.last()?)?)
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

/// Every dependency `manifest` declares for itself, those of its targets included, by its keys.
fn dependencies(manifest: &Table) -> impl Iterator<Item = (Vec<&str>, &Value)> {
    let targets = manifest.get("target").and_then(Value::as_table).into_iter().flatten();
    std::iter::once((Vec::new(), manifest))
        .chain(
            targets.filter_map(|(name, target)| {
                Some((vec!["target", name.as_str()], target.as_table()?))
            }),
        )
        .flat_map(|(keys, table)| {
            DEPENDENCY_TABLES.iter().filter_map(move |name| {
                let keys: Vec<&str> = keys.iter().copied().chain([*name]).collect();
                Some((keys, table.get(*name)?.as_table()?))
            })
        })
        .flat_map(|(keys, table)| {
            table.iter().map(move |(name, dependency)| {
                (keys.iter().copied().chain([name.as_str()]).collect(), dependency)
            })
        })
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
