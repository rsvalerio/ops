//! Run-before-push hook extension: install and manage git pre-push hooks.

use ops_extension::ExtensionType;

/// Extension identifier, also the command the installed hook execs and the
/// `.ops.toml` `[commands.<name>]` key, so all three agree.
pub const NAME: &str = "run-before-push";
/// One-line description shown by `ops about` for this extension.
pub const DESCRIPTION: &str = "Setup git pre-push hook to run an ops command of your choice";
/// CLI-facing short name — the subcommand the user types.
pub const SHORTNAME: &str = "run-before-push";

/// Command extension wiring the pre-push install and dispatch surface.
pub struct RunBeforePushExtension;

ops_extension::impl_extension! {
    RunBeforePushExtension,
    name: NAME,
    description: DESCRIPTION,
    shortname: SHORTNAME,
    types: ExtensionType::COMMAND,
    data_provider_name: None,
    register_data_providers: |_self, _registry| {},
    factory: RUN_BEFORE_PUSH_FACTORY = |_, _| {
        Some((NAME, Box::new(RunBeforePushExtension)))
    },
}

/// The shell script installed as `.git/hooks/pre-push`.
///
/// After the shared bypass-then-probe prologue, it captures git's ref-update
/// stdin into [`REF_UPDATES_ENV_VAR`] and execs `ops` from `/dev/null`, so no
/// configured command consumes the stream. A failed capture aborts (an empty
/// stream would mean "nothing to push"), and the capture is bounded so `exec`
/// cannot hit `E2BIG`; overflow sets [`REFS_TRUNCATED_ENV_VAR`] so every check runs.
const HOOK_SCRIPT: &str = ops_hook_common::hook_script! {
    name: "run-before-push",
    hook_filename: "pre-push",
    skip_env_var: "SKIP_OPS_RUN_BEFORE_PUSH",
    tail:
        "# git writes one ref-update line per pushed ref to this hook's stdin. Read a\n",
        "# bounded prefix here and hand ops /dev/null so no configured command can\n",
        "# consume the stream. Two load-bearing details:\n",
        "#\n",
        "# - The capture's exit status is checked because $(...) collapses 'no ref\n",
        "#   updates' and 'could not read the stream' into the same empty string —\n",
        "#   and the empty stream skips every configured check downstream.\n",
        "# - execve caps one environment string at 131072 bytes, so a whole-stream\n",
        "#   capture would die at exec with E2BIG on pushes beyond ~1000 refs. The\n",
        "#   read is bounded to 96000 bytes plus one probe byte. Command\n",
        "#   substitution strips trailing newlines, so a stream whose bytes\n",
        "#   1..=96000 are refs and byte 96001 is a newline would otherwise\n",
        "#   shrink below the length check and hide the truncation; appending a\n",
        "#   non-newline sentinel byte inside the substitution (then stripping it\n",
        "#   after the check) keeps the captured length honest, while `exit $ret`\n",
        "#   still propagates head's status. A value longer than 96001 with the\n",
        "#   sentinel attached means the stream was truncated, which sets the\n",
        "#   truncation marker below so ops runs every configured check instead of\n",
        "#   classifying a prefix.\n",
        "OPS_PRE_PUSH_REFS=\"$(head -c 96001; ret=$?; printf x; exit $ret)\"\n",
        "capture_status=$?\n",
        "if [ \"$capture_status\" -ne 0 ]; then\n",
        "    echo \"pre-push: failed to read git's ref-update stream (head exited with status $capture_status); refusing to skip the configured checks.\" >&2\n",
        "    exit 1\n",
        "fi\n",
        "if [ \"${#OPS_PRE_PUSH_REFS}\" -gt 96001 ]; then\n",
        "    OPS_PRE_PUSH_REFS_TRUNCATED=1\n",
        "    echo \"pre-push: ref-update stream exceeds the 96000-byte capture budget; running all configured checks.\" >&2\n",
        "else\n",
        "    OPS_PRE_PUSH_REFS_TRUNCATED=\n",
        "fi\n",
        "# Strip the sentinel byte appended inside the capture; it has served its\n",
        "# purpose (preserving trailing newlines through the substitution) and must\n",
        "# not reach ops as stream content.\n",
        "OPS_PRE_PUSH_REFS=\"${OPS_PRE_PUSH_REFS%x}\"\n",
        "export OPS_PRE_PUSH_REFS OPS_PRE_PUSH_REFS_TRUNCATED\n",
        "exec ops run-before-push </dev/null\n",
};

