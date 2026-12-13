//! Test-only helpers shared by hook crates, behind the `test-helpers` feature.

/// RAII guard that restores an env var on drop; pair with
/// `#[serial_test::serial]`.
pub use ops_core::test_utils::EnvGuard;

/// Working-directory guard; it serialises on a process-wide mutex itself.
pub use ops_core::test_utils::CwdGuard;

/// Env guards that make every `git` child hermetic while held.
///
/// Points global/system config at `/dev/null` and removes `GIT_DIR`,
/// `GIT_WORK_TREE` and `GIT_INDEX_FILE`, which git exports to hooks. Mutates
/// the process environment: callers need `#[serial_test::serial]`.
#[must_use = "the environment is restored as soon as the guards drop"]
pub fn hermetic_git_env() -> [EnvGuard; 5] {
    [
        EnvGuard::set("GIT_CONFIG_GLOBAL", "/dev/null"),
        EnvGuard::set("GIT_CONFIG_SYSTEM", "/dev/null"),
        EnvGuard::remove("GIT_DIR"),
        EnvGuard::remove("GIT_WORK_TREE"),
        EnvGuard::remove("GIT_INDEX_FILE"),
    ]
}
