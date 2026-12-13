//! Test harness re-exports from `ops_core::test_utils`.

/// RAII guard restoring an env var on drop, including on unwind; `#[serial]` alone
/// does not clean up after a panicking test.
pub use ops_core::test_utils::EnvGuard as EnvVarGuard;

/// RAII guard restoring the CWD, serialised on a process-wide mutex. A skipped
/// restore would leave the whole test binary in a deleted tempdir.
pub use ops_core::test_utils::CwdGuard;

/// Run a closure with `tracing` output captured, pinning the global dispatcher.
pub use ops_core::test_utils::capture_tracing;