/// Environment variable that skips the run-before-push check.
///
/// Truthy values are defined by [`ops_hook_common::should_skip`].
pub const SKIP_ENV_VAR: &str = "SKIP_OPS_RUN_BEFORE_PUSH";

/// Environment variable through which the installed hook forwards git's
/// pre-push ref-update stream to `ops`.
///
/// Absent on a manual invocation; present (possibly empty) only when the
/// stream was actually read, since the hook aborts on a failed capture. The
/// value is a bounded prefix; truncation is flagged by [`REFS_TRUNCATED_ENV_VAR`].
pub const REF_UPDATES_ENV_VAR: &str = "OPS_PRE_PUSH_REFS";

/// Environment variable the hook sets to `1` when the ref-update stream
/// exceeded its capture budget.
///
/// [`push_refs`] then returns [`PushRefs::Run`] rather than classify a
/// prefix that might look delete-only.
pub const REFS_TRUNCATED_ENV_VAR: &str = "OPS_PRE_PUSH_REFS_TRUNCATED";

/// The most bytes of git's ref-update stream the hook forwards; kept under
/// [`EXECVE_MAX_ARG_STRLEN`] so `exec ops` cannot fail with `E2BIG`.
/// [`HOOK_SCRIPT`] spells it out literally; a unit test pins those spellings.
const CAPTURE_BUDGET_BYTES: usize = 96_000;

/// `execve`'s cap on one argument or environment string, including its
/// `NAME=` prefix and terminating NUL (`MAX_ARG_STRLEN`, 32 pages on Linux).
const EXECVE_MAX_ARG_STRLEN: usize = 131_072;

// The forwarded `OPS_PRE_PUSH_REFS=<capture>` string must fit under the
// exec cap, or `exec ops` dies with `E2BIG` on exactly the large pushes.
const _: () = assert!(
    REF_UPDATES_ENV_VAR.len() + 1 + CAPTURE_BUDGET_BYTES + 1 + 1 < EXECVE_MAX_ARG_STRLEN,
    "the capture budget must leave the forwarded env string under execve's cap"
);

/// Upper bound on parsed ref-update lines (external input); past it, run the checks.
///
/// With SHA-1 ids short-named streams can reach it within
/// [`CAPTURE_BUDGET_BYTES`]; with SHA-256 the capture truncates first.
const MAX_REF_UPDATE_LINES: usize = 1_000;

/// What git's pre-push ref-update stream says about this push.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushRefs {
    /// At least one ref update writes to the remote, the stream was absent
    /// (manual invocation), or it was malformed: run the configured commands.
    Run,
    /// Every ref update deletes a remote ref — nothing is being sent.
    DeleteOnly,
    /// git reported no ref updates at all.
    NothingToPush,
}

impl PushRefs {
    /// The operator-facing reason to short-circuit, or `None` to run.
    #[must_use]
    pub const fn skip_reason(self) -> Option<&'static str> {
        match self {
            Self::Run => None,
            Self::DeleteOnly => Some("delete-only push"),
            Self::NothingToPush => Some("nothing to push"),
        }
    }
}

/// The local-ref field git's pre-push stream carries for a ref deletion,
/// always paired with an all-zero local object id (githooks(5), pre-push).
const DELETE_MARKER: &str = "(delete)";

