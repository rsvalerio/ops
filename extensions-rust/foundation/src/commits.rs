//! The commit checks of `ops init --rust --commits`: the git hooks, the commands that turn them
//! on and run them by hand, and the wrapper around forge's commits.yml. Once written the files
//! are the repo's own, so [`check_commits`] holds them to rules, not to the templates.

use std::io::ErrorKind;
use std::path::Path;

use anyhow::Context;
use indexmap::IndexMap;
use ops_core::config::{atomic_write, mise_ops_pin, OpsVersion};
use ops_core::text::read_capped_to_string;
use toml::Value;

use crate::compare::{self, Drift, Rule};
use crate::release::{self, Workflow, LINT_ALLOW_LOCATION};
use crate::{
    apply_waivers, gates, split_location, template_value, waiver_covers, write_file, Outcome,
    Report, Written, MISE,
};

const OPS_TOML: &str = ".ops.toml";
const HINT: &str = "`ops init --rust --commits` writes it";

/// The commands turning the hooks on and running their checks by hand.
const COMMANDS_TEMPLATE: &str = include_str!("../templates/commits/ops-commands.toml");
const COMMANDS: [&str; 3] = ["hooks", "commits", "secrets"];

const GITLEAKS: &str = "gitleaks";
/// forge's pin, used when mise.toml has none.
const GITLEAKS_VERSION: &str = "8.30.1";
const GITLEAKS_PIN_LOCATION: &str = "mise.toml:tools.gitleaks";
/// The first ops with `ops lint-commits`.
const LINT_COMMITS_SINCE: &str = "0.108.0";

/// The wrapper around forge's commits.yml.
pub const COMMITS_WORKFLOW: Workflow = Workflow {
    path: ".github/workflows/commits.yml",
    template: include_str!("../templates/commits/commits.yml"),
    calls: "rsvalerio/forge/.github/workflows/commits.yml",
    formerly: None,
};

/// Text a script must hold outside its comments.
struct Needs {
    /// The key after the script's path in the drift location.
    key: &'static str,
    text: &'static str,
    otherwise: &'static str,
}

struct Script {
    path: &'static str,
    template: &'static str,
    /// Git runs it itself, and skips it when it is not executable.
    hook: bool,
    needs: &'static [Needs],
}

const FORWARDS: Needs = Needs {
    key: "forward",
    text: "--git-common-dir",
    otherwise: "does not run the hook of the same name in git's own hooks directory, which \
                core.hooksPath turns off",
};

const SCRIPTS: [Script; 4] = [
    Script {
        path: ".githooks/commit-msg",
        template: include_str!("../templates/commits/commit-msg"),
        hook: true,
        needs: &[
            Needs {
                key: "lint-commits",
                text: "lint-commits",
                otherwise: "does not run `ops lint-commits`, so it lets any message through",
            },
            FORWARDS,
        ],
    },
    Script {
        path: ".githooks/pre-commit",
        template: include_str!("../templates/commits/pre-commit"),
        hook: true,
        needs: &[
            Needs {
                key: GITLEAKS,
                text: GITLEAKS,
                otherwise: "does not run gitleaks, so it lets a secret through",
            },
            FORWARDS,
        ],
    },
    Script {
        path: ".githooks/pre-push",
        template: include_str!("../templates/commits/pre-push"),
        hook: true,
        needs: &[FORWARDS],
    },
    Script {
        path: ".githooks/enable",
        template: include_str!("../templates/commits/enable"),
        hook: false,
        needs: &[],
    },
];

/// Whether a waiver key names a location only [`check_commits`] reports.
pub fn is_commits_location(key: &str) -> bool {
    let (file, _) = split_location(key);
    file == COMMITS_WORKFLOW.path
        || SCRIPTS.iter().any(|script| script.path == file)
        || waiver_covers(GITLEAKS_PIN_LOCATION, key)
        || COMMANDS.iter().any(|name| waiver_covers(&format!("{OPS_TOML}:commands.{name}"), key))
}

