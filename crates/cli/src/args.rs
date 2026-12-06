//! CLI argument definitions, subcommand enums, and arg preprocessing.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;

pub use clap::{CommandFactory, Parser};
use ops_core::stack::Stack;

#[derive(Parser, Debug)]
#[command(
    name = "ops",
    bin_name = "ops",
    about = "Batteries-included task runner for any stack",
    version,
    next_display_order = None
)]
pub struct Cli {
    /// Preview commands without executing (dry-run mode).
    ///
    /// Prints the resolved command(s) that would be run, including all
    /// arguments and environment variables. Useful for:
    /// - Verifying config changes before running
    /// - Auditing what commands are defined
    /// - Debugging composite command expansion
    // No `short`: `-d` is reserved for subcommand-local flags (e.g.
    // `backlog task create -d`), and a global short would collide with them
    // under clap's duplicate-short debug assert.
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Show full stderr output on failure (overrides `stderr_tail_lines` config).
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Capture raw command output to a file.
    #[arg(long, global = true, value_name = "FILE")]
    pub tap: Option<PathBuf>,

    /// Write a `JUnit` XML report of the run's steps to a file.
    ///
    /// One testcase per plan step; a failed step carries the failure message
    /// and the tail of its output, a step that never ran is skipped. For CI
    /// test-report consumers. Cannot be combined with `--raw`.
    #[arg(long, global = true, value_name = "FILE", conflicts_with = "raw")]
    pub junit: Option<PathBuf>,

    /// Inherit child stdio directly and suppress ops' own output (like make/just).
    ///
    /// The child process writes straight to the terminal — colors, TUIs, and
    /// interactive prompts work natively. ops emits no step line, spinner,
    /// summary, or error box; only the child's output is visible. Exit code is
    /// propagated verbatim.
    ///
    /// Composite commands run sequentially under `--raw` (parallel is ignored).
    /// Cannot be combined with `--tap`. A command's own `raw = true` config
    /// flag forces the same mode without passing `--raw`.
    #[arg(long, global = true, conflicts_with = "tap")]
    pub raw: bool,

    #[command(subcommand)]
    pub subcommand: Option<CoreSubcommand>,
}

/// `ops init` flags.
#[derive(clap::Args, Debug, Clone)]
pub struct InitArgs {
    /// Overwrite existing `.ops.toml` if present (with `--rust`: the
    /// foundation files and the lint table instead).
    #[arg(short, long)]
    pub force: bool,
    /// Include output settings (theme, columns, error detail).
    #[arg(long)]
    pub output: bool,
    /// Include built-in theme definitions (classic, compact).
    #[arg(long)]
    pub themes: bool,
    /// Include stack-detected commands (e.g. build, test, verify).
    #[arg(long)]
    pub commands: bool,
    /// Write the Rust foundation config instead of `.ops.toml`: clippy.toml,
    /// deny.toml, rustfmt.toml, .config/nextest.toml, mise.toml, the lint
    /// policy in Cargo.toml, and the ci.yml wrapper around forge's rust-ci
    /// with its `[lint_actions] allow` entry in `.ops.toml`. Existing files
    /// are kept unless `--force`.
    #[cfg(feature = "stack-rust")]
    #[arg(long, conflicts_with_all = ["output", "themes", "commands"])]
    pub rust: bool,
    /// With `--rust`: also write the release config: cog.toml,
    /// dist-workspace.toml, `[profile.dist]` (and `[package.metadata.dist]`
    /// for an unpublished root package) in Cargo.toml, and forge's bump and
    /// publish-deb-dist wrapper workflows. With `--check`, check them too.
    #[cfg(feature = "stack-rust")]
    #[arg(long, requires = "rust")]
    pub release: bool,
    /// With `--rust`, for a repo that ships a long-running binary: the
    /// release config plus the container files (Dockerfile, .dockerignore,
    /// docker.yml and forge's publish-ghcr wrapper) and the service .deb
    /// (packaging/deb, the spec-based publish-deb-dist wrapper and a `deb`
    /// job in ci.yml). Implies `--release`. With `--check`, check them too.
    #[cfg(feature = "stack-rust")]
    #[arg(long, requires = "rust")]
    pub service: bool,
    /// With `--service`: the port the service listens on, in the image and
    /// the .deb's settings. Defaults to 8080.
    #[cfg(feature = "stack-rust")]
    #[arg(long, value_name = "PORT", requires = "service", conflicts_with = "check")]
    pub port: Option<u16>,
    /// With `--rust`: write nothing, report drift from this ops version's
    /// templates, and exit 1 on drift not waived under
    /// `[foundation.waivers]` in `.ops.toml`.
    #[cfg(feature = "stack-rust")]
    #[arg(long, requires = "rust", conflicts_with = "force")]
    pub check: bool,
}

