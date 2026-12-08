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

/// Commands that check the release config, so only `--release` (or
/// `--service`, which implies it) writes or requires them.
const RELEASE_COMMANDS: &[&str] = &["foundation-release"];

/// The `ops init` flag the template's release commands check with, and the
/// one a service repo's check with in its place.
const RELEASE_FLAG: &str = "--release";
const SERVICE_FLAG: &str = "--service";

/// Which gates a scaffold or check covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// `[cargo] locked` and every gate but the release ones.
    Foundation,
    /// The release gates, checking the release config
    /// (`ops init --rust --release --check`).
    Release,
    /// The release gates of a repo scaffolded with `--service`, which check
    /// the service config on top (`ops init --rust --service --check`), so a
    /// lost service file fails `ops qa`.
    Service,
}

impl Scope {
    const fn release(self) -> bool {
        !matches!(self, Self::Foundation)
    }

    /// The flags after `--rust` that write this scope, for hints.
    const fn flags(self) -> &'static str {
        match self {
            Self::Foundation => "",
            Self::Release => " --release",
            Self::Service => " --service",
        }
    }
}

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

/// The template's commands in the half `scope` selects: the release-only
/// ones for a release or service scope, the rest otherwise. A release
/// command's `--release` reads `--service` in the service scope.
fn commands(template: &Value, scope: Scope) -> Vec<(&'static str, Value)> {
    GATE_COMMANDS
        .iter()
        .filter(|name| RELEASE_COMMANDS.contains(name) == scope.release())
        .filter_map(|name| {
            let spec = template.get("commands")?.get(name)?;
            Some((*name, if scope == Scope::Service { for_service(spec) } else { spec.clone() }))
        })
        .collect()
}

/// `spec` with its `--release` argument, and the check its help names, as
/// `--service`.
fn for_service(spec: &Value) -> Value {
    let mut spec = spec.clone();
    if let Some(args) = spec.get_mut("args").and_then(Value::as_array_mut) {
        for arg in args.iter_mut().filter(|a| a.as_str() == Some(RELEASE_FLAG)) {
            *arg = Value::String(SERVICE_FLAG.to_owned());
        }
    }
    if let Some(Value::String(help)) = spec.get_mut("help") {
        *help =
            help.replace(&format!("{RELEASE_FLAG} --check"), &format!("{SERVICE_FLAG} --check"));
    }
    spec
}

/// The template block for command `name`, its `--release` check reading
/// `--service` in the service scope.
fn command_block(name: &str, scope: Scope) -> Option<String> {
    let text = block(&format!("commands.{name}"))?;
    Some(if scope == Scope::Service && RELEASE_COMMANDS.contains(&name) {
        text.replace(&format!("\"{RELEASE_FLAG}\""), &format!("\"{SERVICE_FLAG}\""))
            .replace(&format!("{RELEASE_FLAG} --check"), &format!("{SERVICE_FLAG} --check"))
    } else {
        text.to_owned()
    })
}

/// The template's text block whose table header is `header`, comments
/// included. Blocks are separated by a blank line.
fn block(header: &str) -> Option<&'static str> {
    GATES_TEMPLATE
        .split("\n\n")
        .find(|block| block.lines().any(|line| line == format!("[{header}]")))
}

