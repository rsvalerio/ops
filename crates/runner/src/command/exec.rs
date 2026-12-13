//! Async command execution: running a built [`tokio::process::Command`],
//! capturing output, emitting [`RunnerEvent`]s, and applying timeouts.
//!
//! Captured steps get `stdin` = [`Stdio::null()`]: a prompt would go to the
//! captured pipe, and parallel children would race for fd 0. Interactive
//! commands must use `--raw` ([`exec_command_raw`]), which inherits stdio.
//!
//! Commands run from `.ops.toml` unsanitized, under the same trust model as
//! `make`. `env` values reach child processes (and `ps`), so secrets belong in
//! the OS environment, not the config;
//! [`warn_if_sensitive_env`](super::secret_patterns::warn_if_sensitive_env)
//! flags likely ones.

use super::abort::AbortSignal;
use super::build::{build_command_async, CwdEscapePolicy, WorkspaceCanonicalCache};
use super::events::RunnerEvent;
use super::process_group::{configure_process_group, ChildGroup};
use super::results::{CommandOutput, StepResult};
use ops_core::config::{CommandId, ExecCommandSpec};
use ops_core::expand::Variables;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};
#[cfg(test)]
use tokio::process::Command;
use tokio::sync::{mpsc, watch};

/// Await a future with an optional timeout, mapping elapsed timeouts to an
/// `io::ErrorKind::TimedOut` with a unified "timed out after Ns" message.
async fn await_with_timeout<F, T>(future: F, timeout: Option<Duration>) -> Result<T, std::io::Error>
where
    F: std::future::Future<Output = Result<T, std::io::Error>>,
{
    // Both arms move and await `future`, which `map_or_else` closures cannot do.
    #[allow(clippy::option_if_let_else)]
    if let Some(t) = timeout {
        match tokio::time::timeout(t, future).await {
            Ok(result) => result,
            Err(_) => Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("timed out after {}s", t.as_secs()),
            )),
        }
    } else {
        future.await
    }
}

/// Run a future with an optional timeout, returning its elapsed duration.
async fn run_with_timeout<F, T>(
    future: F,
    timeout: Option<Duration>,
) -> (Result<T, std::io::Error>, Duration)
where
    F: std::future::Future<Output = Result<T, std::io::Error>>,
{
    let start = Instant::now();
    let result = await_with_timeout(future, timeout).await;
    (result, start.elapsed())
}

