// `forbid` (not the workspace `deny`): this crate parses untrusted plan JSON and
// must never admit a scoped `#[allow(unsafe_code)]`.
#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )
)]

mod describe;
/// Plan model deserialized from terraform's JSON plan format.
pub mod model;
/// Rendering of classified plans as summary, resource and output tables.
pub mod render;

// The crate root re-exports nothing, so every item has exactly one public path.
use crate::model::{Action, ClassifiedChange, Plan};
use crate::render::render_outputs_table;
use crate::render::render_resource_table;
use crate::render::render_summary_table;
use crate::render::{TableColor, TableWidth};

use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};

use anyhow::{bail, Context};

use crate::render::sanitize_terminal_text;

const DEFAULT_BINARY_PLAN: &str = ".ops/tfplan.binary";
const DEFAULT_JSON_PLAN: &str = ".ops/tfplan.json";

/// The canonical definition of every `ops plans` flag.
///
/// The CLI variant carries one `PlanOptions` and the dispatch arm forwards it
/// directly to `run_plan_pipeline`, so adding a new flag only edits this
/// struct.
///
/// `--json-file` selects a mode in which terraform never runs, so the flags
/// that only steer a terraform run (`--out`, `--json-out`, `--keep-plan` and
/// the passthrough arguments) conflict with it at parse time rather than
/// being accepted and silently ignored.
#[derive(clap::Args, Debug, Clone)]
pub struct PlanOptions {
    /// Read plan JSON from a file instead of running terraform. Use `-` for stdin.
    ///
    /// Conflicts with `--out`, `--json-out`, `--keep-plan` and passthrough
    /// arguments, which only apply when terraform runs.
    #[arg(
        long,
        value_name = "PATH",
        conflicts_with_all = ["out", "json_out", "keep_plan", "passthrough"]
    )]
    pub json_file: Option<String>,
    /// Binary plan output path (default: .ops/tfplan.binary).
    #[arg(long, value_name = "PATH")]
    pub out: Option<String>,
    /// JSON plan output path (default: .ops/tfplan.json).
    #[arg(long, value_name = "PATH")]
    pub json_out: Option<String>,
    /// Keep plan artifacts after summary.
    #[arg(long)]
    pub keep_plan: bool,
    /// Force non-TTY table styling.
    #[arg(long)]
    pub no_color: bool,
    /// Forward -detailed-exitcode to terraform plan and map exit codes.
    #[arg(long)]
    pub detailed_exitcode: bool,
    /// Show planned output value changes.
    #[arg(long)]
    pub show_outputs: bool,
    /// Arguments passed through to `terraform plan` (default mode only;
    /// rejected together with `--json-file`).
    ///
    /// `-out`, `-input`, `-detailed-exitcode` and `-json` are reserved by
    /// this pipeline and are rejected here; use `--out`,
    /// `--detailed-exitcode` or `--json-file` instead.
    #[arg(last = true)]
    pub passthrough: Vec<String>,
}

/// Deserializes a terraform plan document and classifies its changes.
///
/// # Errors
///
/// If `json` does not deserialize as a terraform plan document.
pub fn parse_and_classify(json: &str) -> anyhow::Result<(Plan, Vec<ClassifiedChange>)> {
    let plan: Plan = serde_json::from_str(json).context("failed to parse terraform plan JSON")?;
    let changes = classify_plan(&plan);
    Ok((plan, changes))
}

/// Whether at least one classified change is a real change (not `NoOp`).
#[must_use = "branch on the verdict to pick the exit path; it has no side effect"]
pub fn has_changes(classified: &[ClassifiedChange]) -> bool {
    classified.iter().any(|c| c.action.is_change())
}

/// Runs the plan pipeline against the process's own stdout.
///
/// # Errors
///
/// If the plan JSON cannot be read (stdin, file, or a `terraform` invocation
/// that fails or is not on `PATH`), is empty, or does not parse as a
/// terraform plan; if writing to the output sink fails; or if
/// `OPS_PLAN_JSON_MAX_BYTES` or `OPS_TERRAFORM_TIMEOUT_SECS` is set to anything
/// but a positive integer.
pub fn run_plan_pipeline(opts: &PlanOptions) -> anyhow::Result<ExitCode> {
    use std::io::IsTerminal;
    let width = TableWidth::for_terminal(std::io::stdout().is_terminal());
    let stdout = std::io::stdout();
    let mut handle = stdout.lock();
    run_plan_pipeline_to_with_tty(opts, &mut handle, width)
}

/// Runs the plan pipeline, writing the tables to `out` instead of global stdout.
///
/// Width probing stays off ([`TableWidth::Fixed`]) since an arbitrary writer is
/// not a terminal; TTY-backed writers should call [`run_plan_pipeline_to_with_tty`].
///
/// # Errors
///
/// If the plan JSON cannot be read (stdin, file, or a `terraform` invocation
/// that fails or is not on `PATH`), is empty, or does not parse as a
/// terraform plan; if writing to the output sink fails; or if
/// `OPS_PLAN_JSON_MAX_BYTES` or `OPS_TERRAFORM_TIMEOUT_SECS` is set to anything
/// but a positive integer.
pub fn run_plan_pipeline_to(
    opts: &PlanOptions,
    out: &mut dyn std::io::Write,
) -> anyhow::Result<ExitCode> {
    run_plan_pipeline_to_with_tty(opts, out, TableWidth::Fixed)
}

/// Runs the plan pipeline with the writer's TTY-ness (`width`) kept separate
/// from the colour preference (`opts.no_color`).
///
/// # Errors
///
/// If the plan JSON cannot be read (stdin, file, or a `terraform` invocation
/// that fails or is not on `PATH`), is empty, or does not parse as a
/// terraform plan; if writing to the output sink fails; or if
/// `OPS_PLAN_JSON_MAX_BYTES` or `OPS_TERRAFORM_TIMEOUT_SECS` is set to anything
/// but a positive integer.
pub fn run_plan_pipeline_to_with_tty(
    opts: &PlanOptions,
    out: &mut dyn std::io::Write,
    width: TableWidth,
) -> anyhow::Result<ExitCode> {
    run_plan_pipeline_code(opts, out, width).map(ExitCode::from)
}

/// Kept as `u8` because `ExitCode` has no `PartialEq`. The environment is
/// resolved once here and threaded down as [`PipelineEnv`].
fn run_plan_pipeline_code(
    opts: &PlanOptions,
    out: &mut dyn std::io::Write,
    width: TableWidth,
) -> anyhow::Result<u8> {
    run_plan_pipeline_code_with(opts, out, width, &PipelineEnv::from_env()?)
}

fn run_plan_pipeline_code_with(
    opts: &PlanOptions,
    out: &mut dyn std::io::Write,
    width: TableWidth,
    env: &PipelineEnv,
) -> anyhow::Result<u8> {
    // Recorded as created so cleanup runs on every exit path, not only success.
    let mut created: Vec<PathBuf> = Vec::new();
    let result = plan_pipeline_body(opts, out, width, &mut created, env);
    with_artifact_cleanup(opts, &created, result)
}

fn plan_pipeline_body(
    opts: &PlanOptions,
    out: &mut dyn std::io::Write,
    width: TableWidth,
    created: &mut Vec<PathBuf>,
    env: &PipelineEnv,
) -> anyhow::Result<u8> {
    let color = if opts.no_color { TableColor::Off } else { TableColor::On };

    let json_str = match opts.json_file.as_deref() {
        Some("-") => read_stdin(env.json_cap)?,
        Some(path) => read_json_file(path, env.json_cap)?,
        None => run_terraform_pipeline(opts, created, env)?,
    };

    if json_str.trim().is_empty() {
        bail!("plan JSON is empty");
    }

    let (plan, classified) = parse_and_classify(&json_str)?;

    let summary = render_summary_table(&classified, color);
    write!(out, "{summary}").context("write summary table")?;

    let changes_present = classified.iter().any(|c| c.action.is_change());
    if changes_present {
        let resources = render_resource_table(&classified, width, color);
        write!(out, "{resources}").context("write resource table")?;
    }

    if opts.show_outputs {
        if let Some(ref outputs) = plan.output_changes {
            if !outputs.is_empty() {
                let out_tbl = render_outputs_table(outputs, color);
                write!(out, "{out_tbl}").context("write outputs table")?;
            }
        }
    }

    let code = if opts.detailed_exitcode && changes_present { 2u8 } else { 0u8 };
    Ok(code)
}

