//! Cargo update extension: runs `cargo update --dry-run` and parses available dependency updates.

// Tests use `unwrap` freely; production code does not.
#![cfg_attr(test, allow(clippy::unwrap_used))]

#[cfg(test)]
mod tests;

use ops_core::output::format_error_tail;
use ops_core::subprocess::{run_cargo, RunError};
use ops_extension::{
    Context, DataField, DataProvider, DataProviderError, DataProviderSchema, ExtensionType,
};
use ops_theme::style::strip_ansi_preserving_raw;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Output;
use std::time::Duration;

/// Extension registry identifier.
pub const NAME: &str = "cargo-update";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str = "Cargo update dry-run: available dependency updates";
/// CLI-facing short name (`update`) used in commands and user-facing output.
pub const SHORTNAME: &str = "update";
/// Registry key of the `cargo_update` data provider.
pub const DATA_PROVIDER_NAME: &str = "cargo_update";

/// The action type for a dependency update entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum UpdateAction {
    /// A dependency moves from one version to another.
    Update,
    /// A dependency moves *down* to a lower version.
    Downgrade,
    /// A dependency appears in the lockfile with no prior version.
    Add,
    /// A dependency leaves the lockfile with no replacement version.
    Remove,
}

/// One parsed dependency change; each variant carries exactly the versions its verb has.
///
/// Deserialization (the about page reads this back from a cache) fails on a missing
/// required version and ignores one foreign to the action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
#[non_exhaustive]
pub enum UpdateEntry {
    /// `Updating <name> <from> -> <to>`.
    Update {
        /// Crate name.
        name: String,
        /// Version being updated from.
        from: String,
        /// Version being updated to.
        to: String,
    },
    /// `Downgrading <name> <from> -> <to>`.
    Downgrade {
        /// Crate name.
        name: String,
        /// Version being downgraded from.
        from: String,
        /// Version being downgraded to.
        to: String,
    },
    /// `Adding <name> <to>` — no prior version exists.
    Add {
        /// Crate name.
        name: String,
        /// Version being added.
        to: String,
    },
    /// `Removing <name> <from>` — no replacement version exists.
    Remove {
        /// Crate name.
        name: String,
        /// Version being removed.
        from: String,
    },
}

impl UpdateEntry {
    /// The lockfile verb this entry was parsed from.
    #[must_use]
    pub const fn action(&self) -> UpdateAction {
        match self {
            Self::Update { .. } => UpdateAction::Update,
            Self::Downgrade { .. } => UpdateAction::Downgrade,
            Self::Add { .. } => UpdateAction::Add,
            Self::Remove { .. } => UpdateAction::Remove,
        }
    }

    /// The crate name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name_and_versions().0
    }

    /// Version moved from; `None` only on [`UpdateEntry::Add`].
    #[must_use]
    pub fn from(&self) -> Option<&str> {
        let (_, from, _) = self.name_and_versions();
        from
    }

    /// Version moved to; `None` only on [`UpdateEntry::Remove`].
    #[must_use]
    pub fn to(&self) -> Option<&str> {
        let (_, _, to) = self.name_and_versions();
        to
    }

    fn name_and_versions(&self) -> (&str, Option<&str>, Option<&str>) {
        match self {
            Self::Update { name, from, to } | Self::Downgrade { name, from, to } => {
                (name, Some(from), Some(to))
            }
            Self::Add { name, to } => (name, None, Some(to)),
            Self::Remove { name, from } => (name, Some(from), None),
        }
    }
}

/// Result of parsing `cargo update --dry-run` output.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[must_use = "CargoUpdateResult carries the parsed update entries and counts — silently dropping it makes the cargo update --dry-run invocation observe nothing"]
#[non_exhaustive]
pub struct CargoUpdateResult {
    /// One entry per parsed action line, in cargo's output order.
    pub entries: Vec<UpdateEntry>,
    /// Number of `Updating` lines in [`CargoUpdateResult::entries`].
    pub update_count: usize,
    /// Number of `Downgrading` lines in [`CargoUpdateResult::entries`].
    /// Defaulted so cached payloads written before this field still deserialize.
    #[serde(default)]
    pub downgrade_count: usize,
    /// Number of `Adding` lines in [`CargoUpdateResult::entries`].
    pub add_count: usize,
    /// Number of `Removing` lines in [`CargoUpdateResult::entries`].
    pub remove_count: usize,
}