/// Core subcommands shared between direct invocation and `cargo ops` wrapper.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum CoreSubcommand {
    /// Create a default `.ops.toml` in the current directory.
    ///
    /// Without section flags, generates a minimal config with output settings only.
    /// Use `--themes`, `--commands`, or `--output` to include specific sections.
    /// When any section flag is given, only the requested sections are included.
    ///
    /// `--rust` writes the Rust foundation config instead, and `--rust --check`
    /// reports where the project has drifted from this ops version's copy.
    Init(InitArgs),
    /// Check `.ops.toml` against the ops version a project pins.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Manage output themes.
    Theme {
        #[command(subcommand)]
        action: ThemeAction,
    },
    /// Manage extensions.
    Extension {
        #[command(subcommand)]
        action: ExtensionAction,
    },
    /// Display project identity card.
    About {
        /// Force re-collection of data (ignores cached results).
        #[arg(long)]
        refresh: bool,
        #[command(subcommand)]
        action: Option<AboutAction>,
    },
    /// Dependency health: upgrades, advisories, licenses, bans, sources, unused deps.
    #[cfg(feature = "stack-rust")]
    Deps {
        /// Force re-collection of data (ignores cached results).
        #[arg(long)]
        refresh: bool,
        /// CI-safe check: run only cargo-deny and cargo-machete (no
        /// cargo-edit, no upgrade scan), always fresh, never writing the
        /// data cache.
        #[arg(long)]
        check: bool,
    },
    /// Interactively add a new command to `.ops.toml`.
    NewCommand,
    /// Import Makefile targets as `.ops.toml` commands (interactive picker).
    ///
    /// Parses the project Makefile, shows a checklist of its targets, and
    /// writes each selected one as `[commands.<target>]` running
    /// `make <target>` — so it becomes invocable as `ops <target>`.
    ImportMakefile {
        /// Path to the Makefile (defaults to GNUmakefile/makefile/Makefile
        /// in the workspace root, in make's own lookup order).
        #[arg(long, value_name = "FILE")]
        file: Option<PathBuf>,
    },
    /// Setup git pre-commit hook to run an ops command of your choice.
    ///
    /// Without a subcommand, runs the configured command. Pass `--changed-only`
    /// to skip the run when nothing is staged.
    RunBeforeCommit {
        /// Skip the hook when no files are staged for commit.
        ///
        /// This flag gates a preflight that short-circuits the run when
        /// `git diff --cached` reports no staged changes. It does *not*
        /// scope the user-configured command to staged paths.
        #[arg(long)]
        changed_only: bool,
        #[command(subcommand)]
        action: Option<RunBeforeCommitAction>,
    },
    /// Setup git pre-push hook to run an ops command of your choice.
    ///
    /// Without a subcommand, runs the configured command.
    //
    // No per-variant `next_help_heading` — `help::builtin_category` already
    // categorizes this command under "Setup". No `--changed-only` because
    // no pre-push preflight exists; carrying the flag here previously
    // silently no-op'd.
    RunBeforePush {
        #[command(subcommand)]
        action: Option<RunBeforePushAction>,
    },
    /// Summarized Terraform plans as two tables (actions + resource changes).
    ///
    /// The variant embeds a single clap-derived `PlanOptions` (defined in
    /// `ops_tfplan`) so a new plan flag is added in exactly one place
    /// rather than copied across the variant, the dispatch destructure,
    /// and the `PlanOptions` repack.
    #[cfg(feature = "stack-terraform")]
    Plans(ops_tfplan::PlanOptions),
    /// Strip trailing spaces and tabs from every text file under cwd.
    ///
    /// Fixes files in place (or, with `--check`, only reports them). Exits
    /// non-zero when at least one file was modified, matching the
    /// `pre-commit-hooks` contract so a commit hook fails on change.
    #[command(name = "trailing-whitespace", visible_alias = "tw")]
    TrailingWhitespace {
        /// Limit to git-tracked files (uses `git ls-files`).
        #[arg(long)]
        tracked: bool,
        /// Report files that need fixing without writing them (CI mode);
        /// the exit code is the same as if they had been fixed.
        #[arg(long)]
        check: bool,
    },
    /// Ensure every text file ends with exactly one newline.
    ///
    /// Fixes files in place (or, with `--check`, only reports them). Exits
    /// non-zero when at least one file was modified, matching the
    /// `pre-commit-hooks` contract so a commit hook fails on change.
    #[command(name = "end-of-file-fixer", visible_alias = "eof")]
    EndOfFileFixer {
        /// Limit to git-tracked files (uses `git ls-files`).
        #[arg(long)]
        tracked: bool,
        /// Report files that need fixing without writing them (CI mode);
        /// the exit code is the same as if they had been fixed.
        #[arg(long)]
        check: bool,
    },
    /// Verify every `*.json` file under cwd parses as JSON.
    ///
    /// Exits non-zero if at least one file fails to parse, matching the
    /// `pre-commit-hooks` `check-json` contract. Pass `--allow-json5` to
    /// also accept JSON5 (comments, trailing commas, unquoted keys, etc.).
    #[command(name = "check-json")]
    CheckJson {
        /// Limit to git-tracked files (uses `git ls-files`).
        #[arg(long)]
        tracked: bool,
        /// Accept JSON5 (a strict superset of JSONC: comments, trailing
        /// commas, unquoted keys, single-quoted strings, hex numbers, etc.).
        #[arg(long = "allow-json5")]
        allow_json5: bool,
    },
    /// Verify every `*.yaml` / `*.yml` file under cwd parses as YAML.
    ///
    /// Exits non-zero if at least one file fails to parse, matching the
    /// `pre-commit-hooks` `check-yaml` contract. Multi-document streams
    /// are accepted.
    #[command(name = "check-yaml")]
    CheckYaml {
        /// Limit to git-tracked files (uses `git ls-files`).
        #[arg(long)]
        tracked: bool,
    },
    /// Run security scans via Trivy, auto-selected by detected file types.
    ///
    /// Always runs a secret scan; adds a vulnerability scan when a dependency
    /// manifest/lockfile is present, and a misconfiguration (`IaC`) scan when a
    /// Dockerfile, Kubernetes manifest, or other infrastructure-as-code file is
    /// present. Each scan shells out to the `trivy` CLI, which must be installed.
    ///
    /// Override the auto-detection with `--skip <scan>` to drop a scan or
    /// `--force <scan>` to run one regardless of detection (scans: `secrets`,
    /// `vuln`, `misconfig`). Use the global `--dry-run` flag to preview which
    /// scans would run (and which would be skipped, with reasons) without
    /// executing Trivy. Exit code is non-zero if any scan fails, times out, or
    /// reports findings — and also when `--skip` leaves *no* scan to run, since
    /// exiting 0 there would report a clean scan for a gate that never ran.
    ///
    /// Each scan is bounded by a 10-minute timeout; override it with
    /// `OPS_SEC_TIMEOUT_SECS=<seconds>` (a cold vulnerability-DB download is
    /// legitimately slow).
    ///
    /// Every scan skips each detected stack's build/dependency directories
    /// (`target`, `node_modules`, `.venv`, `vendor`, `.terraform`, …) at
    /// any depth, plus `.git` — build output is generated artefact, not
    /// source, and races the builds producing it. Generic names (`build`,
    /// `dist`) are skipped only where a stack manifest beside them marks
    /// them as generated output, so checked-in directories with those
    /// names stay scanned. Pass `--no-default-skips` to scan them anyway.
    ///
    /// A `.trivyignore.yaml` or `.trivyignore` at the scan root or the git
    /// toplevel is passed to every scan. Run inside a subproject, the plan
    /// names infrastructure-as-code files elsewhere in the repo it leaves out; `--repo` scans
    /// the whole repository instead.
    Sec {
        /// Skip a scan even if it would otherwise run (repeatable).
        #[arg(long = "skip", value_enum, value_name = "SCAN")]
        skip: Vec<crate::sec_cmd::ScanArg>,
        /// Force a scan to run even if detection would skip it (repeatable).
        #[arg(long = "force", value_enum, value_name = "SCAN")]
        force: Vec<crate::sec_cmd::ScanArg>,
        /// Do not pass the default build/dependency skip dirs to Trivy.
        /// Scan auto-detection still skips them; `--force <scan>` overrides
        /// detection.
        #[arg(long = "no-default-skips")]
        no_default_skips: bool,
        /// Exclude dev dependencies from the vulnerability scan (included by
        /// default; Trivy supports them for npm, yarn and gradle).
        #[arg(long = "no-dev-deps")]
        no_dev_deps: bool,
        /// Scan the whole git repository (its toplevel) instead of the
        /// current directory — covers files outside a subproject, such as a
        /// root Dockerfile.
        #[arg(long = "repo")]
        repo: bool,
    },
    /// Survey Clippy: one normalized JSON row per Clippy diagnostic.
    ///
    /// Not a gate — `ops clippy` stays the gate. Runs `cargo clippy
    /// --workspace --locked --all-features --all-targets
    /// --message-format=json` with the lint flags given after `--` (e.g. `--
    /// -W clippy::pedantic`) and never adds `-D warnings`. Under `--locked` a
    /// stale or missing `Cargo.lock` fails the survey instead of being
    /// written. Prints a versioned JSON report: per
    /// diagnostic the lint (without `clippy::`), `name@version`, the
    /// repo-relative manifest dir, target name and kind, repo-relative file,
    /// line, column and the verbatim message. A spanless diagnostic is
    /// attributed to its crate's `Cargo.toml` at line 0. Spans outside the
    /// repository (registry, toolchain, `OUT_DIR`) are dropped and counted;
    /// plain rustc warnings are counted separately. Rows are sorted and
    /// de-duplicated, so one commit yields the same report from any checkout
    /// path.
    #[command(name = "clippy-findings")]
    ClippyFindings(ClippyFindingsArgs),
    /// Build the workspace on its declared minimum supported Rust version.
    ///
    /// Reads `rust-version` from `Cargo.toml` (`[workspace.package]`, else
    /// `[package]`), fails unless `clippy.toml`'s `msrv` names the same
    /// version, then runs `rustup run <version> cargo check --workspace
    /// --all-features --all-targets`. `clippy::incompatible_msrv` only sees
    /// library calls; compiling on the floor also catches language features.
    /// The global `--dry-run` checks the agreement and prints the commands.
    Msrv {
        /// Install the toolchain first (`rustup toolchain install <version>
        /// --profile minimal`), as a fresh CI runner needs.
        #[arg(long)]
        install: bool,
    },
    /// Check the Rust foundation for drift (`ops init --rust --check`).
    ///
    /// Compares the project with the templates in the running ops and exits
    /// non-zero on drift. Composites can list it with no `[commands.foundation]`
    /// entry, and it always runs the ops of the outer process.
    Foundation,
    /// Catch broken release config before the bump tags it.
    ///
    /// Static checks of cog.toml, dist-workspace.toml and Cargo.toml for what
    /// a release otherwise fails on only after the tag: a missing
    /// `[profile.dist]`, a cargo pre-bump hook under a `.cargo/config.toml`
    /// rustc wrapper, a `cargo-dist-version` that differs from mise.toml's
    /// pin, a pushing post-bump hook, and an unpublished root package without
    /// `[package.metadata.dist] dist = true`. Waivers come from
    /// `[foundation.waivers]`. Passes with nothing to check when the repo has
    /// neither cog.toml nor dist-workspace.toml.
    #[command(name = "release-check")]
    ReleaseCheck,
    /// Check public API compatibility with cargo-semver-checks.
    ///
    /// Runs `cargo semver-checks --workspace` against each crate's latest
    /// crates.io release. Needs `cargo install cargo-semver-checks`. The
    /// global `--dry-run` prints the command.
    Semver,
    /// Check each feature on its own with cargo-hack.
    ///
    /// Runs `cargo hack check --workspace --each-feature`. Needs `cargo
    /// install cargo-hack`. The global `--dry-run` prints the command.
    #[command(name = "feature-matrix")]
    FeatureMatrix,
    /// Fail on task or review-rule ids in Rust doc comments.
    ///
    /// Scans `///` and `//!` lines of every non-ignored `*.rs` file under the
    /// current directory, nested workspaces included. Needs no external tool.
    #[command(name = "doc-ids")]
    DocIds,
    /// Check the nested workspaces in `[cargo] workspaces` against the root.
    ///
    /// Each nested `Cargo.lock` must agree with the root one on every shared
    /// crate and its dependency edges, and each nested `[lints]` table must
    /// be the root `[workspace.lints]`, modulo `[cargo] lint_exemptions`.
    #[command(name = "check-workspaces")]
    CheckWorkspaces,
    /// Lint GitHub workflows: full-SHA action pins, no `secrets: inherit`.
    ///
    /// Every `uses:` under `.github/workflows/` and in composite action
    /// manifests (`action.yml` at the root, or one directory deep under
    /// `.github/actions/` or `actions/`) must be pinned to a 40-hex
    /// commit SHA with a trailing `# vX.Y.Z` comment (`docker://` images to
    /// an `@sha256:` digest), and no job may forward every secret with
    /// `secrets: inherit`. Local references (`./…`), the prefixes listed
    /// under `[lint_actions] allow` in `.ops.toml` and those passed with
    /// `--allow` are exempt. Exits non-zero on any violation.
    #[command(name = "lint-actions")]
    LintActions {
        /// Exempt `uses:` references starting with this prefix at a path
        /// boundary, e.g. `owner/repo/` or `owner` (repeatable; adds to
        /// `[lint_actions] allow`).
        #[arg(long = "allow", value_name = "PREFIX")]
        allow: Vec<String>,
    },
    /// Show a command's resolved execution plan without running anything.
    ///
    /// Resolves each command exactly as `ops <cmd>...` would and prints the
    /// plan: every composite's `parallel` / `fail_fast`, the stages a
    /// parallel group splits into at its `exclusive` steps, the `after`
    /// edges between its steps, and each step's `wrap`, program, args, env,
    /// cwd and origin (stack default, config, `clone`, `[extend]`, extension
    /// or builtin). Never executes a step — not even for `run-before-commit`
    /// / `run-before-push`.
    Explain(ExplainArgs),
    /// Manage `.backlog` task files (backlog.md-compatible subset). With no
    /// subcommand, print the bird's-eye overview of the tree (the same page
    /// as `ops about backlog`): per-status totals, live work, priority,
    /// activity.
    Backlog {
        #[command(subcommand)]
        action: Option<BacklogAction>,
    },
    /// Run a command while holding a named repository lock.
    ///
    /// `ops lock <name> -- <cmd…>` waits for the lock, runs the command, and
    /// releases the lock when it exits — on failure and on SIGINT/SIGTERM
    /// too (both are forwarded to the command). Locks live under the common
    /// git dir, so every worktree of one repository shares them, and the OS
    /// drops a lock whose holder died. `ops lock status [<name>]` shows the
    /// holders; `ops lock break <name>` clears a dead holder's record.
    Lock(LockArgs),
    /// Catch-all for dynamic config-defined commands (e.g. `ops verify`).
    #[command(external_subcommand)]
    External(Vec<OsString>),
}

/// `ops config` actions.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum ConfigAction {
    /// Name the fields an ops version would reject, and print the minimum
    /// version that accepts `.ops.toml` and `.ops.d/*.toml`.
    ///
    /// Exits non-zero when the target version rejects a field. Field values
    /// are not checked.
    Check {
        /// The ops version to check against; defaults to the `ops` pin in
        /// `mise.toml`, when there is one.
        #[arg(long = "as", value_name = "VERSION")]
        target: Option<ops_core::config::OpsVersion>,
    },
}

/// Arguments of `ops explain`.
#[derive(clap::Args, Debug, Clone)]
pub struct ExplainArgs {
    /// Command names, as `ops <cmd>...` would run them.
    #[arg(required = true, value_name = "COMMAND")]
    pub commands: Vec<String>,
    /// Versioned machine-readable JSON (`schemaVersion`).
    #[arg(long)]
    pub json: bool,
    /// With `--json`, report each tool's installed version by running its
    /// `--version`. Plain `explain` spawns nothing.
    #[arg(long, requires = "json")]
    pub tool_versions: bool,
}

/// Arguments of `ops clippy-findings`: the build selection and the lint
/// flags after `--`.
#[derive(clap::Args, Debug, Clone)]
pub struct ClippyFindingsArgs {
    /// Do not pass `--locked` (Cargo may then write `Cargo.lock`).
    #[arg(long = "no-locked")]
    pub no_locked: bool,
    /// Do not pass `--all-features`: survey the default features.
    #[arg(long = "no-all-features")]
    pub no_all_features: bool,
    /// Pass `--no-default-features` (implies `--no-all-features`).
    #[arg(long = "no-default-features")]
    pub no_default_features: bool,
    /// Features to activate, comma-separated or repeated (implies
    /// `--no-all-features`).
    #[arg(long = "features", value_name = "FEATURES", value_delimiter = ',')]
    pub features: Vec<String>,
    /// Report wire format: 2 (camelCase keys) or 1 (`snake_case` keys, for
    /// readers that predate v2).
    #[arg(
        long = "schema-version",
        value_name = "N",
        default_value_t = 2,
        value_parser = clap::value_parser!(u32).range(1..=2)
    )]
    pub schema_version: u32,
    /// Lint flags passed to clippy after `--`.
    #[arg(last = true, value_name = "LINT_FLAGS")]
    pub lint_flags: Vec<String>,
}

