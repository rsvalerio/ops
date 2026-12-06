//! The house gates a Rust repo declares in `.ops.toml`: `[cargo] locked`, the
//! `release-lint`, `default-features` and `msrv-install` commands and, with
//! the release config, `foundation-release`, each run by `qa` through an
//! `[extend.qa]` entry.
//!
//! They are not stack defaults: `--locked` refuses a repo without a
//! `Cargo.lock`, `msrv-install` needs a `rust-version`, and the rest cost a
//! clippy pass a repo outside the foundation may not want. `ops init --rust`
//! writes them, and the foundation check reports each one missing at its own
//! location, so a repo leaves one out with a waiver naming just that one.

use std::path::Path;

use anyhow::Context;
use toml::Value;

use crate::compare::{self, Drift, Rule};
use crate::{append_block, Outcome, Written};

const OPS_TOML: &str = ".ops.toml";

/// The `.ops.toml` blocks the scaffold writes and the check compares.
pub const GATES_TEMPLATE: &str = include_str!("../templates/ops-gates.toml");

/// The template's commands, in the order they are written and checked.
const GATE_COMMANDS: &[&str] =
    &["release-lint", "default-features", "msrv-install", "foundation-release"];

/// Commands that check the release config, so only `--release` writes or
/// requires them.
const RELEASE_COMMANDS: &[&str] = &["foundation-release"];

/// The keys of a command the check holds to the template. Its `help` and
/// `category` are the repo's to reword.
const COMPARED_KEYS: &[&str] = &["program", "args"];

const LOCKED_LOCATION: &str = ".ops.toml:cargo.locked";
const EXTEND_LOCATION: &str = ".ops.toml:extend.qa.commands";

/// Whether `location` is one this module reports, for tests that look at
/// the rest of the check.
#[cfg(test)]
pub fn is_gate_location(location: &str) -> bool {
    location == LOCKED_LOCATION
        || location.starts_with(&format!("{EXTEND_LOCATION}."))
        || GATE_COMMANDS.iter().any(|name| {
            let command = format!("{OPS_TOML}:commands.{name}");
            location == command || location.starts_with(&format!("{command}."))
        })
}

/// Whether a waiver key names a gate only the release check requires.
pub fn is_release_location(key: &str) -> bool {
    RELEASE_COMMANDS.iter().any(|name| {
        [format!("{OPS_TOML}:commands.{name}"), format!("{EXTEND_LOCATION}.{name}")]
            .iter()
            .any(|location| key == location || key.starts_with(&format!("{location}.")))
    })
}

fn template() -> anyhow::Result<Value> {
    crate::template_value(GATES_TEMPLATE)
}

/// The template's commands in the half `release` selects: the release-only
/// ones with it, the rest without.
fn commands(template: &Value, release: bool) -> Vec<(&'static str, &Value)> {
    GATE_COMMANDS
        .iter()
        .filter(|name| RELEASE_COMMANDS.contains(name) == release)
        .filter_map(|name| Some((*name, template.get("commands")?.get(name)?)))
        .collect()
}

/// The template's text block whose table header is `header`, comments
/// included. Blocks are separated by a blank line.
fn block(header: &str) -> Option<&'static str> {
    GATES_TEMPLATE
        .split("\n\n")
        .find(|block| block.lines().any(|line| line == format!("[{header}]")))
}