/// Default timeout for `cargo update --dry-run`; overridable via
/// `OPS_SUBPROCESS_TIMEOUT_SECS`.
pub const CARGO_UPDATE_TIMEOUT: Duration = Duration::from_mins(2);

/// Stderr lines kept in the error message on a non-zero exit.
/// exits non-zero.
/// Cargo prints its diagnosis (error line, cause chain) at the end of stderr.
const STDERR_TAIL_LINES: usize = 10;

const CARGO_UPDATE_ARGS: &[&str] = &["update", "--dry-run"];

const CARGO_UPDATE_LABEL: &str = "cargo update --dry-run";

/// The invocation as data, so a test can pin it without spawning cargo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CargoUpdateInvocation<'a> {
    args: &'static [&'static str],
    working_dir: &'a Path,
    timeout: Duration,
    label: &'static str,
}

const fn cargo_update_invocation(working_dir: &Path) -> CargoUpdateInvocation<'_> {
    CargoUpdateInvocation {
        args: CARGO_UPDATE_ARGS,
        working_dir,
        timeout: CARGO_UPDATE_TIMEOUT,
        label: CARGO_UPDATE_LABEL,
    }
}

/// Run `cargo update --dry-run` in the given working directory.
///
/// # Errors
///
/// Returns [`RunError::Io`] on spawn failure and [`RunError::Timeout`] past
/// [`CARGO_UPDATE_TIMEOUT`] (or the `OPS_SUBPROCESS_TIMEOUT_SECS` override).
pub fn run_cargo_update_dry_run(working_dir: &Path) -> Result<Output, RunError> {
    let invocation = cargo_update_invocation(working_dir);
    run_cargo(invocation.args, invocation.working_dir, invocation.timeout, invocation.label)
}

fn strip_v_prefix(version: &str) -> &str {
    version.strip_prefix('v').unwrap_or(version)
}

/// Parse the stderr output of `cargo update --dry-run` into structured data.
pub fn parse_update_output(stderr: &[u8]) -> CargoUpdateResult {
    let text = String::from_utf8_lossy(stderr);
    let mut entries = Vec::new();
    let mut counts = ActionCounts::default();

    for line in text.lines() {
        let trimmed = line.trim();

        let clean_cow = strip_ansi_preserving_raw(trimmed);
        let clean = clean_cow.trim();

        if is_noise_line(clean) {
            continue;
        }

        absorb_outcome(parse_action_line(clean), clean, &mut counts, &mut entries);
    }

    CargoUpdateResult {
        entries,
        update_count: counts.update,
        downgrade_count: counts.downgrade,
        add_count: counts.add,
        remove_count: counts.remove,
    }
}

#[derive(Default)]
struct ActionCounts {
    update: usize,
    downgrade: usize,
    add: usize,
    remove: usize,
}

impl ActionCounts {
    /// `saturating_add` cannot saturate: at most one bump per stderr line.
    const fn bump(&mut self, action: UpdateAction) {
        match action {
            UpdateAction::Update => self.update = self.update.saturating_add(1),
            UpdateAction::Downgrade => self.downgrade = self.downgrade.saturating_add(1),
            UpdateAction::Add => self.add = self.add.saturating_add(1),
            UpdateAction::Remove => self.remove = self.remove.saturating_add(1),
        }
    }
}

/// `true` iff `clean` (ANSI-stripped, trimmed) carries no dependency-change information.
fn is_noise_line(clean: &str) -> bool {
    if clean.is_empty()
        || clean.starts_with("Locking")
        || clean.starts_with("Unchanged")
        || clean.starts_with("warning:")
        || clean.starts_with("note:")
    {
        return true;
    }
    // Positional shape test, so a crate named like `indexer` is never treated as noise.
    clean.starts_with("Updating") && is_index_progress_line(clean)
}

/// Fold one line's parse outcome in; rejected or drift-suspect lines warn, never drop silently.
fn absorb_outcome(
    outcome: ActionLineOutcome,
    clean: &str,
    counts: &mut ActionCounts,
    entries: &mut Vec<UpdateEntry>,
) {
    match outcome {
        ActionLineOutcome::Parsed(entry) => {
            counts.bump(entry.action());
            entries.push(entry);
        }
        ActionLineOutcome::Rejected(reason) => {
            tracing::warn!(
                line = ?clean,
                reason,
                "skipping cargo-update line whose parsed fields failed validation"
            );
        }
        // A known verb that failed to parse is likely format drift; warn so it shows by default.
        ActionLineOutcome::NoMatch => {
            if starts_with_known_verb(clean) {
                tracing::warn!(
                    line = ?clean,
                    "skipping cargo-update line that begins with a known verb but did not parse — possible format drift"
                );
            }
        }
    }
}

