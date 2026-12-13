//! Command specs and command identifiers.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use serde::{Deserialize, Serialize};

use super::strategy::{substitute, MatrixCell, MatrixRefError, Strategy};
use crate::serde_defaults;

/// Command definition: either a single exec or a composite of multiple commands.
///
/// Custom `Deserialize` picks the variant from `program` or `commands` first,
/// so a typo like `progam` reports the Exec error, not "missing field `commands`".
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum CommandSpec {
    Exec(ExecCommandSpec),
    Composite(CompositeCommandSpec),
    /// A `clone = "<source>"` declaration: a load-time placeholder the loader
    /// materializes, so only loader-bypassing deserialization meets it.
    Clone(CloneCommandSpec),
}

impl<'de> Deserialize<'de> for CommandSpec {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::de::Deserializer<'de>,
    {
        use serde::de::{Error, IntoDeserializer};
        let value = toml::Value::deserialize(deserializer)?;
        let table =
            value.as_table().ok_or_else(|| D::Error::custom("command spec must be a table"))?;
        let has_program = table.contains_key("program");
        let has_commands = table.contains_key("commands");
        // `clone` excludes `program`/`commands` (they come from the source) with a
        // named error; `args` beside it appends.
        if table.contains_key("clone") {
            for key in ["program", "commands"] {
                if table.contains_key(key) {
                    return Err(D::Error::custom(format!(
                        "command spec sets both `clone` and `{key}`; a clone copies the \
                         source's `{key}` — add extras via [extend.<name>]"
                    )));
                }
            }
            return CloneCommandSpec::deserialize(value.into_deserializer())
                .map(CommandSpec::Clone)
                .map_err(D::Error::custom);
        }
        if has_program && has_commands {
            return Err(D::Error::custom(
                "command spec has both `program` (Exec) and `commands` (Composite); pick one",
            ));
        }
        // With no discriminating key (a typo), still pick the likelier variant so
        // the error names the typo.
        const COMPOSITE_KEYS: &[&str] = &["commands", "parallel", "fail_fast"];
        let composite_score = COMPOSITE_KEYS.iter().filter(|k| table.contains_key(**k)).count();
        let pick_composite = has_commands || (!has_program && composite_score > 0);
        if pick_composite {
            CompositeCommandSpec::deserialize(value.into_deserializer())
                .map(CommandSpec::Composite)
                .map_err(D::Error::custom)
        } else {
            ExecCommandSpec::deserialize(value.into_deserializer())
                .map(CommandSpec::Exec)
                .map_err(D::Error::custom)
        }
    }
}

/// Metadata accessors shared by every [`CommandSpec`] variant.
pub trait CommandMeta {
    fn help(&self) -> Option<&str>;
    fn category(&self) -> Option<&str>;
    fn aliases(&self) -> &[String];
}
/// Resolve the program every `ops`-re-invoking registration should spawn.
///
/// A bare `"ops"` resolves through `PATH`, where a shim could shadow it, so
/// this prefers [`std::env::current_exe`] and falls back to `"ops"` only when
/// that fails. Pair with [`ExecCommandSpec::display_program`] = `"ops"`.
/// Configs get the same value through `${OPS_BIN}`.
#[must_use]
pub fn current_ops_program() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
        .unwrap_or_else(|| "ops".to_string())
}

impl CommandSpec {
    fn meta(&self) -> &dyn CommandMeta {
        match self {
            Self::Exec(e) => e,
            Self::Composite(c) => c,
            Self::Clone(c) => c,
        }
    }

    /// Return the help text for this command, if any.
    #[must_use]
    pub fn help(&self) -> Option<&str> {
        self.meta().help()
    }

    /// Return the category for this command, if any.
    #[must_use]
    pub fn category(&self) -> Option<&str> {
        self.meta().category()
    }

    /// Return the aliases for this command.
    #[must_use]
    pub fn aliases(&self) -> &[String] {
        self.meta().aliases()
    }