/// Read up to `cap` bytes from `reader`, then sink and count the rest, bounding
/// peak memory near `cap`.
///
/// Returns early with the bytes so far once `stop` turns `true`, so a pipe held
/// open from outside the step can be abandoned without losing captured output.
async fn read_capped<R: AsyncRead + Unpin>(
    reader: R,
    cap: usize,
    mut stop: watch::Receiver<bool>,
) -> std::io::Result<(Vec<u8>, u64)> {
    // A dropped sender means `spawn_capped` itself was dropped, which aborts
    // this task through its `JoinSet`; until then, never stop on its own.
    let stopped = async move {
        if stop.wait_for(|stop| *stop).await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    tokio::pin!(stopped);
    let mut head = Vec::new();
    // `u64::MAX` is `take`'s "no limit", the right saturation for a wider `usize`.
    let mut limited = reader.take(u64::try_from(cap).unwrap_or(u64::MAX));
    // `read_to_end` appends to `head` as it reads, so stopping it midway
    // keeps every byte read so far.
    let finished = tokio::select! {
        read = limited.read_to_end(&mut head) => Some(read),
        () = &mut stopped => None,
    };
    match finished {
        Some(read) => {
            read?;
        }
        None => return Ok((head, 0)),
    }
    let mut inner = limited.into_inner();
    let mut sink = CountingSink::default();
    let copied = tokio::select! {
        copied = tokio::io::copy(&mut inner, &mut sink) => Some(copied),
        () = &mut stopped => None,
    };
    match copied {
        Some(copied) => Ok((head, copied?)),
        None => Ok((head, sink.0)),
    }
}

/// An async sink that counts the bytes written to it, so a stopped discard
/// still reports what it dropped.
#[derive(Default)]
struct CountingSink(u64);

impl tokio::io::AsyncWrite for CountingSink {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        // `usize` is never wider than `u64` on supported targets.
        self.0 = self.0.saturating_add(u64::try_from(buf.len()).unwrap_or(u64::MAX));
        std::task::Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

/// Outcome of one drain task: the join result wrapping the read result.
type DrainOutcome = Result<std::io::Result<(Vec<u8>, u64)>, tokio::task::JoinError>;

/// How long the post-exit pipe drain may run before the step is assumed to be
/// held open by an orphan.
///
/// `child.wait()` returning does not close the pipes: a grandchild that inherited
/// the write end keeps them open, and without a bound the plan hangs. Expiry kills
/// that descendant; override via [`DRAIN_GRACE_ENV`].
const DEFAULT_POST_EXIT_DRAIN_GRACE_SECS: u64 = 5;

/// Override for [`DEFAULT_POST_EXIT_DRAIN_GRACE_SECS`], in whole seconds; invalid
/// values fall back or clamp with a warning, like `OPS_MAX_PARALLEL`.
const DRAIN_GRACE_ENV: &str = "OPS_OUTPUT_DRAIN_GRACE_SECS";

/// Ceiling for [`DRAIN_GRACE_ENV`] (one hour), so the drain stays bounded.
const MAX_POST_EXIT_DRAIN_GRACE_SECS: u64 = 3600;

/// Resolved once per process; the value is constant for a run.
static POST_EXIT_DRAIN_GRACE: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();

/// The `(default, ceiling)` pair in `usize`, without an `as` cast.
fn drain_grace_bounds() -> (usize, usize) {
    (
        usize::try_from(DEFAULT_POST_EXIT_DRAIN_GRACE_SECS).unwrap_or(usize::MAX),
        usize::try_from(MAX_POST_EXIT_DRAIN_GRACE_SECS).unwrap_or(usize::MAX),
    )
}

/// Resolve the post-exit drain deadline, honouring [`DRAIN_GRACE_ENV`].
fn post_exit_drain_grace() -> Duration {
    *POST_EXIT_DRAIN_GRACE.get_or_init(|| {
        let (default, ceiling) = drain_grace_bounds();
        let secs = super::parallel::resolve_env_usize(DRAIN_GRACE_ENV, default, ceiling);
        // The resolver clamps to `ceiling`, so this conversion cannot fail.
        Duration::from_secs(u64::try_from(secs).unwrap_or(MAX_POST_EXIT_DRAIN_GRACE_SECS))
    })
}

/// Short deadline after the orphan holding the pipes has been `SIGKILL`ed.
/// Not tunable: only the kernel closing descriptors is outstanding.
const POST_KILL_DRAIN_GRACE: Duration = Duration::from_secs(2);

/// Await both drain tasks by id, recording each into its own slot.
///
/// Resumable: if the first call's grace expires, a second call keeps whichever
/// stream already returned.
async fn collect_drain_results(
    drains: &mut tokio::task::JoinSet<std::io::Result<(Vec<u8>, u64)>>,
    stdout_id: tokio::task::Id,
    stderr_id: tokio::task::Id,
    stdout_result: &mut Option<DrainOutcome>,
    stderr_result: &mut Option<DrainOutcome>,
) -> std::io::Result<()> {
    // A third drain surfaces as a step failure rather than a panic, which the
    // outer JoinSet's redaction would not cover.
    while stdout_result.is_none() || stderr_result.is_none() {
        match drains.join_next_with_id().await {
            Some(Ok((id, val))) if id == stdout_id => *stdout_result = Some(Ok(val)),
            Some(Ok((id, val))) if id == stderr_id => *stderr_result = Some(Ok(val)),
            Some(Err(e)) if e.id() == stdout_id => *stdout_result = Some(Err(e)),
            Some(Err(e)) if e.id() == stderr_id => *stderr_result = Some(Err(e)),
            Some(_) => {
                tracing::error!("unexpected drain id from spawn_capped JoinSet");
                return Err(std::io::Error::other("spawn_capped: unexpected drain id"));
            }
            None => return Err(missing_drain()),
        }
    }
    Ok(())
}

/// The drain `JoinSet` ran dry before both readers reported.
fn missing_drain() -> std::io::Error {
    tracing::error!("spawn_capped JoinSet drained without yielding both readers");
    std::io::Error::other("spawn_capped: drain JoinSet exhausted before stdout/stderr returned")
}

/// Spawn `cmd` under the process-wide spawn lock
/// ([`ops_core::subprocess::spawn_locked`]) on the blocking pool and hand the
/// child to `then` on that same thread.
///
/// Lock waits and slow spawns never occupy a runtime worker. `then` runs on the
/// blocking thread so its guard still takes effect if this future is dropped
/// mid-spawn. A poisoned lock fails the step, not the runner.
async fn spawn_locked_on_pool<T: Send + 'static>(
    cmd: &mut tokio::process::Command,
    then: impl FnOnce(tokio::process::Child) -> T + Send + 'static,
) -> std::io::Result<T> {
    let mut owned = std::mem::replace(cmd, tokio::process::Command::new(""));
    let joined = tokio::task::spawn_blocking(move || {
        #[expect(clippy::disallowed_methods, reason = "the spawn runs under spawn_locked")]
        let spawned = ops_core::subprocess::spawn_locked(|| owned.spawn());
        (owned, spawned.map(then))
    })
    .await;
    match joined {
        Ok((owned, armed)) => {
            *cmd = owned;
            armed
        }
        Err(join_err) => {
            tracing::error!(
                error = %join_err,
                "spawn panicked on blocking pool; converting to step failure"
            );
            Err(std::io::Error::other("spawn task failed"))
        }
    }
}

/// [`spawn_locked_on_pool`] that arms the child's [`ChildGroup`] on the
/// blocking thread, so a future dropped mid-spawn still tears the new group
/// down.
async fn spawn_serialized(
    cmd: &mut tokio::process::Command,
) -> std::io::Result<(tokio::process::Child, ChildGroup)> {
    spawn_locked_on_pool(cmd, |child| {
        let group = ChildGroup::new(&child);
        (child, group)
    })
    .await
}

/// Spawn a raw step's `cmd` under the spawn lock and wait for it.
///
/// On unix the child leads its own group and gets the terminal foreground (see
/// [`super::process_group::spawn_raw_group_and_wait`]); non-unix reaches only the
/// direct child via `kill_on_drop`.
async fn spawn_raw_and_wait(
    cmd: &mut tokio::process::Command,
) -> std::io::Result<std::process::ExitStatus> {
    #[cfg(unix)]
    {
        super::process_group::spawn_raw_group_and_wait(cmd).await
    }
    #[cfg(not(unix))]
    {
        let mut child = spawn_locked_on_pool(cmd, std::convert::identity).await?;
        child.wait().await
    }
}

/// Spawn `cmd` with piped stdio, stream both pipes through `read_capped`, and
/// assemble a `CommandOutput`, so runaway output is sinked, not buffered.
///
/// The child leads its own process group under a [`ChildGroup`] guard, so a
/// cancelled step tears down the whole tree, and the post-exit drain is bounded
/// by [`post_exit_drain_grace`].
async fn spawn_capped(
    cmd: &mut tokio::process::Command,
    cap: usize,
) -> std::io::Result<CommandOutput> {
    spawn_capped_with_graces(cmd, cap, post_exit_drain_grace(), POST_KILL_DRAIN_GRACE).await
}

/// [`spawn_capped`] with its two drain deadlines passed in, so tests can
/// exercise the abandon path without waiting out the production graces.
async fn spawn_capped_with_graces(
    cmd: &mut tokio::process::Command,
    cap: usize,
    drain_grace: Duration,
    post_kill_grace: Duration,
) -> std::io::Result<CommandOutput> {
    // Pin stdin to null: the default `inherit` lets a prompting child block on
    // fd 0 while its prompt sits in the captured pipe. Interactive steps use `--raw`.
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Lead its own group so cancellation reaches the whole tree.
    configure_process_group(cmd);
    let (mut child, mut group) = spawn_serialized(cmd).await?;
    // Typed error rather than a panic if the stdio setup above ever moves.
    debug_assert!(
        child.stdout.is_some() && child.stderr.is_some(),
        "stdio must be piped before spawn"
    );
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("stdout pipe missing after spawn"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("stderr pipe missing after spawn"))?;
    // A local `JoinSet` aborts these readers if the parallel task is aborted.
    let mut drains: tokio::task::JoinSet<std::io::Result<(Vec<u8>, u64)>> =
        tokio::task::JoinSet::new();
    let (stop_tx, stop_rx) = watch::channel(false);
    let stdout_handle = drains.spawn(read_capped(stdout, cap, stop_rx.clone()));
    let stderr_handle = drains.spawn(read_capped(stderr, cap, stop_rx));
    let status = child.wait().await?;
    let join_to_io = |e: tokio::task::JoinError| std::io::Error::other(e);
    // Await the specific handles by id so we keep the per-stream result
    // mapping; `JoinSet::join_next` would yield in completion order.
    let (stdout_id, stderr_id) = (stdout_handle.id(), stderr_handle.id());
    let mut stdout_result: Option<DrainOutcome> = None;
    let mut stderr_result: Option<DrainOutcome> = None;
    // Bound the post-exit drain: anything still holding these pipes is an orphan
    // grandchild, and `read_capped` would wait forever for EOF.
    if tokio::time::timeout(
        drain_grace,
        collect_drain_results(
            &mut drains,
            stdout_id,
            stderr_id,
            &mut stdout_result,
            &mut stderr_result,
        ),
    )
    .await
    .is_err()
    {
        tracing::warn!(
            grace_secs = drain_grace.as_secs(),
            env = DRAIN_GRACE_ENV,
            "captured output still open after the child exited; killing the process group"
        );
        // Straight to SIGKILL: orphans of an exited leader, nothing to stop gracefully.
        group.kill_now();
        if tokio::time::timeout(
            post_kill_grace,
            collect_drain_results(
                &mut drains,
                stdout_id,
                stderr_id,
                &mut stdout_result,
                &mut stderr_result,
            ),
        )
        .await
        .is_err()
        {
            // Still open with the group dead: a holder outside the step's group. The
            // command itself finished, so keep its exit status and the output so far.
            tracing::warn!(
                grace_secs = post_kill_grace.as_secs(),
                "captured output still open after killing the step's process group; \
                 a process outside the step holds the pipe — keeping the exit status \
                 and the output captured so far"
            );
            let _ = stop_tx.send(true);
            collect_drain_results(
                &mut drains,
                stdout_id,
                stderr_id,
                &mut stdout_result,
                &mut stderr_result,
            )
            .await?;
        }
    }
    // A descendant still alive here closed its pipes on purpose; not ours to signal.
    group.disarm();
    let (stdout_bytes, stdout_dropped) =
        stdout_result.ok_or_else(missing_drain)?.map_err(join_to_io)??;
    let (stderr_bytes, stderr_dropped) =
        stderr_result.ok_or_else(missing_drain)?.map_err(join_to_io)??;
    Ok(CommandOutput::from_streamed(
        status,
        stdout_bytes,
        stdout_dropped,
        stderr_bytes,
        stderr_dropped,
    ))
}

/// Test shim for [`spawn_capped`].
#[cfg(test)]
pub async fn spawn_capped_for_test(
    cmd: &mut tokio::process::Command,
    cap: usize,
) -> std::io::Result<CommandOutput> {
    spawn_capped(cmd, cap).await
}

/// Test shim: [`spawn_capped`] with short drain graces.
#[cfg(test)]
pub async fn spawn_capped_with_graces_for_test(
    cmd: &mut tokio::process::Command,
    cap: usize,
    drain_grace: Duration,
    post_kill_grace: Duration,
) -> std::io::Result<CommandOutput> {
    spawn_capped_with_graces(cmd, cap, drain_grace, post_kill_grace).await
}

/// Execute a command with an optional timeout, capturing its output.
#[cfg(test)]
pub async fn execute_with_timeout(
    mut cmd: Command,
    timeout: Option<Duration>,
) -> Result<std::process::Output, std::io::Error> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = spawn_locked_on_pool(&mut cmd, std::convert::identity).await?;
    await_with_timeout(child.wait_with_output(), timeout).await
}

