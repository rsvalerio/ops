//! The package a release ships: the root's, or in a virtual workspace the member with the binary.

use std::path::Path;

use anyhow::Context;
use toml::Value;

use crate::release::get_value;
use crate::{member_manifest, workspace_members, MANIFEST};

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
        self.unpublished() && self.dist_setting() != Some(true)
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
            Self::Nothing | Self::Unclear { .. } => None,
        }
    }
}

fn parse(path: String, text: String) -> anyhow::Result<Package> {
    let manifest = toml::from_str(&text).with_context(|| format!("parsing {path}"))?;
    Ok(Package { path, text, manifest: Value::Table(manifest) })
}

fn has_binary(root: &Path, member: &str, manifest: &Value) -> bool {
    let declared = manifest.get("bin").and_then(Value::as_array).is_some_and(|b| !b.is_empty());
    let src = root.join(member).join("src");
    declared || src.join("main.rs").is_file() || src.join("bin").is_dir()
}

/// Find the package `root` ships. A root `[package]` is always it.
///
/// # Errors
///
/// If a manifest cannot be read or does not parse.
pub fn shipped(root: &Path) -> anyhow::Result<Shipped> {
    let path = root.join(MANIFEST);
    let text = std::fs::read_to_string(&path).with_context(|| {
        format!("reading {} (run from the root of a Rust project)", path.display())
    })?;
    let top = parse(MANIFEST.to_owned(), text)?;
    if top.manifest.get("package").is_some() {
        return Ok(Shipped::One(Box::new(top)));
    }
    let mut binaries = Vec::new();
    for member in workspace_members(root, &top.text, false)? {
        let path = member_manifest(&member);
        let text =
            std::fs::read_to_string(root.join(&path)).with_context(|| format!("reading {path}"))?;
        let mut package = parse(path, text)?;
        if let (Some(table), Some(workspace)) =
            (package.manifest.as_table_mut(), top.manifest.get("workspace"))
        {
            table.insert("workspace".to_owned(), workspace.clone());
        }
        if has_binary(root, &member, &package.manifest) {
            binaries.push(package);
        }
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
