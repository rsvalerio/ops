//! Shared test utilities, exported to other crates via the `test-support` feature.
//! Test-only API, outside the crate's semver promises.

/// Resolve a tempdir root through its symlinked prefix (macOS: `/var` → `/private/var`)
/// so the path is not refused by `text::open_refusing_symlinks` readers.
#[cfg(test)]
#[must_use = "canonicalizing without using the resolved root wastes the syscall"]
pub fn canonical_root(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().canonicalize().unwrap_or_else(|_| dir.path().to_path_buf())
}

/// A fresh tempdir whose `path()` is already canonical (macOS `/private/var/…`, not `/var/…`).
///
/// Use it for fixtures whose path reaches the symlink-refusing readers; Linux CI's `/tmp`
/// is not a symlink, so a raw `tempdir()` only fails on a Mac.
///
/// # Errors
///
/// If the system temp dir cannot be resolved or the tempdir created.
#[cfg(any(test, feature = "test-support"))]
pub fn canonical_tempdir() -> std::io::Result<tempfile::TempDir> {
    tempfile::tempdir_in(std::env::temp_dir().canonicalize()?)
}

use indexmap::IndexMap;
use std::collections::HashMap;
use std::process::Command;

use crate::config::theme_types::ThemeConfig;
use crate::config::{
    CommandSpec, CompositeCommandSpec, ConfigOverlay, ExecCommandSpec, ExtensionConfigOverlay,
    OutputConfig, OutputConfigOverlay,
};

/// Create an `ExecCommandSpec` with the given program and args.
#[must_use]
pub fn exec_spec(program: &str, args: &[&str]) -> ExecCommandSpec {
    exec_spec_with_cwd(program, args, None)
}

/// Create an `ExecCommandSpec` with an optional cwd.
pub fn exec_spec_with_cwd(
    program: &str,
    args: &[&str],
    cwd: Option<std::path::PathBuf>,
) -> ExecCommandSpec {
    ExecCommandSpec {
        program: program.to_string(),
        args: args.iter().map(std::string::ToString::to_string).collect(),
        cwd,
        ..Default::default()
    }
}

/// Create an `ExecCommandSpec` that works on both Unix and Windows.
#[must_use]
pub fn platform_exec_spec(unix: (&str, &[&str]), windows: (&str, &[&str])) -> ExecCommandSpec {
    if cfg!(windows) {
        exec_spec(windows.0, windows.1)
    } else {
        exec_spec(unix.0, unix.1)
    }
}

/// Create an `ExecCommandSpec` that echoes a message.
#[must_use]
pub fn echo_cmd(msg: &str) -> ExecCommandSpec {
    platform_exec_spec(("echo", &[msg]), ("cmd", &["/C", "echo", msg]))
}

/// Create an `ExecCommandSpec` that exits with success (true).
#[must_use]
pub fn true_cmd() -> ExecCommandSpec {
    platform_exec_spec(("true", &[]), ("cmd", &["/C", "exit", "0"]))
}

/// Create an `ExecCommandSpec` that exits with failure (false).
#[must_use]
pub fn false_cmd() -> ExecCommandSpec {
    platform_exec_spec(("false", &[]), ("cmd", &["/C", "exit", "1"]))
}

/// Create an `ExecCommandSpec` that sleeps for the given number of seconds.
#[must_use]
pub fn sleep_cmd(secs: u64) -> ExecCommandSpec {
    let secs_str = secs.to_string();
    if cfg!(windows) {
        exec_spec("ping", &["-n", &format!("{}", secs.saturating_add(1)), "127.0.0.1"])
    } else {
        exec_spec("sleep", &[&secs_str])
    }
}

/// Create a composite command spec from a list of command names.
#[allow(dead_code)]
pub fn composite_cmd(commands: &[&str]) -> CompositeCommandSpec {
    CompositeCommandSpec {
        commands: commands.iter().map(std::string::ToString::to_string).collect(),
        parallel: false,
        fail_fast: true,
        help: None,
        aliases: Vec::new(),
        category: None,
        raw: false,
    }
}