/// Render a build or spawn failure without leaking the resolved absolute path.
///
/// Uses the bare program name plus the `ErrorKind`, since `io::Error::to_string`
/// embeds the full resolved path.
fn redact_spawn_error(program: &str, e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::TimedOut {
        return e.to_string();
    }
    if let Some(failure) = super::build::build_failure(e) {
        return format!("cannot run `{program}`: {failure}");
    }
    format!("failed to spawn `{program}`: {kind:?}", kind = e.kind())
}

/// Log the full spawn error at debug and return the redacted user-facing message.
fn log_and_redact_spawn_error(program: &str, e: &std::io::Error, context: &'static str) -> String {
    // Debug-format `.ops.toml`-supplied `program` so it cannot forge log entries.
    tracing::debug!(error = %e, program = ?program, context, "exec spawn failed (full error)");
    redact_spawn_error(program, e)
}

/// Emit `StepOutput` events for captured stdout and stderr.
///
/// Per-line events are [`super::events::OutputLine`] views into one shared
/// `Arc<str>` per stream: one buffer copy per stream instead of one allocation
/// per line.
pub fn emit_output_events(
    id: &str,
    stdout: &Arc<str>,
    stderr: &Arc<str>,
    emit: &mut impl FnMut(RunnerEvent),
) {
    output_line_events(id, stdout, stderr).for_each(emit);
}

