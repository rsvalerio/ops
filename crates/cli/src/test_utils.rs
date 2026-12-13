//! CLI-specific test utilities on top of the shared ops-core and ops-runner helpers.

pub use ops_core::test_utils::*;

/// Resolve a tempdir root through its symlinked prefix (macOS `/var` -> `/private/var`);
/// the config writer's symlink guard refuses the unresolved prefix.
pub fn canonical_root(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().canonicalize().unwrap_or_else(|_| dir.path().to_path_buf())
}

#[cfg(test)]
#[allow(unused_imports)]
pub use ops_runner::test_support::{test_runner, EventAssertions};

/// Create a test Context with default config and given path.
#[cfg(test)]
#[allow(dead_code)]
pub fn test_context(path: std::path::PathBuf) -> ops_extension::Context {
    use std::sync::Arc;
    ops_extension::Context::new(Arc::new(ops_core::config::Config::empty()), path)
}

/// Register an extension and return both registries.
#[cfg(test)]
#[allow(dead_code)]
pub fn register_extension(
    ext: &dyn ops_extension::Extension,
) -> (ops_extension::CommandRegistry, ops_extension::DataRegistry) {
    let mut cmd_registry = ops_extension::CommandRegistry::new();
    let mut data_registry = ops_extension::DataRegistry::new();
    ext.register_commands(&mut cmd_registry);
    ext.register_data_providers(&mut data_registry);
    (cmd_registry, data_registry)
}

/// Create a temp directory with .ops.toml content and chdir into it.
#[cfg(test)]
#[allow(dead_code)]
pub fn with_temp_config(content: &str) -> (tempfile::TempDir, CwdGuard) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join(".ops.toml"), content).expect("write .ops.toml");
    let guard = CwdGuard::new(dir.path()).expect("CwdGuard");
    (dir, guard)
}

/// Capture tracing output at `level` while running `f`.
#[cfg(test)]
#[allow(dead_code)]
pub fn capture_tracing<F: FnOnce()>(level: tracing::Level, f: F) -> String {
    ops_core::test_utils::capture_tracing(level, f).0
}

#[cfg(test)]
#[allow(dead_code)]
pub fn capture_warnings<F: FnOnce()>(f: F) -> String {
    capture_tracing(tracing::Level::WARN, f)
}

#[cfg(test)]
#[allow(dead_code)]
pub fn capture_debug<F: FnOnce()>(f: F) -> String {
    capture_tracing(tracing::Level::DEBUG, f)
}

/// RAII guard restoring a process-global environment variable on drop, including on panic.
pub use ops_core::test_utils::EnvGuard as EnvVarGuard;

#[cfg(test)]
mod cwd_guard_tests {
    use super::*;

    #[test]
    fn cwd_guard_changes_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _guard = CwdGuard::new(dir.path()).expect("CwdGuard");
        let current = std::env::current_dir().expect("current cwd");
        let current_canonical = current.canonicalize().unwrap_or(current);
        let dir_canonical = dir.path().canonicalize().unwrap_or_else(|_| dir.path().to_path_buf());
        assert_eq!(current_canonical, dir_canonical, "should change to target directory");
    }

    /// A panicking `CwdGuard` holder poisons `CWD_MUTEX`; the next guard must still acquire it.
    #[test]
    fn cwd_guard_mutex_is_recoverable() {
        let dir = tempfile::tempdir().expect("tempdir");
        let target = dir.path().to_path_buf();
        let panicked = std::thread::spawn(move || {
            let _guard = CwdGuard::new(&target).expect("CwdGuard");
            panic!("simulated cwd test failure while holding the guard");
        })
        .join();
        assert!(panicked.is_err(), "the holder must have panicked");
        assert!(CWD_MUTEX.is_poisoned(), "a panicking holder poisons the mutex");
        let _guard =
            CwdGuard::new(dir.path()).expect("a poisoned CWD_MUTEX must still be acquirable");
    }
}