/// `rel`'s text, or `None` when there is no such file. A symlink on the way is an error.
fn read(root: &Path, rel: &str) -> anyhow::Result<Option<String>> {
    match read_capped_to_string(&root.join(rel)) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {rel}")),
    }
}

/// Write the commit checks into `root`, keeping existing files and commands unless `force`.
///
/// # Errors
///
/// If `.ops.toml` or `mise.toml` does not parse, a target directory is a symlink, or a write
/// fails.
pub fn scaffold_commits(root: &Path, force: bool) -> anyhow::Result<Vec<Written>> {
    // Planned first, so a config the merge cannot handle writes nothing.
    let current = read(root, OPS_TOML)?.unwrap_or_default();
    let lint_allow = release::plan_lint_allow(root, &[COMMITS_WORKFLOW.calls])?;
    let text = lint_allow.as_ref().map_or_else(|| current.clone(), |(doc, _)| doc.to_string());
    let (merged, commands) = gates::merge_commands(&text, force, COMMANDS_TEMPLATE, &COMMANDS)?;
    let gitleaks = plan_gitleaks_pin(root)?;

    let mut written = Vec::new();
    for script in &SCRIPTS {
        let outcome = write_file(root, script.path, script.template, force)?;
        if outcome != Outcome::Kept {
            make_executable(&root.join(script.path))
                .with_context(|| format!("making {} executable", script.path))?;
        }
        written.push(Written { target: script.path.to_owned(), outcome });
    }
    let Workflow { path, template, .. } = COMMITS_WORKFLOW;
    written.push(Written {
        target: path.to_owned(),
        outcome: write_file(root, path, template, force)?,
    });
    if let Some(text) = gitleaks {
        atomic_write(&root.join(MISE), text.as_bytes())
            .with_context(|| format!("writing {MISE}"))?;
        written.push(Written { target: GITLEAKS_PIN_LOCATION.to_owned(), outcome: Outcome::Added });
    }
    if merged != current {
        atomic_write(&root.join(OPS_TOML), merged.as_bytes())
            .with_context(|| format!("writing {OPS_TOML}"))?;
    }
    if let Some((_, outcome)) = lint_allow {
        written.push(Written { target: LINT_ALLOW_LOCATION.to_owned(), outcome });
    }
    written.extend(commands);
    Ok(written)
}

#[cfg(unix)]
fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    meta.permissions().mode() & 0o100 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &std::fs::Metadata) -> bool {
    true
}

/// Whether `[tools]` pins gitleaks, under its name or a backend's such as `aqua:gitleaks/gitleaks`.
fn pins_gitleaks(mise: &Value) -> bool {
    mise.get("tools").and_then(Value::as_table).is_some_and(|tools| {
        tools.keys().any(|key| key.rsplit([':', '/']).next() == Some(GITLEAKS))
    })
}

/// `mise.toml` with a gitleaks pin added, or `None` when it has one or there is no such file.
fn plan_gitleaks_pin(root: &Path) -> anyhow::Result<Option<String>> {
    let Some(text) = read(root, MISE)? else {
        return Ok(None);
    };
    let parsing = || format!("parsing {MISE}");
    if pins_gitleaks(&Value::Table(toml::from_str(&text).with_context(parsing)?)) {
        return Ok(None);
    }
    let mut doc: toml_edit::DocumentMut = text.parse().with_context(parsing)?;
    doc.entry("tools")
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .with_context(|| format!("[tools] is not a table in {MISE}"))?
        .insert(GITLEAKS, toml_edit::value(GITLEAKS_VERSION));
    Ok(Some(doc.to_string()))
}