    /// Whether this command asks for raw mode (see [`ExecCommandSpec::raw`]).
    #[must_use]
    pub fn raw(&self) -> bool {
        match self {
            Self::Exec(e) => e.raw,
            Self::Composite(c) => c.raw,
            Self::Clone(c) => c.raw.unwrap_or(false),
        }
    }

    /// Fallback description when no `help` text is set.
    #[must_use]
    pub fn display_cmd_fallback(&self) -> String {
        match self {
            Self::Exec(e) => e.display_cmd().into_owned(),
            Self::Composite(c) => c.commands.join(", "),
            Self::Clone(c) => format!("clone of {}", c.clone_source()),
        }
    }
}

/// Single executable command.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ExecCommandSpec {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    /// Timeout in seconds; None means no timeout.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    /// Short help text shown in `ops --help`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// Alternative names that can be used to invoke this command.
    #[serde(default, alias = "alias", skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// Category for grouping in help output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Run this step alone when its plan runs in parallel.
    ///
    /// A parallel plan is split into ordered stages at every exclusive step;
    /// consecutive non-exclusive steps run concurrently. No effect in a
    /// sequential plan.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exclusive: bool,
    /// Run the invocation in raw mode (inherited stdio, no progress display,
    /// sequential), as if `--raw` was passed. Promotes the whole run that
    /// names the command. No effect under `--dry-run`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub raw: bool,
    /// Display-only program name that overrides `program` in rendered
    /// command lines; spawn still uses `program`.
    ///
    /// `serde(skip)` so a config cannot make the render diverge from what runs.
    #[serde(skip)]
    pub display_program: Option<String>,
    /// Run the command once per matrix cell; see [`crate::config::Strategy`].
    /// The matrix is still one step: [`Self::exclusive`] covers every cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<Strategy>,
    /// Steps of the same parallel plan this step starts after.
    ///
    /// Unlike [`Self::exclusive`] it splits no stage. A name not in the plan
    /// is no constraint. Cycles are load errors; unknown names are rejected by
    /// the runner, which knows the extension and builtin stores.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    /// Command line prepended at spawn time: `<wrap...> <program> <args...>`.
    /// `program` and `args` stay the wrapped command so `clone`, `[extend]` and
    /// `--locked` still apply to them. `${matrix.<key>}` is not substituted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrap: Vec<String>,
}

/// One cell of a matrix command: the cell's values and the command with
/// every `${matrix.<key>}` substituted (and no strategy of its own).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct MatrixCellSpec {
    /// The cell's step id and progress label, `name [key=value, ...]`.
    pub id: String,
    pub cell: MatrixCell,
    pub spec: ExecCommandSpec,
}

impl CommandMeta for ExecCommandSpec {
    fn help(&self) -> Option<&str> {
        self.help.as_deref()
    }
    fn category(&self) -> Option<&str> {
        self.category.as_deref()
    }
    fn aliases(&self) -> &[String] {
        &self.aliases
    }
}