/// The `StepOutput` events for one step, stdout first, produced lazily so the
/// parallel path ([`exec_standalone`]) holds one event at a time.
fn output_line_events<'a>(
    id: &'a str,
    stdout: &'a Arc<str>,
    stderr: &'a Arc<str>,
) -> impl Iterator<Item = RunnerEvent> + 'a {
    [(stdout, false), (stderr, true)].into_iter().flat_map(move |(buf, is_stderr)| {
        LineRanges { bytes: buf.as_bytes(), start: 0 }.map(move |range| RunnerEvent::StepOutput {
            id: id.into(),
            line: crate::command::OutputLine::slice(Arc::clone(buf), range),
            stderr: is_stderr,
        })
    })
}

/// Byte ranges of the lines in a capture buffer, excluding the terminator.
/// Mirrors `str::lines`: splits on `\n` and strips an optional preceding `\r`.
struct LineRanges<'a> {
    bytes: &'a [u8],
    start: usize,
}

impl Iterator for LineRanges<'_> {
    type Item = std::ops::Range<usize>;

    fn next(&mut self) -> Option<Self::Item> {
        let start = self.start;
        let rest = self.bytes.get(start..).filter(|rest| !rest.is_empty())?;
        let rel = rest.iter().position(|b| *b == b'\n');
        let (line_end, next_start) = rel.map_or((self.bytes.len(), self.bytes.len()), |off| {
            // `start + off < bytes.len()` and `end` is a newline index, so the saturating
            // forms below equal plain `+`/`-`.
            let end = start.saturating_add(off);
            let trimmed_end = if end > start
                && self.bytes.get(end.saturating_sub(1)).is_some_and(|b| *b == b'\r')
            {
                end.saturating_sub(1)
            } else {
                end
            };
            (trimmed_end, end.saturating_add(1))
        });
        self.start = next_start;
        Some(start..line_end)
    }
}