/// Create a parallel composite command spec from a list of command names.
#[allow(dead_code)]
pub fn parallel_cmd(commands: &[&str]) -> CompositeCommandSpec {
    CompositeCommandSpec {
        commands: commands.iter().map(std::string::ToString::to_string).collect(),
        parallel: true,
        fail_fast: true,
        help: None,
        aliases: Vec::new(),
        category: None,
        raw: false,
    }
}

/// Builder for creating test configs.
#[allow(dead_code)]
#[derive(Debug)]
pub struct TestConfigBuilder {
    output: OutputConfig,
    commands: IndexMap<String, CommandSpec>,
}

#[allow(dead_code)]
impl TestConfigBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self { output: OutputConfig::default(), commands: IndexMap::new() }
    }

    #[must_use]
    pub fn exec(mut self, name: &str, program: &str, args: &[&str]) -> Self {
        self.commands.insert(name.to_string(), CommandSpec::Exec(exec_spec(program, args)));
        self
    }

    /// Create a `CommandSpec::Exec` variant directly.
    #[must_use]
    pub fn raw_exec(_name: &str, program: &str, args: &[&str]) -> CommandSpec {
        CommandSpec::Exec(exec_spec(program, args))
    }

    #[must_use]
    pub fn command(mut self, name: &str, spec: CommandSpec) -> Self {
        self.commands.insert(name.to_string(), spec);
        self
    }

    #[must_use]
    pub fn composite(mut self, name: &str, commands: &[&str]) -> Self {
        self.commands.insert(name.to_string(), CommandSpec::Composite(composite_cmd(commands)));
        self
    }

    #[must_use]
    pub fn parallel_composite(mut self, name: &str, commands: &[&str]) -> Self {
        self.commands.insert(name.to_string(), CommandSpec::Composite(parallel_cmd(commands)));
        self
    }

    #[must_use]
    pub fn theme(mut self, theme: &str) -> Self {
        self.output.theme = theme.to_string();
        self
    }

    #[must_use]
    pub const fn columns(mut self, columns: u16) -> Self {
        self.output.columns = columns;
        self
    }

    #[must_use]
    pub const fn show_error_detail(mut self, show: bool) -> Self {
        self.output.show_error_detail = show;
        self
    }

    #[must_use]
    pub const fn stderr_tail_lines(mut self, n: usize) -> Self {
        self.output.stderr_tail_lines = n;
        self
    }

    #[must_use]
    pub fn build(self) -> crate::config::Config {
        crate::config::Config {
            output: self.output,
            commands: self.commands,
            extend: IndexMap::new(),
            skip: IndexMap::new(),
            data: crate::config::DataConfig::default(),
            themes: IndexMap::new(),
            extensions: crate::config::ExtensionConfig::default(),
            about: crate::config::AboutConfig::default(),
            backlog: crate::config::BacklogSection::default(),
            foundation: crate::config::FoundationSection::default(),
            lint_actions: crate::config::LintActionsSection::default(),
            bump: crate::config::BumpSection::default(),
            cargo: crate::config::CargoSection::default(),
            stack: None,
            provenance: crate::config::CommandProvenance::default(),
        }
    }
}

impl Default for TestConfigBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for creating `ConfigOverlay` in tests.
#[allow(dead_code)]
#[derive(Debug)]
pub struct ConfigOverlayBuilder {
    output: Option<OutputConfigOverlay>,
    commands: Option<IndexMap<String, CommandSpec>>,
    themes: Option<IndexMap<String, ThemeConfig>>,
    extensions: Option<ExtensionConfigOverlay>,
}

#[allow(dead_code)]
impl ConfigOverlayBuilder {
    #[must_use]
    pub const fn new() -> Self {
        Self { output: None, commands: None, themes: None, extensions: None }
    }