impl ExecCommandSpec {
    /// Build a minimal [`ExecCommandSpec`] from `program` and `args`; the type
    /// is `#[non_exhaustive]`, so downstream crates set other fields after.
    #[must_use]
    pub fn new(
        program: impl Into<String>,
        args: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// Build a spec that re-invokes the running `ops` binary with `subcommand`.
    ///
    /// [`Self::exclusive`] defaults to `true`: an ops subcommand may rewrite the
    /// worktree, so forgetting to opt out costs parallelism, never a lost edit.
    #[must_use]
    pub fn ops_subcommand(subcommand: &str) -> Self {
        let mut spec = Self::new(current_ops_program(), [subcommand]);
        spec.display_program = Some("ops".to_string());
        spec.exclusive = true;
        spec
    }

    /// The `--check` twin of a text fixer: never writes, so not exclusive.
    #[must_use]
    pub fn ops_subcommand_check(subcommand: &str) -> Self {
        let mut spec = Self::ops_subcommand(subcommand);
        spec.args.push("--check".into());
        spec.exclusive = false;
        spec.help = Some(format!("Fail if `{subcommand}` would change a file; never writes"));
        spec
    }

    /// Validate fields that would cause confusing errors at execution time.
    ///
    /// Control characters fail at load with a named field rather than as
    /// `EINVAL` at spawn; a relative `cwd` may not contain `..`.
    ///
    /// # Errors
    ///
    /// If `program` is empty, `timeout_secs` is `Some(0)`, any field
    /// contains control characters, or an `env` key contains `=`.
    pub fn validate(&self, name: &str) -> anyhow::Result<()> {
        anyhow::ensure!(!self.program.is_empty(), "command '{name}': program must not be empty");
        if self.timeout_secs == Some(0) {
            anyhow::bail!("command '{name}': timeout_secs must be greater than 0");
        }
        check_control_chars(name, "program", &self.program)?;
        for (idx, arg) in self.args.iter().enumerate() {
            check_control_chars(name, &format!("args[{idx}]"), arg)?;
        }
        for (idx, part) in self.wrap.iter().enumerate() {
            check_control_chars(name, &format!("wrap[{idx}]"), part)?;
        }
        if self.wrap.first().is_some_and(String::is_empty) {
            anyhow::bail!("command '{name}': wrap[0] must not be empty");
        }
        if let Some(cwd) = &self.cwd {
            let cwd_str = cwd.to_string_lossy();
            check_control_chars(name, "cwd", &cwd_str)?;
            if cwd.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                anyhow::bail!(
                    "command '{name}': cwd must not contain '..' components (got {cwd_str:?})"
                );
            }
        }
        self.validate_env(name)?;
        self.validate_matrix(name)
    }

    /// `${matrix.<key>}` references must resolve in every cell, and a command
    /// without a strategy must not use them; `program` and `env` keys are never
    /// substituted.
    fn validate_matrix(&self, name: &str) -> anyhow::Result<()> {
        let no_match = |_: &str| None::<&str>;
        if let Err(e) = substitute(&self.program, no_match) {
            anyhow::bail!(
                "command '{name}': program contains {e}; ${{matrix.<key>}} is substituted \
                 only in args, env values and cwd"
            );
        }
        for (idx, part) in self.wrap.iter().enumerate() {
            if let Err(e) = substitute(part, no_match) {
                anyhow::bail!(
                    "command '{name}': wrap[{idx}] contains {e}; ${{matrix.<key>}} is \
                     substituted only in args, env values and cwd"
                );
            }
        }
        for key in self.env.keys() {
            if let Err(e) = substitute(key, no_match) {
                anyhow::bail!(
                    "command '{name}': env key {key:?} contains {e}; ${{matrix.<key>}} is \
                     substituted only in args, env values and cwd"
                );
            }
        }
        if self.strategy.is_none() {
            for (field, value) in self.matrix_fields() {
                if let Err(e) = substitute(&value, no_match) {
                    anyhow::bail!(
                        "command '{name}': {field} references {e}, but the command has no \
                         [commands.{name}.strategy] matrix"
                    );
                }
            }
            return Ok(());
        }
        for cell in self.matrix_cells(name)? {
            cell.spec.validate(&cell.id)?;
        }
        Ok(())
    }