/// Arguments of `ops lock`: either a subcommand (`status`, `break`) or a
/// lock name and the command to run under it.
#[derive(clap::Args, Debug, Clone)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub struct LockArgs {
    #[command(subcommand)]
    pub action: Option<LockAction>,
    /// Lock name (letters, digits, `.`, `_`, `-`).
    #[arg(required = true)]
    pub name: Option<String>,
    /// Give up after this many seconds of waiting (default: wait forever).
    #[arg(long, value_name = "SECS")]
    pub timeout: Option<u64>,
    /// The command to run while holding the lock, after `--`.
    #[arg(last = true, required = true, value_name = "COMMAND")]
    pub command: Vec<OsString>,
}

/// `ops lock …` subcommands.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum LockAction {
    /// Show each lock's holder: pid, host, worktree, command, age, and
    /// whether the holder is alive (a dead holder is reported stale).
    Status {
        /// One lock; omit for every lock of this repository.
        name: Option<String>,
    },
    /// Clear a dead holder's record. Refused while the holder is alive.
    Break {
        /// The lock to break.
        name: String,
    },
}

/// `ops backlog …` subcommands.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum BacklogAction {
    /// Bootstrap the backlog tasks tree; optional, since every command that
    /// adds tasks creates it on first use. `--ops-toml` also writes a
    /// `[backlog]` section into `.ops.toml`, `--backlog-md` a
    /// `backlog.config.yml` for the external backlog.md CLI. Idempotent —
    /// existing files are left unchanged.
    Init {
        /// Also write a `[backlog]` section with the defaults into
        /// `.ops.toml` (created when missing).
        #[arg(long = "ops-toml", conflicts_with = "backlog_md")]
        ops_toml: bool,
        /// Also write `backlog.config.yml` with the defaults — for
        /// workspaces where the npm `backlog` CLI also reads the config.
        #[arg(long = "backlog-md")]
        backlog_md: bool,
    },
    /// Task create/edit/list/view.
    Task {
        #[command(subcommand)]
        action: BacklogTaskAction,
    },
    /// Search tasks by keyword and modified file.
    Search {
        /// Keyword query; omit to list everything the filters match.
        query: Option<String>,
        /// Keep tasks whose modified files contain this substring
        /// (repeatable).
        #[arg(long = "modified-file", value_name = "PATH")]
        modified_file: Vec<String>,
        /// Drop tasks with this status (repeatable).
        #[arg(long = "exclude-status")]
        exclude_status: Vec<String>,
        /// Plain text output.
        #[arg(long)]
        plain: bool,
        /// Versioned machine-readable JSON.
        #[arg(long, conflicts_with = "plain")]
        json: bool,
    },
    /// Code-review wave grouping: list, members, overlap, create, claim,
    /// park, migrate.
    Wave {
        #[command(subcommand)]
        action: BacklogWaveAction,
    },
    /// Commit exactly the given tasks' changed files, refusing when
    /// anything else is staged and when none of them changed. Waits for
    /// the `code-review-merge` lock (unless an enclosing `ops lock` holds
    /// it), so the commit never lands mid-merge.
    Commit {
        /// Task ids whose files to commit.
        #[arg(required = true, value_name = "TASK_ID")]
        task_ids: Vec<String>,
        /// The commit message.
        #[arg(short, long)]
        message: String,
    },
    /// Move terminal-status tasks older than a cutoff to `completed/`.
    Cleanup {
        /// Move tasks older than this many days (default 30).
        #[arg(long = "older-than", value_name = "DAYS", default_value_t = 30)]
        older_than: u32,
        /// Report what would move without moving anything.
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
    /// Create a code-review request: a `review-request-<date>-<n>` main
    /// task plus one `REVIEW: Run skill code-review-<stack> against
    /// <crate>` subtask per workspace review target.
    CreateReviewTasks {
        /// Report the tasks that would be created, touching nothing on disk.
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
    /// Request a CodeRabbit review of each crate's whole content: a
    /// `coderabbit-review-request-<date>-<n>` main task plus one subtask per
    /// review target. With `--run`, review each crate now (throwaway orphan
    /// worktree, `coderabbit review --agent`) and file every finding as a
    /// Triage task, committed on the current branch.
    CreateCoderabbitTasks {
        /// Only these review targets (comma-separated or repeatable).
        #[arg(long = "crate", value_name = "NAME", value_delimiter = ',')]
        crates: Vec<String>,
        /// Run the reviews now and file their findings, instead of filing
        /// review-request tasks.
        #[arg(long)]
        run: bool,
        /// Pass `--fresh` to `coderabbit review`.
        #[arg(long, requires = "run")]
        fresh: bool,
        /// Pass `--use-credits` to `coderabbit review`.
        #[arg(long, requires = "run")]
        use_credits: bool,
        /// Report what would be created or reviewed, touching nothing on
        /// disk and never calling coderabbit.
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
}

/// `ops backlog wave …` subcommands. A wave is a parent task carrying the
/// marker label; its members link back with `parent_task_id`.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum BacklogWaveAction {
    /// List wave parents, grouped by status. Done waves collapse to a
    /// one-line total; filter by their status to list them.
    List {
        /// Filter by status, case-insensitive (comma-separated or
        /// repeatable).
        #[arg(short, long, value_delimiter = ',')]
        status: Vec<String>,
        /// The label marking a wave parent.
        #[arg(long, default_value = ops_backlog::cmd::DEFAULT_WAVE_MARKER)]
        marker: String,
        /// Plain text output.
        #[arg(long)]
        plain: bool,
        /// Versioned machine-readable JSON.
        #[arg(long, conflicts_with = "plain")]
        json: bool,
    },
    /// List one wave's member tasks.
    Members {
        /// Wave task id (e.g. TASK-\<number>).
        wave_id: String,
        /// Plain text output.
        #[arg(long)]
        plain: bool,
        /// Versioned machine-readable JSON.
        #[arg(long, conflicts_with = "plain")]
        json: bool,
    },
    /// Each wave's file scope, its shared paths with every other open
    /// wave, and a suggested merge order (least-overlapping first).
    Overlap {
        /// Waves to report on; omit for every open wave.
        #[arg(value_name = "WAVE_ID")]
        wave_ids: Vec<String>,
        /// The label marking a wave parent.
        #[arg(long, default_value = ops_backlog::cmd::DEFAULT_WAVE_MARKER)]
        marker: String,
        /// Plain text output.
        #[arg(long)]
        plain: bool,
        /// Versioned machine-readable JSON.
        #[arg(long, conflicts_with = "plain")]
        json: bool,
    },
    /// Create a wave parent and link its members in one step: marker label
    /// and dependencies on the parent, `parent_task_id` and status on each
    /// member. Refused, with nothing written, when any member is missing,
    /// already in a wave, or itself a wave.
    Create {
        /// Wave title (e.g. code-review-plan-wave29).
        title: String,
        /// Member task ids (comma-separated or repeatable).
        #[arg(long, required = true, value_delimiter = ',', value_name = "TASK_ID")]
        members: Vec<String>,
        /// Description body.
        #[arg(short, long)]
        description: Option<String>,
        /// The wave's own status.
        #[arg(short, long, default_value = ops_backlog::cmd::DEFAULT_WAVE_STATUS)]
        status: String,
        /// Status every member is flipped to.
        #[arg(long = "member-status", default_value = "To Do")]
        member_status: String,
        /// Priority: critical, high, medium, or low.
        #[arg(long)]
        priority: Option<String>,
        /// Implementation plan.
        #[arg(long)]
        plan: Option<String>,
        /// Implementation notes (e.g. the wave's overlaps).
        #[arg(long)]
        notes: Option<String>,
        /// The wave's file scope (repeatable).
        #[arg(long = "modified-file", value_name = "PATH")]
        modified_file: Vec<String>,
        /// The label marking a wave parent.
        #[arg(long, default_value = ops_backlog::cmd::DEFAULT_WAVE_MARKER)]
        marker: String,
    },
    /// Claim a wave: create its branch and worktree, then flip it to In
    /// Progress. Refused, with nothing changed, when the branch exists.
    Claim {
        /// Wave task id (e.g. TASK-\<number>).
        wave_id: String,
        /// Branch to create (default `code-review/<wave-id>`).
        #[arg(long)]
        branch: Option<String>,
        /// Worktree path (default `../.wave-<wave-id>` beside the repo).
        #[arg(long, value_name = "PATH")]
        worktree: Option<PathBuf>,
        /// The label marking a wave parent.
        #[arg(long, default_value = ops_backlog::cmd::DEFAULT_WAVE_MARKER)]
        marker: String,
    },
    /// Park a wave whose merge did not land: keep its branch and worktree,
    /// set its status and record why.
    Park {
        /// Wave task id (e.g. TASK-\<number>).
        wave_id: String,
        /// Why the wave was parked.
        #[arg(long)]
        reason: String,
        /// Status to leave the wave in.
        #[arg(short, long, default_value = "In Progress")]
        status: String,
        /// The wave's branch (default `code-review/<wave-id>`).
        #[arg(long)]
        branch: Option<String>,
    },
    /// Retire the assignee overload: marker to label, membership to
    /// `parent_task_id`.
    Migrate {
        /// The marker to migrate off the assignee field.
        #[arg(long, default_value = ops_backlog::cmd::DEFAULT_WAVE_MARKER)]
        marker: String,
        /// Report what would change without writing anything.
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
}

/// Arguments of `ops backlog task create` (a struct, boxed in the enum, so
/// one large variant does not inflate every `CoreSubcommand` — the
/// `Plans(ops_tfplan::PlanOptions)` idiom).
#[derive(clap::Args, Debug, Clone)]
pub struct BacklogCreateArgs {
    /// Task title.
    pub title: String,
    /// Description body.
    #[arg(short, long)]
    pub description: Option<String>,
    /// Assignees (comma-separated or repeatable; `""` clears).
    #[arg(short, long, value_delimiter = ',')]
    pub assignee: Vec<String>,
    /// Status; defaults to the config's `default_status`.
    #[arg(short, long)]
    pub status: Option<String>,
    /// Labels (comma-separated or repeatable).
    #[arg(short, long, value_delimiter = ',')]
    pub labels: Vec<String>,
    /// Priority: critical, high, medium, or low.
    #[arg(long)]
    pub priority: Option<String>,
    /// Acceptance criterion (repeatable).
    #[arg(long = "ac")]
    pub ac: Vec<String>,
    /// Definition-of-done item (repeatable).
    #[arg(long = "dod")]
    pub dod: Vec<String>,
    /// Modified file, repo-root-relative (repeatable).
    #[arg(long = "modified-file", value_name = "PATH")]
    pub modified_file: Vec<String>,
    /// Implementation plan.
    #[arg(long)]
    pub plan: Option<String>,
    /// Implementation notes.
    #[arg(long)]
    pub notes: Option<String>,
    /// Dependency task ids (comma-separated or repeatable).
    #[arg(long = "depends-on", visible_alias = "dep", value_delimiter = ',')]
    pub depends_on: Vec<String>,
    /// Idempotent filing: store KEY as the task's `dedup_key`; when an open
    /// (not Done) task already carries it, create nothing and print
    /// `Exists <id>`. Checked and written under the allocation lock.
    #[arg(long = "unless-exists", value_name = "KEY")]
    pub unless_exists: Option<String>,
    /// Set `parent_task_id` on the new task — link it to an existing
    /// parent in the same call. The parent id is validated (it must
    /// resolve) and stored in canonical form; with `--unless-exists`, an
    /// `Exists` hit leaves the existing task's parent untouched and says so.
    #[arg(long)]
    pub parent: Option<String>,
    /// Plain text output.
    #[arg(long)]
    pub plain: bool,
}

/// Arguments of `ops backlog task edit` — boxed in the enum so one large
/// variant does not inflate every `CoreSubcommand`.
#[derive(clap::Args, Debug, Clone)]
pub struct BacklogEditArgs {
    /// Task id (e.g. TASK-\<number>).
    pub task_id: String,
    /// New status.
    #[arg(short, long)]
    pub status: Option<String>,
    /// Replace assignees (`""` clears; comma-separated or repeatable).
    #[arg(short, long, value_delimiter = ',')]
    pub assignee: Option<Vec<String>>,
    /// Replace the label list (`""` clears; comma-separated or repeatable).
    #[arg(
        long = "set-label",
        value_delimiter = ',',
        conflicts_with_all = ["add_label", "remove_label"]
    )]
    pub set_label: Option<Vec<String>>,
    /// Add labels without replacing existing ones.
    #[arg(long = "add-label", value_delimiter = ',')]
    pub add_label: Vec<String>,
    /// Remove individual labels without restating the list (matched
    /// case-insensitively; comma-separated or repeatable).
    #[arg(long = "remove-label", value_delimiter = ',')]
    pub remove_label: Vec<String>,
    /// Append implementation notes (repeatable).
    #[arg(long = "append-notes")]
    pub append_notes: Vec<String>,
    /// New priority.
    #[arg(long)]
    pub priority: Option<String>,
    /// New title (renames the file).
    #[arg(short, long)]
    pub title: Option<String>,
    /// New description.
    #[arg(short, long)]
    pub description: Option<String>,
    /// Replace all acceptance criteria (repeatable).
    #[arg(long = "ac")]
    pub ac: Option<Vec<String>>,
    /// Check acceptance criterion by 1-based index (repeatable).
    #[arg(long = "check-ac")]
    pub check_ac: Vec<usize>,
    /// Uncheck acceptance criterion by 1-based index (repeatable).
    #[arg(long = "uncheck-ac")]
    pub uncheck_ac: Vec<usize>,
    /// Replace all definition-of-done items (repeatable).
    #[arg(long = "dod")]
    pub dod: Option<Vec<String>>,
    /// Check definition-of-done item by 1-based index (repeatable).
    #[arg(long = "check-dod")]
    pub check_dod: Vec<usize>,
    /// Uncheck definition-of-done item by 1-based index (repeatable).
    #[arg(long = "uncheck-dod")]
    pub uncheck_dod: Vec<usize>,
    /// Set `parent_task_id` — the structural member-to-parent link.
    #[arg(long)]
    pub parent: Option<String>,
    /// Remove `parent_task_id` entirely.
    #[arg(long, conflicts_with = "parent")]
    pub clear_parent: bool,
    /// Append dependencies without replacing the list (comma-separated or
    /// repeatable).
    #[arg(long = "add-dep", value_delimiter = ',')]
    pub add_dep: Vec<String>,
    /// Remove individual dependencies without restating the list
    /// (comma-separated or repeatable).
    #[arg(long = "remove-dep", value_delimiter = ',')]
    pub remove_dep: Vec<String>,
    /// Plain text output.
    #[arg(long)]
    pub plain: bool,
}