/// Cleans up on both `Ok` and `Err`: any early exit after `terraform plan` would
/// otherwise leave the secret-bearing binary plan on disk.
fn with_artifact_cleanup<T>(
    opts: &PlanOptions,
    created: &[PathBuf],
    result: anyhow::Result<T>,
) -> anyhow::Result<T> {
    if !opts.keep_plan && opts.json_file.is_none() {
        cleanup_artifacts(created);
    }
    result
}

/// Classifies every resource change; an empty `actions` list fails closed as
/// [`Action::Unknown`] so `--detailed-exitcode` cannot hide it.
fn classify_plan(plan: &Plan) -> Vec<ClassifiedChange> {
    plan.resource_changes.as_ref().map_or_default(|rcs| {
        rcs.iter()
            .map(|rc| {
                let action = Action::classify(&rc.change.actions).unwrap_or_else(|| {
                    // Untrusted plan text that may reach a terminal.
                    tracing::warn!(
                        address = %sanitize_terminal_text(&rc.address),
                        "terraform resource change reports an empty `actions` list; \
                         surfacing as Unknown"
                    );
                    Action::Unknown
                });
                // Sanitized at ingress too: library callers may print it themselves.
                ClassifiedChange {
                    action,
                    address: sanitize_terminal_text(&rc.address),
                    resource_type: sanitize_terminal_text(rc.r#type.as_deref().unwrap_or_default()),
                    name: sanitize_terminal_text(rc.name.as_deref().unwrap_or_default()),
                    module: rc.module.as_deref().map(sanitize_terminal_text),
                    target: sanitize_terminal_text(&describe::target(rc)),
                    kind: sanitize_terminal_text(&describe::kind(rc)),
                    changed: describe::changed(rc, action)
                        .iter()
                        .map(|c| sanitize_terminal_text(c))
                        .collect(),
                    mode: rc
                        .mode
                        .as_deref()
                        .map_or_else(|| "managed".to_string(), sanitize_terminal_text),
                }
            })
            .collect()
    })
}

fn read_stdin(cap: u64) -> anyhow::Result<String> {
    read_capped(&mut std::io::stdin().lock(), "on stdin", cap)
}

/// The single capped reader for every plan-JSON ingress (file, stdin, `terraform
/// show -json`), so the cap cannot drift between them. Reads `cap + 1` bytes so
/// overage is detectable.
fn read_capped<R: std::io::Read>(reader: &mut R, source: &str, cap: u64) -> anyhow::Result<String> {
    use std::io::Read as _;
    let limit = cap.saturating_add(1);
    // Decide the cap on bytes before UTF-8 validation, or a multi-byte character
    // split at `cap + 1` reports bad UTF-8 instead of the cap.
    let mut bytes = Vec::new();
    reader
        .take(limit)
        .read_to_end(&mut bytes)
        .with_context(|| format!("failed to read plan JSON {source}"))?;
    // The `u64::MAX` fallback compares as over-cap: the safe direction.
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > cap {
        anyhow::bail!(
            "plan JSON {source} exceeds {cap} bytes (override via {PLAN_JSON_MAX_BYTES_ENV})"
        );
    }
    String::from_utf8(bytes)
        .map_err(|error| anyhow::anyhow!("plan JSON {source} is not valid UTF-8: {error}"))
}

/// Default plan-JSON cap; plans for large stacks routinely exceed 100 MB.
const DEFAULT_PLAN_JSON_MAX_BYTES: u64 = 256 * 1024 * 1024;
const PLAN_JSON_MAX_BYTES_ENV: &str = "OPS_PLAN_JSON_MAX_BYTES";

/// Bound on captured `terraform show -json` stderr; the rest is drained, not buffered.
const TERRAFORM_STDERR_MAX_BYTES: u64 = 8 * 1024;

/// Default wall-clock bound, in seconds, on each terraform child, so a hung
/// provider or credential prompt cannot wedge `ops plans` indefinitely.
const DEFAULT_TERRAFORM_TIMEOUT_SECS: u64 = 600;
const TERRAFORM_TIMEOUT_SECS_ENV: &str = "OPS_TERRAFORM_TIMEOUT_SECS";

/// The configured wall-clock bound (`OPS_TERRAFORM_TIMEOUT_SECS`).
///
/// # Errors
///
/// If the variable is set to anything but a positive integer.
fn terraform_timeout() -> anyhow::Result<std::time::Duration> {
    let secs = parse_positive_override(
        TERRAFORM_TIMEOUT_SECS_ENV,
        std::env::var_os(TERRAFORM_TIMEOUT_SECS_ENV),
    )?;
    Ok(std::time::Duration::from_secs(secs.unwrap_or(DEFAULT_TERRAFORM_TIMEOUT_SECS)))
}

/// Parses a positive-integer override from the raw value of env var `var`.
///
/// Unset or empty is `Ok(None)`; anything else invalid is an error, not a silent
/// fallback that would ignore the operator's setting.
///
/// # Errors
///
/// If `raw` is set, non-empty, and not a positive decimal integer.
fn parse_positive_override(
    var: &str,
    raw: Option<std::ffi::OsString>,
) -> anyhow::Result<Option<u64>> {
    let Some(raw) = raw.filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    raw.to_str().and_then(|s| s.parse::<u64>().ok()).filter(|&n| n > 0).map(Some).ok_or_else(|| {
        // Debug formatting escapes control characters in the echoed value.
        anyhow::anyhow!(
            "{var}={:?} is not a positive integer; set it to a whole number \
                 greater than zero, or unset it to use the default",
            raw.to_string_lossy()
        )
    })
}

/// Waits for a terraform child under the wall-clock bound, killing and reaping
/// it on expiry (an unreaped child keeps its pipes open).
fn wait_for_child(
    child: &mut std::process::Child,
    invocation: &str,
    timeout: std::time::Duration,
) -> anyhow::Result<std::process::ExitStatus> {
    match wait_timeout::ChildExt::wait_timeout(child, timeout) {
        Ok(Some(status)) => Ok(status),
        Ok(None) => {
            let _ = child.kill();
            let _ = child.wait();
            bail!(
                "`{invocation}` produced no result within {} seconds \
                 (override via {TERRAFORM_TIMEOUT_SECS_ENV})",
                timeout.as_secs(),
            );
        }
        Err(e) => Err(anyhow::Error::new(e).context(format!("waiting for `{invocation}` to exit"))),
    }
}

/// The configured plan-JSON byte cap (`OPS_PLAN_JSON_MAX_BYTES`).
///
/// # Errors
///
/// If the variable is set to anything but a positive integer.
fn plan_json_max_bytes() -> anyhow::Result<u64> {
    let bytes = parse_positive_override(
        PLAN_JSON_MAX_BYTES_ENV,
        std::env::var_os(PLAN_JSON_MAX_BYTES_ENV),
    )?;
    Ok(bytes.unwrap_or(DEFAULT_PLAN_JSON_MAX_BYTES))
}

/// Everything the pipeline reads from the environment, resolved once at entry.
/// Tests build it directly: a `setenv` racing a sibling's spawn is a data race.
#[derive(Debug, Clone)]
struct PipelineEnv {
    json_cap: u64,
    timeout: std::time::Duration,
    /// Tests point this at a stub script instead of mutating `PATH`.
    terraform_program: String,
}

impl PipelineEnv {
    /// Resolves documented env overrides, else defaults.
    ///
    /// # Errors
    ///
    /// If either override is set to anything but a positive integer.
    fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            json_cap: plan_json_max_bytes()?,
            timeout: terraform_timeout()?,
            terraform_program: "terraform".to_string(),
        })
    }
}