/// Merge the gates in the half `release` selects into the `.ops.toml` text,
/// returning the new text and what was done. Keys the repo already set are
/// kept unless `force`; `[extend.qa] commands` is only ever added to.
///
/// # Errors
///
/// If `text` does not parse, a table the merge needs holds something else,
/// or the merged text would not parse.
pub fn merge(text: &str, force: bool, release: bool) -> anyhow::Result<(String, Vec<Written>)> {
    let template = template()?;
    let mut doc: toml_edit::DocumentMut = text.parse().context("parsing .ops.toml")?;
    let mut blocks: Vec<String> = Vec::new();
    let mut written = Vec::new();

    if !release {
        written.push(Written {
            target: LOCKED_LOCATION.to_owned(),
            outcome: merge_locked(&mut doc, force, &mut blocks)?,
        });
    }
    for (name, spec) in commands(&template, release) {
        written.push(Written {
            target: format!("{OPS_TOML}:commands.{name}"),
            outcome: merge_command(&mut doc, name, spec, force, &mut blocks)?,
        });
    }
    let names: Vec<&str> = commands(&template, release).into_iter().map(|(n, _)| n).collect();
    if let Some(outcome) = merge_extend(&mut doc, &names, release, &mut blocks)? {
        written.push(Written { target: EXTEND_LOCATION.to_owned(), outcome });
    }

    let mut out = doc.to_string();
    for b in blocks {
        append_block(&mut out, &b);
        out.push('\n');
    }
    out.parse::<toml_edit::DocumentMut>()
        .context("merging the house gates into .ops.toml would not parse; add them by hand")?;
    Ok((out, written))
}

fn merge_locked(
    doc: &mut toml_edit::DocumentMut,
    force: bool,
    blocks: &mut Vec<String>,
) -> anyhow::Result<Outcome> {
    let Some(cargo) = doc.get_mut("cargo") else {
        blocks.push(block("cargo").context("gates template has no [cargo] block")?.to_owned());
        return Ok(Outcome::Added);
    };
    let cargo = cargo.as_table_like_mut().context("[cargo] is not a table in .ops.toml")?;
    let present = cargo.contains_key("locked");
    let locked = cargo.get("locked").and_then(toml_edit::Item::as_bool) == Some(true);
    if locked || (present && !force) {
        return Ok(Outcome::Kept);
    }
    cargo.insert("locked", toml_edit::value(true));
    Ok(if present { Outcome::Replaced } else { Outcome::Added })
}

fn merge_command(
    doc: &mut toml_edit::DocumentMut,
    name: &str,
    spec: &Value,
    force: bool,
    blocks: &mut Vec<String>,
) -> anyhow::Result<Outcome> {
    // `as_table_like_mut` first: `Item::get_mut` would insert the key.
    let existing = doc
        .get_mut("commands")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|c| c.get_mut(name));
    let Some(existing) = existing else {
        blocks.push(
            block(&format!("commands.{name}"))
                .with_context(|| format!("gates template has no [commands.{name}] block"))?
                .to_owned(),
        );
        return Ok(Outcome::Added);
    };
    if !force {
        return Ok(Outcome::Kept);
    }
    let table = existing
        .as_table_like_mut()
        .with_context(|| format!("[commands.{name}] is not a table in .ops.toml"))?;
    let rendered: toml_edit::DocumentMut =
        toml::to_string(spec).context("rendering a gates command")?.parse()?;
    for (key, item) in rendered.iter() {
        table.insert(key, item.clone());
    }
    Ok(Outcome::Replaced)
}

/// Add the missing `names` to `[extend.qa] commands`, or append the
/// template's block when there is no `[extend.qa]`. `None` when nothing
/// was missing.
fn merge_extend(
    doc: &mut toml_edit::DocumentMut,
    names: &[&str],
    release: bool,
    blocks: &mut Vec<String>,
) -> anyhow::Result<Option<Outcome>> {
    let existing = doc
        .get_mut("extend")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|e| e.get_mut("qa"));
    let Some(qa) = existing else {
        if release {
            // Only the release half is wanted: write just its names.
            let mut table = toml_edit::Table::new();
            table.insert(
                "commands",
                toml_edit::value(names.iter().copied().collect::<toml_edit::Array>()),
            );
            let extend = doc
                .entry("extend")
                .or_insert_with(|| {
                    let mut t = toml_edit::Table::new();
                    t.set_implicit(true);
                    toml_edit::Item::Table(t)
                })
                .as_table_like_mut()
                .context("[extend] is not a table in .ops.toml")?;
            extend.insert("qa", toml_edit::Item::Table(table));
        } else {
            // The template lists every gate; the release-only ones are
            // added by `--release`.
            let text = block("extend.qa").context("gates template has no [extend.qa] block")?;
            blocks.push(release_free_extend(text));
        }
        return Ok(Some(Outcome::Added));
    };
    let qa = qa.as_table_like_mut().context("[extend.qa] is not a table in .ops.toml")?;
    let list = qa
        .entry("commands")
        .or_insert(toml_edit::value(toml_edit::Array::new()))
        .as_array_mut()
        .context("[extend.qa] commands is not an array in .ops.toml")?;
    let missing: Vec<&str> =
        names.iter().copied().filter(|n| !list.iter().any(|v| v.as_str() == Some(n))).collect();
    if missing.is_empty() {
        return Ok(None);
    }
    for name in missing {
        list.push(name);
    }
    Ok(Some(Outcome::Added))
}