/// Merge the gates in the half `scope` selects into the `.ops.toml` text,
/// returning the new text and what was done. Keys the repo already set are
/// kept unless `force`, except that the service scope widens a release
/// command still running the template's `--release` check to `--service`;
/// `[extend.qa] commands` is only ever added to.
///
/// # Errors
///
/// If `text` does not parse, a table the merge needs holds something else,
/// or the merged text would not parse.
pub fn merge(text: &str, force: bool, scope: Scope) -> anyhow::Result<(String, Vec<Written>)> {
    let template = template()?;
    let mut doc: toml_edit::DocumentMut = text.parse().context("parsing .ops.toml")?;
    let mut blocks: Vec<String> = Vec::new();
    let mut written = Vec::new();

    if !scope.release() {
        written.push(Written {
            target: LOCKED_LOCATION.to_owned(),
            outcome: merge_locked(&mut doc, force, &mut blocks)?,
        });
    }
    let commands = commands(&template, scope);
    for (name, spec) in &commands {
        let gate = Gate {
            name,
            spec,
            block: command_block(name, scope)
                .with_context(|| format!("gates template has no [commands.{name}] block"))?,
            widen: template
                .get("commands")
                .and_then(|c| c.get(name))
                .filter(|_| scope == Scope::Service),
        };
        written.push(Written {
            target: format!("{OPS_TOML}:commands.{name}"),
            outcome: merge_command(&mut doc, &gate, force, &mut blocks)?,
        });
    }
    let names: Vec<&str> = commands.iter().map(|(n, _)| *n).collect();
    if let Some(outcome) = merge_extend(&mut doc, &names, scope.release(), &mut blocks)? {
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

/// One gate command as the scaffold merges it.
struct Gate<'a> {
    name: &'a str,
    /// The command as the scope wants it.
    spec: &'a Value,
    /// The template text appended when the command is missing.
    block: String,
    /// The release spec a service scaffold upgrades from: a command whose
    /// `args` still equal it gets `spec`'s, `force` or not, because the repo
    /// now has service config for the check to cover.
    widen: Option<&'a Value>,
}

fn merge_command(
    doc: &mut toml_edit::DocumentMut,
    gate: &Gate<'_>,
    force: bool,
    blocks: &mut Vec<String>,
) -> anyhow::Result<Outcome> {
    let Gate { name, spec, widen, .. } = *gate;
    // `as_table_like_mut` first: `Item::get_mut` would insert the key.
    let existing = doc
        .get_mut("commands")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|c| c.get_mut(name));
    let Some(existing) = existing else {
        blocks.push(gate.block.clone());
        return Ok(Outcome::Added);
    };
    let table = existing
        .as_table_like_mut()
        .with_context(|| format!("[commands.{name}] is not a table in .ops.toml"))?;
    if !force {
        let args = |v: Option<&Value>| -> Option<Vec<String>> {
            let list = v?.get("args")?.as_array()?;
            list.iter().map(|a| a.as_str().map(str::to_owned)).collect()
        };
        let have: Option<Vec<String>> = table.get("args").and_then(|item| {
            let list = item.as_array()?;
            list.iter().map(|a| a.as_str().map(str::to_owned)).collect()
        });
        let narrow = widen.is_some() && have.is_some() && have == args(widen);
        if !narrow {
            return Ok(Outcome::Kept);
        }
        let rendered: toml_edit::DocumentMut =
            toml::to_string(spec).context("rendering a gates command")?.parse()?;
        if let Some(item) = rendered.get("args") {
            table.insert("args", item.clone());
        }
        // The template's help names the check it runs; a reworded one is the repo's.
        let help = |v: Option<&Value>| v?.get("help")?.as_str().map(str::to_owned);
        let have_help = table.get("help").and_then(toml_edit::Item::as_str).map(str::to_owned);
        if have_help.is_some() && have_help == help(widen) {
            if let Some(item) = rendered.get("help") {
                table.insert("help", item.clone());
            }
        }
        return Ok(Outcome::Replaced);
    }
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
pub fn scaffold(root: &Path, force: bool, scope: Scope) -> anyhow::Result<Vec<Written>> {
    let path = root.join(OPS_TOML);
    let text = read(&path)?;
    let (merged, written) = merge(&text, force, scope)?;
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
pub fn plan(root: &Path, scope: Scope) -> anyhow::Result<()> {
    merge(&read(&root.join(OPS_TOML))?, false, scope).map(|_| ())
}

fn read(path: &Path) -> anyhow::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// Report each gate in the half `scope` selects that `.ops.toml` lacks or
/// declares differently. The release scope also takes a release command
/// that checks `--service`, a superset of its own check; the service scope
/// requires it. A `.ops.toml` that does not parse is reported by the config
/// check, so it is skipped here.
///
/// # Errors
///
/// If `.ops.toml` exists but cannot be read.
pub fn check(root: &Path, scope: Scope, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let template = template()?;
    let Ok(actual) = toml::from_str::<toml::Table>(&read(&root.join(OPS_TOML))?) else {
        return Ok(());
    };
    let actual = Value::Table(actual);
    let hint = |what: &str| format!("missing {what}; `ops init --rust{}` writes it", scope.flags());

    if !scope.release() {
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
    let compared = |spec: &Value| -> Value {
        Value::Table(
            COMPARED_KEYS
                .iter()
                .filter_map(|k| Some(((*k).to_owned(), spec.get(k)?.clone())))
                .collect(),
        )
    };
    for (name, spec) in commands(&template, scope) {
        let location = format!("{OPS_TOML}:commands.{}", compare::key_segment(name));
        match actual.get("commands").and_then(|c| c.get(name)) {
            None => out.push(Drift::new(&location, hint(&format!("[commands.{name}]")))),
            Some(have) => {
                let mut drift = Vec::new();
                compare::compare(&compared(&spec), Some(have), &location, Rule::Exact, &mut drift);
                let service_ok = scope == Scope::Release && !drift.is_empty() && {
                    let mut service = Vec::new();
                    let want = compared(&for_service(&spec));
                    compare::compare(&want, Some(have), &location, Rule::Exact, &mut service);
                    service.is_empty()
                };
                if !service_ok {
                    out.extend(drift);
                }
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