    /// The fields `${matrix.<key>}` is substituted into, `env` in sorted key
    /// order so the first reported error is stable.
    fn matrix_fields(&self) -> Vec<(String, Cow<'_, str>)> {
        let mut fields: Vec<(String, Cow<'_, str>)> = self
            .args
            .iter()
            .enumerate()
            .map(|(i, a)| (format!("args[{i}]"), Cow::Borrowed(a.as_str())))
            .collect();
        let mut env: Vec<(&String, &String)> = self.env.iter().collect();
        env.sort_unstable();
        for (key, value) in env {
            fields.push((format!("env[{key}]"), Cow::Borrowed(value.as_str())));
        }
        if let Some(cwd) = &self.cwd {
            fields.push(("cwd".to_string(), cwd.to_string_lossy()));
        }
        fields
    }

    /// Expand a matrix command into one substituted spec per cell (empty
    /// without a strategy).
    ///
    /// # Errors
    ///
    /// If the matrix is malformed (see [`crate::config::Matrix::cells`]),
    /// `max_parallel` is zero, or a reference names a key some cell does not
    /// define — each naming the command.
    pub fn matrix_cells(&self, name: &str) -> anyhow::Result<Vec<MatrixCellSpec>> {
        let Some(strategy) = &self.strategy else {
            return Ok(Vec::new());
        };
        if strategy.max_parallel == Some(0) {
            anyhow::bail!(
                "command '{name}': strategy.max_parallel must be at least 1 (1 runs the \
                 cells one at a time)"
            );
        }
        let cells = strategy
            .matrix
            .cells()
            .with_context(|| format!("command '{name}': strategy.matrix"))?;
        let mut out = Vec::with_capacity(cells.len());
        for cell in cells {
            let fill = |field: &str, value: &str| -> anyhow::Result<String> {
                substitute(value, |k| cell.get(k)).map(Cow::into_owned).map_err(|e| match e {
                    MatrixRefError::Unknown(_) => anyhow::anyhow!(
                        "command '{name}': {field} references {e}, which cell [{}] \
                             does not define",
                        cell.describe()
                    ),
                    MatrixRefError::Unterminated => {
                        anyhow::anyhow!("command '{name}': {field} contains {e}")
                    }
                })
            };
            let mut spec = self.clone();
            spec.strategy = None;
            for (i, arg) in spec.args.iter_mut().enumerate() {
                *arg = fill(&format!("args[{i}]"), arg)?;
            }
            let mut env: Vec<(&String, &mut String)> = spec.env.iter_mut().collect();
            env.sort_unstable_by(|a, b| a.0.cmp(b.0));
            for (key, value) in env {
                *value = fill(&format!("env[{key}]"), value)?;
            }
            if let Some(cwd) = &mut spec.cwd {
                if let Some(raw) = cwd.to_str() {
                    *cwd = PathBuf::from(fill("cwd", raw)?);
                }
            }
            out.push(MatrixCellSpec { id: cell.label(name), cell, spec });
        }
        Ok(out)
    }

    /// Screen the `env` map with the control-character policy.
    ///
    /// An `=` in a key makes a variable the child can never look up. Keys are
    /// visited sorted so the reported error is deterministic.
    fn validate_env(&self, name: &str) -> anyhow::Result<()> {
        let mut keys: Vec<&str> = self.env.keys().map(String::as_str).collect();
        keys.sort_unstable();
        for key in keys {
            check_control_chars(name, &format!("env key {key:?}"), key)?;
            anyhow::ensure!(
                !key.contains('='),
                "command '{name}': env key {key:?} must not contain '='; \
                 the child process could never look such a variable up"
            );
            if let Some(value) = self.env.get(key) {
                check_control_chars(name, &format!("env[{key}]"), value)?;
            }
        }
        Ok(())
    }

    /// The spawned command line: `wrap`, `program`, then `args`, unexpanded.
    /// Its first item is what actually starts, not `program`.
    pub fn argv(&self) -> impl Iterator<Item = &String> {
        self.wrap.iter().chain(std::iter::once(&self.program)).chain(&self.args)
    }

    /// The program the spawn starts: `wrap[0]` when wrapped, else `program`.
    #[must_use]
    pub fn spawn_program(&self) -> &str {
        self.wrap.first().unwrap_or(&self.program)
    }

    /// The configured timeout as a `Duration`.
    pub fn timeout(&self) -> Option<Duration> {
        self.timeout_secs.map(Duration::from_secs)
    }

    /// Format as a display string for CLI step lines (e.g. "cargo build --all-targets").
    ///
    /// Each argument is shell-quoted: this string is what users audit in dry-run
    /// output, so a space-only join could misrepresent the argv. A `wrap`
    /// renders in front because it is what spawns.
    #[must_use]
    pub fn display_cmd(&self) -> Cow<'_, str> {
        let program = self.display_program.as_deref().unwrap_or(&self.program);
        if self.args.is_empty() && self.wrap.is_empty() {
            return shell_quote(program);
        }
        let mut line = String::new();
        if !self.wrap.is_empty() {
            line.push_str(&join_shell_quoted(&self.wrap));
            line.push(' ');
        }
        line.push_str(&shell_quote(program));
        if !self.args.is_empty() {
            line.push(' ');
            line.push_str(&join_shell_quoted(&self.args));
        }
        Cow::Owned(line)
    }