    #[must_use]
    pub fn output(mut self, output: OutputConfigOverlay) -> Self {
        self.output = Some(output);
        self
    }

    #[must_use]
    pub fn theme(self, theme: impl Into<String>) -> Self {
        self.output(OutputConfigOverlay { theme: Some(theme.into()), ..Default::default() })
    }

    #[must_use]
    pub fn columns(self, columns: u16) -> Self {
        self.output(OutputConfigOverlay { columns: Some(columns), ..Default::default() })
    }

    #[must_use]
    pub fn show_error_detail(self, show: bool) -> Self {
        self.output(OutputConfigOverlay { show_error_detail: Some(show), ..Default::default() })
    }

    #[must_use]
    pub fn commands(mut self, commands: IndexMap<String, CommandSpec>) -> Self {
        self.commands = Some(commands);
        self
    }

    #[must_use]
    pub fn exec(self, name: &str, program: &str, args: &[&str]) -> Self {
        let mut cmds = self.commands.unwrap_or_default();
        cmds.insert(name.to_string(), CommandSpec::Exec(exec_spec(program, args)));
        Self { commands: Some(cmds), ..self }
    }

    #[must_use]
    pub fn composite(self, name: &str, commands: &[&str]) -> Self {
        let mut cmds = self.commands.unwrap_or_default();
        cmds.insert(name.to_string(), CommandSpec::Composite(composite_cmd(commands)));
        Self { commands: Some(cmds), ..self }
    }

    #[must_use]
    pub fn themes(mut self, themes: IndexMap<String, ThemeConfig>) -> Self {
        self.themes = Some(themes);
        self
    }

    #[must_use]
    pub fn custom_theme(self, name: &str, theme: ThemeConfig) -> Self {
        let mut themes = self.themes.unwrap_or_default();
        themes.insert(name.to_string(), theme);
        Self { themes: Some(themes), ..self }
    }

    #[must_use]
    pub fn extensions(mut self, extensions: ExtensionConfigOverlay) -> Self {
        self.extensions = Some(extensions);
        self
    }

    #[must_use]
    pub fn enabled_extensions(self, enabled: Vec<String>) -> Self {
        self.extensions(ExtensionConfigOverlay { enabled: Some(enabled) })
    }

    #[must_use]
    pub fn build(self) -> ConfigOverlay {
        ConfigOverlay {
            output: self.output,
            commands: self.commands,
            extend: None,
            skip: None,
            data: None,
            themes: self.themes,
            extensions: self.extensions,
            about: None,
            backlog: None,
            foundation: None,
            lint_actions: None,
            bump: None,
            cargo: None,
            stack: None,
        }
    }
}

impl Default for ConfigOverlayBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Create a simple test config with the given commands.
pub fn test_config_with_commands<S: std::hash::BuildHasher>(
    commands: HashMap<String, CommandSpec, S>,
) -> crate::config::Config {
    let mut builder = TestConfigBuilder::new();
    for (name, spec) in commands {
        builder = builder.command(&name, spec);
    }
    builder.build()
}

/// Synthesize a `std::process::Output` with the given exit code and output bytes.
#[allow(dead_code)]
#[must_use]
pub fn make_test_output(status_code: i32, stdout: &[u8], stderr: &[u8]) -> std::process::Output {
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    #[cfg(windows)]
    use std::os::windows::process::ExitStatusExt;

    #[cfg(unix)]
    {
        std::process::Output {
            status: std::process::ExitStatus::from_raw(status_code << 8),
            stdout: stdout.to_vec(),
            stderr: stderr.to_vec(),
        }
    }
    #[cfg(windows)]
    {
        std::process::Output {
            status: std::process::ExitStatus::from_raw(status_code),
            stdout: stdout.to_vec(),
            stderr: stderr.to_vec(),
        }
    }
}