/// Emit final step event (`StepFinished` or `StepFailed`) based on success.
pub fn emit_step_completion(
    id: &str,
    duration: Duration,
    output: &CommandOutput,
    display_cmd: Option<String>,
    emit: &mut impl FnMut(RunnerEvent),
) {
    if output.success {
        emit(RunnerEvent::StepFinished {
            id: id.into(),
            duration_secs: duration.as_secs_f64(),
            display_cmd,
        });
    } else {
        emit(RunnerEvent::StepFailed {
            id: id.into(),
            duration_secs: duration.as_secs_f64(),
            message: output.status_message.clone(),
            display_cmd,
        });
    }
}

/// Build `StepResult` from command output.
pub fn build_step_result(id: &str, duration: Duration, output: CommandOutput) -> StepResult {
    StepResult {
        id: id.into(),
        success: output.success,
        duration,
        stdout: output.stdout,
        stderr: output.stderr,
        message: if output.success { None } else { Some(output.status_message) },
    }
}

/// Build and run `spec`, capturing its output without emitting events.
///
/// Errors carry the redacted message; a build failure reports zero duration
/// because nothing ran.
async fn capture(
    spec: &Arc<ExecCommandSpec>,
    env: &ExecEnv,
) -> (Result<CommandOutput, String>, Duration) {
    let mut cmd = match build_command_async(
        Arc::clone(&env.workspace_cache),
        Arc::clone(spec),
        Arc::clone(&env.cwd),
        Arc::clone(&env.vars),
        env.policy,
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            // Surface config errors as a step failure instead of spawning a literal `${VAR}`.
            let msg = log_and_redact_spawn_error(spec.spawn_program(), &e, "captured");
            return (Err(msg), Duration::ZERO);
        }
    };
    let cap = super::results::output_byte_cap();
    let (result, duration) = run_with_timeout(spawn_capped(&mut cmd, cap), spec.timeout()).await;
    let captured = result.map_err(|e| {
        // Redacted: the raw error embeds the absolute program path and cwd, which
        // would reach CI logs via `StepFailed`.
        log_and_redact_spawn_error(spec.spawn_program(), &e, "captured")
    });
    (captured, duration)
}

/// Core command execution: build, run, collect output, emit events, return result.
///
/// No spawn retries: a half-started spawn may not be idempotent, and the
/// pre/post-spawn boundary is not visible from here.
pub async fn exec_command(
    id: &str,
    spec: &Arc<ExecCommandSpec>,
    env: &ExecEnv,
    emit: &mut impl FnMut(RunnerEvent),
) -> StepResult {
    let display_cmd = Some(spec.display_cmd().into_owned());
    emit(RunnerEvent::StepStarted { id: id.into(), display_cmd: display_cmd.clone() });

    let (captured, duration) = capture(spec, env).await;
    let output = match captured {
        Ok(o) => o,
        Err(message) => {
            emit(RunnerEvent::StepFailed {
                id: id.into(),
                duration_secs: duration.as_secs_f64(),
                message: message.clone(),
                display_cmd,
            });
            return StepResult::failure(id, duration, message);
        }
    };

    // One `Arc<str>` per stream so per-line events only bump a refcount.
    let stdout_arc: Arc<str> =
        if output.stdout.is_empty() { Arc::from("") } else { Arc::from(output.stdout.as_str()) };
    let stderr_arc: Arc<str> =
        if output.stderr.is_empty() { Arc::from("") } else { Arc::from(output.stderr.as_str()) };
    emit_output_events(id, &stdout_arc, &stderr_arc, emit);
    emit_step_completion(id, duration, &output, display_cmd, emit);
    build_step_result(id, duration, output)
}

