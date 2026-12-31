//! The house gates a Rust repo declares in `.ops.toml`, each run by `qa`.
//! They are not stack defaults, so the check reports each missing one at its
//! own location, where a waiver can leave it out.

use std::path::Path;

use anyhow::Context;
use toml::Value;

use crate::compare::{self, Drift, Rule};
use crate::{append_block, Outcome, Written};

const OPS_TOML: &str = ".ops.toml";

/// The `.ops.toml` blocks the scaffold writes and the check compares.
pub const GATES_TEMPLATE: &str = include_str!("../templates/ops-gates.toml");

const GATE_COMMANDS: &[&str] =
    &["release-lint", "default-features", "msrv-install", "foundation-release"];

/// Release-config checks, written and required only with `--release` or `--service`.
const RELEASE_COMMANDS: &[&str] = &["foundation-release"];

const RELEASE_FLAG: &str = "--release";
const SERVICE_FLAG: &str = "--service";

/// Which gates a scaffold or check covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// `[cargo] locked` and every gate but the release ones.
    Foundation,
    /// The release gates (`ops init --rust --release --check`).
    Release,
    /// The release gates of a `--service` repo, so a lost service file fails `ops qa`.
    Service,
}

impl Scope {
    const fn release(self) -> bool {
        !matches!(self, Self::Foundation)
    }

    const fn flags(self) -> &'static str {
        match self {
            Self::Foundation => "",
            Self::Release => " --release",
            Self::Service => " --service",
        }
    }
}

/// The keys the check compares; `help` and `category` are the repo's to reword.
const COMPARED_KEYS: &[&str] = &["program", "args"];

const LOCKED_LOCATION: &str = ".ops.toml:cargo.locked";
const EXTEND_LOCATION: &str = ".ops.toml:extend.qa.commands";

/// Whether `location` is one this module reports.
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

/// The template's commands in the half `scope` selects, adjusted for the service scope.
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

fn command_block(name: &str, scope: Scope) -> Option<String> {
    let text = block(GATES_TEMPLATE, &format!("commands.{name}"))?;
    Some(if scope == Scope::Service && RELEASE_COMMANDS.contains(&name) {
        text.replace(&format!("\"{RELEASE_FLAG}\""), &format!("\"{SERVICE_FLAG}\""))
            .replace(&format!("{RELEASE_FLAG} --check"), &format!("{SERVICE_FLAG} --check"))
    } else {
        text.to_owned()
    })
}

fn block(template: &'static str, header: &str) -> Option<&'static str> {
    template.split("\n\n").find(|block| block.lines().any(|line| line == format!("[{header}]")))
}

/// Merge the gates `scope` selects into `.ops.toml` text, keeping set keys unless `force`.
///
/// # Errors
///
/// If `text` or the merged text does not parse, or a needed table holds something else.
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

    Ok((append_blocks(&doc, &blocks)?, written))
}

fn append_blocks(doc: &toml_edit::DocumentMut, blocks: &[String]) -> anyhow::Result<String> {
    let mut out = doc.to_string();
    for b in blocks {
        append_block(&mut out, b.trim_end());
        out.push('\n');
    }
    out.parse::<toml_edit::DocumentMut>()
        .context("the merged .ops.toml would not parse; add the commands by hand")?;
    Ok(out)
}

/// Merge the commands `names` of `template` into `.ops.toml` text, keeping set keys unless
/// `force`. Nothing is added to `[extend.qa]`.
///
/// # Errors
///
/// As [`merge`].
pub fn merge_commands(
    text: &str,
    force: bool,
    template: &'static str,
    names: &[&str],
) -> anyhow::Result<(String, Vec<Written>)> {
    let specs = crate::template_value(template)?;
    let mut doc: toml_edit::DocumentMut = text.parse().context("parsing .ops.toml")?;
    let mut blocks = Vec::new();
    let mut written = Vec::new();
    for name in names {
        let missing = || format!("template has no [commands.{name}] block");
        let gate = Gate {
            name,
            spec: specs
                .get("commands")
                .and_then(|commands| commands.get(name))
                .with_context(missing)?,
            block: block(template, &format!("commands.{name}")).with_context(missing)?.to_owned(),
            widen: None,
        };
        written.push(Written {
            target: format!("{OPS_TOML}:commands.{name}"),
            outcome: merge_command(&mut doc, &gate, force, &mut blocks)?,
        });
    }
    Ok((append_blocks(&doc, &blocks)?, written))
}

/// The keys of a command's `spec` the check compares.
pub fn compared(spec: &Value) -> Value {
    Value::Table(
        COMPARED_KEYS
            .iter()
            .filter_map(|k| Some(((*k).to_owned(), spec.get(k)?.clone())))
            .collect(),
    )
}

fn merge_locked(
    doc: &mut toml_edit::DocumentMut,
    force: bool,
    blocks: &mut Vec<String>,
) -> anyhow::Result<Outcome> {
    let Some(cargo) = doc.get_mut("cargo") else {
        blocks.push(
            block(GATES_TEMPLATE, "cargo")
                .context("gates template has no [cargo] block")?
                .to_owned(),
        );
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

struct Gate<'a> {
    name: &'a str,
    spec: &'a Value,
    block: String,
    /// A release spec whose matching `args` a service scaffold widens, even without `force`.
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
    // The spec is a single program, and a composite's or a clone's keys do not load beside it.
    let converted = ["commands", "clone"].iter().any(|key| table.contains_key(key));
    if converted {
        let names = ["aliases", "alias"].map(|key| (key, table.remove(key)));
        table.clear();
        for (key, item) in names {
            if let Some(item) = item {
                table.insert(key, item);
            }
        }
    }
    let rendered: toml_edit::DocumentMut =
        toml::to_string(spec).context("rendering a gates command")?.parse()?;
    for (key, item) in rendered.iter() {
        table.insert(key, item.clone());
    }
    if converted {
        drop_composite_extend(doc, name);
    }
    Ok(Outcome::Replaced)
}

/// Drop from `[extend.<name>]` what a single program without a strategy does not take, and the
/// entry when nothing is left: neither loads.
fn drop_composite_extend(doc: &mut toml_edit::DocumentMut, name: &str) {
    let Some(extend) = doc.get_mut("extend").and_then(toml_edit::Item::as_table_like_mut) else {
        return;
    };
    let Some(entry) = extend.get_mut(name).and_then(toml_edit::Item::as_table_like_mut) else {
        return;
    };
    entry.remove("commands");
    entry.remove("matrix");
    if entry.is_empty() {
        extend.remove(name);
    }
}

/// Add the missing `names` to `[extend.qa]`; `None` when nothing was missing.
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
            let text = block(GATES_TEMPLATE, "extend.qa")
                .context("gates template has no [extend.qa] block")?;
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

fn release_free_extend(block: &str) -> String {
    let mut text = block.to_owned();
    for name in RELEASE_COMMANDS {
        text = text.replace(&format!(", \"{name}\""), "").replace(&format!("\"{name}\", "), "");
    }
    text
}

/// Merge the gates into `.ops.toml` and write it back if anything changed.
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

/// Report each gate `scope` selects that `.ops.toml` lacks or declares differently.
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