/// Table-driven dispatch for cargo's lockfile-change verbs.
///
/// Lists every verb cargo's `print_lockfile_updates` emits except `Unchanged` (noise).
const ACTION_PREFIXES: &[(&str, UpdateAction)] = &[
    ("Updating", UpdateAction::Update),
    ("Downgrading", UpdateAction::Downgrade),
    ("Adding", UpdateAction::Add),
    ("Removing", UpdateAction::Remove),
];

/// `true` iff `line` is index-progress noise (`Updating crates.io index`, optionally with a
/// parenthesised alternate-registry suffix).
fn is_index_progress_line(line: &str) -> bool {
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("Updating") {
        return false;
    }
    if tokens.next().is_none() {
        return false;
    }
    // No third token: the 2-token `Updating crates.io` form some cargo releases print.
    let Some(third) = tokens.next() else {
        return true;
    };
    if third != "index" {
        return false;
    }
    // Only an alternate-registry suffix may follow `index`; a real update has `-> vX.Y.Z`.
    tokens.next().is_none_or(|rest| rest.starts_with('('))
}

/// Matches `line` against [`ACTION_PREFIXES`], returning the action and the trimmed rest.
///
/// Requires a whitespace boundary so `Updatingxyz ...` is not a known verb.
fn match_verb(line: &str) -> Option<(UpdateAction, &str)> {
    ACTION_PREFIXES.iter().find_map(|&(prefix, action)| {
        let rest = line.strip_prefix(prefix)?;
        rest.chars().next().is_none_or(char::is_whitespace).then(|| (action, rest.trim()))
    })
}

/// True when `line` starts with a known verb; narrows the drift warn.
fn starts_with_known_verb(line: &str) -> bool {
    if match_verb(line).is_none() {
        return false;
    }
    // Requires a `v<digit>` token so versionless `Updating` progress lines never warn as drift.
    line.split_whitespace().any(is_version_token)
}

/// `true` iff `tok` is `v<digit>...`, the version shape on a real update line.
fn is_version_token(tok: &str) -> bool {
    let mut chars = tok.chars();
    chars.next() == Some('v') && chars.next().is_some_and(|c| c.is_ascii_digit())
}

/// `true` iff `tok` looks like a version (optional `v`, then a digit) with no control chars.
///
/// Looser than [`is_version_token`], which gates the drift warn: bare `1.0.0` is accepted.
fn is_version_shaped(tok: &str) -> bool {
    let version = strip_v_prefix(tok);
    version.starts_with(|c: char| c.is_ascii_digit()) && is_control_free(version)
}

/// `true` iff `tok` carries no control character.
///
/// [`ops_theme::style::strip_ansi_preserving_raw`] keeps truncated escapes, and these values
/// reach an operator's terminal.
fn is_control_free(tok: &str) -> bool {
    !tok.chars().any(char::is_control)
}

/// Outcome of interpreting a single non-noise line.
enum ActionLineOutcome {
    Parsed(UpdateEntry),
    /// Known verb whose fields failed validation; never produces an entry.
    Rejected(&'static str),
    /// Not an action line; the caller decides whether it is format drift.
    NoMatch,
}

/// How a clause of cargo's trailing note ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ClauseEnd {
    Comma,
    Paren,
}

/// Split a clause's last token into its value and terminator.
fn split_clause_end(tok: &str) -> (&str, Option<ClauseEnd>) {
    tok.strip_suffix(')')
        .map(|value| (value, Some(ClauseEnd::Paren)))
        .or_else(|| tok.strip_suffix(',').map(|value| (value, Some(ClauseEnd::Comma))))
        .unwrap_or((tok, None))
}

/// Consume a `requires Rust <msrv>` clause body (the `requires` word already
/// read) and return how it ends, or `None` when it is not that shape.
fn requires_rust_clause<'a>(it: &mut impl Iterator<Item = &'a str>) -> Option<ClauseEnd> {
    if it.next()? != "Rust" {
        return None;
    }
    let (msrv, end) = split_clause_end(it.next()?);
    if is_version_shaped(msrv) {
        end
    } else {
        None
    }
}