    /// Expand and shell-quote args for display; `None` when empty.
    ///
    /// Strict expansion so a bad variable is a visible diagnostic, not a
    /// literal `${VAR}` in the preview.
    ///
    /// # Errors
    ///
    /// [`ExpandError`](crate::expand::ExpandError) if any argument references an
    /// undefined variable or a value that is not valid Unicode.
    pub fn expanded_args_display(
        &self,
        vars: &crate::expand::Variables,
    ) -> Result<Option<String>, crate::expand::ExpandError> {
        expand_quoted(&self.args, vars)
    }

    /// [`Self::expanded_args_display`] for `wrap`.
    ///
    /// # Errors
    ///
    /// As [`Self::expanded_args_display`].
    pub fn expanded_wrap_display(
        &self,
        vars: &crate::expand::Variables,
    ) -> Result<Option<String>, crate::expand::ExpandError> {
        expand_quoted(&self.wrap, vars)
    }
}

/// Expand `parts` strictly and join them shell-quoted; `None` when empty.
fn expand_quoted(
    parts: &[String],
    vars: &crate::expand::Variables,
) -> Result<Option<String>, crate::expand::ExpandError> {
    if parts.is_empty() {
        return Ok(None);
    }
    let mut expanded = Vec::with_capacity(parts.len());
    for part in parts {
        expanded.push(vars.try_expand(part)?.into_owned());
    }
    Ok(Some(join_shell_quoted(&expanded)))
}

/// Render `value` for display as one unambiguous POSIX shell word.
///
/// The safe set `[A-Za-z0-9_/.:=@%+,-]` passes verbatim; anything else is
/// single-quoted with `'\''` escaping.
pub fn shell_quote(value: &str) -> Cow<'_, str> {
    let safe = !value.is_empty()
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '/' | '.' | ':' | '=' | '@' | '%' | '+' | ',' | '-')
        });
    if safe {
        Cow::Borrowed(value)
    } else {
        let mut out = String::with_capacity(value.len().saturating_add(2));
        out.push('\'');
        for c in value.chars() {
            if c == '\'' {
                out.push_str("'\\''");
            } else {
                out.push(c);
            }
        }
        out.push('\'');
        Cow::Owned(out)
    }
}

/// Reject NUL or any C0 control byte other than horizontal tab.
fn check_control_chars(name: &str, field: &str, value: &str) -> anyhow::Result<()> {
    if let Some((idx, ch)) =
        value.chars().enumerate().find(|(_, c)| u32::from(*c) < 0x20 && *c != '\t')
    {
        anyhow::bail!(
            "command '{name}': {field} contains control character U+{code:04X} at position {idx}",
            code = u32::from(ch),
        );
    }
    Ok(())
}