fn read_json_file(path: &str, cap: u64) -> anyhow::Result<String> {
    let expanded = shellexpand::full(path).with_context(|| format!("invalid path: {path}"))?;
    let mut file = std::fs::File::open(expanded.as_ref())
        .with_context(|| format!("failed to open plan JSON {path}"))?;
    read_capped(&mut file, &format!("at {path}"), cap)
}

/// Artifact paths expanded once, so cleanup deletes exactly what was written.
#[derive(Debug)]
struct ArtifactPaths {
    binary: PathBuf,
    json: PathBuf,
}

fn prepare_artifact_paths(opts: &PlanOptions) -> anyhow::Result<ArtifactPaths> {
    let binary = expand_path(opts.out.as_deref().unwrap_or(DEFAULT_BINARY_PLAN))?;
    let json = expand_path(opts.json_out.as_deref().unwrap_or(DEFAULT_JSON_PLAN))?;

    for (path, label) in [(&binary, "binary plan"), (&json, "JSON plan")] {
        let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) else {
            continue;
        };
        create_artifact_dir(parent)
            .with_context(|| format!("creating {label} artifact directory {}", parent.display()))?;
    }

    Ok(ArtifactPaths { binary, json })
}

/// The one symlink-refusal error, so wording and `ErrorKind` cannot drift.
fn symlink_refusal_error(path: &Path, what: &str, refusing: &str) -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        format!("{what} {} is a symlink; {refusing}", path.display()),
    )
}

/// Non-unix symlink/reparse-point probe; std has no portable `O_NOFOLLOW` there.
#[cfg(not(unix))]
fn symlink_probe_error(path: &Path, what: &str, refusing: &str) -> Option<std::io::Error> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() {
        return Some(symlink_refusal_error(path, what, refusing));
    }
    None
}

/// Creates the artifact directory at 0700 and verifies a pre-existing one: plan
/// artifacts are among the most secret-dense files a stack produces.
fn create_artifact_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        verify_artifact_dir(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)?;
        // No portable mode to inspect: refuse a symlink/reparse point only.
        if let Some(e) = symlink_probe_error(
            dir,
            "artifact directory",
            "refusing to stage plan artifacts through it",
        ) {
            return Err(e);
        }
        Ok(())
    }
}

/// Refuses a pre-existing artifact directory that is a symlink or group/other
/// writable: `DirBuilder::mode` only applies to directories it creates.
#[cfg(unix)]
fn verify_artifact_dir(dir: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    use std::os::unix::fs::PermissionsExt as _;

    let lstat = std::fs::symlink_metadata(dir)?;
    let file_type = lstat.file_type();
    if file_type.is_symlink() {
        return Err(symlink_refusal_error(
            dir,
            "artifact directory",
            "refusing to stage plan artifacts through it",
        ));
    }
    if !file_type.is_dir() {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            format!("artifact directory {} exists but is not a directory", dir.display()),
        ));
    }
    let mode = lstat.permissions().mode() & 0o7777;
    if mode & 0o022 != 0 {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!(
                "artifact directory {} is writable by other local principals (mode {:o}); refusing to write plan artifacts into it",
                dir.display(),
                mode & 0o777
            ),
        ));
    }
    Ok(())
}

/// Narrows an artifact terraform wrote under its own umask to 0600.
/// Best-effort: not worth failing the run for.
fn harden_artifact_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if let Err(e) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(
                    path = %path.display(),
                    error = %e,
                    "could not restrict terraform plan artifact permissions"
                );
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Creates the plan JSON at 0600 without following a pre-existing symlink.
///
/// `O_NOFOLLOW` turns a planted link into `ELOOP`, and the chmod runs on the
/// opened descriptor; the mode is set after opening since the file may exist.
/// The non-unix fallback probes then opens, an accepted check-then-act window.
fn write_plan_json(path: &Path, contents: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut open_opts = std::fs::OpenOptions::new();
    open_opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        open_opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(not(unix))]
    {
        // No portable O_NOFOLLOW: see the platform note on `write_plan_json`.
        if let Some(e) = symlink_probe_error(path, "plan JSON", "refusing to write through it") {
            return Err(e);
        }
    }
    let mut file = match open_opts.open(path) {
        Ok(file) => file,
        #[cfg(unix)]
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => {
            return Err(symlink_refusal_error(path, "plan JSON", "refusing to write through it"));
        }
        Err(e) => return Err(e),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(contents.as_bytes())
}

/// Flags this pipeline sets itself, each with the `ops plans` flag to use instead.
const RESERVED_PASSTHROUGH_FLAGS: [(&str, &str); 4] = [
    ("out", "use the `--out` flag so the pipeline reads back the plan it just wrote"),
    ("input", "the pipeline always runs terraform with -input=false and a null stdout"),
    ("detailed-exitcode", "use the `--detailed-exitcode` flag"),
    ("json", "use `--json-file` to supply plan JSON directly"),
];

/// Rejects passthrough arguments overriding a flag this pipeline owns.
///
/// Terraform honours the last occurrence, so a passthrough `-out` would make
/// `show -json` render a stale plan as the current one.
fn reject_reserved_passthrough(passthrough: &[String]) -> anyhow::Result<()> {
    for arg in passthrough {
        let Some(rest) = arg.strip_prefix('-') else {
            continue;
        };
        let rest = rest.strip_prefix('-').unwrap_or(rest);
        let name = rest.split('=').next().unwrap_or(rest);
        if let Some((flag, hint)) =
            RESERVED_PASSTHROUGH_FLAGS.iter().find(|(f, _)| f.eq_ignore_ascii_case(name))
        {
            bail!(
                "`-{flag}` is reserved by `ops plans` and cannot be passed through to `terraform plan`: {hint}"
            );
        }
    }
    Ok(())
}

/// Runs the default (non-`--json-file`) path and returns the plan JSON.
fn run_terraform_pipeline(
    opts: &PlanOptions,
    created: &mut Vec<PathBuf>,
    env: &PipelineEnv,
) -> anyhow::Result<String> {
    reject_reserved_passthrough(&opts.passthrough)?;
    let paths = prepare_artifact_paths(opts)?;
    run_terraform_plan(opts, &paths.binary, created, env)?;
    let json_str = capture_plan_json(&paths.binary, env)?;

    if opts.keep_plan {
        write_plan_json(&paths.json, &json_str)
            .with_context(|| format!("writing plan JSON to {}", paths.json.display()))?;
        created.push(paths.json);
    }

    Ok(json_str)
}

fn run_terraform_plan(
    opts: &PlanOptions,
    binary_path: &Path,
    created: &mut Vec<PathBuf>,
    env: &PipelineEnv,
) -> anyhow::Result<()> {
    let mut plan_cmd = std::process::Command::new(&env.terraform_program);
    plan_cmd
        .arg("plan")
        .arg(format!("-out={}", binary_path.display()))
        .arg("-input=false")
        .arg("-no-color");

    if opts.detailed_exitcode {
        plan_cmd.arg("-detailed-exitcode");
    }

    plan_cmd.args(&opts.passthrough);

    plan_cmd.stdout(Stdio::null()).stderr(Stdio::inherit());

    let mut child = ops_core::subprocess::spawn_child_locked(&mut plan_cmd).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            anyhow::anyhow!(
                "`terraform` binary not found on PATH.\n\
                 install it from https://developer.hashicorp.com/terraform/install"
            )
        } else {
            anyhow::Error::new(e).context("failed to run terraform plan")
        }
    })?;

    // Recorded once the process exists: terraform may leave a partial `-out` even
    // on failure, but a failed spawn must not delete a pre-existing `--out` file.
    created.push(binary_path.to_path_buf());

    let status = match wait_for_child(&mut child, "terraform plan", env.timeout) {
        Ok(status) => status,
        Err(error) => {
            // No usable exit status, but a partial artifact is as secret-dense.
            harden_artifact_permissions(binary_path);
            return Err(error);
        }
    };

    // Harden before interpreting the exit status: a failed plan can leave a
    // partial artifact behind.
    harden_artifact_permissions(binary_path);

    plan_status_result(opts.detailed_exitcode, ChildExit::from_status(status))
}