/// `ops backlog task …` subcommands.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum BacklogTaskAction {
    /// Create a task.
    Create(Box<BacklogCreateArgs>),
    /// Edit a task.
    Edit(Box<BacklogEditArgs>),
    /// List tasks grouped by status.
    List {
        /// Filter by status, case-insensitive (comma-separated or
        /// repeatable).
        #[arg(short, long, value_delimiter = ',')]
        status: Vec<String>,
        /// Filter by assignee.
        #[arg(short, long, value_delimiter = ',')]
        assignee: Vec<String>,
        /// Keep tasks carrying every one of these labels
        /// (comma-separated or repeatable).
        #[arg(short, long, value_delimiter = ',')]
        labels: Vec<String>,
        /// Keep tasks whose `parent_task_id` matches.
        #[arg(short, long)]
        parent: Option<String>,
        /// Keep tasks whose dependencies include this task id — the
        /// dependents-of-X reverse query.
        #[arg(long)]
        dependents: Option<String>,
        /// Plain text output.
        #[arg(long)]
        plain: bool,
        /// Versioned machine-readable JSON.
        #[arg(long, conflicts_with = "plain")]
        json: bool,
    },
    /// Show one task.
    View {
        /// Task id (e.g. TASK-\<number>).
        task_id: String,
        /// Plain text output (first line is `File: <path>`).
        #[arg(long, conflicts_with = "json")]
        plain: bool,
        /// Versioned machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Theme management subcommands.
#[derive(clap::Subcommand, Debug, Clone, Copy)]
pub enum ThemeAction {
    /// List available themes.
    List,
    /// Interactively select a theme.
    Select,
}

/// About subcommands.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum AboutAction {
    /// Interactively choose which fields to show on the about card.
    Setup,
    /// Display detailed test coverage table (requires `cargo install cargo-llvm-cov` and `rustup component add llvm-tools-preview`).
    Coverage,
    // `about code` renders SQLite-backed code statistics (LOC by language).
    // Gating the variant under the `sqlite` feature keeps the CLI surface
    // honest — without the database the binary has no way to compute the stats,
    // so the subcommand simply doesn't exist in help / parse / tab
    // completion instead of bailing at runtime after a successful parse.
    //
    // The rationale is a plain comment, not a doc comment: clap folds every
    // `///` line on a variant into the user-facing help text.
    #[cfg(feature = "sqlite")]
    /// Display code statistics (lines of code, languages).
    Code,
    // `about loc` renders the Rust production / test / example split from
    // the `rust-loc` provider. Feature-gated for the same reason as `Code`:
    // the breakdown is stored in the database, so without that feature the binary
    // cannot answer and the subcommand should not parse.
    //
    // The rationale is a plain comment, not a doc comment: clap folds every
    // `///` line on a variant into the user-facing help text.
    #[cfg(feature = "sqlite")]
    /// Display Rust line counts split into production, test and example.
    Loc {
        /// Versioned machine-readable JSON, including the per-crate split.
        #[arg(long)]
        json: bool,
    },
    /// Display dependency tree.
    Dependencies {
        /// Versioned machine-readable JSON.
        #[arg(long)]
        json: bool,
        /// List crates locked at two or more distinct versions (dev-only
        /// ones excluded unless --include-dev), what pulls each older version in, and whether a
        /// semver-compatible update of it removes the duplicate (checked
        /// with `cargo update --dry-run`; Cargo.lock is never written).
        #[arg(long)]
        duplicates: bool,
        /// With --duplicates: also follow dev-dependency edges, so
        /// duplicates reachable only through dev-dependencies are listed.
        #[arg(long, requires = "duplicates")]
        include_dev: bool,
        /// With --duplicates: count only dependency edges active on this
        /// target triple (repeatable; default: the host). `all` counts
        /// every edge, whatever platform it is gated on.
        #[arg(long, value_name = "TRIPLE", requires = "duplicates")]
        target: Vec<String>,
    },
    // `crates` and `modules` render the same stack-aware project-units view
    // via `ops_about::units::run_about_units`; the alias keeps the
    // Go-idiomatic name working without duplicating dispatch. Plain comment so
    // the rationale stays out of the user-facing help (clap folds `///` lines
    // on a variant into the help text).
    #[command(visible_alias = "modules")]
    /// Display project units — crates (Rust) or modules (Go).
    Crates {
        /// Versioned machine-readable JSON: name, version, repo-relative
        /// manifest dir, in-tree flag and build targets (kind + name) per
        /// unit.
        #[arg(long)]
        json: bool,
    },
    /// Display build-relevant machine state: cores, load, competing build
    /// processes, effective cargo jobs/wrapper/target dir/linker/rustflags/incremental
    /// with their source, and tmpfs status of TMPDIR and the target dir.
    Machine {
        /// Versioned machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Display backlog task overview: per-status totals (including
    /// completed and archived) plus health metrics.
    Backlog,
}

/// Extension management subcommands.
#[derive(clap::Subcommand, Debug, Clone)]
pub enum ExtensionAction {
    /// List compiled-in extensions and their status.
    List,
    /// Show details for a specific extension (interactive picker if omitted).
    Show { name: Option<String> },
}

/// Run-before-commit hook management subcommands.
#[derive(clap::Subcommand, Debug, Clone, Copy)]
pub enum RunBeforeCommitAction {
    /// Install the git pre-commit hook and add a default command to `.ops.toml`.
    Install,
}

/// Run-before-push hook management subcommands.
#[derive(clap::Subcommand, Debug, Clone, Copy)]
pub enum RunBeforePushAction {
    /// Install the git pre-push hook and add a default command to `.ops.toml`.
    Install,
}

/// Subcommand names that are only relevant to a specific stack.
/// Unlisted commands are always visible.
const fn stack_specific_commands() -> &'static [(&'static str, Stack)] {
    &[
        #[cfg(feature = "stack-rust")]
        ("deps", Stack::Rust),
        #[cfg(feature = "stack-terraform")]
        ("plans", Stack::Terraform),
        ("clippy-findings", Stack::Rust),
        ("msrv", Stack::Rust),
        ("foundation", Stack::Rust),
        ("release-check", Stack::Rust),
        ("semver", Stack::Rust),
        ("feature-matrix", Stack::Rust),
        ("doc-ids", Stack::Rust),
        ("check-workspaces", Stack::Rust),
    ]
}

/// Hide subcommands whose required stack doesn't match the detected one.
pub fn hide_irrelevant_commands(mut cmd: clap::Command, stack: Option<Stack>) -> clap::Command {
    for &(name, required_stack) in stack_specific_commands() {
        let dominated = stack.is_none_or(|s| s != required_stack);
        if dominated {
            cmd = cmd.mut_subcommand(name, |sub| sub.hide(true));
        }
    }
    cmd
}