/// True for a git object id: 40 (SHA-1) or 64 (SHA-256) hex digits.
fn is_object_id(field: &str) -> bool {
    matches!(field.len(), 40 | 64) && field.bytes().all(|b| b.is_ascii_hexdigit())
}

/// True for the all-zero object id git uses as its "no such object" sentinel.
fn is_zero_object_id(field: &str) -> bool {
    is_object_id(field) && field.bytes().all(|b| b == b'0')
}

/// Classify git's pre-push ref-update stream.
///
/// `None` (variable unset) is a manual invocation. Only a fully understood
/// stream can skip work: a malformed line, a `(delete)` without an all-zero
/// local oid (or vice versa), or more than `MAX_REF_UPDATE_LINES` lines
/// yields [`PushRefs::Run`], so a parser gap never disables the gate.
#[must_use]
pub fn classify_ref_updates(stream: Option<&str>) -> PushRefs {
    let Some(stream) = stream else {
        return PushRefs::Run;
    };

    let mut updates = 0usize;
    let mut deletions = 0usize;
    for line in stream.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if updates.saturating_add(deletions) >= MAX_REF_UPDATE_LINES {
            return PushRefs::Run;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [local_ref, local_oid, _remote_ref, remote_oid] = fields[..] else {
            return PushRefs::Run;
        };
        if !is_object_id(local_oid) || !is_object_id(remote_oid) {
            return PushRefs::Run;
        }
        // A deletion carries both `(delete)` and an all-zero local oid; either
        // alone is not understood, so run the checks.
        match (local_ref == DELETE_MARKER, is_zero_object_id(local_oid)) {
            (true, true) => deletions = deletions.saturating_add(1),
            (false, false) => updates = updates.saturating_add(1),
            _ => return PushRefs::Run,
        }
    }

    match (updates, deletions) {
        (0, 0) => PushRefs::NothingToPush,
        (0, _) => PushRefs::DeleteOnly,
        _ => PushRefs::Run,
    }
}

/// Classify the stream the hook forwarded through [`REF_UPDATES_ENV_VAR`].
///
/// A set truncation marker yields [`PushRefs::Run`]: a prefix could look delete-only.
#[must_use]
pub fn push_refs() -> PushRefs {
    if refs_truncated() {
        return PushRefs::Run;
    }
    classify_ref_updates(std::env::var(REF_UPDATES_ENV_VAR).ok().as_deref())
}

/// True when the installed hook signalled [`REFS_TRUNCATED_ENV_VAR`] = `1`.
fn refs_truncated() -> bool {
    std::env::var(REFS_TRUNCATED_ENV_VAR).is_ok_and(|v| v == "1")
}

/// Pre-run gate for the `run-before-push` dispatch path: `Some(reason)` to
/// short-circuit the hook with success, `None` to run the configured commands.
#[must_use]
pub fn skip_reason() -> Option<&'static str> {
    push_refs().skip_reason()
}