/// Check the hooks, the commands, the wrapper and the pins they need.
///
/// # Errors
///
/// If a file exists but cannot be read, or is reached through a symlink.
pub fn check_commits(root: &Path, waivers: &IndexMap<String, String>) -> anyhow::Result<Report> {
    let mut drift = Vec::new();
    for script in &SCRIPTS {
        check_script(root, script, &mut drift)?;
    }
    check_wrapper(root, &mut drift)?;
    check_commands(root, &mut drift)?;
    check_pins(root, &mut drift)?;
    Ok(apply_waivers(drift, waivers, is_commits_location))
}

/// Whether `text` holds `needle` on a line, before any `#`.
fn holds(text: &str, needle: &str) -> bool {
    text.lines().any(|line| line.split('#').next().is_some_and(|code| code.contains(needle)))
}

fn check_script(root: &Path, script: &Script, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let Some(text) = read(root, script.path)? else {
        out.push(Drift::new(script.path, format!("missing; {HINT}")));
        return Ok(());
    };
    let meta = std::fs::symlink_metadata(root.join(script.path))
        .with_context(|| format!("inspecting {}", script.path))?;
    if script.hook && !is_executable(&meta) {
        out.push(Drift::new(
            script.path,
            format!("is not executable, so git skips it; run `chmod +x {}`", script.path),
        ));
    }
    for needs in script.needs.iter().filter(|needs| !holds(&text, needs.text)) {
        out.push(Drift::new(format!("{}:{}", script.path, needs.key), needs.otherwise));
    }
    Ok(())
}

fn check_wrapper(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let Workflow { path, calls, .. } = COMMITS_WORKFLOW;
    let Some(text) = read(root, path)? else {
        out.push(Drift::new(path, format!("missing; {HINT}")));
        return Ok(());
    };
    if !release::calls_workflow(&text, calls) {
        out.push(Drift::new(
            path,
            format!(
                "does not call forge's {calls}; `ops init --rust --commits --force` rewrites it"
            ),
        ));
    } else if !holds(&text, "edited") {
        out.push(Drift::new(
            format!("{path}:edited"),
            "the pull_request types lack `edited`, so a title changed after the check is never \
             checked",
        ));
    }
    Ok(())
}

fn check_commands(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let template = template_value(COMMANDS_TEMPLATE)?;
    // The foundation check reports a `.ops.toml` that does not parse.
    let Ok(actual) =
        toml::from_str::<toml::Table>(&read(root, OPS_TOML)?.unwrap_or_default()).map(Value::Table)
    else {
        return Ok(());
    };
    for name in COMMANDS {
        let location = format!("{OPS_TOML}:commands.{name}");
        let command = |config: &Value| config.get("commands")?.get(name).cloned();
        let spec = command(&template)
            .with_context(|| format!("template has no [commands.{name}] block"))?;
        match command(&actual) {
            None => {
                out.push(Drift::new(location, format!("missing [commands.{name}]; {HINT}")));
            }
            Some(have) => {
                compare::compare(&gates::compared(&spec), Some(&have), &location, Rule::Exact, out);
            }
        }
    }
    Ok(())
}

/// The hooks and the wrapper run the ops and gitleaks mise.toml pins.
fn check_pins(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    // The foundation check reports a missing or unreadable ops pin.
    let since: OpsVersion = LINT_COMMITS_SINCE.parse()?;
    if let Some(pin) = mise_ops_pin(root).ok().flatten().filter(|pin| pin.version < since) {
        out.push(Drift::new(
            ".githooks/commit-msg:ops",
            format!(
                "runs `ops lint-commits`, which needs ops {since}, but {} pins {}; raise the pin",
                pin.file, pin.version
            ),
        ));
    }
    let pinned = read(root, MISE)?
        .and_then(|text| toml::from_str::<toml::Table>(&text).ok())
        .is_some_and(|mise| pins_gitleaks(&Value::Table(mise)));
    if !pinned {
        out.push(Drift::new(
            GITLEAKS_PIN_LOCATION,
            format!("missing, so the pre-commit hook has no gitleaks to run; {HINT}"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