/// Every token clap resolves to a builtin before the `External` catch-all:
/// each registered subcommand's name, every alias (`tw`, `eof`, …) and the
/// auto-generated `help`. A `[commands.<name>]` entry — user-defined or a
/// stack default — named any of these parses as the builtin and is never
/// reachable as `ops <name>`.
///
/// Derived from clap's own built command tree (so a new `CoreSubcommand`
/// is covered without editing a list) and cached for the process lifetime:
/// `new-command` validates on every keystroke.
pub fn builtin_subcommand_names() -> &'static HashSet<String> {
    static NAMES: OnceLock<HashSet<String>> = OnceLock::new();
    NAMES.get_or_init(|| builtin_tokens().keys().cloned().collect())
}

/// The pristine built clap command tree, once per process.
///
/// `Cli::command()` walks the full derive metadata and rebuilds the tree on
/// every call — and a typical invocation used to build it three times (the
/// value-taking-globals probe on the help path, `run()`'s parse tree, and
/// [`builtin_tokens`]), each in its own `OnceLock`. One cache serves all
/// consumers; `build()` materialises the implicit `help` subcommand so every
/// consumer sees the same shape. Callers that mutate (hide commands, parse)
/// clone first — `clap::Command::clone` is the cheap copy clap itself uses.
pub fn command_tree() -> &'static clap::Command {
    static TREE: OnceLock<clap::Command> = OnceLock::new();
    TREE.get_or_init(|| {
        let mut cmd = Cli::command();
        cmd.build();
        cmd
    })
}

/// Every builtin token (see [`builtin_subcommand_names`]) mapped to the
/// name of the subcommand that owns it: `tw` → `trailing-whitespace`.
fn builtin_tokens() -> &'static HashMap<String, String> {
    static TOKENS: OnceLock<HashMap<String, String>> = OnceLock::new();
    TOKENS.get_or_init(|| {
        command_tree()
            .get_subcommands()
            .flat_map(|c| {
                std::iter::once(c.get_name())
                    .chain(c.get_all_aliases())
                    .map(|token| (token.to_owned(), c.get_name().to_owned()))
            })
            .collect()
    })
}

/// Builtins that run the config command of their own name: a
/// `[commands.<name>]` entry for these is their input, not shadowed.
const BUILTINS_RUNNING_OWN_CONFIG_COMMAND: &[&str] =
    &[ops_run_before_commit::NAME, ops_run_before_push::NAME];

/// `[commands.<name>]` entries clap resolves to a builtin, as
/// `(command, builtin)`. Such a command loads fine but never runs as
/// `ops <name>`; the caller warns so the shadowing is not silent.
pub fn shadowed_config_commands(config: &ops_core::config::Config) -> Vec<(&str, &'static str)> {
    let tokens = builtin_tokens();
    config
        .commands
        .keys()
        .filter(|name| !BUILTINS_RUNNING_OWN_CONFIG_COMMAND.contains(&name.as_str()))
        .filter_map(|name| Some((name.as_str(), tokens.get(name)?.as_str())))
        .collect()
}

/// Warn once per config command shadowed by a builtin.
pub fn warn_shadowed_config_commands(config: &ops_core::config::Config) {
    for (name, builtin) in shadowed_config_commands(config) {
        let owner = if name == builtin {
            format!("the builtin `ops {builtin}`")
        } else {
            format!("the builtin `ops {builtin}` (alias `{name}`)")
        };
        ops_core::ui::warn(format!(
            "config command `{name}` is shadowed by {owner} and never runs; rename it"
        ));
    }
}

/// Normalise argv: drop the redundant `ops` token in `ops ops <cmd>`
/// (cargo-style invocation); everything else passes through unchanged.
pub fn preprocess_args(args: Vec<OsString>) -> Vec<OsString> {
    if args.get(1).is_some_and(|arg| arg == "ops") {
        // Drop the redundant `ops` token in `ops ops <cmd>` (cargo-style
        // invocation) without needing to re-assert that argv[0] exists.
        let mut args = args;
        args.remove(1);
        args
    } else {
        args
    }
}

/// Rewrite `ops backlog task <id> [flags…]` into `ops backlog task view <id>
/// [flags…]`: the backlog.md CLI accepts `backlog task <id>` as a view, and
/// agents reach for that form. Only the *leading command chain* — argv\\[0\\],
/// global flags, then the `backlog task` command tokens and the id candidate
/// — is considered, never a `backlog task <id>` sequence deeper in argv:
/// after a `--` passthrough (`ops lock review -- backlog task 1765`) or
/// among another command's positionals (`ops run echo backlog task 1765`)
/// those tokens belong to a child program and pass through untouched. The
/// rewrite fires only when the candidate is task-id-shaped (`TASK-N`, `N`,
/// `N.M`, case-insensitive, any prefix — the same shape
/// [`ops_backlog::store::task_id_key`] parses) *and* not a `task`
/// subcommand name, so subcommands keep priority and no id can shadow
/// `create`/`edit`/`list`/`view`. Anything else — a non-id token, a flag —
/// passes through untouched and fails in clap with the same
/// unrecognized-subcommand error as before.
pub fn expand_backlog_task_shorthand(args: Vec<OsString>) -> Vec<OsString> {
    let Some(id_at) = backlog_task_id_position(&args) else {
        return args;
    };
    let mut args = args;
    args.insert(id_at, OsString::from("view"));
    args
}

/// Index of the token the leading `backlog task` chain presents as the task
/// id — the position `view` must be inserted at — or `None`.
///
/// The walk starts after argv\\[0\\] and steps over the root's global flags
/// (with the value those that take one consume) to each command-position
/// token; the first must be `backlog`, the next `task`, and the one after
/// that is the id candidate. Anything else — a different subcommand, `--`,
/// the end of argv — stops with no rewrite, which is what keeps child
/// programs' own argv (`-- backlog task 1765`) and other commands'
/// positionals out of the rewrite's reach.
fn backlog_task_id_position(args: &[OsString]) -> Option<usize> {
    let mut i = 1;
    for expected in ["backlog", "task"] {
        i = skip_global_flags(args, i)?;
        if args.get(i).and_then(|a| a.to_str()) != Some(expected) {
            return None;
        }
        i = i.saturating_add(1);
    }
    let id_at = skip_global_flags(args, i)?;
    let token = args.get(id_at)?.to_str()?;
    (looks_like_task_id(token) && !is_task_subcommand_token(token)).then_some(id_at)
}

/// Advance `i` past global flags to the next command-position token, or
/// `None` when the chain ends first — at `--` (everything after it is a
/// child program's argv, never ours to rewrite) or at the end of argv.
///
/// Only flags the built tree marks `global` on the root command are
/// stepped over — the only tokens clap lets sit before a subcommand — with
/// `--flag value` consuming the value token and `--flag=value` needing no
/// second one. Any other token ends the skip: it is a command-position
/// token (or a typo clap will report itself). A non-UTF-8 token cannot be
/// a flag; it ends the skip the same way.
fn skip_global_flags(args: &[OsString], mut i: usize) -> Option<usize> {
    while let Some(arg) = args.get(i) {
        let Some(token) = arg.to_str() else {
            return Some(i);
        };
        if token == "--" {
            return None;
        }
        if let Some(long) = token.strip_prefix("--") {
            let (name, attached) = long.split_once('=').unwrap_or((long, ""));
            let Some(shape) = global_flag_shapes().iter().find(|f| f.long.as_deref() == Some(name))
            else {
                // Not one of the root's global flags: a command-position
                // token (a subcommand-level flag like `--plain`, or a
                // typo clap will report itself). The walk stops here.
                return Some(i);
            };
            let value_token = usize::from(attached.is_empty() && shape.takes_value);
            i = i.saturating_add(1).saturating_add(value_token);
            continue;
        }
        if token.starts_with('-') && token.len() > 1 {
            // A short cluster only counts while every char is a known
            // global short; the value follows as its own token when the
            // last char is a value-taking one.
            let shorts = token.chars().skip(1).collect::<Vec<char>>();
            if !shorts.iter().copied().all(|c| global_flag_shorts().contains(&c)) {
                return Some(i);
            }
            let value_token =
                usize::from(shorts.last().copied().is_some_and(global_flag_shorts_takes_value));
            i = i.saturating_add(1).saturating_add(value_token);
            continue;
        }
        return Some(i);
    }
    None
}

/// One of the root command's global flags: its long and/or short spelling,
/// and whether it consumes a value.
struct GlobalFlagShape {
    long: Option<String>,
    short: Option<char>,
    takes_value: bool,
}

/// The root's global flags, derived from the built command tree so a new
/// global arg is covered without editing a list.
fn global_flag_shapes() -> &'static Vec<GlobalFlagShape> {
    static SHAPES: OnceLock<Vec<GlobalFlagShape>> = OnceLock::new();
    SHAPES.get_or_init(|| {
        command_tree()
            .get_arguments()
            .filter(|arg| arg.is_global_set())
            .map(|arg| GlobalFlagShape {
                long: arg.get_long().map(str::to_string),
                short: arg.get_short(),
                takes_value: arg.get_action().takes_values(),
            })
            .collect()
    })
}

/// The short spellings of the root's global flags.
fn global_flag_shorts() -> &'static std::collections::HashSet<char> {
    static SHORTS: OnceLock<std::collections::HashSet<char>> = OnceLock::new();
    SHORTS.get_or_init(|| global_flag_shapes().iter().filter_map(|f| f.short).collect())
}

/// Is `short` a global flag that consumes a value (making the token after
/// its cluster that value)?
fn global_flag_shorts_takes_value(short: char) -> bool {
    global_flag_shapes().iter().any(|f| f.takes_value && f.short == Some(short))
}

/// Is `token` a name clap resolves to a `backlog task` subcommand (including
/// aliases and the implicit `help`)? Derived from the built command tree so a
/// new `BacklogTaskAction` variant is covered without editing a list.
fn is_task_subcommand_token(token: &str) -> bool {
    command_tree()
        .find_subcommand("backlog")
        .and_then(|backlog| backlog.find_subcommand("task"))
        .is_some_and(|task| {
            task.get_subcommands().any(|sub| {
                sub.get_name() == token || sub.get_all_aliases().any(|alias| alias == token)
            })
        })
}

