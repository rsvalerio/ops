//! The process-wide spawn lock.
//!
//! Without `pipe2` (macOS), `std` sets `FD_CLOEXEC` on capture pipes only after
//! creating them, so a child forked on another thread in that window inherits the
//! write end and holds the pipe open. Every spawn therefore takes [`spawn_locked`]
//! (`clippy.toml` bans the bare `Command` spawners). It covers the spawn, never the wait.

use std::io;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::Mutex;

/// The lock [`spawn_locked`] holds; one per process, as a second would reopen the window.
static SPAWN_LOCK: Mutex<()> = Mutex::new(());

/// Run `spawn` while holding the process-wide spawn lock. `spawn` should do nothing
/// but spawn: it delays every other spawn. Async callers use `spawn_blocking`.
///
/// # Panics
///
/// Panics when the lock is poisoned, under the [`crate::sync::lock`] policy.
pub fn spawn_locked<T>(spawn: impl FnOnce() -> T) -> T {
    let _serialized = crate::sync::lock(&SPAWN_LOCK, "spawn serialization lock");
    spawn()
}

/// [`Command::spawn`] under [`spawn_locked`].
///
/// # Errors
///
/// The child cannot be spawned.
pub fn spawn_child_locked(cmd: &mut Command) -> io::Result<Child> {
    #[expect(clippy::disallowed_methods, reason = "this is the locked spawn the ban points to")]
    spawn_locked(|| cmd.spawn())
}

/// [`Command::status`] with the spawn taken under [`spawn_locked`]; the wait runs
/// after the lock is released.
///
/// # Errors
///
/// The child cannot be spawned, or waiting for it fails.
pub fn status_locked(cmd: &mut Command) -> io::Result<ExitStatus> {
    spawn_child_locked(cmd)?.wait()
}

/// [`Command::output`] with the spawn taken under [`spawn_locked`]: stdin is
/// `/dev/null`, stdout and stderr are piped.
///
/// # Errors
///
/// The child cannot be spawned, or reading its output or waiting for it fails.
pub fn output_locked(cmd: &mut Command) -> io::Result<Output> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    spawn_child_locked(cmd)?.wait_with_output()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_locked_returns_the_closure_value() {
        assert_eq!(spawn_locked(|| 7), 7);
    }

    #[test]
    fn spawn_locked_releases_the_lock_after_the_spawn() {
        spawn_locked(|| ());
        let joined = std::thread::spawn(|| spawn_locked(|| 1)).join();
        assert_eq!(joined.expect("second spawn must not panic"), 1);
    }

    #[test]
    fn spawn_locked_closures_on_two_threads_never_overlap() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc;
        use std::sync::Arc;
        use std::time::Duration;

        let first_inside = Arc::new(AtomicBool::new(false));
        let second_ran = Arc::new(AtomicBool::new(false));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();

        let first = {
            let first_inside = Arc::clone(&first_inside);
            std::thread::spawn(move || {
                spawn_locked(|| {
                    first_inside.store(true, Ordering::SeqCst);
                    entered_tx.send(()).expect("signal entry");
                    release_rx.recv().expect("wait for release");
                    first_inside.store(false, Ordering::SeqCst);
                });
            })
        };
        entered_rx.recv().expect("first closure entered");

        let second = {
            let first_inside = Arc::clone(&first_inside);
            let second_ran = Arc::clone(&second_ran);
            std::thread::spawn(move || {
                spawn_locked(|| {
                    assert!(!first_inside.load(Ordering::SeqCst), "closures overlapped");
                    second_ran.store(true, Ordering::SeqCst);
                });
            })
        };
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            !second_ran.load(Ordering::SeqCst),
            "the second closure must wait while the first holds the lock"
        );

        release_tx.send(()).expect("release the first closure");
        first.join().expect("first thread");
        second.join().expect("second thread must not see an overlap");
        assert!(second_ran.load(Ordering::SeqCst), "the second closure runs after the first");
    }

    #[cfg(unix)]
    #[test]
    fn output_locked_captures_both_streams_and_the_status() {
        let out = output_locked(Command::new("sh").args(["-c", "echo out; echo err >&2; exit 3"]))
            .expect("sh must spawn");
        assert_eq!(out.stdout, b"out\n");
        assert_eq!(out.stderr, b"err\n");
        assert_eq!(out.status.code(), Some(3));
    }

    #[cfg(unix)]
    #[test]
    fn status_locked_reports_the_exit_code() {
        let status =
            status_locked(Command::new("sh").args(["-c", "exit 4"])).expect("sh must spawn");
        assert_eq!(status.code(), Some(4));
    }

    #[cfg(unix)]
    #[test]
    fn spawn_child_locked_keeps_the_configured_stdio() {
        let child = spawn_child_locked(
            Command::new("sh").args(["-c", "echo piped"]).stdout(Stdio::piped()),
        )
        .expect("sh must spawn");
        let out = child.wait_with_output().expect("wait");
        assert_eq!(out.stdout, b"piped\n");
    }

    #[cfg(unix)]
    #[test]
    fn output_locked_gives_the_child_an_empty_stdin() {
        let out = output_locked(Command::new("sh").args(["-c", "cat; echo done"]))
            .expect("sh must spawn");
        assert_eq!(out.stdout, b"done\n");
    }
}
