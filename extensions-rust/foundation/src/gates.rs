//! The release gate a Rust repo declares in `.ops.toml`, run by `qa`, and the `[cargo] locked`
//! switch no repo turns off. The other house gates are Rust stack defaults.

use std::path::Path;

use anyhow::Context;
use toml::Value;

use crate::compare::{self, Drift, Rule};
use crate::{append_block, Outcome, Written};

const OPS_TOML: &str = ".ops.toml";

/// The `.ops.toml` block the scaffold writes and the check compares.
pub const GATES_TEMPLATE: &str = include_str!("../templates/ops-gates.toml");

/// Release-config checks, written and required only with `--release` or `--service`.
const GATE_COMMANDS: &[&str] = &["foundation-release"];

pub const ARGS_LOCATION: &str = ".ops.toml:commands.foundation-release.args";
const RELEASE_FLAG: &str = "--release";

/// What a scaffold or check covers, each including the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The release gates (`ops init --rust --release --check`).
    Release,
    /// The release gates of a `--service` repo, so a lost service file fails `ops qa`.
    Service,
    /// The same for a `--service --container` repo and its image's files.
    Container,
}

impl Scope {
    const ALL: [Self; 3] = [Self::Release, Self::Service, Self::Container];

    /// The flags after `ops init --rust`.
    const fn flags(self) -> &'static [&'static str] {
        match self {
            Self::Release => &[RELEASE_FLAG],
            Self::Service => &["--service"],
            Self::Container => &["--service", "--container"],
        }
    }

    fn narrower(self) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().take_while(move |scope| *scope != self)
    }

    fn wider(self) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().skip_while(move |scope| *scope != self).skip(1)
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
    GATE_COMMANDS.iter().any(|name| {
        [format!("{OPS_TOML}:commands.{name}"), format!("{EXTEND_LOCATION}.{name}")]
            .iter()
            .any(|location| key == location || key.starts_with(&format!("{location}.")))
    })
}

fn template() -> anyhow::Result<Value> {
    crate::template_value(GATES_TEMPLATE)
}

/// The template's commands, checking what `scope` covers.
fn commands(template: &Value, scope: Scope) -> Vec<(&'static str, Value)> {
    GATE_COMMANDS
        .iter()
        .filter_map(|name| {
            let spec = template.get("commands")?.get(name)?;
            Some((*name, for_scope(spec, scope)))
        })
        .collect()
}

fn for_scope(spec: &Value, scope: Scope) -> Value {
    let mut spec = spec.clone();
    if let Some(args) = spec.get_mut("args").and_then(Value::as_array_mut) {
        if let Some(at) = args.iter().position(|a| a.as_str() == Some(RELEASE_FLAG)) {
            let flags = scope.flags().iter().map(|flag| Value::String((*flag).to_owned()));
            args.splice(at..=at, flags);
        }
    }
    if let Some(Value::String(help)) = spec.get_mut("help") {
        *help = help_for_scope(help, scope);
    }
    spec
}

fn help_for_scope(text: &str, scope: Scope) -> String {
    let flags = scope.flags().join(" ");
    text.replace(&format!("{RELEASE_FLAG} --check"), &format!("{flags} --check"))
}

fn command_block(name: &str, scope: Scope) -> Option<String> {
    let text = block(&format!("commands.{name}"))?;
    let args: Vec<String> = scope.flags().iter().map(|flag| format!("\"{flag}\"")).collect();
    let text = text.replace(&format!("\"{RELEASE_FLAG}\""), &args.join(", "));
    Some(help_for_scope(&text, scope))
}

fn block(header: &str) -> Option<&'static str> {
    GATES_TEMPLATE
        .split("\n\n")
        .find(|block| block.lines().any(|line| line == format!("[{header}]")))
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

    let commands = commands(&template, scope);
    for (name, spec) in &commands {
        let gate = Gate {
            name,
            spec,
            block: command_block(name, scope)
                .with_context(|| format!("gates template has no [commands.{name}] block"))?,
            narrower: scope
                .narrower()
                .filter_map(|scope| Some(for_scope(template.get("commands")?.get(name)?, scope)))
                .collect(),
        };
        written.push(Written {
            target: format!("{OPS_TOML}:commands.{name}"),
            outcome: merge_command(&mut doc, &gate, force, &mut blocks)?,
        });
    }
    let names: Vec<&str> = commands.iter().map(|(n, _)| *n).collect();
    if let Some(outcome) = merge_extend(&mut doc, &names)? {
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

struct Gate<'a> {
    name: &'a str,
    spec: &'a Value,
    block: String,
    /// Specs of a narrower scope, whose matching `args` are widened even without `force`.
    narrower: Vec<Value>,
}

