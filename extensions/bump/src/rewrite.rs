//! Putting a new version into TOML text without touching anything else in it.

use std::ops::Range;

use anyhow::Context as _;
use semver::{Op, Version, VersionReq};
use toml_edit::{Document, Item};

/// `requirement` moved to `version` with its operator and precision: going to 0.105.0, `0.104`
/// becomes `0.105` and `=0.104.1` becomes `=0.105.0`. `None` when it is not a single comparator
/// that then accepts `version`.
pub fn move_requirement(requirement: &str, version: &Version) -> Option<String> {
    let parsed = VersionReq::parse(requirement).ok()?;
    match &*parsed.comparators {
        [] => return Some(requirement.to_owned()),
        // An exclusive bound would shut out the very version it is set to.
        [only] if !matches!(only.op, Op::Less | Op::Greater) => {}
        _ => return None,
    }
    let (operator, old) = requirement.split_at(requirement.find(|c: char| c.is_ascii_digit())?);
    let old = old.trim_end().split(['-', '+']).next()?;
    let parts: Vec<String> = old
        .split('.')
        .zip([version.major, version.minor, version.patch])
        .map(|(part, new)| {
            if part.starts_with(|c: char| c.is_ascii_digit()) {
                new.to_string()
            } else {
                part.to_owned()
            }
        })
        .collect();
    let moved = format!("{operator}{}", parts.join("."));
    VersionReq::parse(&moved).ok()?.matches(version).then_some(moved)
}

/// A string in a TOML document, by its keys from the root, and what it becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub keys: Vec<String>,
    pub old: String,
    pub new: String,
}

/// Apply `changes` to `text`.
///
/// # Errors
///
/// `text` does not parse, or a string is not where a change expects it.
pub fn apply(text: &str, changes: &[Change]) -> anyhow::Result<String> {
    let document = Document::parse(text)?;
    let mut spans = Vec::new();
    for change in changes {
        let mut item = Some(document.as_item());
        for key in &change.keys {
            item = item.and_then(|item| item.get(key));
        }
        let place = || change.keys.join(".");
        spans.push((span(item).with_context(place)?, change));
    }
    replace(text, spans)
}

/// Set the version of the packages `names` in the lockfile `text` from `old` to `new`.
///
/// # Errors
///
/// `text` does not parse, or does not hold each package once, as a crate of the workspace, at
/// `old`. A second package of that name would put the version into other entries as well.
pub fn apply_to_lockfile(
    text: &str,
    names: &[&str],
    old: &Version,
    new: &Version,
) -> anyhow::Result<String> {
    let document = Document::parse(text)?;
    let packages = document.get("package").and_then(Item::as_array_of_tables);
    let mut changes = Vec::new();
    for name in names {
        let named: Vec<_> = packages
            .into_iter()
            .flatten()
            .filter(|package| package.get("name").and_then(Item::as_str) == Some(name))
            .collect();
        let [package] = named.as_slice() else {
            anyhow::bail!("it has {} packages named {name}, not one", named.len());
        };
        anyhow::ensure!(!package.contains_key("source"), "{name} is not the workspace's crate");
        let change = Change { keys: Vec::new(), old: old.to_string(), new: new.to_string() };
        changes.push((span(package.get("version")).with_context(|| (*name).to_owned())?, change));
    }
    replace(text, changes.iter().map(|(span, change)| (span.clone(), change)).collect())
}

fn span(item: Option<&Item>) -> anyhow::Result<Range<usize>> {
    item.and_then(Item::as_value).and_then(toml_edit::Value::span).context("there is no value")
}

fn replace(text: &str, mut changes: Vec<(Range<usize>, &Change)>) -> anyhow::Result<String> {
    changes.sort_by_key(|(span, _)| span.start);
    let mut out = String::with_capacity(text.len());
    let mut done = 0_usize;
    for (span, change) in changes {
        let literal = text.get(span.clone()).unwrap_or_default();
        // Keeps the quotes the file uses, and refuses a string with escapes.
        let quote = literal.chars().next().unwrap_or_default();
        anyhow::ensure!(
            literal == format!("{quote}{}{quote}", change.old),
            "found {literal} instead of {:?}",
            change.old
        );
        out.push_str(text.get(done..span.start).context("two changes overlap")?);
        out.push(quote);
        out.push_str(&change.new);
        out.push(quote);
        done = span.end;
    }
    out.push_str(text.get(done..).unwrap_or_default());
    Ok(out)
}

#[cfg(test)]
mod tests;