/// Task-id-shaped per [`ops_backlog::store::task_id_key`]; a leading `-`
/// marks a flag, never an id.
fn looks_like_task_id(token: &str) -> bool {
    !token.starts_with('-') && ops_backlog::store::task_id_key(token).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stack default named like a builtin (or a builtin's
    /// alias) parses as the builtin and never runs as `ops <name>`. Pin
    /// that every stack's default command is reachable.
    #[test]
    fn every_stack_default_command_is_reachable() {
        use strum::IntoEnumIterator as _;
        let builtins = builtin_subcommand_names();
        for stack in Stack::iter() {
            for name in stack.default_commands_ref().keys() {
                assert!(
                    !builtins.contains(name),
                    "{} default `{name}` is shadowed by the builtin `ops {name}`",
                    stack.as_str()
                );
                let cli = Cli::parse_from(["ops", name.as_str()]);
                assert!(
                    matches!(cli.subcommand, Some(CoreSubcommand::External(_))),
                    "{} default `{name}` must parse as a config command",
                    stack.as_str()
                );
            }
        }
    }

    /// A config command named like a builtin or a builtin's
    /// alias is reported with the builtin that shadows it; a hook builtin's
    /// own config command is its input, not shadowed.
    #[test]
    fn shadowed_config_commands_names_the_builtin() {
        let config: ops_core::config::Config = toml::from_str(
            "[commands.init]\nprogram = \"echo\"\n\
             [commands.tw]\nprogram = \"echo\"\n\
             [commands.verify]\nprogram = \"echo\"\n\
             [commands.run-before-commit]\ncommands = [\"verify\"]\n",
        )
        .expect("config");
        assert_eq!(
            shadowed_config_commands(&config),
            vec![("init", "init"), ("tw", "trailing-whitespace")]
        );
    }

    #[test]
    fn builtin_names_cover_aliases_and_help() {
        let builtins = builtin_subcommand_names();
        for name in ["init", "trailing-whitespace", "tw", "eof", "help"] {
            assert!(builtins.contains(name), "missing {name} in {builtins:?}");
        }
    }

    // -- Subcommand parsing --

    #[test]
    fn parse_direct_external_subcommand() {
        let cli = Cli::parse_from(["ops", "verify"]);
        assert!(matches!(cli.subcommand, Some(CoreSubcommand::External(_))));
    }

    #[test]
    fn parse_direct_init_subcommand() {
        let cli = Cli::parse_from(["ops", "init"]);
        assert!(matches!(
            cli.subcommand,
            Some(CoreSubcommand::Init(InitArgs { force: false, .. }))
        ));
    }

    #[test]
    fn parse_extension_list_subcommand() {
        let cli = Cli::parse_from(["ops", "extension", "list"]);
        assert!(matches!(
            cli.subcommand,
            Some(CoreSubcommand::Extension { action: ExtensionAction::List })
        ));
    }

    #[test]
    fn parse_extension_show_subcommand() {
        let cli = Cli::parse_from(["ops", "extension", "show", "metadata"]);
        match cli.subcommand {
            Some(CoreSubcommand::Extension { action: ExtensionAction::Show { name } }) => {
                assert_eq!(name, Some("metadata".to_string()));
            }
            other => panic!("expected Extension Show, got {other:?}"),
        }
    }

    #[test]
    fn parse_extension_show_no_arg() {
        let cli = Cli::parse_from(["ops", "extension", "show"]);
        match cli.subcommand {
            Some(CoreSubcommand::Extension { action: ExtensionAction::Show { name } }) => {
                assert_eq!(name, None);
            }
            other => panic!("expected Extension Show with None, got {other:?}"),
        }
    }

    #[test]
    fn parse_no_subcommand() {
        let cli = Cli::parse_from(["ops"]);
        assert!(cli.subcommand.is_none());
    }

    #[test]
    fn parse_raw_flag() {
        let cli = Cli::try_parse_from(["ops", "--raw", "build"]).unwrap();
        assert!(cli.raw);
        assert!(cli.tap.is_none());
    }

    #[test]
    fn parse_raw_and_tap_conflicts() {
        let err = Cli::try_parse_from(["ops", "--raw", "--tap", "out.log", "build"])
            .expect_err("--raw and --tap must conflict");
        let msg = err.to_string();
        assert!(
            msg.contains("cannot be used with") || msg.contains("conflict"),
            "expected conflict error, got: {msg}"
        );
    }

    // -- preprocess_args --

    #[test]
    fn preprocess_args_strips_ops_prefix() {
        let args: Vec<OsString> = vec!["ops".into(), "ops".into(), "build".into()];
        let result = preprocess_args(args);
        assert_eq!(result, vec![OsString::from("ops"), OsString::from("build")]);
    }

    #[test]
    fn preprocess_args_preserves_all_after_ops() {
        let args: Vec<OsString> =
            vec!["ops".into(), "ops".into(), "run".into(), "mycommand".into()];
        let result = preprocess_args(args);
        assert_eq!(
            result,
            vec![OsString::from("ops"), OsString::from("run"), OsString::from("mycommand")]
        );
    }

    #[test]
    fn preprocess_args_no_change_without_ops() {
        let args: Vec<OsString> = vec!["ops".into(), "build".into()];
        let result = preprocess_args(args);
        assert_eq!(result, vec![OsString::from("ops"), OsString::from("build")]);
    }

    #[test]
    fn preprocess_args_single_arg_no_change() {
        let args: Vec<OsString> = vec!["ops".into()];
        let result = preprocess_args(args);
        assert_eq!(result, vec![OsString::from("ops")]);
    }

    // -- hide_irrelevant_commands --

    #[test]
    fn hide_irrelevant_commands_preserves_non_stack_commands() {
        // Build the clap command tree exactly once and
        // pre-compute the set of originally-hidden subcommand names instead
        // of calling `Cli::command()` inside the loop, which would
        // re-walk the entire derive metadata on every iteration.
        let original = Cli::command();
        let originally_hidden: std::collections::HashSet<String> = original
            .get_subcommands()
            .filter(|s| s.is_hide_set())
            .map(|s| s.get_name().to_string())
            .collect();
        let result = hide_irrelevant_commands(original, None);
        // Compute the set of stack-specific subcommand names once, then assert
        // that every *other* visible, non-hidden subcommand remains visible —
        // future non-stack built-ins are covered automatically without having
        // to edit this list.
        let stack_specific: std::collections::HashSet<&'static str> =
            stack_specific_commands().iter().map(|(n, _)| *n).collect();
        for sub in result.get_subcommands() {
            let name = sub.get_name();
            if stack_specific.contains(name) {
                continue;
            }
            // Skip subcommands that were already hidden before our call (clap
            // may ship internal hidden helpers); we only guarantee we don't
            // flip a previously-visible non-stack command to hidden.
            if originally_hidden.contains(name) {
                continue;
            }
            assert!(!sub.is_hide_set(), "{name} is not stack-specific and should remain visible");
        }
    }

    /// Pin the visibility of every name returned
    /// by `stack_specific_commands()` under a chosen `Option<Stack>`.
    /// Checking each name against a hand-written list would let a feature
    /// combo that drops every stack-specific subcommand run an empty loop
    /// and pass without checking anything.
    /// Sourcing the expected names from `stack_specific_commands()` covers
    /// future additions automatically and the up-front presence check
    /// fails loudly when no stack-specific subcommand is registered at
    /// all.
    #[cfg(feature = "stack-rust")]
    fn assert_stack_specific_visibility(stack: Option<Stack>) {
        let expected = stack_specific_commands();
        assert!(
            !expected.is_empty(),
            "stack_specific_commands() must register at least one entry under this feature set; nothing to check otherwise"
        );

        let result = hide_irrelevant_commands(Cli::command(), stack);
        let subcommand_names: std::collections::HashSet<String> =
            result.get_subcommands().map(|s| s.get_name().to_string()).collect();
        for (name, _) in expected {
            assert!(
                subcommand_names.contains(*name),
                "stack-specific subcommand {name:?} must be registered in the clap tree for this test to be meaningful: {subcommand_names:?}"
            );
        }

        for sub in result.get_subcommands() {
            let name = sub.get_name();
            let Some(&(_, required_stack)) = expected.iter().find(|(n, _)| *n == name) else {
                continue;
            };
            let should_be_visible = matches!(stack, Some(s) if s == required_stack);
            assert_eq!(
                sub.is_hide_set(),
                !should_be_visible,
                "{name} expected hide={} for stack={stack:?} (required={required_stack:?})",
                !should_be_visible
            );
        }
    }

    #[cfg(feature = "stack-rust")]
    #[test]
    fn hide_irrelevant_commands_no_stack_hides_stack_specific() {
        assert_stack_specific_visibility(None);
    }

    #[cfg(feature = "stack-rust")]
    #[test]
    fn hide_irrelevant_commands_matching_stack_shows() {
        assert_stack_specific_visibility(Some(Stack::Rust));
    }

    #[cfg(feature = "stack-rust")]
    #[test]
    fn hide_irrelevant_commands_wrong_stack_hides() {
        assert_stack_specific_visibility(Some(Stack::Go));
    }

    // -- parse subcommand edge cases --

    // `clippy-findings` is a survey beside the gate: `ops clippy` must still
    // resolve to the config-defined gate command, not the built-in.
    #[test]
    fn parse_clippy_stays_the_external_gate() {
        let cli = Cli::parse_from(["ops", "clippy"]);
        assert!(matches!(cli.subcommand, Some(CoreSubcommand::External(_))));
    }

    #[test]
    fn parse_clippy_findings_takes_lint_flags_after_double_dash() {
        let cli = Cli::parse_from(["ops", "clippy-findings", "--", "-W", "clippy::pedantic"]);
        match cli.subcommand {
            Some(CoreSubcommand::ClippyFindings(ClippyFindingsArgs {
                lint_flags,
                no_locked,
                no_all_features,
                no_default_features,
                features,
                schema_version,
            })) => {
                assert_eq!(lint_flags, ["-W", "clippy::pedantic"]);
                assert!(!no_locked && !no_all_features && !no_default_features);
                assert!(features.is_empty(), "expected empty: {features:?}");
                assert_eq!(schema_version, 2);
            }
            other => panic!("expected ClippyFindings, got {other:?}"),
        }
    }

    #[test]
    fn parse_clippy_findings_build_selection_flags() {
        let cli = Cli::parse_from([
            "ops",
            "clippy-findings",
            "--no-locked",
            "--no-all-features",
            "--no-default-features",
            "--features",
            "a,b",
            "--features",
            "c",
            "--schema-version",
            "1",
        ]);
        match cli.subcommand {
            Some(CoreSubcommand::ClippyFindings(ClippyFindingsArgs {
                lint_flags,
                no_locked,
                no_all_features,
                no_default_features,
                features,
                schema_version,
            })) => {
                assert!(lint_flags.is_empty(), "expected empty: {lint_flags:?}");
                assert!(no_locked && no_all_features && no_default_features);
                assert_eq!(features, ["a", "b", "c"]);
                assert_eq!(schema_version, 1);
            }
            other => panic!("expected ClippyFindings, got {other:?}"),
        }
    }

    #[test]
    fn parse_clippy_findings_rejects_unknown_schema_version() {
        for n in ["0", "3"] {
            assert!(Cli::try_parse_from(["ops", "clippy-findings", "--schema-version", n]).is_err());
        }
    }

    #[test]
    fn parse_dry_run_flag() {
        let cli = Cli::parse_from(["ops", "--dry-run", "build"]);
        assert!(cli.dry_run);
    }

    /// `-d` belongs to the backlog subcommand, not the (long-only) global
    /// dry-run: two args sharing one short would trip clap's duplicate-short
    /// debug assert, which is why the global dropped its short.
    #[test]
    fn parse_backlog_task_create_short_d_binds_description() {
        let cli = Cli::parse_from(["ops", "backlog", "task", "create", "-d", "the body", "T"]);
        let Some(CoreSubcommand::Backlog {
            action: Some(BacklogAction::Task { action: BacklogTaskAction::Create(create) }),
        }) = cli.subcommand
        else {
            panic!("must parse as backlog task create");
        };
        assert_eq!(create.title, "T");
        assert_eq!(create.description.as_deref(), Some("the body"));
        assert!(!cli.dry_run, "-d must not leak into the global dry-run");
    }

    /// `task create --parent <id>` parses onto the create args — the
    /// same-call link `task edit --parent` would otherwise need a second
    /// invocation for.
    #[test]
    fn parse_backlog_task_create_parent() {
        let cli = Cli::parse_from([
            "ops",
            "backlog",
            "task",
            "create",
            "--parent",
            "TASK-1764",
            "the child",
        ]);
        let Some(CoreSubcommand::Backlog {
            action: Some(BacklogAction::Task { action: BacklogTaskAction::Create(create) }),
        }) = cli.subcommand
        else {
            panic!("must parse as backlog task create");
        };
        assert_eq!(create.title, "the child");
        assert_eq!(create.parent.as_deref(), Some("TASK-1764"));
    }

    #[test]
    fn parse_tap_flag() {
        let cli = Cli::parse_from(["ops", "--tap", "out.log", "build"]);
        assert_eq!(cli.tap, Some(PathBuf::from("out.log")));
    }

    #[test]
    fn parse_junit_flag() {
        let cli = Cli::parse_from(["ops", "--junit", "report.xml", "build"]);
        assert_eq!(cli.junit, Some(PathBuf::from("report.xml")));
        assert!(Cli::parse_from(["ops", "build"]).junit.is_none());
    }

    #[test]
    fn parse_raw_and_junit_conflict() {
        let err = Cli::try_parse_from(["ops", "--raw", "--junit", "r.xml", "build"])
            .expect_err("--raw and --junit must conflict");
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn parse_no_tap_flag() {
        let cli = Cli::parse_from(["ops", "build"]);
        assert!(cli.tap.is_none());
    }

    #[test]
    fn parse_verbose_flag() {
        let cli = Cli::parse_from(["ops", "-v", "build"]);
        assert!(cli.verbose);
    }

    #[test]
    fn parse_about_with_refresh() {
        let cli = Cli::parse_from(["ops", "about", "--refresh"]);
        match cli.subcommand {
            Some(CoreSubcommand::About { refresh, action }) => {
                assert!(refresh);
                assert!(action.is_none());
            }
            other => panic!("expected About with refresh, got {other:?}"),
        }
    }

    #[test]
    fn parse_create_review_tasks() {
        let cli = Cli::parse_from(["ops", "backlog", "create-review-tasks"]);
        let Some(CoreSubcommand::Backlog {
            action: Some(BacklogAction::CreateReviewTasks { dry_run }),
        }) = cli.subcommand
        else {
            panic!("must parse as backlog create-review-tasks");
        };
        assert!(!dry_run);
    }

    /// The subcommand-local `--dry-run` (the `backlog cleanup` idiom, not
    /// the global flag) must reach the variant's field — the handler reads
    /// it there, never `cli.dry_run`.
    #[test]
    fn parse_create_review_tasks_dry_run() {
        let cli = Cli::parse_from(["ops", "backlog", "create-review-tasks", "--dry-run"]);
        let Some(CoreSubcommand::Backlog {
            action: Some(BacklogAction::CreateReviewTasks { dry_run }),
        }) = cli.subcommand
        else {
            panic!("must parse as backlog create-review-tasks");
        };
        assert!(dry_run);
    }

    #[test]
    fn parse_create_coderabbit_tasks() {
        let cli = Cli::parse_from([
            "ops",
            "backlog",
            "create-coderabbit-tasks",
            "--crate",
            "ops-core,ops-cli",
            "--crate",
            "ops",
            "--run",
            "--fresh",
            "--use-credits",
        ]);
        let Some(CoreSubcommand::Backlog {
            action:
                Some(BacklogAction::CreateCoderabbitTasks { crates, run, fresh, use_credits, dry_run }),
        }) = cli.subcommand
        else {
            panic!("must parse as backlog create-coderabbit-tasks");
        };
        assert_eq!(crates, ["ops-core", "ops-cli", "ops"]);
        assert!(run && fresh && use_credits && !dry_run);
    }

    /// `--fresh` and `--use-credits` only mean something to a review that
    /// runs now.
    #[test]
    fn coderabbit_review_flags_require_run() {
        for flag in ["--fresh", "--use-credits"] {
            assert!(
                Cli::try_parse_from(["ops", "backlog", "create-coderabbit-tasks", flag]).is_err(),
                "{flag} without --run must be rejected"
            );
        }
    }

    /// The global `--dry-run` spelled *before* the subcommand must still
    /// reach the backlog actions' local flag: clap propagates global args
    /// down, and the local field shares the global's arg id. Dispatch reads
    /// only the variant field, so this propagation is the contract that
    /// makes `ops --dry-run backlog create-review-tasks` a dry run — pin it
    /// before anyone "simplifies" the id coincidence away.
    #[test]
    fn global_dry_run_propagates_into_backlog_local_flags() {
        for argv in [
            ["ops", "--dry-run", "backlog", "create-review-tasks"].as_slice(),
            ["ops", "backlog", "create-review-tasks", "--dry-run"].as_slice(),
        ] {
            let cli = Cli::parse_from(argv);
            let Some(CoreSubcommand::Backlog {
                action: Some(BacklogAction::CreateReviewTasks { dry_run }),
            }) = cli.subcommand
            else {
                panic!("must parse as backlog create-review-tasks");
            };
            assert!(dry_run, "both spellings must set the local flag");
        }

        let cli = Cli::parse_from(["ops", "--dry-run", "backlog", "cleanup"]);
        let Some(CoreSubcommand::Backlog { action: Some(BacklogAction::Cleanup { dry_run, .. }) }) =
            cli.subcommand
        else {
            panic!("must parse as backlog cleanup");
        };
        assert!(dry_run, "cleanup shares the same propagation contract");

        let cli =
            Cli::parse_from(["ops", "--dry-run", "backlog", "create-coderabbit-tasks", "--run"]);
        let Some(CoreSubcommand::Backlog {
            action: Some(BacklogAction::CreateCoderabbitTasks { dry_run, .. }),
        }) = cli.subcommand
        else {
            panic!("must parse as backlog create-coderabbit-tasks");
        };
        assert!(dry_run, "create-coderabbit-tasks shares the same propagation contract");
    }

    #[test]
    fn parse_explain_names_and_json() {
        let cli = Cli::parse_from(["ops", "explain", "verify", "qa", "--json"]);
        let Some(CoreSubcommand::Explain(ExplainArgs { commands, json, tool_versions })) =
            cli.subcommand
        else {
            panic!("must parse as explain");
        };
        assert_eq!(commands, ["verify", "qa"]);
        assert!(json);
        assert!(!tool_versions);
        assert!(
            Cli::try_parse_from(["ops", "explain", "qa", "--tool-versions"]).is_err(),
            "--tool-versions only extends the JSON document"
        );
        assert!(matches!(
            Cli::parse_from(["ops", "explain", "qa", "--json", "--tool-versions"]).subcommand,
            Some(CoreSubcommand::Explain(ExplainArgs { tool_versions: true, .. }))
        ));
        assert!(
            Cli::try_parse_from(["ops", "explain"]).is_err(),
            "explain without a command must be rejected"
        );
    }

    /// `ops about modules` must continue to parse — it is
    /// the Go-idiomatic alias for the stack-aware project-units view
    /// (`AboutAction::Crates`).
    #[test]
    fn parse_about_modules_aliases_crates() {
        let cli = Cli::parse_from(["ops", "about", "modules"]);
        match cli.subcommand {
            Some(CoreSubcommand::About { action, .. }) => {
                assert!(matches!(action, Some(AboutAction::Crates { .. })));
            }
            other => panic!("expected About::Crates via modules alias, got {other:?}"),
        }
    }

    /// Under a build without the `sqlite` feature the
    /// `about code` subcommand must not appear in `about`'s help output —
    /// the binary cannot compute the stats so the CLI surface must reflect
    /// that. Mirrors the `Tools` gating already in place.
    #[cfg(not(feature = "sqlite"))]
    #[test]
    fn about_code_not_in_help_without_sqlite_feature() {
        let cmd = Cli::command();
        let about = cmd.find_subcommand("about").expect("about subcommand must exist");
        let names: Vec<&str> = about.get_subcommands().map(clap::Command::get_name).collect();
        assert!(
            !names.contains(&"code"),
            "about subcommands without sqlite must not include `code`: {names:?}"
        );
    }

    #[cfg(feature = "sqlite")]
    #[test]
    fn about_code_in_help_with_sqlite_feature() {
        let cmd = Cli::command();
        let about = cmd.find_subcommand("about").expect("about subcommand must exist");
        let names: Vec<&str> = about.get_subcommands().map(clap::Command::get_name).collect();
        assert!(
            names.contains(&"code"),
            "about subcommands with sqlite must include `code`: {names:?}"
        );
    }

    /// `about loc` is gated on `sqlite` exactly like `about code` — the
    /// region breakdown lives in the database, so a build without it must not
    /// offer a subcommand it cannot answer.
    #[cfg(not(feature = "sqlite"))]
    #[test]
    fn about_loc_not_in_help_without_sqlite_feature() {
        let cmd = Cli::command();
        let about = cmd.find_subcommand("about").expect("about subcommand must exist");
        let names: Vec<&str> = about.get_subcommands().map(clap::Command::get_name).collect();
        assert!(
            !names.contains(&"loc"),
            "about subcommands without sqlite must not include `loc`: {names:?}"
        );
    }

    #[cfg(feature = "sqlite")]
    #[test]
    fn about_loc_in_help_with_sqlite_feature() {
        let cmd = Cli::command();
        let about = cmd.find_subcommand("about").expect("about subcommand must exist");
        let names: Vec<&str> = about.get_subcommands().map(clap::Command::get_name).collect();
        assert!(
            names.contains(&"loc"),
            "about subcommands with sqlite must include `loc`: {names:?}"
        );
    }

    /// `ops about --help` shows only the one-line summaries of the
    /// subcommands, never the internal rationale behind a variant (clap
    /// folds every `///` line on a variant into the help text, so
    /// rationale lives in plain `//` comments on the enum).
    #[test]
    fn about_help_keeps_internal_rationale_out_of_user_facing_text() {
        let mut cmd = Cli::command();
        let about = cmd.find_subcommand_mut("about").expect("about subcommand must exist");
        let help = about.render_help().to_string();
        let long_help = about.render_long_help().to_string();
        for phrase in
            ["Gating the variant", "CLI surface honest", "duplicating dispatch", "stack-aware"]
        {
            assert!(
                !help.contains(phrase),
                "`ops about --help` leaks internal rationale ({phrase}):\n{help}"
            );
            assert!(
                !long_help.contains(phrase),
                "`ops about --help` (long) leaks internal rationale ({phrase}):\n{long_help}"
            );
        }
    }

    #[cfg(feature = "sqlite")]
    #[test]
    fn parse_about_loc() {
        let cli = Cli::parse_from(["ops", "about", "loc"]);
        match cli.subcommand {
            Some(CoreSubcommand::About { action, .. }) => {
                assert!(matches!(action, Some(AboutAction::Loc { .. })));
            }
            other => panic!("expected About::Loc, got {other:?}"),
        }
    }

    /// The machine-readable flags parse
    /// onto their subcommands.
    #[test]
    fn parse_about_json_flags() {
        let action_of = |args: &[&str]| match Cli::parse_from(args).subcommand {
            Some(CoreSubcommand::About { action, .. }) => action,
            other => panic!("expected About, got {other:?}"),
        };
        assert!(matches!(
            action_of(&["ops", "about", "crates", "--json"]),
            Some(AboutAction::Crates { json: true })
        ));
        assert!(matches!(
            action_of(&["ops", "about", "dependencies", "--json"]),
            Some(AboutAction::Dependencies {
                json: true,
                duplicates: false,
                include_dev: false,
                ..
            })
        ));
        assert!(matches!(
            action_of(&["ops", "about", "dependencies", "--duplicates"]),
            Some(AboutAction::Dependencies {
                json: false,
                duplicates: true,
                include_dev: false,
                ..
            })
        ));
        assert!(matches!(
            action_of(&["ops", "about", "dependencies", "--duplicates", "--include-dev"]),
            Some(AboutAction::Dependencies {
                json: false,
                duplicates: true,
                include_dev: true,
                ..
            })
        ));
        assert!(
            Cli::try_parse_from(["ops", "about", "dependencies", "--include-dev"]).is_err(),
            "--include-dev requires --duplicates"
        );
        match action_of(&[
            "ops",
            "about",
            "dependencies",
            "--duplicates",
            "--target",
            "x86_64-pc-windows-msvc",
            "--target",
            "wasm32-wasip1",
        ]) {
            Some(AboutAction::Dependencies { target, .. }) => {
                assert_eq!(target, ["x86_64-pc-windows-msvc", "wasm32-wasip1"]);
            }
            other => panic!("expected Dependencies, got {other:?}"),
        }
        assert!(
            Cli::try_parse_from(["ops", "about", "dependencies", "--target", "all"]).is_err(),
            "--target requires --duplicates"
        );
        assert!(matches!(
            action_of(&["ops", "about", "machine", "--json"]),
            Some(AboutAction::Machine { json: true })
        ));
    }

    #[cfg(feature = "sqlite")]
    #[test]
    fn parse_about_loc_json() {
        let cli = Cli::parse_from(["ops", "about", "loc", "--json"]);
        match cli.subcommand {
            Some(CoreSubcommand::About { action, .. }) => {
                assert!(matches!(action, Some(AboutAction::Loc { json: true })));
            }
            other => panic!("expected About::Loc, got {other:?}"),
        }
    }

    #[test]
    fn parse_about_setup() {
        let cli = Cli::parse_from(["ops", "about", "setup"]);
        match cli.subcommand {
            Some(CoreSubcommand::About { action, .. }) => {
                assert!(matches!(action, Some(AboutAction::Setup)));
            }
            other => panic!("expected About Setup, got {other:?}"),
        }
    }

    #[test]
    fn parse_theme_list() {
        let cli = Cli::parse_from(["ops", "theme", "list"]);
        assert!(matches!(
            cli.subcommand,
            Some(CoreSubcommand::Theme { action: ThemeAction::List })
        ));
    }

    #[test]
    fn parse_run_before_commit_with_changed_only() {
        let cli = Cli::parse_from(["ops", "run-before-commit", "--changed-only"]);
        match cli.subcommand {
            Some(CoreSubcommand::RunBeforeCommit { changed_only, action }) => {
                assert!(changed_only);
                assert!(action.is_none());
            }
            other => panic!("expected RunBeforeCommit, got {other:?}"),
        }
    }

    /// `run-before-push` does not accept `--changed-only`
    /// because no pre-push preflight exists. The flag previously parsed and
    /// silently no-op'd; clap now rejects it so the user is not misled.
    #[test]
    fn parse_run_before_push_changed_only_is_rejected() {
        let err = Cli::try_parse_from(["ops", "run-before-push", "--changed-only"])
            .expect_err("--changed-only must not parse for run-before-push");
        let msg = err.to_string();
        assert!(
            msg.contains("--changed-only") || msg.contains("unexpected"),
            "expected clap to reject the unknown flag, got: {msg}"
        );
    }

    #[test]
    fn parse_run_before_commit_install() {
        let cli = Cli::parse_from(["ops", "run-before-commit", "install"]);
        match cli.subcommand {
            Some(CoreSubcommand::RunBeforeCommit { action, .. }) => {
                assert!(matches!(action, Some(RunBeforeCommitAction::Install)));
            }
            other => panic!("expected RunBeforeCommit Install, got {other:?}"),
        }
    }

    #[test]
    fn preprocess_args_ops_only_at_second_position() {
        let args: Vec<OsString> = vec!["ops".into(), "build".into(), "ops".into()];
        let result = preprocess_args(args);
        assert_eq!(
            result,
            vec![OsString::from("ops"), OsString::from("build"), OsString::from("ops")]
        );
    }

    // -- expand_backlog_task_shorthand --

    fn expanded(argv: &[&str]) -> Vec<String> {
        let args: Vec<OsString> = argv.iter().map(OsString::from).collect();
        expand_backlog_task_shorthand(args)
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    /// `ops backlog task <id>` gains `view`; every id form the store's
    /// `task_id_key` accepts is rewritten, and trailing flags pass through.
    #[test]
    fn shorthand_inserts_view_before_every_id_form() {
        for id in ["1765", "TASK-1765", "task-1765", "1764.02", "TASK-1764.02", "TASK-0042"] {
            assert_eq!(
                expanded(&["ops", "backlog", "task", id, "--plain"]),
                vec!["ops", "backlog", "task", "view", id, "--plain"],
                "{id} must dispatch to view"
            );
        }
        // Global flags before the subcommand survive the rewrite.
        assert_eq!(
            expanded(&["ops", "--dry-run", "backlog", "task", "1765", "--json"]),
            vec!["ops", "--dry-run", "backlog", "task", "view", "1765", "--json"]
        );
    }

    /// Subcommand names keep priority — no id-shaped rewrite for them — and
    /// a non-id token passes through untouched to fail in clap with the
    /// same unrecognized-subcommand error as before.
    #[test]
    fn shorthand_leaves_subcommands_and_non_ids_alone() {
        for argv in [
            vec!["ops", "backlog", "task", "create", "T"],
            vec!["ops", "backlog", "task", "edit", "TASK-1", "-s", "Done"],
            vec!["ops", "backlog", "task", "list"],
            vec!["ops", "backlog", "task", "view", "TASK-1"],
            vec!["ops", "backlog", "task", "help"],
            vec!["ops", "backlog", "task", "1765-9999-foo"],
            vec!["ops", "backlog", "search", "1765"],
            vec!["ops", "backlog", "task"],
        ] {
            assert_eq!(expanded(&argv), argv, "{argv:?} must pass through unchanged");
        }
    }

    /// A flag directly after `task` is not an id, even a numeric one —
    /// `--plain` and the clap negative-number-ish `-1` stay flags.
    #[test]
    fn shorthand_never_treats_a_flag_as_an_id() {
        for argv in [
            vec!["ops", "backlog", "task", "--plain", "1765"],
            vec!["ops", "backlog", "task", "-1"],
        ] {
            assert_eq!(expanded(&argv), argv, "{argv:?} must pass through unchanged");
        }
    }

    /// A `backlog task <id>` sequence beyond the leading command chain is a
    /// child program's own argv and must pass through untouched — the
    /// rewrite must not hand a child program an inserted `view`. After a
    /// `--` passthrough (`ops lock review -- backlog task 1765 --plain`)
    /// and among another command's positionals (`ops run echo …`).
    #[test]
    fn shorthand_leaves_child_program_arguments_alone() {
        for argv in [
            vec!["ops", "lock", "review", "--", "backlog", "task", "1765", "--plain"],
            vec!["ops", "run", "echo", "backlog", "task", "1765"],
            vec!["ops", "--", "backlog", "task", "1765"],
        ] {
            assert_eq!(expanded(&argv), argv, "{argv:?} must pass through unchanged");
        }
    }

    /// Global flags before `backlog` — including a value-taking one in both
    /// spellings — do not hide the chain from the walk.
    #[test]
    fn shorthand_sees_through_leading_global_flags() {
        for argv in [
            vec!["ops", "--dry-run", "backlog", "task", "1765"],
            vec!["ops", "--tap", "out.log", "backlog", "task", "1765"],
            vec!["ops", "--tap=out.log", "backlog", "task", "1765"],
            vec!["ops", "-v", "backlog", "task", "1765"],
        ] {
            let mut expected = argv.clone();
            let at = argv.iter().position(|t| *t == "1765").expect("id token");
            expected.insert(at, "view");
            assert_eq!(expanded(&argv), expected, "{argv:?} must gain view");
        }
    }

    /// The rewritten argv parses as `task view` carrying the id and flags —
    /// the end-to-end contract `ops backlog task 1765 --plain` relies on.
    #[test]
    fn rewritten_argv_parses_as_view() {
        for (argv, plain, json) in [
            (vec!["ops", "backlog", "task", "1765", "--plain"], true, false),
            (vec!["ops", "backlog", "task", "TASK-1765", "--json"], false, true),
            (vec!["ops", "backlog", "task", "1764.02"], false, false),
        ] {
            let args: Vec<OsString> = argv.iter().map(OsString::from).collect();
            let cli = Cli::parse_from(expand_backlog_task_shorthand(args));
            let Some(CoreSubcommand::Backlog {
                action:
                    Some(BacklogAction::Task {
                        action: BacklogTaskAction::View { task_id, plain: p, json: j },
                    }),
            }) = cli.subcommand
            else {
                panic!("{argv:?} must parse as backlog task view");
            };
            assert_eq!(task_id, argv[3], "the id token is forwarded verbatim");
            assert_eq!((p, j), (plain, json), "{argv:?}: flags must land on view");
        }
    }
}