/// How a terraform child ended: with an exit code, or killed by a signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChildExit {
    Code(i32),
    /// The signal number, where the platform reports one.
    Signal(Option<i32>),
}

impl ChildExit {
    fn from_status(status: std::process::ExitStatus) -> Self {
        status.code().map_or_else(|| Self::Signal(exit_signal(status)), Self::Code)
    }

    fn failure_message(self, invocation: &str) -> String {
        match self {
            Self::Code(c) => format!("{invocation} failed with exit code {c}"),
            Self::Signal(Some(n)) => format!("{invocation} was terminated by signal {n}"),
            Self::Signal(None) => format!("{invocation} was terminated by a signal"),
        }
    }
}

#[cfg(unix)]
fn exit_signal(status: std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt as _;
    status.signal()
}

#[cfg(not(unix))]
const fn exit_signal(_status: std::process::ExitStatus) -> Option<i32> {
    None
}

/// Interprets `terraform plan`'s exit status: with `-detailed-exitcode`, 2 also
/// means success (changes present).
fn plan_status_result(detailed_exitcode: bool, exit: ChildExit) -> anyhow::Result<()> {
    let ok = match exit {
        ChildExit::Code(0) => true,
        ChildExit::Code(2) => detailed_exitcode,
        ChildExit::Code(_) | ChildExit::Signal(_) => false,
    };
    if ok {
        Ok(())
    } else {
        bail!("{}", exit.failure_message("terraform plan"));
    }
}

/// Captures the plan document via `terraform show -json`.
///
/// stdout goes through [`read_capped`] and stderr is bounded; both are read on
/// their own threads so the wall-clock bound covers a child that never writes.
fn capture_plan_json(binary_path: &Path, env: &PipelineEnv) -> anyhow::Result<String> {
    let mut cmd = std::process::Command::new(&env.terraform_program);
    cmd.args(["show", "-json"]).arg(binary_path).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = ops_core::subprocess::spawn_child_locked(&mut cmd)
        .context("failed to run `terraform show -json`")?;

    let mut stderr =
        child.stderr.take().context("`terraform show -json` stderr was not captured")?;
    let stderr_reader = std::thread::spawn(move || {
        use std::io::Read as _;
        let mut buf = Vec::new();
        let _ = (&mut stderr).take(TERRAFORM_STDERR_MAX_BYTES).read_to_end(&mut buf);
        // Drain the remainder so the child never blocks on a full pipe.
        let _ = std::io::copy(&mut stderr, &mut std::io::sink());
        buf
    });

    let mut stdout =
        child.stdout.take().context("`terraform show -json` stdout was not captured")?;
    let cap = env.json_cap;
    let stdout_reader =
        std::thread::spawn(move || read_capped(&mut stdout, "from `terraform show -json`", cap));

    let status = wait_for_child(&mut child, "terraform show -json", env.timeout)?;
    let stderr_bytes = stderr_reader.join().unwrap_or_default();
    let json_str = stdout_reader.join().unwrap_or_else(|_| {
        Err(anyhow::anyhow!("the `terraform show -json` stdout reader panicked"))
    })?;

    if status.success() {
        Ok(json_str)
    } else {
        Err(show_failure_error(ChildExit::from_status(status), &stderr_bytes))
    }
}

/// Builds the `terraform show -json` failure error; raw stderr, which can echo
/// credentials and `-var` values, goes only to `tracing::debug!`.
fn show_failure_error(exit: ChildExit, stderr: &[u8]) -> anyhow::Error {
    if !stderr.is_empty() {
        tracing::debug!(
            stderr = %String::from_utf8_lossy(stderr),
            "`terraform show -json` diagnostics (truncated to {TERRAFORM_STDERR_MAX_BYTES} bytes)"
        );
    }
    anyhow::anyhow!(
        "{}; its diagnostics were logged at debug level",
        exit.failure_message("`terraform show -json`")
    )
}

/// Shell-expands an artifact path, propagating failure: a literal fallback
/// would create a directory named `$UNSET` holding secrets.
fn expand_path(path: &str) -> anyhow::Result<PathBuf> {
    let expanded = shellexpand::full(path).with_context(|| format!("invalid path: {path}"))?;
    Ok(PathBuf::from(expanded.as_ref()))
}

