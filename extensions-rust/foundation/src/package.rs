//! The package a release ships: the root's, or in a virtual workspace the member with the binary.

use std::path::Path;

use anyhow::Context;
use toml::Value;

use crate::release::get_value;
use crate::{
    ensure_inside, member_manifest, read_inside, read_root_manifest, workspace_members, MANIFEST,
};

/// A package's manifest, with the root's `[workspace]` for the fields it inherits.
#[derive(Debug, Clone)]
pub struct Package {
    /// The manifest's path, relative to the repo root.
    pub path: String,
    pub text: String,
    pub manifest: Value,
}

impl Package {
    /// A `[package]` field, following `key.workspace = true`.
    pub fn field(&self, key: &str) -> Option<&Value> {
        let value = self.manifest.get("package")?.get(key)?;
        if value.get("workspace").and_then(Value::as_bool) == Some(true) {
            return get_value(&self.manifest, &["workspace", "package", key]);
        }
        Some(value)
    }

    pub fn str_field(&self, key: &str) -> Option<&str> {
        self.field(key).and_then(Value::as_str)
    }

    pub fn first_author(&self) -> Option<&str> {
        self.field("authors")?.as_array()?.first()?.as_str()
    }

    /// `publish = false`, or an empty registry list: cargo-dist skips the package.
    fn unpublished(&self) -> bool {
        match self.field("publish") {
            Some(Value::Boolean(false)) => true,
            Some(Value::Array(registries)) => registries.is_empty(),
            _ => false,
        }
    }

    fn dist_setting(&self) -> Option<bool> {
        get_value(&self.manifest, &["package", "metadata", "dist", "dist"]).and_then(Value::as_bool)
    }

    /// Whether dist skips the package until `[package.metadata.dist] dist = true`.
    pub fn needs_opt_in(&self) -> bool {
        !self.released()
    }

    /// Every binary the package builds, declared or where cargo finds it.
    ///
    /// # Errors
    ///
    /// If a source path resolves outside the repo.
    pub fn binaries(&self, root: &Path) -> anyhow::Result<Vec<String>> {
        let package = self.str_field("name").unwrap_or_default();
        let mut names: Vec<String> = declared_binaries(&self.manifest).map(str::to_owned).collect();
        if get_value(&self.manifest, &["package", "autobins"]).and_then(Value::as_bool)
            != Some(false)
        {
            names.extend(discovered_binaries(root, &self.path, package)?);
        }
        Ok(names)
    }

    /// The name of the binary to run as a service: the one target, or the package's namesake.
    ///
    /// # Errors
    ///
    /// If the package has no binary, or several and none carries its name, or a source path resolves
    /// outside the repo.
    pub fn service_binary(&self, root: &Path) -> anyhow::Result<String> {
        let package = self
            .str_field("name")
            .with_context(|| format!("[package] has no name in {}", self.path))?;
        if let [one] = declared_binaries(&self.manifest).collect::<Vec<_>>().as_slice() {
            return Ok((*one).to_owned());
        }
        let names = self.binaries(root)?;
        match names.as_slice() {
            [] => anyhow::bail!(
                "{} builds no binary, and --service needs one: add src/main.rs or a [[bin]]",
                self.path
            ),
            [one] => Ok(one.clone()),
            _ if names.iter().any(|name| name == package) => Ok(package.to_owned()),
            _ => anyhow::bail!(
                "{} has several binaries and none is named {package}, so --service cannot tell \
                 which is the service: {}",
                self.path,
                names.join(", ")
            ),
        }
    }

    /// Cargo's flag for building this package from the root: `--bin` alone misses a member
    /// that `default-members` leaves out.
    pub fn select_flag(&self) -> String {
        if self.path == MANIFEST {
            return String::new();
        }
        self.str_field("name").map_or_else(String::new, |name| format!("--package {name} "))
    }

    fn released(&self) -> bool {
        self.dist_setting().unwrap_or_else(|| !self.unpublished())
    }
}

/// What dist would release from a repo.
#[derive(Debug, Clone)]
pub enum Shipped {
    One(Box<Package>),
    /// No member has a binary.
    Nothing,
    /// Members with no manifest at their path, such as a glob only cargo expands, so any
    /// answer could be wrong.
    Unresolved(Vec<String>),
    /// Members with a binary, none or several of them released.
    Unclear {
        members: Vec<String>,
        released: bool,
    },
}