/// Shell-quote each arg and join with spaces into one pre-sized `String`.
fn join_shell_quoted(parts: &[String]) -> String {
    let cap = parts.iter().map(|p| p.len().saturating_add(1)).sum::<usize>();
    let mut out = String::with_capacity(cap);
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&shell_quote(part));
    }
    out
}

/// Composite command: runs multiple commands (sequential or parallel).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct CompositeCommandSpec {
    pub commands: Vec<String>,
    /// Run this group's steps concurrently.
    ///
    /// A parallel group flattens its subtree into one leaf plan; a sequential
    /// group runs each entry as its own plan. A parallel group containing a
    /// sequential one is rejected at expansion.
    #[serde(default)]
    pub parallel: bool,
    /// When true (default), stop remaining steps on first failure. When false, run all steps.
    ///
    /// Within one parallel plan every group must agree, since the plan is
    /// scheduled as one unit.
    #[serde(default = "serde_defaults::default_true")]
    pub fail_fast: bool,
    /// Short help text shown in `ops --help`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// Alternative names that can be used to invoke this command.
    #[serde(default, alias = "alias", skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// Category for grouping in help output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Run the invocation in raw mode; see [`ExecCommandSpec::raw`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub raw: bool,
}

impl CommandMeta for CompositeCommandSpec {
    fn help(&self) -> Option<&str> {
        self.help.as_deref()
    }
    fn category(&self) -> Option<&str> {
        self.category.as_deref()
    }
    fn aliases(&self) -> &[String] {
        &self.aliases
    }
}

impl CompositeCommandSpec {
    /// Build a sequential, fail-fast composite from a list of command names.
    #[must_use]
    pub fn new(commands: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            commands: commands.into_iter().map(Into::into).collect(),
            parallel: false,
            fail_fast: true,
            help: None,
            aliases: Vec::new(),
            category: None,
            raw: false,
        }
    }
}

/// A `[commands.<name>] clone = "<source>"` declaration, materialized at
/// load time as a copy of the resolved source.
///
/// Fields beside `clone` override the copy, except `args`, which appends
/// (before `--`). Exec-only overrides on a composite source are load errors.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct CloneCommandSpec {
    /// Name of the command to copy: a `[commands]` entry or a stack default.
    pub clone: String,
    /// Extra arguments appended to the source's args, before any `--`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// Short help text shown in `ops --help`; replaces the source's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// Aliases for the clone; never inherited, since a copy would collide
    /// with the source's.
    #[serde(default, alias = "alias", skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// Category for grouping in help output; replaces the source's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Replaces the source's `env` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<HashMap<String, String>>,
    /// Overrides the source's `cwd` when set; TOML has no null to clear it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<PathBuf>,
    /// Overrides the source's `timeout_secs` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
    /// Overrides the source's `exclusive` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclusive: Option<bool>,
    /// Overrides the source's `raw` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<bool>,
    /// Replaces the source's `strategy` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<Strategy>,
    /// Replaces the source's `after` when set; an empty list clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Vec<String>>,
    /// Replaces the source's `wrap` when set; an empty list clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<Vec<String>>,
}

impl CommandMeta for CloneCommandSpec {
    fn help(&self) -> Option<&str> {
        self.help.as_deref()
    }
    fn category(&self) -> Option<&str> {
        self.category.as_deref()
    }
    fn aliases(&self) -> &[String] {
        &self.aliases
    }
}

impl CloneCommandSpec {
    /// Build a bare clone declaration from its source name.
    #[must_use]
    pub fn new(clone: impl Into<String>) -> Self {
        Self {
            clone: clone.into(),
            args: Vec::new(),
            help: None,
            aliases: Vec::new(),
            category: None,
            env: None,
            cwd: None,
            timeout_secs: None,
            exclusive: None,
            raw: None,
            strategy: None,
            after: None,
            wrap: None,
        }
    }

    /// The name this declaration copies.
    #[must_use]
    pub fn clone_source(&self) -> &str {
        &self.clone
    }
}