/// Raw command execution: inherits child stdio directly to the terminal.
///
/// No output capture and no `RunnerEvent`s; exit code and timeout behaviour are
/// preserved. Used by `--raw` mode.
///
/// The child leads its own process group and is handed the terminal foreground
/// for the step (see [`super::process_group::spawn_raw_group_and_wait`]). A
/// backgrounded runner and non-unix targets keep the shared-group behaviour,
/// where a timeout stops only the direct child.
pub async fn exec_command_raw(id: &str, spec: &Arc<ExecCommandSpec>, env: &ExecEnv) -> StepResult {
    let mut cmd = match build_command_async(
        Arc::clone(&env.workspace_cache),
        Arc::clone(spec),
        Arc::clone(&env.cwd),
        Arc::clone(&env.vars),
        env.policy,
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            // Raw mode has no event stream, so just return the failure.
            return StepResult::failure(
                id,
                std::time::Duration::ZERO,
                log_and_redact_spawn_error(spec.spawn_program(), &e, "raw"),
            );
        }
    };
    cmd.stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit());

    let (status_result, duration) =
        run_with_timeout(spawn_raw_and_wait(&mut cmd), spec.timeout()).await;

    match status_result {
        Ok(status) => {
            if status.success() {
                StepResult {
                    id: id.into(),
                    success: true,
                    duration,
                    stdout: String::new(),
                    stderr: String::new(),
                    message: None,
                }
            } else {
                StepResult::failure(id, duration, status.to_string())
            }
        }
        Err(e) => {
            // Same log+redact as `exec_command`, via the shared helper.
            StepResult::failure(
                id,
                duration,
                log_and_redact_spawn_error(spec.spawn_program(), &e, "raw"),
            )
        }
    }
}

/// The runner-scoped execution handles every spawn path shares (sequential,
/// raw and parallel). Cloning is an `Arc` refcount bump per field.
#[derive(Clone)]
pub struct ExecEnv {
    pub cwd: Arc<PathBuf>,
    pub vars: Arc<Variables>,
    /// Cwd-escape policy threaded from `CommandRunner`.
    pub policy: CwdEscapePolicy,
    /// The same cache `CommandRunner::invalidate_workspace_cache` mutates.
    pub workspace_cache: Arc<WorkspaceCanonicalCache>,
}

/// Shared infrastructure passed to every parallel task: [`ExecEnv`] plus the
/// event `tx` and the `abort` signal.
///
/// `#[non_exhaustive]` so new handles are not a `SemVer` break; embedders
/// construct it via [`ExecTaskCtx::new`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ExecTaskCtx {
    pub env: ExecEnv,
    pub tx: mpsc::Sender<RunnerEvent>,
    pub abort: Arc<AbortSignal>,
}

impl ExecTaskCtx {
    /// Construct an [`ExecTaskCtx`] from its required handles.
    #[must_use]
    pub const fn new(env: ExecEnv, tx: mpsc::Sender<RunnerEvent>, abort: Arc<AbortSignal>) -> Self {
        Self { env, tx, abort }
    }
}

/// Send `ev` on `tx` with backpressure, giving up if abort fires first so a
/// stalled display pump cannot hold a task past `fail_fast`. Returns whether
/// the event was delivered.
async fn send_unless_aborted(
    tx: &mpsc::Sender<RunnerEvent>,
    ev: RunnerEvent,
    abort: &AbortSignal,
) -> bool {
    tokio::select! {
        biased;
        sent = tx.send(ev) => sent.is_ok(),
        () = abort.cancelled() => false,
    }
}

/// Forward a terminal event on `tx`, dropping it if abort fires first so
/// `fail_fast` never blocks on a full bounded channel.
async fn forward_terminal_event_or_drop(
    tx: &mpsc::Sender<RunnerEvent>,
    ev: RunnerEvent,
    abort: &AbortSignal,
    id: &CommandId,
) {
    tokio::select! {
        biased;
        _ = tx.send(ev) => {}
        () = abort.cancelled() => {
            tracing::debug!(
                id = ?id.as_str(),
                "CONC-9: dropping terminal event under abort to avoid blocking on full outer channel"
            );
        }
    }
}