/// The template's `[extend.qa]` block without the release-only commands.
fn release_free_extend(block: &str) -> String {
    let mut text = block.to_owned();
    for name in RELEASE_COMMANDS {
        text = text.replace(&format!(", \"{name}\""), "").replace(&format!("\"{name}\", "), "");
    }
    text
}

/// Read `.ops.toml` (missing is empty), merge the gates in, and write it
/// back when anything changed.
///
/// # Errors
///
/// As [`merge`], or if the file cannot be read or written.
pub fn scaffold(root: &Path, force: bool, release: bool) -> anyhow::Result<Vec<Written>> {
    let path = root.join(OPS_TOML);
    let text = read(&path)?;
    let (merged, written) = merge(&text, force, release)?;
    if merged != text {
        crate::atomic_write(&path, merged.as_bytes()).context("writing .ops.toml")?;
    }
    Ok(written)
}

/// Check that `.ops.toml` can take the merge, before anything is written.
///
/// # Errors
///
/// As [`merge`].
pub fn plan(root: &Path, release: bool) -> anyhow::Result<()> {
    merge(&read(&root.join(OPS_TOML))?, false, release).map(|_| ())
}

fn read(path: &Path) -> anyhow::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// Report each gate in the half `release` selects that `.ops.toml` lacks or
/// declares differently. A `.ops.toml` that does not parse is reported by
/// the config check, so it is skipped here.
///
/// # Errors
///
/// If `.ops.toml` exists but cannot be read.
pub fn check(root: &Path, release: bool, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let template = template()?;
    let Ok(actual) = toml::from_str::<toml::Table>(&read(&root.join(OPS_TOML))?) else {
        return Ok(());
    };
    let actual = Value::Table(actual);
    let hint = |what: &str| {
        format!(
            "missing {what}; `ops init --rust{}` writes it",
            if release { " --release" } else { "" }
        )
    };

    if !release {
        match actual.get("cargo").and_then(|c| c.get("locked")) {
            Some(Value::Boolean(true)) => {}
            Some(other) => {
                out.push(Drift::new(LOCKED_LOCATION, format!("expected true, found {other}")));
            }
            None => out.push(Drift::new(LOCKED_LOCATION, hint("`[cargo] locked = true`"))),
        }
    }
    let qa_commands = |path: &[&str]| -> Vec<String> {
        path.iter()
            .try_fold(&actual, |v, key| v.get(key))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let mut run_by_qa = qa_commands(&["extend", "qa", "commands"]);
    run_by_qa.extend(qa_commands(&["commands", "qa", "commands"]));
    for (name, spec) in commands(&template, release) {
        let location = format!("{OPS_TOML}:commands.{}", compare::key_segment(name));
        match actual.get("commands").and_then(|c| c.get(name)) {
            None => out.push(Drift::new(&location, hint(&format!("[commands.{name}]")))),
            Some(have) => {
                let want: toml::Table = COMPARED_KEYS
                    .iter()
                    .filter_map(|k| Some(((*k).to_owned(), spec.get(k)?.clone())))
                    .collect();
                compare::compare(&Value::Table(want), Some(have), &location, Rule::Exact, out);
            }
        }
        if !run_by_qa.iter().any(|n| n == name) {
            out.push(Drift::new(
                format!("{EXTEND_LOCATION}.{}", compare::key_segment(name)),
                format!("`{name}` is not in [extend.qa] commands, so `ops qa` does not run it"),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