impl Shipped {
    pub const fn package(&self) -> Option<&Package> {
        match self {
            Self::One(package) => Some(package),
            Self::Nothing | Self::Unresolved(_) | Self::Unclear { .. } => None,
        }
    }
}

fn parse(path: String, text: String) -> anyhow::Result<Package> {
    let manifest = toml::from_str(&text).with_context(|| format!("parsing {path}"))?;
    Ok(Package { path, text, manifest: Value::Table(manifest) })
}

fn declared_binaries(manifest: &Value) -> impl Iterator<Item = &str> {
    let bins = manifest.get("bin").and_then(Value::as_array).into_iter().flatten();
    bins.filter_map(|bin| bin.get("name")?.as_str())
}

/// The targets cargo finds beside the manifest at `path`: `src/main.rs`, named after the package,
/// `src/bin/<name>.rs` and `src/bin/<name>/main.rs`.
fn discovered_binaries(root: &Path, path: &str, package: &str) -> anyhow::Result<Vec<String>> {
    let src = path.strip_suffix(MANIFEST).unwrap_or_default().to_owned() + "src";
    let bin = format!("{src}/bin");
    let canonical_root =
        root.canonicalize().with_context(|| format!("resolving {}", root.display()))?;
    let inside = |rel: &str| ensure_inside(root, &canonical_root, rel);
    let is_file = |rel: &str| Ok::<_, anyhow::Error>(inside(rel)?.is_some_and(|p| p.is_file()));
    inside(&src)?;
    let mut names = Vec::new();
    if is_file(&format!("{src}/main.rs"))? {
        names.push(package.to_owned());
    }
    let Some(Ok(entries)) = inside(&bin)?.map(std::fs::read_dir) else {
        return Ok(names);
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else { continue };
        let rel = format!("{bin}/{name}");
        if let Some(stem) = name.strip_suffix(".rs") {
            if is_file(&rel)? {
                names.push(stem.to_owned());
            }
        } else if inside(&rel)?.is_some_and(|p| p.is_dir()) && is_file(&format!("{rel}/main.rs"))? {
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn has_binary(root: &Path, package: &Package) -> anyhow::Result<bool> {
    Ok(!package.binaries(root)?.is_empty())
}

/// Find the package `root` ships. A root `[package]` is it, unless it sets `dist = false` and
/// dist releases a member.
///
/// # Errors
///
/// If a manifest cannot be read, does not parse, or resolves outside the repo.
pub fn shipped(root: &Path) -> anyhow::Result<Shipped> {
    let top = parse(MANIFEST.to_owned(), read_root_manifest(root)?)?;
    if top.manifest.get("package").is_some() {
        if top.dist_setting() == Some(false) && top.manifest.get("workspace").is_some() {
            match shipped_member(root, &top)? {
                Shipped::One(member) if member.released() => return Ok(Shipped::One(member)),
                several @ (Shipped::Unclear { released: true, .. } | Shipped::Unresolved(_)) => {
                    return Ok(several);
                }
                _ => {}
            }
        }
        return Ok(Shipped::One(Box::new(top)));
    }
    shipped_member(root, &top)
}

fn shipped_member(root: &Path, top: &Package) -> anyhow::Result<Shipped> {
    let mut binaries = Vec::new();
    let mut unresolved = Vec::new();
    for member in workspace_members(root, &top.text, false)? {
        let path = member_manifest(&member);
        let Some(text) = read_inside(root, &path)? else {
            unresolved.push(member);
            continue;
        };
        let mut package = parse(path, text)?;
        if let (Some(table), Some(workspace)) =
            (package.manifest.as_table_mut(), top.manifest.get("workspace"))
        {
            table.insert("workspace".to_owned(), workspace.clone());
        }
        if has_binary(root, &package)? {
            binaries.push(package);
        }
    }
    if !unresolved.is_empty() {
        return Ok(Shipped::Unresolved(unresolved));
    }
    let released: Vec<&Package> = binaries.iter().filter(|p| p.released()).collect();
    let one = match (released.as_slice(), binaries.as_slice()) {
        ([one], _) => Some((*one).clone()),
        ([], [one]) => Some(one.clone()),
        _ => None,
    };
    if let Some(one) = one {
        return Ok(Shipped::One(Box::new(one)));
    }
    if binaries.is_empty() {
        return Ok(Shipped::Nothing);
    }
    Ok(Shipped::Unclear {
        released: !released.is_empty(),
        members: binaries.into_iter().map(|p| p.path).collect(),
    })
}

#[cfg(test)]
mod tests;