/// Consume a `published <age>` clause body; the age is free text, so the clause runs to
/// the closing token.
fn published_clause_closes<'a>(it: &mut impl Iterator<Item = &'a str>) -> bool {
    let mut saw_body = false;
    for tok in it.by_ref() {
        if tok.ends_with(')') {
            return saw_body || tok.len() > 1;
        }
        saw_body = true;
    }
    false
}

/// True when the remaining tokens are empty or one of cargo's trailing lockfile notes:
/// - `(requires Rust <msrv>)`
/// - `(published <age>, minimum age <age>)`
/// - `(available: v<ver>)`, optionally followed by `, requires Rust <msrv>`
///   and then `, published <age>`
fn is_known_annotation<'a>(it: &mut impl Iterator<Item = &'a str>) -> bool {
    let closed = match it.next() {
        None => return true,
        Some("(requires") => requires_rust_clause(it) == Some(ClauseEnd::Paren),
        Some("(published") => published_clause_closes(it),
        Some("(available:") => available_note_closes(it),
        Some(_) => false,
    };
    closed && it.next().is_none()
}

/// Consume the body of an `(available: v<ver>[, requires Rust <msrv>][,
/// published <age>])` note, the opening token already read.
fn available_note_closes<'a>(it: &mut impl Iterator<Item = &'a str>) -> bool {
    let Some(tok) = it.next() else {
        return false;
    };
    let (version, mut end) = split_clause_end(tok);
    if !is_version_shaped(version) {
        return false;
    }
    let mut saw_requires = false;
    loop {
        match end {
            Some(ClauseEnd::Paren) => return true,
            None => return false,
            Some(ClauseEnd::Comma) => match it.next() {
                Some("requires") if !saw_requires => {
                    saw_requires = true;
                    end = requires_rust_clause(it);
                }
                Some("published") => return published_clause_closes(it),
                _ => return false,
            },
        }
    }
}

/// Parse one `Updating`/`Downgrading`/`Adding`/`Removing` line into an entry.
fn parse_action_line(line: &str) -> ActionLineOutcome {
    let Some((action, rest)) = match_verb(line) else {
        return ActionLineOutcome::NoMatch;
    };

    let mut it = rest.split_whitespace();
    let Some(name) = it.next() else {
        return ActionLineOutcome::NoMatch;
    };

    match action {
        UpdateAction::Update => parse_arrow_line(line, name, it, |name, from, to| {
            UpdateEntry::Update { name, from, to }
        }),
        UpdateAction::Downgrade => parse_arrow_line(line, name, it, |name, from, to| {
            UpdateEntry::Downgrade { name, from, to }
        }),
        UpdateAction::Add => {
            parse_single_version_line(line, name, it, |name, to| UpdateEntry::Add { name, to })
        }
        UpdateAction::Remove => parse_single_version_line(line, name, it, |name, from| {
            UpdateEntry::Remove { name, from }
        }),
    }
}

/// Validate the crate name and every version token of an action line.
///
/// Validated, not just occupied: `Adding foo (locked) v0.1.0` must not publish `(locked)`.
fn validate_fields(name: &str, versions: &[&str]) -> Result<(), &'static str> {
    if !is_control_free(name) {
        return Err("crate name carries control characters");
    }
    if !versions.iter().copied().all(is_version_shaped) {
        return Err("version token is not shaped like a version");
    }
    Ok(())
}

/// Parse the `<from> -> <to>` remainder of an `Updating`/`Downgrading` line;
/// `tokens` starts right after the crate name.
fn parse_arrow_line<'a>(
    line: &str,
    name: &str,
    mut tokens: impl Iterator<Item = &'a str>,
    build: fn(String, String, String) -> UpdateEntry,
) -> ActionLineOutcome {
    let (Some(from), Some("->"), Some(to)) = (tokens.next(), tokens.next(), tokens.next()) else {
        return ActionLineOutcome::NoMatch;
    };
    // Cargo's known notes pass silently; other trailing tokens warn as drift rather than
    // being glued onto `to`.
    if !is_known_annotation(&mut tokens) {
        tracing::warn!(line = ?line, "cargo-update `Updating`/`Downgrading` line has unexpected trailing tokens; annotation discarded");
    }
    if let Err(reason) = validate_fields(name, &[from, to]) {
        return ActionLineOutcome::Rejected(reason);
    }
    ActionLineOutcome::Parsed(build(
        name.to_string(),
        strip_v_prefix(from).to_string(),
        strip_v_prefix(to).to_string(),
    ))
}