/// RAII guard that restores an environment variable (or removes it) on drop.
///
/// Env vars are process-global and `set_var` is unsafe in Rust 2024: tests using
/// the same key must be `#[serial]`.
///
/// ```ignore
/// #[test]
/// #[serial]
/// fn test_with_env() {
///     let _guard = EnvGuard::set("MY_VAR", "test_value");
///     // test code
/// }
/// ```
#[allow(dead_code)]
pub struct EnvGuard {
    key: std::ffi::OsString,
    original: Option<std::ffi::OsString>,
}

// Redacts the original value: env vars often hold credentials.
impl std::fmt::Debug for EnvGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvGuard")
            .field("key", &self.key)
            .field("original", &self.original.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

#[allow(dead_code, unused_unsafe)]
impl EnvGuard {
    /// Set an environment variable, returning a guard that restores it on drop.
    pub fn set(key: impl AsRef<std::ffi::OsStr>, value: impl AsRef<std::ffi::OsStr>) -> Self {
        let key = key.as_ref().to_os_string();
        let original = std::env::var_os(&key);
        // SAFETY: Test-only. Callers use #[serial] to prevent concurrent env access.
        unsafe { std::env::set_var(&key, value.as_ref()) };
        Self { key, original }
    }

    /// Remove an environment variable, returning a guard that restores it on drop.
    pub fn remove(key: impl AsRef<std::ffi::OsStr>) -> Self {
        let key = key.as_ref().to_os_string();
        let original = std::env::var_os(&key);
        // SAFETY: Test-only. Callers use #[serial] to prevent concurrent env access.
        unsafe { std::env::remove_var(&key) };
        Self { key, original }
    }

    /// Alias of [`Self::remove`].
    pub fn unset(key: impl AsRef<std::ffi::OsStr>) -> Self {
        Self::remove(key)
    }

    /// Change the value again, keeping the original snapshot.
    pub fn set_value(&self, value: impl AsRef<std::ffi::OsStr>) {
        // SAFETY: Test-only. Callers use #[serial] to prevent concurrent env access.
        unsafe { std::env::set_var(&self.key, value.as_ref()) };
    }

    /// Clear the value without losing the original snapshot.
    pub fn unset_value(&self) {
        // SAFETY: Test-only. Callers use #[serial] to prevent concurrent env access.
        unsafe { std::env::remove_var(&self.key) };
    }
}

/// Point `XDG_CONFIG_HOME` at an empty dir under `dir` and clear the global-config
/// cache, so a test never sees the developer's real config. Keep the guard alive for
/// the whole test, which must be `#[serial]`.
#[allow(dead_code)]
#[must_use]
pub fn isolate_global_config(dir: &std::path::Path) -> GlobalConfigIsolation {
    crate::config::reset_global_config_path_cache(crate::config::GlobalConfigPathResetToken::new());
    let guard = EnvGuard::set("XDG_CONFIG_HOME", dir.join("xdg-empty").display().to_string());
    crate::config::reset_global_config_path_cache(crate::config::GlobalConfigPathResetToken::new());
    GlobalConfigIsolation { _env: guard }
}

/// Guard returned by [`isolate_global_config`]; its `Drop` also clears the memoised
/// `GLOBAL_CONFIG_PATH`, which would otherwise keep the deleted tempdir path.
#[derive(Debug)]
pub struct GlobalConfigIsolation {
    _env: EnvGuard,
}

impl Drop for GlobalConfigIsolation {
    fn drop(&mut self) {
        // Runs before `_env` restores `XDG_CONFIG_HOME`; harmless, since the cache is
        // left empty rather than repopulated.
        crate::config::reset_global_config_path_cache(
            crate::config::GlobalConfigPathResetToken::new(),
        );
    }
}

/// True when the current effective UID is 0 on Unix (always `false` elsewhere).
///
/// Root skips DAC checks, so tests asserting that a `chmod 0o000` read fails must
/// return early when this is true.
#[allow(dead_code)]
#[cfg(unix)]
#[must_use]
pub fn is_root_euid() -> bool {
    // Declared locally to avoid a libc dep; `geteuid` cannot fail.
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: `geteuid` takes no arguments and cannot fail per POSIX.
    unsafe { geteuid() == 0 }
}

#[allow(dead_code)]
#[cfg(not(unix))]
pub fn is_root_euid() -> bool {
    false
}

/// Print a greppable `skip:` line so a test that bails on an unmet precondition is
/// distinguishable from one whose assertions ran. Call it from the guard that bails.
pub fn skip_precondition(what: &str, why: &str) {
    eprintln!("skip: {what}: {why}");
}

/// Why a git fixture command could not run.
///
/// `BinaryAbsent` means skip (see [`skip_precondition`]); `CommandFailed` means git
/// ran and refused, a broken fixture that must fail the test.
#[derive(Debug)]
pub enum GitFixtureError {
    /// No `git` executable on `PATH`.
    BinaryAbsent,
    /// git ran and exited non-zero, or could not be spawned for another reason.
    CommandFailed {
        /// The `git …` invocation that failed, for the panic message.
        cmd: String,
        /// Rendered exit status (or spawn error) for the same.
        status: String,
        /// git's stderr, if any was captured.
        stderr: String,
    },
}

impl std::fmt::Display for GitFixtureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BinaryAbsent => f.write_str("git is not on PATH"),
            Self::CommandFailed { cmd, status, stderr } => {
                write!(f, "`{cmd}` failed ({status}): {stderr}")
            }
        }
    }
}