fn merge_command(
    doc: &mut toml_edit::DocumentMut,
    gate: &Gate<'_>,
    force: bool,
    blocks: &mut Vec<String>,
) -> anyhow::Result<Outcome> {
    let Gate { name, spec, .. } = *gate;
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
        let args = |v: &Value| -> Option<Vec<String>> {
            let list = v.get("args")?.as_array()?;
            list.iter().map(|a| a.as_str().map(str::to_owned)).collect()
        };
        let have: Option<Vec<String>> = table.get("args").and_then(|item| {
            let list = item.as_array()?;
            list.iter().map(|a| a.as_str().map(str::to_owned)).collect()
        });
        let Some(narrow) = gate.narrower.iter().find(|s| have.is_some() && have == args(s)) else {
            return Ok(Outcome::Kept);
        };
        let rendered: toml_edit::DocumentMut =
            toml::to_string(spec).context("rendering a gates command")?.parse()?;
        if let Some(item) = rendered.get("args") {
            table.insert("args", item.clone());
        }
        // The template's help names the check it runs; a reworded one is the repo's.
        let have_help = table.get("help").and_then(toml_edit::Item::as_str);
        if have_help.is_some() && have_help == narrow.get("help").and_then(Value::as_str) {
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

/// Add the missing `names` to `[extend.qa]`; `None` when nothing was missing.
fn merge_extend(
    doc: &mut toml_edit::DocumentMut,
    names: &[&str],
) -> anyhow::Result<Option<Outcome>> {
    let existing = doc
        .get_mut("extend")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|e| e.get_mut("qa"));
    let Some(qa) = existing else {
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

/// Report a `[cargo] locked` that is set to anything but `true`, in `.ops.toml` or the `.ops.d`
/// fragment that overrides it; unset, ops locks by itself.
///
/// # Errors
///
/// If the file that sets it cannot be read.
pub fn check_locked(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    // A config that does not load is already drift of the pin check.
    let Ok(fields) = ops_core::config::fields_used(root) else {
        return Ok(());
    };
    let Some(used) = fields.iter().find(|used| used.field == "cargo.locked") else {
        return Ok(());
    };
    let Ok(table) = toml::from_str::<toml::Table>(&read(&root.join(&used.file))?) else {
        return Ok(());
    };
    match table.get("cargo").and_then(|c| c.get("locked")) {
        None | Some(Value::Boolean(true)) => {}
        Some(other) => out.push(Drift::new(
            LOCKED_LOCATION,
            format!("expected true or unset, found {other} in {}", used.file),
        )),
    }
    Ok(())
}

/// Set the `[cargo] locked` in effect, in `.ops.toml` or an `.ops.d` fragment, to `true`; `None`
/// when it does not turn locking off.
///
/// # Errors
///
/// If a config file does not parse, or cannot be read or written.
pub fn repair_locked(root: &Path) -> anyhow::Result<Option<Written>> {
    let fields = ops_core::config::fields_used(root)?;
    let Some(used) = fields.into_iter().find(|used| used.field == "cargo.locked") else {
        return Ok(None);
    };
    let path = root.join(&used.file);
    let mut doc: toml_edit::DocumentMut =
        read(&path)?.parse().with_context(|| format!("parsing {}", used.file))?;
    let locked = doc
        .get_mut("cargo")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|cargo| cargo.get_mut("locked"));
    let Some(locked) = locked.filter(|item| item.as_bool() != Some(true)) else {
        return Ok(None);
    };
    *locked = toml_edit::value(true);
    ops_core::config::write_ops_toml(&path, &doc)?;
    let target = format!("{}:cargo.locked", used.file);
    Ok(Some(Written { target, outcome: Outcome::Replaced }))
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
    let flags = scope.flags().join(" ");
    let hint = |what: &str| format!("missing {what}; `ops init --rust {flags}` writes it");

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
    let wider: Vec<_> = scope.wider().map(|scope| commands(&template, scope)).collect();
    for (name, spec) in commands(&template, scope) {
        let location = format!("{OPS_TOML}:commands.{}", compare::key_segment(name));
        match actual.get("commands").and_then(|c| c.get(name)) {
            None => out.push(Drift::new(&location, hint(&format!("[commands.{name}]")))),
            Some(have) => {
                let mut drift = Vec::new();
                compare::compare(&compared(&spec), Some(have), &location, Rule::Exact, &mut drift);
                let checks_more = wider.iter().flatten().any(|(other, spec)| {
                    let mut drift = Vec::new();
                    compare::compare(
                        &compared(spec),
                        Some(have),
                        &location,
                        Rule::Exact,
                        &mut drift,
                    );
                    *other == name && drift.is_empty()
                });
                if !checks_more {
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