/// Deletes only the artifacts this invocation created, never paths re-derived
/// from the flags (`--json-out` may name a pre-existing file).
fn cleanup_artifacts(created: &[PathBuf]) {
    for path in created {
        // No `exists()` probe: `remove_file` already reports `NotFound`, race-free.
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                // Operator-only detail: log it rather than `ui::note` it.
                tracing::warn!(
                    path = %path.display(),
                    error = %e,
                    "could not remove terraform plan artifact"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_opts() -> PlanOptions {
        PlanOptions {
            json_file: None,
            out: None,
            json_out: None,
            keep_plan: false,
            no_color: true,
            detailed_exitcode: false,
            show_outputs: false,
            passthrough: vec![],
        }
    }

    fn opts_for_fixture(path: &Path) -> PlanOptions {
        PlanOptions { json_file: Some(path.to_string_lossy().into_owned()), ..test_opts() }
    }

    fn stage_fixture(dir: &Path, contents: &str) -> PathBuf {
        let path = dir.join("plan.json");
        std::fs::write(&path, contents).unwrap();
        path
    }

    fn parse_cli(args: &[&str]) -> Result<PlanOptions, clap::Error> {
        #[derive(clap::Parser, Debug)]
        struct Cli {
            #[command(flatten)]
            opts: PlanOptions,
        }
        <Cli as clap::Parser>::try_parse_from(std::iter::once("plans").chain(args.iter().copied()))
            .map(|cli| cli.opts)
    }

    #[test]
    fn json_file_rejects_terraform_mode_flags() {
        for (extra, named) in [
            (&["--out", "x.binary"][..], "--out"),
            (&["--json-out", "x.json"][..], "--json-out"),
            (&["--keep-plan"][..], "--keep-plan"),
            (&["--", "-target=foo"][..], "passthrough"),
        ] {
            let mut args = vec!["--json-file", "plan.json"];
            args.extend_from_slice(extra);
            let err = parse_cli(&args).expect_err("conflicting flags must be rejected");
            assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict, "{extra:?}");
            let msg = err.to_string();
            assert!(msg.contains("--json-file"), "error must name --json-file: {msg}");
            assert!(msg.to_lowercase().contains(named), "error must name {named}: {msg}");
        }
    }

    #[test]
    fn json_file_accepts_mode_independent_flags() {
        let opts = parse_cli(&["--json-file", "plan.json", "--no-color", "--detailed-exitcode"])
            .expect("mode-independent flags combine with --json-file");
        assert_eq!(opts.json_file.as_deref(), Some("plan.json"));
        assert!(opts.no_color && opts.detailed_exitcode);

        let opts = parse_cli(&["--keep-plan", "--out", "x.binary", "--", "-target=foo"])
            .expect("terraform-mode flags parse without --json-file");
        assert_eq!(opts.passthrough, vec!["-target=foo"]);
    }

    #[test]
    fn parse_minimal_fixture() {
        let json = include_str!("../tests/fixtures/minimal.json");
        let (plan, changes) = parse_and_classify(json).expect("parse should succeed");
        assert_eq!(changes.len(), 3);

        let actions: Vec<Action> = changes.iter().map(|c| c.action).collect();
        assert!(actions.contains(&Action::Create));
        assert!(actions.contains(&Action::Delete));
        assert!(actions.contains(&Action::NoOp));
        assert!(plan.format_version.as_deref() == Some("1.2"), "format_version should be 1.2");
    }

    #[test]
    fn parse_replace_fixture() {
        let json = include_str!("../tests/fixtures/replace.json");
        let (_plan, changes) = parse_and_classify(json).expect("parse should succeed");
        assert_eq!(changes.len(), 2);

        let actions: Vec<Action> = changes.iter().map(|c| c.action).collect();
        assert!(actions.contains(&Action::Replace));
        assert!(actions.contains(&Action::Read));
    }

    #[test]
    fn parse_unknown_fixture_surfaces_unknown_action() {
        // Unrecognized actions must surface as `Action::Unknown`, not be filtered out.
        let json = include_str!("../tests/fixtures/unknown.json");
        let (_plan, changes) = parse_and_classify(json).expect("parse should succeed");
        let actions: Vec<Action> = changes.iter().map(|c| c.action).collect();
        assert_eq!(
            actions.iter().filter(|a| **a == Action::Unknown).count(),
            2,
            "both forget and import+update should surface as Unknown: {actions:?}"
        );
    }

    #[test]
    fn parse_empty_fixture() {
        let json = include_str!("../tests/fixtures/empty.json");
        let (_plan, changes) = parse_and_classify(json).expect("parse should succeed");
        assert!(changes.is_empty());
    }

    #[test]
    fn has_changes_true_when_create() {
        let changes = vec![ClassifiedChange {
            action: Action::Create,
            address: "test".into(),
            resource_type: "test".into(),
            name: "test".into(),
            module: None,
            target: String::new(),
            kind: "test".into(),
            changed: Vec::new(),
            mode: "managed".into(),
        }];
        assert!(has_changes(&changes));
    }

    #[test]
    fn classify_plan_strips_control_characters_from_change_fields() {
        let json = r#"{
            "format_version": "1.2",
            "resource_changes": [
                {
                    "address": "aws_instance.web\u001b[2K",
                    "mode": "man\raged",
                    "type": "aws_\u001b[1minstance",
                    "name": "web\rfake",
                    "module": "module.a\u0007b",
                    "change": { "actions": ["create"] }
                }
            ]
        }"#;
        let (_plan, changes) = parse_and_classify(json).expect("parse should succeed");
        let change = &changes[0];
        for field in [
            &change.address,
            &change.resource_type,
            &change.name,
            &change.mode,
            change.module.as_ref().unwrap(),
        ] {
            assert!(
                !field.chars().any(char::is_control),
                "control characters must be stripped: {field:?}"
            );
        }
        assert_eq!(change.resource_type, "aws_[1minstance");
        assert_eq!(change.name, "webfake");
        assert_eq!(change.mode, "managed");
    }

    #[test]
    fn classify_plan_reads_module_address_and_describes_changes() {
        let json = r#"{
            "format_version": "1.2",
            "resource_changes": [
                {
                    "address": "module.vm[\"vm1\"].oci_core_instance.instance",
                    "module_address": "module.vm[\"vm1\"]",
                    "type": "oci_core_instance",
                    "name": "instance",
                    "change": {
                        "actions": ["delete", "create"],
                        "before": { "display_name": "vm1" },
                        "replace_paths": [["source_details", "image_id"]]
                    }
                }
            ]
        }"#;
        let (_plan, changes) = parse_and_classify(json).expect("parse should succeed");
        let c = &changes[0];
        assert_eq!(c.module.as_deref(), Some("module.vm[\"vm1\"]"));
        assert_eq!(c.target, "vm1");
        assert_eq!(c.kind, "core instance");
        assert_eq!(c.changed, vec!["source_details.image_id"]);
    }

    #[test]
    fn classify_plan_surfaces_empty_actions_as_unknown() {
        let json = r#"{
            "format_version": "1.2",
            "resource_changes": [
                {
                    "address": "aws_instance.web",
                    "type": "aws_instance",
                    "name": "web",
                    "change": { "actions": [] }
                }
            ]
        }"#;
        let (_plan, changes) = parse_and_classify(json).expect("parse should succeed");
        assert_eq!(changes.len(), 1, "the entry must not be dropped");
        assert_eq!(changes[0].action, Action::Unknown);
        assert!(has_changes(&changes));

        let dir = tempfile::tempdir().unwrap();
        let path = stage_fixture(dir.path(), json);
        let opts = PlanOptions { detailed_exitcode: true, ..opts_for_fixture(&path) };
        let mut buf: Vec<u8> = Vec::new();
        let code = run_plan_pipeline_code(&opts, &mut buf, TableWidth::Fixed).expect("pipeline ok");
        assert_eq!(code, 2, "an unreadable change must not report 'no changes'");
        let rendered = String::from_utf8(buf).unwrap();
        assert!(rendered.contains("WARNING: 1 resource change(s)"), "banner missing: {rendered}");
        assert!(rendered.contains("unknown"), "unknown row missing: {rendered}");
    }

    #[test]
    fn read_json_file_rejects_oversized_payload() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.json");
        std::fs::write(&path, "x".repeat(1024)).unwrap();

        let result = read_json_file(path.to_string_lossy().as_ref(), 64);
        let err = result.expect_err("oversized plan JSON must error");
        let msg = format!("{err}");
        assert!(msg.contains("exceeds 64 bytes"), "error must name the cap, got: {msg}");
    }

    #[test]
    fn read_capped_rejects_over_cap_payload_from_every_source() {
        for source in ["on stdin", "at plan.json", "from `terraform show -json`"] {
            let mut reader = std::io::Cursor::new(vec![b'x'; 1024]);
            let err = read_capped(&mut reader, source, 64).expect_err("over-cap must error");
            let msg = format!("{err}");
            assert!(msg.contains(source), "error must name the source, got: {msg}");
            assert!(msg.contains("exceeds 64 bytes"), "error must name the cap, got: {msg}");
            assert!(
                msg.contains(PLAN_JSON_MAX_BYTES_ENV),
                "error must name the override env var, got: {msg}"
            );
        }
    }

    #[test]
    fn read_capped_reports_the_cap_when_the_cut_splits_a_multibyte_character() {
        // 62 ASCII bytes then `€`s: byte 65, the first past the cap, starts a
        // multi-byte sequence.
        let payload = format!("{}{}", "x".repeat(62), "€".repeat(8));
        let mut reader = std::io::Cursor::new(payload.into_bytes());
        let result = read_capped(&mut reader, "from `terraform show -json`", 64);
        let msg = format!("{}", result.expect_err("oversized payload must be a cap error"));
        assert!(
            msg.contains("exceeds 64 bytes"),
            "error must name the cap even when the cut splits a character, got: {msg}"
        );
        assert!(
            msg.contains(PLAN_JSON_MAX_BYTES_ENV),
            "error must name the override env var, got: {msg}"
        );
        assert!(
            !msg.contains("UTF-8"),
            "the multi-byte boundary must not surface as an encoding error, got: {msg}"
        );
    }

    #[test]
    fn read_capped_gives_non_utf8_under_the_cap_its_own_error() {
        let mut reader = std::io::Cursor::new(vec![0xff, 0xfe, 0x01]);
        let err = read_capped(&mut reader, "on stdin", DEFAULT_PLAN_JSON_MAX_BYTES)
            .expect_err("non-UTF-8 must error");
        let msg = format!("{err}");
        assert!(
            msg.contains("not valid UTF-8"),
            "error must name the encoding problem, got: {msg}"
        );
        assert!(msg.contains("on stdin"), "error must name the source, got: {msg}");
        assert!(
            !msg.contains("exceeds"),
            "an under-cap payload must not be reported as a cap error, got: {msg}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn write_plan_json_refuses_a_symlink_at_the_destination() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("exfil");
        std::fs::write(&target, "original contents").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();

        let link = dir.path().join("tfplan.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let err = write_plan_json(&link, "{\"secret\": true}")
            .expect_err("a symlinked destination must be refused");
        let msg = format!("{err}");
        assert!(
            msg.contains("symlink") && msg.contains(&link.display().to_string()),
            "error must name the symlink and the path, got: {msg}"
        );
        assert_eq!(
            std::fs::read_to_string(&target).unwrap(),
            "original contents",
            "the link target must not be written through"
        );
        let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o644, "the link target must keep its mode, not be chmod-ed to 0600");
    }

    #[cfg(unix)]
    #[test]
    fn a_shared_writable_artifact_directory_is_refused() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("shared");
        std::fs::create_dir(&shared).unwrap();
        std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o777)).unwrap();

        let opts = PlanOptions {
            out: Some(shared.join("tfplan.binary").display().to_string()),
            ..test_opts()
        };
        let err = prepare_artifact_paths(&opts)
            .expect_err("a shared-writable artifact directory must be refused");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("writable by other local principals"),
            "error must name the problem, got: {msg}"
        );
        assert!(
            msg.contains(&shared.display().to_string()),
            "error must name the directory, got: {msg}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_artifact_directory_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = dir.path().join("linked");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let opts = PlanOptions {
            out: Some(link.join("tfplan.binary").display().to_string()),
            ..test_opts()
        };
        let err = prepare_artifact_paths(&opts)
            .expect_err("a symlinked artifact directory must be refused");
        assert!(
            format!("{err:#}").contains("is a symlink"),
            "error must name the symlink, got: {err:#}"
        );
    }

    /// Writes the stub via `sh` so no fd open for writing leaks into a forked
    /// sibling test, which would make `execve` fail with `ETXTBSY`.
    #[cfg(unix)]
    fn write_stub(path: &std::path::Path, script: &str) {
        use std::io::Write as _;

        let mut child = ops_core::subprocess::spawn_child_locked(
            std::process::Command::new("/bin/sh")
                .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
                .arg(path)
                .stdin(std::process::Stdio::piped()),
        )
        .unwrap();
        // Dropping stdin closes the pipe so `cat` sees EOF.
        child.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
        assert!(child.wait().unwrap().success(), "writing stub {path:?}");
    }

    #[cfg(unix)]
    #[test]
    fn write_stub_writes_an_executable_script() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let stub = dir.path().join("stub");
        write_stub(&stub, "#!/bin/sh\necho \"$1\"\n");
        assert_eq!(std::fs::metadata(&stub).unwrap().permissions().mode() & 0o777, 0o755);
        let out = ops_core::subprocess::output_locked(std::process::Command::new(&stub).arg("hi"))
            .unwrap();
        assert_eq!(out.stdout, b"hi\n");
    }

    #[cfg(unix)]
    #[test]
    fn a_hung_terraform_plan_is_killed_cleaned_up_and_reported() {
        let dir = tempfile::tempdir().unwrap();
        // Some hosts create tempdirs 775, which the shared-writable check refuses.
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        // Stub: write the (partial) artifact, then never exit.
        let stub = dir.path().join("terraform");
        write_stub(&stub, "#!/bin/sh\nout=${2#-out=}\nprintf partial > \"$out\"\nexec sleep 600\n");

        let binary = dir.path().join("tfplan.binary");
        let opts = PlanOptions { out: Some(binary.display().to_string()), ..test_opts() };

        let mut out = Vec::new();
        let result = run_plan_pipeline_code_with(
            &opts,
            &mut out,
            TableWidth::Fixed,
            &PipelineEnv {
                json_cap: DEFAULT_PLAN_JSON_MAX_BYTES,
                timeout: std::time::Duration::from_secs(1),
                terraform_program: stub.display().to_string(),
            },
        );

        let msg = format!("{:#}", result.expect_err("a hung terraform plan must time out"));
        assert!(
            msg.contains("`terraform plan` produced no result within 1 seconds"),
            "error must name the invocation and the limit, got: {msg}"
        );
        assert!(
            msg.contains(TERRAFORM_TIMEOUT_SECS_ENV),
            "error must name the override env var, got: {msg}"
        );
        assert!(
            !binary.exists(),
            "artifact cleanup must remove the partial plan the hang stranded"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_hung_terraform_show_is_killed_cleaned_up_and_reported() {
        let dir = tempfile::tempdir().unwrap();
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let stub = dir.path().join("terraform");
        write_stub(
            &stub,
            "#!/bin/sh\nif [ \"$1\" = \"show\" ]; then exec sleep 600; fi\nout=${2#-out=}\nprintf partial > \"$out\"\nexit 0\n",
        );

        let binary = dir.path().join("tfplan.binary");
        let opts = PlanOptions { out: Some(binary.display().to_string()), ..test_opts() };

        let mut out = Vec::new();
        let result = run_plan_pipeline_code_with(
            &opts,
            &mut out,
            TableWidth::Fixed,
            &PipelineEnv {
                json_cap: DEFAULT_PLAN_JSON_MAX_BYTES,
                timeout: std::time::Duration::from_secs(1),
                terraform_program: stub.display().to_string(),
            },
        );

        let msg = format!("{:#}", result.expect_err("a hung show must time out"));
        assert!(
            msg.contains("`terraform show -json` produced no result within 1 seconds"),
            "error must name the invocation and the limit, got: {msg}"
        );
        assert!(!binary.exists(), "artifact cleanup must still remove the plan artifact");
    }

    #[test]
    fn read_capped_at_cap_returns_payload_unchanged() {
        let mut reader = std::io::Cursor::new(b"12345678".to_vec());
        let result = read_capped(&mut reader, "on stdin", 8);
        assert_eq!(result.expect("at-cap payload reads ok"), "12345678");
    }

    #[test]
    fn run_plan_pipeline_to_writes_to_supplied_buffer() {
        let dir = tempfile::tempdir().unwrap();
        let path = stage_fixture(dir.path(), include_str!("../tests/fixtures/minimal.json"));
        let opts = opts_for_fixture(&path);

        let mut buf: Vec<u8> = Vec::new();
        let _code = run_plan_pipeline_to(&opts, &mut buf).expect("pipeline ok");

        let out = String::from_utf8(buf).expect("utf-8");
        assert!(out.contains("Plan:"), "must contain summary line: {out}");
        assert!(out.contains("create"), "must contain create row: {out}");
        assert!(out.contains("delete"), "must contain delete row: {out}");
        // No-op rows are filtered from the resource table.
        assert!(!out.contains("aws_s3_bucket"), "no-op must be filtered: {out}");
    }

    #[test]
    fn detailed_exitcode_yields_two_when_changes_present() {
        let dir = tempfile::tempdir().unwrap();
        let path = stage_fixture(dir.path(), include_str!("../tests/fixtures/minimal.json"));
        let opts = PlanOptions { detailed_exitcode: true, ..opts_for_fixture(&path) };

        let mut buf: Vec<u8> = Vec::new();
        let code = run_plan_pipeline_code(&opts, &mut buf, TableWidth::Fixed).expect("pipeline ok");
        assert_eq!(code, 2, "changes present under --detailed-exitcode is 2");
    }

    #[test]
    fn exit_code_is_zero_without_changes_or_without_detailed_exitcode() {
        let dir = tempfile::tempdir().unwrap();

        let no_changes = dir.path().join("empty-plan.json");
        std::fs::write(&no_changes, include_str!("../tests/fixtures/empty.json")).unwrap();
        let opts = PlanOptions { detailed_exitcode: true, ..opts_for_fixture(&no_changes) };
        let mut buf: Vec<u8> = Vec::new();
        assert_eq!(
            run_plan_pipeline_code(&opts, &mut buf, TableWidth::Fixed).expect("pipeline ok"),
            0,
            "a no-op-only plan is 0 even under --detailed-exitcode"
        );

        let with_changes =
            stage_fixture(dir.path(), include_str!("../tests/fixtures/minimal.json"));
        let opts = opts_for_fixture(&with_changes);
        let mut buf: Vec<u8> = Vec::new();
        assert_eq!(
            run_plan_pipeline_code(&opts, &mut buf, TableWidth::Fixed).expect("pipeline ok"),
            0,
            "changes without --detailed-exitcode is 0"
        );
    }

    #[test]
    fn show_outputs_renders_the_outputs_table() {
        let dir = tempfile::tempdir().unwrap();
        let path = stage_fixture(dir.path(), include_str!("../tests/fixtures/outputs.json"));

        let opts = PlanOptions { show_outputs: true, ..opts_for_fixture(&path) };
        let mut buf: Vec<u8> = Vec::new();
        run_plan_pipeline_code(&opts, &mut buf, TableWidth::Fixed).expect("pipeline ok");
        let out = String::from_utf8(buf).expect("utf-8");
        assert!(out.contains("Output"), "outputs table header must appear: {out}");
        assert!(out.contains("db_password"), "output name must appear: {out}");

        // Without the flag the same fixture must not render it.
        let opts = opts_for_fixture(&path);
        let mut buf: Vec<u8> = Vec::new();
        run_plan_pipeline_code(&opts, &mut buf, TableWidth::Fixed).expect("pipeline ok");
        let out = String::from_utf8(buf).expect("utf-8");
        assert!(
            !out.contains("db_password"),
            "outputs table must be gated behind --show-outputs: {out}"
        );
    }

    #[test]
    fn empty_plan_json_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = stage_fixture(dir.path(), "   \n\t  ");
        let opts = opts_for_fixture(&path);
        let mut buf: Vec<u8> = Vec::new();
        let err = run_plan_pipeline_code(&opts, &mut buf, TableWidth::Fixed)
            .expect_err("whitespace-only plan JSON must error");
        assert!(
            format!("{err}").contains("plan JSON is empty"),
            "error must name the empty input, got: {err}"
        );
    }

    #[test]
    fn run_plan_pipeline_to_buffered_sink_is_terminal_width_independent() {
        let dir = tempfile::tempdir().unwrap();
        let path = stage_fixture(dir.path(), include_str!("../tests/fixtures/minimal.json"));

        let make_opts = || PlanOptions {
            // Colour enabled: width must still not be probed.
            no_color: false,
            ..opts_for_fixture(&path)
        };

        let mut buf_a: Vec<u8> = Vec::new();
        let _code = run_plan_pipeline_to(&make_opts(), &mut buf_a).expect("pipeline ok");
        let mut buf_b: Vec<u8> = Vec::new();
        let _code = run_plan_pipeline_to(&make_opts(), &mut buf_b).expect("pipeline ok");

        assert_eq!(
            buf_a, buf_b,
            "byte-identical output is required across runs for a buffered sink"
        );

        let mut buf_c: Vec<u8> = Vec::new();
        let _code = run_plan_pipeline_to_with_tty(&make_opts(), &mut buf_c, TableWidth::Fixed)
            .expect("pipeline ok");
        assert_eq!(buf_a, buf_c, "run_plan_pipeline_to must default to TableWidth::Fixed");
    }

    #[test]
    fn has_changes_false_when_only_noop() {
        let changes = vec![ClassifiedChange {
            action: Action::NoOp,
            address: "test".into(),
            resource_type: "test".into(),
            name: "test".into(),
            module: None,
            target: String::new(),
            kind: "test".into(),
            changed: Vec::new(),
            mode: "managed".into(),
        }];
        assert!(!has_changes(&changes));
    }

    #[test]
    fn has_changes_false_when_empty() {
        assert!(!has_changes(&[]));
    }

    #[test]
    fn artifacts_are_cleaned_up_on_the_error_path() {
        let dir = tempfile::tempdir().unwrap();
        let artifact = dir.path().join("tfplan.binary");
        std::fs::write(&artifact, b"binary plan").unwrap();

        let opts = test_opts();
        let created = vec![artifact.clone()];
        let result: anyhow::Result<()> = Err(anyhow::anyhow!("plan JSON is empty"));

        let out = with_artifact_cleanup(&opts, &created, result);
        assert!(out.is_err(), "the original error must be preserved");
        assert!(!artifact.exists(), "artifact must be removed on the error path");
    }

    #[test]
    fn artifacts_survive_the_error_path_under_keep_plan() {
        let dir = tempfile::tempdir().unwrap();
        let artifact = dir.path().join("tfplan.binary");
        std::fs::write(&artifact, b"binary plan").unwrap();

        let opts = PlanOptions { keep_plan: true, ..test_opts() };
        let created = vec![artifact.clone()];
        let result: anyhow::Result<()> = Err(anyhow::anyhow!("plan JSON is empty"));

        let out = with_artifact_cleanup(&opts, &created, result);
        assert!(out.is_err());
        assert!(artifact.exists(), "--keep-plan must retain the artifact even when the run failed");
    }

    #[test]
    fn pre_existing_json_out_survives_a_run_that_never_wrote_it() {
        let dir = tempfile::tempdir().unwrap();
        let notes = dir.path().join("notes.json");
        std::fs::write(&notes, b"the user's own file").unwrap();
        let artifact = dir.path().join("tfplan.binary");
        std::fs::write(&artifact, b"binary plan").unwrap();

        let opts =
            PlanOptions { json_out: Some(notes.to_string_lossy().into_owned()), ..test_opts() };
        // Only the binary plan was actually created by this run.
        let created = vec![artifact.clone()];
        with_artifact_cleanup(&opts, &created, Ok(())).expect("cleanup path returns Ok");

        assert!(!artifact.exists(), "our own artifact is still removed");
        assert!(notes.exists(), "a file this run never wrote must not be deleted");
        assert_eq!(std::fs::read(&notes).unwrap(), b"the user's own file");
    }

    #[test]
    fn cleanup_of_a_missing_artifact_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("never-created.binary");
        cleanup_artifacts(std::slice::from_ref(&missing));
        assert!(!missing.exists());
    }

    #[cfg(unix)]
    #[test]
    fn unix_artifacts_are_created_with_owner_only_permissions() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let artifact_dir = dir.path().join("nested/.ops");
        create_artifact_dir(&artifact_dir).expect("dir creation ok");
        let dir_mode = std::fs::metadata(&artifact_dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(dir_mode, 0o700, "artifact directory must be 0700");

        let json_path = artifact_dir.join("tfplan.json");
        write_plan_json(&json_path, "{}").expect("json write ok");
        let file_mode = std::fs::metadata(&json_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(file_mode, 0o600, "plan JSON must be 0600");
        assert_eq!(std::fs::read_to_string(&json_path).unwrap(), "{}");

        // The binary plan is written by terraform under its own umask, so
        // it is narrowed afterwards rather than at creation.
        let binary_path = artifact_dir.join("tfplan.binary");
        std::fs::write(&binary_path, b"binary plan").unwrap();
        std::fs::set_permissions(&binary_path, std::fs::Permissions::from_mode(0o644)).unwrap();
        harden_artifact_permissions(&binary_path);
        let binary_mode = std::fs::metadata(&binary_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(binary_mode, 0o600, "binary plan must be narrowed to 0600");

        // A missing artifact is not an error worth failing the run for.
        harden_artifact_permissions(&artifact_dir.join("absent.binary"));
    }

    #[test]
    fn artifact_directory_errors_name_the_path_and_the_role() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let blocked = blocker.join("sub");
        let usable = dir.path().join("ok");

        let opts = PlanOptions {
            out: Some(blocked.join("tfplan.binary").to_string_lossy().into_owned()),
            json_out: Some(usable.join("tfplan.json").to_string_lossy().into_owned()),
            ..test_opts()
        };
        let err = prepare_artifact_paths(&opts).expect_err("unwritable parent must error");
        let msg = format!("{err}");
        assert!(
            msg.contains(&blocked.display().to_string()),
            "error must name the path, got: {msg}"
        );
        assert!(
            msg.contains("binary plan artifact directory"),
            "error must name which artifact it was for, got: {msg}"
        );

        let opts = PlanOptions {
            out: Some(usable.join("tfplan.binary").to_string_lossy().into_owned()),
            json_out: Some(blocked.join("tfplan.json").to_string_lossy().into_owned()),
            ..test_opts()
        };
        let msg =
            format!("{}", prepare_artifact_paths(&opts).expect_err("unwritable parent must error"));
        assert!(
            msg.contains("JSON plan artifact directory"),
            "the two directory errors must be distinguishable, got: {msg}"
        );
    }

    #[test]
    fn unexpandable_paths_error_identically_for_out_and_json_file() {
        let unexpandable = "$OPS_TFPLAN_DEFINITELY_UNSET_1948/plan.binary";

        let opts = PlanOptions { out: Some(unexpandable.to_string()), ..test_opts() };
        let out_msg = format!(
            "{}",
            prepare_artifact_paths(&opts).expect_err("unexpandable --out must error")
        );
        assert!(
            out_msg.contains("invalid path"),
            "--out must report an invalid path, got: {out_msg}"
        );
        assert!(
            out_msg.contains(unexpandable),
            "the message must quote the offending value, got: {out_msg}"
        );

        let json_msg = format!(
            "{}",
            read_json_file(unexpandable, DEFAULT_PLAN_JSON_MAX_BYTES)
                .expect_err("unexpandable --json-file must error")
        );
        assert!(
            json_msg.contains("invalid path"),
            "--json-file must report an invalid path, got: {json_msg}"
        );

        // And nothing was created under the literal variable reference.
        assert!(!Path::new("$OPS_TFPLAN_DEFINITELY_UNSET_1948").exists());
    }

    #[test]
    fn show_failure_error_omits_the_captured_stderr_body() {
        let stderr = b"Error: invalid provider credentials: AKIAIOSFODNN7EXAMPLE / wJalrXUtnFEMI";
        let msg = format!("{}", show_failure_error(ChildExit::Code(1), stderr));
        assert!(
            !msg.contains("AKIAIOSFODNN7EXAMPLE"),
            "the secret-bearing stderr body must not appear: {msg}"
        );
        assert!(
            !msg.contains("invalid provider credentials"),
            "no part of the stderr body may appear: {msg}"
        );
        assert!(msg.contains("exit code 1"), "the exit status must be reported: {msg}");

        let signalled = format!("{}", show_failure_error(ChildExit::Signal(Some(9)), b""));
        assert!(
            signalled.contains("terminated by signal 9"),
            "a signalled child must still be described: {signalled}"
        );
    }

    #[test]
    fn reserved_passthrough_flags_are_rejected() {
        for (arg, expected) in [
            ("-out=elsewhere.tfplan", "--out"),
            ("--out", "--out"),
            ("-input=true", "-input=false"),
            ("-detailed-exitcode", "--detailed-exitcode"),
            ("-json", "--json-file"),
        ] {
            let err = reject_reserved_passthrough(&[arg.to_string()])
                .expect_err("reserved flag must be rejected");
            let msg = format!("{err}");
            assert!(
                msg.contains("reserved by `ops plans`"),
                "{arg} must be reported as reserved, got: {msg}"
            );
            assert!(msg.contains(expected), "{arg} must point at {expected}, got: {msg}");
        }
    }

    #[test]
    fn ordinary_passthrough_flags_are_allowed() {
        let args = [
            "-var".to_string(),
            "env=prod".to_string(),
            "-target=aws_instance.web".to_string(),
            "-refresh=false".to_string(),
            "-parallelism=4".to_string(),
        ];
        reject_reserved_passthrough(&args).expect("non-reserved passthrough must be allowed");
    }

    #[test]
    fn reserved_passthrough_is_rejected_before_terraform_runs() {
        let dir = tempfile::tempdir().unwrap();
        let opts = PlanOptions {
            out: Some(dir.path().join("tfplan.binary").display().to_string()),
            json_out: Some(dir.path().join("tfplan.json").display().to_string()),
            passthrough: vec!["-out=elsewhere.tfplan".to_string()],
            ..test_opts()
        };
        let mut created = Vec::new();
        let env = PipelineEnv {
            json_cap: DEFAULT_PLAN_JSON_MAX_BYTES,
            timeout: std::time::Duration::from_secs(DEFAULT_TERRAFORM_TIMEOUT_SECS),
            terraform_program: "terraform".to_string(),
        };
        let err = run_terraform_pipeline(&opts, &mut created, &env)
            .expect_err("reserved flag must error");
        assert!(format!("{err}").contains("reserved by `ops plans`"));
        assert!(created.is_empty(), "nothing may be recorded as created before terraform runs");
    }

    #[test]
    fn plan_status_interpretation_matches_terraform_exit_codes() {
        plan_status_result(true, ChildExit::Code(0)).expect("detailed 0 is success");
        plan_status_result(true, ChildExit::Code(2)).expect("detailed 2 is success");
        plan_status_result(false, ChildExit::Code(0)).expect("plain 0 is success");

        let err = plan_status_result(true, ChildExit::Code(1)).expect_err("detailed 1 is failure");
        assert!(format!("{err}").contains("exit code 1"));

        // Without -detailed-exitcode, 2 is a plain failure.
        let err = plan_status_result(false, ChildExit::Code(2)).expect_err("plain 2 is failure");
        assert!(format!("{err}").contains("exit code 2"));

        // A signalled child reports the signal, never a fabricated exit code,
        // under either interpretation.
        for detailed in [false, true] {
            let err = plan_status_result(detailed, ChildExit::Signal(Some(9)))
                .expect_err("signalled child is failure");
            let msg = format!("{err}");
            assert!(msg.contains("terminated by signal 9"), "{msg}");
            assert!(!msg.contains("exit code"), "no exit code may be invented: {msg}");
        }
        let err = plan_status_result(false, ChildExit::Signal(None))
            .expect_err("signalled child is failure");
        assert!(format!("{err}").contains("terminated by a signal"));
    }

    #[cfg(unix)]
    #[test]
    fn child_exit_reads_the_terminating_signal() {
        use std::os::unix::process::ExitStatusExt as _;
        // Raw wait status 9: terminated by SIGKILL, no exit code.
        let status = std::process::ExitStatus::from_raw(9);
        assert_eq!(ChildExit::from_status(status), ChildExit::Signal(Some(9)));
        // Raw wait status 0x0100: exited with code 1.
        let status = std::process::ExitStatus::from_raw(0x0100);
        assert_eq!(ChildExit::from_status(status), ChildExit::Code(1));
    }

    #[test]
    fn parse_positive_override_accepts_unset_empty_and_positive_values() {
        let var = PLAN_JSON_MAX_BYTES_ENV;
        assert_eq!(parse_positive_override(var, None).unwrap(), None);
        assert_eq!(parse_positive_override(var, Some("".into())).unwrap(), None);
        assert_eq!(parse_positive_override(var, Some("600".into())).unwrap(), Some(600));
    }

    #[test]
    fn parse_positive_override_rejects_invalid_values_naming_variable_and_value() {
        let var = TERRAFORM_TIMEOUT_SECS_ENV;
        for bad in ["512MB", "1e9", " 600", "0", "-1"] {
            let err = parse_positive_override(var, Some(bad.into()))
                .expect_err("an invalid override must be rejected");
            let msg = format!("{err}");
            assert!(msg.contains(var), "error must name {var}: {msg}");
            assert!(msg.contains(&format!("{bad:?}")), "error must echo {bad:?}: {msg}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn parse_positive_override_rejects_non_utf8_value() {
        use std::os::unix::ffi::OsStringExt as _;
        let raw = std::ffi::OsString::from_vec(vec![0x36, 0xff, 0x30]);
        let err = parse_positive_override(PLAN_JSON_MAX_BYTES_ENV, Some(raw))
            .expect_err("a non-UTF-8 override must be rejected");
        assert!(format!("{err}").contains(PLAN_JSON_MAX_BYTES_ENV));
    }
}