/// Parse the single-version remainder of an `Adding`/`Removing` line;
/// `tokens` starts right after the crate name.
fn parse_single_version_line<'a>(
    line: &str,
    name: &str,
    mut tokens: impl Iterator<Item = &'a str>,
    build: fn(String, String) -> UpdateEntry,
) -> ActionLineOutcome {
    let Some(version) = tokens.next() else {
        return ActionLineOutcome::NoMatch;
    };
    // Same annotation handling as the arrow shape.
    if !is_known_annotation(&mut tokens) {
        tracing::warn!(
            line = ?line,
            "cargo-update `Adding`/`Removing` line has unexpected trailing tokens; annotation discarded"
        );
    }
    if let Err(reason) = validate_fields(name, &[version]) {
        return ActionLineOutcome::Rejected(reason);
    }
    ActionLineOutcome::Parsed(build(name.to_string(), strip_v_prefix(version).to_string()))
}

/// Datasource extension exposing parsed `cargo update --dry-run` results
/// under the [`DATA_PROVIDER_NAME`] key.
#[non_exhaustive]
pub struct CargoUpdateExtension;

ops_extension::impl_extension! {
    CargoUpdateExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::DATASOURCE,
    stack: Some(ops_core::stack::Stack::Rust),
    data_provider_name: Some(DATA_PROVIDER_NAME),
    register_data_providers: |_self, registry| {
        let _ = registry.register(DATA_PROVIDER_NAME, Box::new(CargoUpdateProvider));
    },
    factory: CARGO_UPDATE_FACTORY = |_, _| {
        Some((NAME, Box::new(CargoUpdateExtension)))
    },
}

/// Converts a subprocess [`RunError`] into a [`DataProviderError`], keeping the
/// error's source chain intact.
fn map_run_error(err: RunError) -> DataProviderError {
    DataProviderError::from(anyhow::Error::new(err).context("cargo update --dry-run failed"))
}

/// Turns a finished `cargo update --dry-run` [`Output`] into the provider's
/// JSON value.
///
/// # Errors
///
/// Returns [`DataProviderError::ComputationFailed`] when `cargo` exited
/// non-zero, and [`DataProviderError::Serialization`] if the parsed result
/// cannot be encoded as JSON.
fn interpret_output(output: &Output) -> Result<serde_json::Value, DataProviderError> {
    // A failed run's stderr is not a dry-run report; parsing it would read as "no updates".
    if !output.status.success() {
        let stderr_tail = format_error_tail(&output.stderr, STDERR_TAIL_LINES);
        // Debug-formatted: cargo stderr carries crate metadata an attacker can shape, and C0
        // bytes must not forge log records or repaint the terminal.
        return Err(DataProviderError::from(anyhow::anyhow!(
            "cargo update --dry-run exited with status {}: {:?}",
            output.status,
            stderr_tail
        )));
    }

    // Cargo prints the dry-run lockfile report on stderr, not stdout.
    let result = parse_update_output(&output.stderr);
    serde_json::to_value(&result).map_err(DataProviderError::from)
}

/// Data provider that runs `cargo update --dry-run` and returns parsed results.
pub struct CargoUpdateProvider;

impl DataProvider for CargoUpdateProvider {
    fn name(&self) -> &'static str {
        DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let output = run_cargo_update_dry_run(ctx.working_directory()).map_err(map_run_error)?;
        interpret_output(&output)
    }

    fn schema(&self) -> DataProviderSchema {
        DataProviderSchema::new(
            "Available dependency updates from cargo update --dry-run",
            vec![
                DataField::new(
                    "entries",
                    "Vec<UpdateEntry>",
                    "List of dependency update/add/remove entries",
                ),
                DataField::new("update_count", "usize", "Number of updates available"),
                DataField::new("downgrade_count", "usize", "Number of downgrades available"),
                DataField::new("add_count", "usize", "Number of new dependencies to add"),
                DataField::new("remove_count", "usize", "Number of dependencies to remove"),
            ],
        )
    }
}