/// Run `git -C dir args…` for a test fixture, ignoring global and system git config.
///
/// # Errors
///
/// [`GitFixtureError::BinaryAbsent`] when `git` is missing, otherwise
/// [`GitFixtureError::CommandFailed`].
pub fn git_fixture(dir: &std::path::Path, args: &[&str]) -> Result<(), GitFixtureError> {
    let os_args: Vec<&std::ffi::OsStr> =
        args.iter().map(std::convert::AsRef::<std::ffi::OsStr>::as_ref).collect();
    git_fixture_os(dir, &os_args)
}

/// [`git_fixture`] for OS-path arguments, which may not be UTF-8.
///
/// # Errors
///
/// Same classification as [`git_fixture`].
pub fn git_fixture_os(
    dir: &std::path::Path,
    args: &[&std::ffi::OsStr],
) -> Result<(), GitFixtureError> {
    let rendered = args.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ");
    let cmd = format!("git -C {} {}", dir.display(), rendered);
    match crate::subprocess::output_locked(
        Command::new("git")
            .arg("-C")
            .arg(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            // Env vars beat `-C` discovery, so a leaked GIT_DIR / GIT_WORK_TREE /
            // GIT_INDEX_FILE would point the fixture at some other repo.
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .args(args),
    ) {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => Err(GitFixtureError::CommandFailed {
            cmd,
            status: output.status.to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(GitFixtureError::BinaryAbsent),
        Err(e) => Err(GitFixtureError::CommandFailed {
            cmd,
            status: "spawn failed".to_string(),
            stderr: e.to_string(),
        }),
    }
}

/// Process-wide mutex for tests that change the current working directory.
///
/// Poison is recovered, unlike [`crate::sync::lock`]: the lock guards `()`, [`CwdGuard`]
/// restores the cwd on unwind, and propagating would fail every later cwd test.
#[cfg(any(test, feature = "test-support"))]
pub static CWD_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Acquires [`CWD_MUTEX`], switches to a target directory, and restores the original
/// CWD on drop, including on unwind. Holding the mutex means a caller that forgets
/// `#[serial]` cannot race. Not reentrant.
#[cfg(any(test, feature = "test-support"))]
pub struct CwdGuard {
    _lock: std::sync::MutexGuard<'static, ()>,
    original_dir: std::path::PathBuf,
}

#[cfg(any(test, feature = "test-support"))]
impl CwdGuard {
    /// Acquire [`CWD_MUTEX`], capture the current directory, then switch to `target`.
    ///
    /// # Errors
    ///
    /// If the current directory cannot be read or `target` cannot be entered.
    pub fn new(target: &std::path::Path) -> std::io::Result<Self> {
        // Poison recovery: see `CWD_MUTEX`.
        let lock = CWD_MUTEX.lock().unwrap_or_else(|poisoned| {
            tracing::warn!("CWD_MUTEX poisoned by previous test panic, recovering");
            poisoned.into_inner()
        });
        let original_dir = std::env::current_dir()?;
        // SAFETY: Test-only. CWD_MUTEX serializes all CWD-dependent tests.
        // `unsafe` is required in the 2024 edition; allow unused_unsafe for 2021.
        #[allow(unused_unsafe)]
        unsafe {
            std::env::set_current_dir(target)?;
        };
        Ok(Self { _lock: lock, original_dir })
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Drop for CwdGuard {
    #[allow(unused_unsafe)]
    fn drop(&mut self) {
        // SAFETY: Test-only. CWD_MUTEX serializes all CWD-dependent tests.
        if let Err(e) = unsafe { std::env::set_current_dir(&self.original_dir) } {
            tracing::warn!(
                path = %self.original_dir.display(),
                error = %e,
                "CwdGuard: failed to restore the original working directory"
            );
        }
    }
}

/// The workspace's one tracing-capture harness.
#[cfg(any(test, feature = "test-support"))]
mod tracing_capture {
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    /// `Clone`able `Write` + `MakeWriter` sink accumulating rendered output in memory.
    #[derive(Clone, Default)]
    pub struct TracingBuf(Arc<Mutex<Vec<u8>>>);

    impl TracingBuf {
        /// Captured output, decoded lossily to tolerate a flush that splits a multi-byte char.
        #[must_use]
        pub fn captured(&self) -> String {
            let guard = crate::sync::lock(&self.0, "tracing capture buffer");
            String::from_utf8_lossy(&guard).into_owned()
        }
    }

    impl Write for TracingBuf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            crate::sync::lock(&self.0, "tracing capture buffer").extend_from_slice(b);
            Ok(b.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for TracingBuf {
        type Writer = Self;
        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    /// Minimal `tracing::Subscriber` that counts `WARN`-level events.
    #[derive(Clone, Default)]
    pub struct WarnCounter(Arc<AtomicUsize>);

    impl WarnCounter {
        /// Number of `WARN` events observed so far.
        #[must_use]
        pub fn count(&self) -> usize {
            self.0.load(Ordering::SeqCst)
        }
    }

    impl tracing::Subscriber for WarnCounter {
        fn enabled(&self, _metadata: &tracing::Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }
        fn record(&self, _span: &tracing::span::Id, _values: &tracing::span::Record<'_>) {}
        fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}
        fn event(&self, event: &tracing::Event<'_>) {
            if *event.metadata().level() == tracing::Level::WARN {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        fn enter(&self, _span: &tracing::span::Id) {}
        fn exit(&self, _span: &tracing::span::Id) {}
    }

    /// Register a discard-everything global dispatcher for the whole test binary.
    ///
    /// `tracing` caches callsite `Interest` process-wide; a callsite first hit with only
    /// scoped subscribers caches `never`, so later captures come back empty at random.
    /// The helpers here pin first; call it yourself before installing per-thread subscribers.
    pub fn pin_global_dispatcher() {
        static INSTALL: std::sync::Once = std::sync::Once::new();
        INSTALL.call_once(|| {
            // Already set elsewhere is fine: a global is registered either way.
            let _ = tracing::subscriber::set_global_default(WarnCounter::default());
            // Recompute interest for callsites hit before a dispatcher existed.
            tracing::callsite::rebuild_interest_cache();
        });
    }

    /// Capture rendered records at or above `level` that `f` emits, plus `f`'s value.
    ///
    /// ANSI is off so escapes in the record stay assertable. The subscriber is thread-local:
    /// records from worker threads `f` spawns are not captured.
    pub fn capture_tracing<F, R>(level: tracing::Level, f: F) -> (String, R)
    where
        F: FnOnce() -> R,
    {
        let (dispatch, buf) = capture_dispatch(level);
        let value = tracing::dispatcher::with_default(&dispatch, f);
        (buf.captured(), value)
    }

    /// [`capture_tracing`]'s subscriber as a detached [`tracing::Dispatch`] plus its buffer,
    /// for work not run on the calling thread (e.g. a spawned task with `WithSubscriber`).
    #[must_use]
    pub fn capture_dispatch(level: tracing::Level) -> (tracing::Dispatch, TracingBuf) {
        pin_global_dispatcher();
        let buf = TracingBuf::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(buf.clone())
            .with_max_level(level)
            .with_ansi(false)
            .finish();
        (subscriber.into(), buf)
    }

    /// [`capture_tracing`] fixed at `WARN` — the common case.
    pub fn capture_warn<F: FnOnce()>(body: F) -> String {
        capture_tracing(tracing::Level::WARN, body).0
    }

    /// Count the `WARN` events `f` emits on the calling thread.
    pub fn count_warnings<T>(f: impl FnOnce() -> T) -> (T, usize) {
        pin_global_dispatcher();
        let counter = WarnCounter::default();
        let out = tracing::subscriber::with_default(counter.clone(), f);
        (out, counter.count())
    }
}

#[cfg(any(test, feature = "test-support"))]
pub use tracing_capture::{
    capture_dispatch, capture_tracing, capture_warn, count_warnings, pin_global_dispatcher,
    TracingBuf, WarnCounter,
};

impl Drop for EnvGuard {
    #[allow(unused_unsafe)]
    fn drop(&mut self) {
        // SAFETY: Test-only. Callers use #[serial] to prevent concurrent env access.
        unsafe {
            match &self.original {
                Some(val) => std::env::set_var(&self.key, val),
                None => std::env::remove_var(&self.key),
            }
        }
    }
}

#[cfg(test)]
mod builder_parity_tests {
    //! Fails to compile if [`TestConfigBuilder`] and [`ConfigOverlayBuilder`] drift apart
    //! on their shared fluent methods. Leave genuinely one-sided methods out.
    use super::*;

    #[test]
    fn both_builders_expose_theme_method() {
        let _ = TestConfigBuilder::new().theme("classic").build();
        let _ = ConfigOverlayBuilder::new().theme("classic").build();
    }

    #[test]
    fn both_builders_expose_columns_method() {
        let _ = TestConfigBuilder::new().columns(80).build();
        let _ = ConfigOverlayBuilder::new().columns(80).build();
    }

    #[test]
    fn both_builders_expose_show_error_detail_method() {
        let _ = TestConfigBuilder::new().show_error_detail(true).build();
        let _ = ConfigOverlayBuilder::new().show_error_detail(true).build();
    }

    #[test]
    fn both_builders_expose_exec_method() {
        let _ = TestConfigBuilder::new().exec("c", "echo", &["x"]).build();
        let _ = ConfigOverlayBuilder::new().exec("c", "echo", &["x"]).build();
    }

    #[test]
    fn both_builders_expose_composite_method() {
        let _ = TestConfigBuilder::new().composite("c", &["a", "b"]).build();
        let _ = ConfigOverlayBuilder::new().composite("c", &["a", "b"]).build();
    }
}

#[cfg(test)]
pub mod proptest_strategies {
    use super::*;
    use proptest::prelude::*;

    prop_compose! {
        pub fn arb_exec_spec()(
            program in "[a-zA-Z_][a-zA-Z0-9_-]{0,15}",
            args in prop::collection::vec("[a-zA-Z0-9_./-]{1,10}", 0..5)
        ) -> ExecCommandSpec {
            ExecCommandSpec {
                program,
                args,
                ..Default::default()
            }
        }
    }
}