/// Standalone exec used by parallel plan: runs one command, sends events via channel, respects abort flag.
pub async fn exec_standalone(
    id: CommandId,
    spec: Arc<ExecCommandSpec>,
    ctx: ExecTaskCtx,
) -> StepResult {
    let ExecTaskCtx { env, tx, abort } = ctx;
    if abort.is_set() {
        // Only reached after a sibling failed under fail_fast: `cancelled`
        // (success=false) so aggregation cannot mistake it for a clean skip; the
        // display still renders `StepSkipped`.
        let display_cmd = Some(spec.display_cmd().into_owned());
        let _ = tx.send(RunnerEvent::StepSkipped { id: id.clone(), display_cmd }).await;
        return StepResult::cancelled(id);
    }
    let display_cmd = Some(spec.display_cmd().into_owned());
    // Whether `StepStarted` lands is not checked: an undelivered one means
    // abort fired or the receiver is gone, and the sends below meet the same
    // condition.
    send_unless_aborted(
        &tx,
        RunnerEvent::StepStarted { id: id.clone(), display_cmd: display_cmd.clone() },
        &abort,
    )
    .await;
    let (captured, duration) = capture(&spec, &env).await;
    let output = match captured {
        Ok(o) => o,
        Err(message) => {
            let failed = RunnerEvent::StepFailed {
                id: id.clone(),
                duration_secs: duration.as_secs_f64(),
                message: message.clone(),
                display_cmd,
            };
            forward_terminal_event_or_drop(&tx, failed, &abort, &id).await;
            return StepResult::failure(id, duration, message);
        }
    };
    // Awaited sends let the bounded channel back-pressure this task so no line
    // is lost; lines come lazily from the capped capture. Lines are abandoned
    // only once abort fires or the receiver is gone, and counted below.
    let stdout_arc: Arc<str> = Arc::from(output.stdout.as_str());
    let stderr_arc: Arc<str> = Arc::from(output.stderr.as_str());
    let mut lines = output_line_events(id.as_str(), &stdout_arc, &stderr_arc);
    let mut dropped_outputs: u64 = 0;
    while let Some(ev) = lines.next() {
        if !send_unless_aborted(&tx, ev, &abort).await {
            let rest = u64::try_from(lines.count()).unwrap_or(u64::MAX);
            dropped_outputs = rest.saturating_add(1);
            break;
        }
    }
    // Report the dropped count; if even that cannot be delivered, log it.
    if dropped_outputs > 0 {
        let dropped =
            RunnerEvent::StepOutputDropped { id: id.clone(), dropped_count: dropped_outputs };
        if !send_unless_aborted(&tx, dropped, &abort).await {
            tracing::warn!(
                step_id = ?id.as_str(),
                dropped_count = dropped_outputs,
                "dropped-output count cannot be sent to display \
                 (recording in logs so the count survives)",
            );
        }
    }
    let mut terminal: Option<RunnerEvent> = None;
    emit_step_completion(id.as_str(), duration, &output, display_cmd, &mut |ev| {
        terminal = Some(ev);
    });
    if let Some(ev) = terminal {
        forward_terminal_event_or_drop(&tx, ev, &abort, &id).await;
    }
    build_step_result(id.as_str(), duration, output)
}

/// Emit a zero-duration `StepFailed` event for resolution errors (unknown or composite-in-leaf).
pub fn emit_instant_failure(id: &str, message: &str, on_event: &mut impl FnMut(RunnerEvent)) {
    on_event(RunnerEvent::StepFailed {
        id: id.into(),
        duration_secs: 0.0,
        message: message.to_string(),
        display_cmd: None,
    });
}

/// Emit failure event and return a `StepResult` for resolution errors (unknown command or composite in leaf list).
pub fn resolution_failure(
    id: &str,
    message: String,
    on_event: &mut impl FnMut(RunnerEvent),
) -> StepResult {
    emit_instant_failure(id, &message, on_event);
    StepResult::failure(id, Duration::ZERO, message)
}

#[cfg(test)]
mod drain_grace_knob_tests {
    use super::{drain_grace_bounds, DRAIN_GRACE_ENV};
    use crate::command::parallel::resolve_env_usize;

    /// Run `body` with `DRAIN_GRACE_ENV` set to `value` (or removed when
    /// `None`), restoring the previous value afterwards.
    fn with_env<T>(value: Option<&str>, body: impl FnOnce() -> T) -> T {
        let prev = std::env::var_os(DRAIN_GRACE_ENV);
        // SAFETY: these tests are serialised via `serial_test`, so no other
        // thread reads the environment mid-mutation.
        unsafe {
            match value {
                Some(v) => std::env::set_var(DRAIN_GRACE_ENV, v),
                None => std::env::remove_var(DRAIN_GRACE_ENV),
            }
        }
        let out = body();
        unsafe {
            match prev {
                Some(v) => std::env::set_var(DRAIN_GRACE_ENV, v),
                None => std::env::remove_var(DRAIN_GRACE_ENV),
            }
        }
        out
    }

    /// The cached `post_exit_drain_grace` resolves once per process, so drive the
    /// shared resolver directly.
    fn resolve(value: Option<&str>) -> usize {
        let (default, ceiling) = drain_grace_bounds();
        with_env(value, || resolve_env_usize(DRAIN_GRACE_ENV, default, ceiling))
    }

    #[test]
    #[serial_test::serial(env_output_cap)]
    fn unset_uses_the_default() {
        assert_eq!(resolve(None), drain_grace_bounds().0);
    }

    #[test]
    #[serial_test::serial(env_output_cap)]
    fn a_valid_value_is_honoured() {
        assert_eq!(resolve(Some("30")), 30);
    }

    /// Zero or garbage must not silently disable the deadline.
    #[test]
    #[serial_test::serial(env_output_cap)]
    fn unusable_values_fall_back_to_the_default() {
        let default = drain_grace_bounds().0;
        assert_eq!(resolve(Some("later")), default);
        assert_eq!(resolve(Some("0")), default);
        assert_eq!(resolve(Some("")), default);
    }