ops_hook_common::impl_hook_wrappers! {
    name: NAME,
    hook_filename: "pre-push",
    hook_script: HOOK_SCRIPT,
    skip_env_var: SKIP_ENV_VAR,
    legacy_markers: &["ops run-before-push", "ops before-push"],
    command_help: "Run run-before-push checks before pushing",
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every test here that spawns a child (directly or via `run_hook_script`)
    // must be `#[serial_test::serial]`: `Command` snapshots environ, which the
    // serial `EnvGuard` tests mutate.

    const SHA1_A: &str = "1111111111111111111111111111111111111111";
    const SHA1_B: &str = "2222222222222222222222222222222222222222";
    const ZERO: &str = "0000000000000000000000000000000000000000";

    /// Write an executable `ops` stand-in into `dir`.
    #[cfg(unix)]
    fn fake_ops(dir: &std::path::Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;

        let path = dir.join("ops");
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Run `HOOK_SCRIPT` under `/bin/sh` in `path` with `stdin`, `envs` and
    /// `path_value` as the child's `PATH`. Missing-ops tests pass an empty
    /// tempdir; dispatch tests need `head`/`cat` and pass [`dispatch_path`].
    #[cfg(unix)]
    fn run_hook_script(
        path: &std::path::Path,
        path_value: &std::ffi::OsStr,
        stdin: &str,
        envs: &[(&str, &str)],
    ) -> (std::process::ExitStatus, String, String) {
        use std::io::Write as _;

        let script = path.join("pre-push");
        std::fs::write(&script, HOOK_SCRIPT).unwrap();

        let mut command = std::process::Command::new("/bin/sh");
        command
            .arg(&script)
            .env("PATH", path_value)
            // Drop an inherited bypass, which would exit before the code under
            // test; `envs` re-set it where a test wants it.
            .env_remove(SKIP_ENV_VAR)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        for (key, value) in envs {
            command.env(key, value);
        }
        let mut child = ops_core::subprocess::spawn_child_locked(&mut command).unwrap();
        // The bounded capture may close the pipe early; only BrokenPipe is tolerated.
        if let Err(e) = child.stdin.take().unwrap().write_all(stdin.as_bytes()) {
            assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "unexpected stdin write error");
        }
        let out = child.wait_with_output().unwrap();
        (
            out.status,
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    /// `dir` first so its fake `ops` shadows any real one, then the inherited `PATH`.
    #[cfg(unix)]
    fn dispatch_path(dir: &std::path::Path) -> std::ffi::OsString {
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let entries = std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&inherited));
        std::env::join_paths(entries).expect("tempdir path joins into PATH")
    }

    #[test]
    fn hook_script_contains_ops_run_before_push() {
        assert!(HOOK_SCRIPT.contains("ops run-before-push"));
    }

    /// The script must not depend on bash being installed.
    #[test]
    fn hook_script_uses_posix_sh_shebang() {
        assert!(
            HOOK_SCRIPT.starts_with("#!/bin/sh\n"),
            "HOOK_SCRIPT must not depend on bash, got: {HOOK_SCRIPT}"
        );
        assert!(!HOOK_SCRIPT.contains("bash"));
    }

    #[test]
    fn hook_script_guards_missing_ops_binary() {
        assert!(HOOK_SCRIPT.contains("command -v ops"));
        assert!(HOOK_SCRIPT.contains(SKIP_ENV_VAR));
        assert!(HOOK_SCRIPT.contains("exit 1"));
    }

    /// `ops` must get `/dev/null`, never git's ref-update pipe.
    #[test]
    fn hook_script_redirects_ops_stdin_from_dev_null() {
        assert!(HOOK_SCRIPT.contains("exec ops run-before-push </dev/null"));
        assert!(HOOK_SCRIPT.contains(REF_UPDATES_ENV_VAR));
    }

    /// `HOOK_SCRIPT` spells [`CAPTURE_BUDGET_BYTES`] literally; pin every spelling.
    #[test]
    fn hook_script_capture_probes_derive_from_the_capture_budget() {
        let probe = CAPTURE_BUDGET_BYTES + 1;
        for needle in [
            format!("head -c {probe};"),
            format!("-gt {probe} ]"),
            format!("the {CAPTURE_BUDGET_BYTES}-byte capture budget"),
        ] {
            assert!(HOOK_SCRIPT.contains(&needle), "HOOK_SCRIPT must contain {needle:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_is_valid_posix_sh() {
        let dir = tempfile::tempdir().expect("tempdir");
        let script = dir.path().join("pre-push");
        std::fs::write(&script, HOOK_SCRIPT).unwrap();
        let status = ops_core::subprocess::status_locked(
            std::process::Command::new("/bin/sh").arg("-n").arg(&script),
        )
        .unwrap();
        assert!(status.success(), "HOOK_SCRIPT must parse under `sh -n`");
    }

    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_hands_ops_an_empty_stdin_and_forwards_refs_via_env() {
        let dir = tempfile::tempdir().expect("tempdir");
        fake_ops(
            dir.path(),
            "#!/bin/sh\nprintf 'stdin=[%s]\\n' \"$(cat)\"\nprintf 'refs=[%s]\\n' \"$OPS_PRE_PUSH_REFS\"\n",
        );

        let line = format!("refs/heads/main {SHA1_A} refs/heads/main {SHA1_B}");
        let path_value = dispatch_path(dir.path());
        let (status, stdout, stderr) =
            run_hook_script(dir.path(), &path_value, &format!("{line}\n"), &[]);

        assert!(status.success(), "hook failed: {stderr}");
        assert!(
            stdout.contains("stdin=[]"),
            "spawned command must observe EOF on stdin, got: {stdout}"
        );
        // The sentinel keeps git's trailing newline through `$(...)`.
        assert!(
            stdout.contains(&format!("refs=[{line}\n]")),
            "ref updates must reach ops through {REF_UPDATES_ENV_VAR} with their\n\
             trailing newline intact, got: {stdout:?}"
        );
        // …and the sentinel byte itself must not survive into the value.
        assert!(
            !stdout.contains(&format!("refs=[{line}\nx")),
            "the sentinel byte must be stripped before export, got: {stdout:?}"
        );
    }

    /// PATH is only the empty tempdir, so the probe fails on every machine.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_fails_closed_with_diagnostic_when_ops_is_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path_value = dir.path().as_os_str();
        let (status, _stdout, stderr) = run_hook_script(dir.path(), path_value, "", &[]);

        assert!(!status.success(), "a hook that cannot verify must not pass");
        assert!(stderr.contains("ops"), "stderr must name ops: {stderr}");
        assert!(stderr.contains(".git/hooks/pre-push"), "stderr must name the hook: {stderr}");
        assert!(stderr.contains(SKIP_ENV_VAR), "stderr must name the bypass: {stderr}");
    }

    /// A failed ref capture (no `head` on PATH) must not exit 0: the empty
    /// stream would read as "nothing to push" and skip every check.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_fails_closed_when_the_ref_capture_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        fake_ops(dir.path(), "#!/bin/sh\necho OPS-WAS-REACHED\n");

        // The fake ops resolves but `head` does not, so only the capture fails.
        let (status, stdout, stderr) = run_hook_script(
            dir.path(),
            dir.path().as_os_str(),
            "refs/heads/main 1111 refs/heads/main 2222\n",
            &[],
        );

        assert_ne!(
            status.code(),
            Some(0),
            "a failed capture must never skip the configured checks"
        );
        assert!(stderr.contains("pre-push"), "the diagnostic must name the hook: {stderr}");
        assert!(
            stderr.contains("ref-update"),
            "the diagnostic must name what could not be read: {stderr}"
        );
        assert!(
            !stdout.contains("OPS-WAS-REACHED"),
            "ops must not run on a failed capture, stdout was: {stdout}"
        );
    }

    /// A stream past `execve`'s per-string cap must dispatch without `E2BIG`,
    /// truncated to the budget and marked so [`push_refs`] runs every check.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_dispatches_an_oversized_stream_without_e2big() {
        let dir = tempfile::tempdir().expect("tempdir");
        fake_ops(
            dir.path(),
            "#!/bin/sh\nprintf 'len=%s truncated=[%s]\\n' \"${#OPS_PRE_PUSH_REFS}\" \"$OPS_PRE_PUSH_REFS_TRUNCATED\"\n",
        );

        // ~262 KB, twice the per-string exec cap.
        let line =
            format!("refs/heads/branch-{:04} {SHA1_A} refs/heads/branch-{:04} {SHA1_B}", 0, 0);
        let stream = format!("{line}\n").repeat(2000);

        let path_value = dispatch_path(dir.path());
        let (status, stdout, stderr) = run_hook_script(dir.path(), &path_value, &stream, &[]);

        assert_eq!(
            status.code(),
            Some(0),
            "the oversized push must dispatch, not die at exec; stderr was: {stderr}"
        );
        assert!(
            stderr.contains("capture budget"),
            "the truncation must be said out loud, stderr was: {stderr}"
        );
        assert!(
            stdout.contains("truncated=[1]"),
            "ops must see the truncation marker, stdout was: {stdout}"
        );
        let captured_len = stdout
            .lines()
            .find_map(|l| l.strip_prefix("len="))
            .and_then(|l| l.split_whitespace().next())
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or_default();
        assert_eq!(
            captured_len,
            CAPTURE_BUDGET_BYTES + 1,
            "the capture must stop at the budget plus the sentinel byte, stdout was: {stdout}"
        );
    }

    /// The boundary the sentinel exists for: byte 96001 is a newline, which
    /// `$(...)` would strip, hiding the truncation from the length check.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_marks_truncation_when_byte_96001_is_a_newline() {
        let dir = tempfile::tempdir().expect("tempdir");
        fake_ops(
            dir.path(),
            "#!/bin/sh\nprintf 'len=%s truncated=[%s]\\n' \"${#OPS_PRE_PUSH_REFS}\" \"$OPS_PRE_PUSH_REFS_TRUNCATED\"\n",
        );

        // 96000 non-newline bytes, a newline at byte 96001, then more stream
        // — head stops at 96001 bytes, holding exactly one trailing newline.
        let stream = format!(
            "{}\n{}",
            "a".repeat(CAPTURE_BUDGET_BYTES),
            "refs/heads/x 1111 refs/heads/x 2222\n"
        );

        let path_value = dispatch_path(dir.path());
        let (status, stdout, stderr) = run_hook_script(dir.path(), &path_value, &stream, &[]);

        assert_eq!(
            status.code(),
            Some(0),
            "the boundary push must dispatch, not die; stderr was: {stderr}"
        );
        assert!(
            stdout.contains("truncated=[1]"),
            "a newline at byte 96001 must still read as truncation, stdout was: {stdout}"
        );
        // The newline survives: 96001 bytes, not the 96000 a bare `$(...)` leaves.
        let captured_len = stdout
            .lines()
            .find_map(|l| l.strip_prefix("len="))
            .and_then(|l| l.split_whitespace().next())
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or_default();
        assert_eq!(
            captured_len,
            CAPTURE_BUDGET_BYTES + 1,
            "the newline at byte 96001 must survive into the env var, stdout was: {stdout}"
        );
    }

    /// The missing-ops diagnostic advertises the bypass, so it must work with `ops` off PATH.
    #[cfg(unix)]
    #[test]
    #[serial_test::serial]
    fn hook_script_honours_the_bypass_when_ops_is_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path_value = dir.path().as_os_str();

        for value in ["1", "true", "TRUE", "Yes", "on"] {
            let (status, _stdout, stderr) =
                run_hook_script(dir.path(), path_value, "", &[(SKIP_ENV_VAR, value)]);
            assert_eq!(status.code(), Some(0), "{value:?} must skip cleanly, stderr was: {stderr}");
        }

        // A value `should_skip` rejects must still reach the probe and fail.
        let (status, _stdout, _stderr) =
            run_hook_script(dir.path(), path_value, "", &[(SKIP_ENV_VAR, "maybe")]);
        assert_eq!(status.code(), Some(1));
    }

    #[test]
    fn classify_reports_delete_only_at_exactly_the_line_bound() {
        let line = format!("(delete) {ZERO} refs/heads/old {SHA1_A}\n");
        let stream = line.repeat(MAX_REF_UPDATE_LINES);
        assert_eq!(classify_ref_updates(Some(&stream)), PushRefs::DeleteOnly);
    }

    #[test]
    fn classify_runs_when_the_stream_exceeds_the_line_bound() {
        let line = format!("(delete) {ZERO} refs/heads/old {SHA1_A}\n");
        let stream = line.repeat(MAX_REF_UPDATE_LINES.saturating_add(1));
        assert_eq!(classify_ref_updates(Some(&stream)), PushRefs::Run);
    }

    /// Pins the [`MAX_REF_UPDATE_LINES`] doc's SHA-1 vs SHA-256 arithmetic.
    #[test]
    fn line_bound_relation_to_capture_budget_per_oid_format() {
        // Two oids, three separators, a newline, no refname bytes.
        let min_line = |oid_len: usize| 2 * oid_len + 4;
        assert!(MAX_REF_UPDATE_LINES * min_line(40) < CAPTURE_BUDGET_BYTES);
        assert!(MAX_REF_UPDATE_LINES * min_line(64) > CAPTURE_BUDGET_BYTES);

        // A concrete SHA-1 stream that hits the line bound inside the budget.
        let line = format!("(delete) {ZERO} a {SHA1_A}\n");
        assert!(line.len() * (MAX_REF_UPDATE_LINES + 1) <= CAPTURE_BUDGET_BYTES);
    }

    #[test]
    fn install_hook_updates_legacy_before_push_hook() {
        let dir = tempfile::tempdir().expect("tempdir");
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(git_dir.join("hooks/pre-push"), "#!/bin/sh\nexec ops before-push\n")
            .unwrap();

        let mut buf = Vec::new();
        let path = install_hook(&git_dir, &mut buf).expect("install_hook");

        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, HOOK_SCRIPT);

        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("Updating outdated"));
    }

    #[test]
    fn extension_constants() {
        assert!(
            HOOK_SCRIPT.contains(&format!("ops {NAME}")),
            "HOOK_SCRIPT must dispatch to `ops {NAME}`, got: {HOOK_SCRIPT}"
        );
        assert_eq!(SHORTNAME, NAME, "shortname must track NAME");
        assert!(
            NAME.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                && NAME.starts_with(|c: char| c.is_ascii_lowercase()),
            "NAME must be kebab-case, got: {NAME}"
        );
        assert!(!DESCRIPTION.is_empty(), "expected non-empty: {DESCRIPTION:?}");
    }

    /// Pin each `HOOK_CONFIG` field so a constant copied from the commit crate fails here.
    #[test]
    fn hook_config_pins_every_macro_argument() {
        assert_eq!(HOOK_CONFIG.hook_filename, "pre-push");
        assert_eq!(HOOK_CONFIG.skip_env_var, SKIP_ENV_VAR);
        assert_eq!(SKIP_ENV_VAR, "SKIP_OPS_RUN_BEFORE_PUSH");
        assert_eq!(HOOK_CONFIG.name, NAME);
        assert_eq!(HOOK_CONFIG.hook_script, HOOK_SCRIPT);

        assert!(
            !HOOK_CONFIG.command_help.is_empty(),
            "expected non-empty: {:?}",
            HOOK_CONFIG.command_help
        );
        let help = HOOK_CONFIG.command_help.to_ascii_lowercase();
        assert!(
            help.contains("push") && !help.contains("commit"),
            "command_help must describe the push hook, got: {}",
            HOOK_CONFIG.command_help
        );
    }

    /// Markers copied from the commit crate would block upgrading a real legacy pre-push hook.
    #[test]
    fn hook_config_legacy_markers_only_match_push_hooks() {
        assert!(
            !HOOK_CONFIG.legacy_markers.is_empty(),
            "expected non-empty: {:?}",
            HOOK_CONFIG.legacy_markers
        );
        for marker in HOOK_CONFIG.legacy_markers {
            assert!(
                marker.contains("push") && !marker.contains("commit"),
                "legacy marker must refer to a push hook, got: {marker}"
            );
        }
        assert!(
            HOOK_CONFIG.legacy_markers.iter().any(|m| HOOK_SCRIPT.contains(*m)),
            "the current HOOK_SCRIPT must be covered by a legacy marker"
        );
    }
}