    #[test]
    #[serial_test::serial(env_output_cap)]
    fn out_of_range_clamps_to_the_ceiling() {
        assert_eq!(
            resolve(Some("999999")),
            drain_grace_bounds().1,
            "an arbitrarily large grace must clamp, not pass through"
        );
    }
}

#[cfg(test)]
mod spawn_error_log_format_tests {
    /// Debug-formatting `.ops.toml`-supplied `program` escapes control characters.
    #[test]
    fn program_field_debug_escapes_control_characters() {
        let program = "evil\nFAKE_LOG_LINE\n\u{1b}[31mred\u{1b}[0m";
        let rendered = format!("{program:?}");
        assert!(!rendered.contains('\n'));
        assert!(!rendered.contains('\u{1b}'));
        assert!(rendered.contains("\\n"));
    }

    /// Ids come from `.ops.toml`; Debug on `as_str()` escapes control characters
    /// while keeping a bare quoted string.
    #[test]
    fn command_id_field_debug_escapes_control_characters() {
        let id = ops_core::config::CommandId::from("evil\nFAKE_LOG_LINE\n\u{1b}[31mred\u{1b}[0m");

        let rendered = format!("{:?}", id.as_str());
        assert!(!rendered.contains('\n'), "got: {rendered}");
        assert!(!rendered.contains('\u{1b}'), "got: {rendered}");
        assert!(rendered.contains("\\n"), "got: {rendered}");
        assert!(rendered.starts_with('"') && rendered.ends_with('"'), "got: {rendered}");
        assert!(!rendered.contains("CommandId"), "got: {rendered}");

        // The Display rendering this replaced would not have escaped.
        assert!(format!("{id}").contains('\n'));
    }
}

#[cfg(test)]
mod redact_spawn_error_tests {
    use super::redact_spawn_error;
    use crate::command::build::{
        apply_escape_policy, resolve_spec_cwd, test_default_workspace_cache, CwdEscapePolicy,
    };
    use ops_core::expand::Variables;
    use std::path::{Path, PathBuf};

    fn assert_build_message(msg: &str, cause: &str) {
        assert_eq!(msg, format!("cannot run `cargo`: {cause}"));
        assert!(!msg.contains("failed to spawn"), "build failure reported as spawn: {msg}");
        assert!(!msg.contains('/'), "path leaked: {msg}");
    }

    /// Each build failure names its own cause.
    #[test]
    fn build_failures_report_their_cause_not_a_spawn_failure() {
        let ws = PathBuf::from("/tmp/ws");
        let vars = Variables::from_env(&ws).expect("UTF-8 path");

        let spec = Path::new("../etc");
        let deny = apply_escape_policy(CwdEscapePolicy::Deny, spec, &ws, &ws.join(spec))
            .expect_err("Deny refuses an escaping cwd");
        assert_build_message(
            &redact_spawn_error("cargo", &deny),
            "cwd escapes the workspace (policy: deny)",
        );

        let poisoned = Variables::poisoned(ops_core::expand::ExpandError {
            var_name: "OPS_TASK_2701_SECRET".to_string(),
            cause: std::env::VarError::NotPresent,
        });
        let expand = resolve_spec_cwd(
            test_default_workspace_cache(),
            Some(Path::new("sub")),
            &ws,
            &poisoned,
            CwdEscapePolicy::WarnAndAllow,
        )
        .expect_err("a poisoned Variables fails strict expansion");
        let msg = redact_spawn_error("cargo", &expand);
        assert_build_message(&msg, "variable expansion failed");
        assert!(!msg.contains("OPS_TASK_2701_SECRET"), "variable name leaked: {msg}");

        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let bad = PathBuf::from(std::ffi::OsString::from_vec(vec![b's', 0xff]));
            let non_utf8 = resolve_spec_cwd(
                test_default_workspace_cache(),
                Some(bad.as_path()),
                &ws,
                &vars,
                CwdEscapePolicy::WarnAndAllow,
            )
            .expect_err("a non-UTF-8 cwd is refused");
            assert_build_message(&redact_spawn_error("cargo", &non_utf8), "cwd is not valid UTF-8");
        }
    }

    /// Real OS spawn failures keep the redacted "failed to spawn" text.
    #[test]
    fn spawn_failures_keep_the_redacted_spawn_message() {
        for kind in [std::io::ErrorKind::NotFound, std::io::ErrorKind::PermissionDenied] {
            let e = std::io::Error::new(kind, "/home/someone/.cargo/bin/cargo: denied");
            assert_eq!(
                redact_spawn_error("cargo", &e),
                format!("failed to spawn `cargo`: {kind:?}")
            );
        }
    }
}
