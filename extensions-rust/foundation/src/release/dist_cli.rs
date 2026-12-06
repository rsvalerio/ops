//! `.github/workflows/release.yml` is plain `dist generate --mode=ci` output.
//!
//! ops writes no copy of it: the scaffold writes the dist config it is
//! generated from (`dist-workspace.toml` and `.github/dist-build-setup.yml`)
//! and then runs `dist generate`, and the check runs `dist plan`, which fails
//! when the file is not what dist would generate. Without `allow-dirty =
//! ["ci"]` that comparison is dist's own, so it follows each dist version.

use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use super::{Drift, DIST};

/// Where dist writes the release workflow.
pub const RELEASE_YML: &str = ".github/workflows/release.yml";

/// What [`generate`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Generated {
    /// `dist generate --mode=ci` wrote the workflow.
    Written,
    /// The dist program is not installed.
    NoDist,
    /// dist ran and failed; its output, summarised.
    Failed(String),
}

/// Run `<program> generate --mode=ci` at `root`.
#[must_use]
pub fn generate(root: &Path, program: &str) -> Generated {
    let mut cmd = Command::new(program);
    cmd.args(["generate", "--mode=ci"]).current_dir(root);
    match ops_core::subprocess::output_locked(&mut cmd) {
        Ok(out) if out.status.success() => Generated::Written,
        Ok(out) => Generated::Failed(summary(&out.stdout, &out.stderr)),
        Err(e) if e.kind() == ErrorKind::NotFound => Generated::NoDist,
        Err(e) => Generated::Failed(e.to_string()),
    }
}

/// `<program> plan` at `root` as drift at [`RELEASE_YML`]: `None` when it
/// passes or there is no workflow to check (its absence is drift already).
#[must_use]
pub fn plan_drift(root: &Path, program: &str) -> Option<Drift> {
    if !root.join(RELEASE_YML).is_file() || !root.join(DIST).is_file() {
        return None;
    }
    let mut cmd = Command::new(program);
    cmd.arg("plan").current_dir(root);
    let message = match ops_core::subprocess::output_locked(&mut cmd) {
        Ok(out) if out.status.success() => return None,
        Ok(out) => format!(
            "`{program} plan` fails: {}; regenerate it with `{program} generate --mode=ci`",
            summary(&out.stdout, &out.stderr)
        ),
        Err(e) if e.kind() == ErrorKind::NotFound => format!(
            "not checked: `{program}` is not installed; install cargo-dist at {DIST}'s \
             cargo-dist-version and rerun"
        ),
        Err(e) => format!("not checked: running `{program} plan` failed: {e}"),
    };
    Some(Drift::new(RELEASE_YML, message))
}

/// The most characters of dist's output a message carries.
const MAX_SUMMARY: usize = 400;

/// dist's diagnostics on one line: its box-drawing gutter dropped, blank
/// lines skipped, cut at [`MAX_SUMMARY`] characters.
fn summary(stdout: &[u8], stderr: &[u8]) -> String {
    let text = format!("{}\n{}", String::from_utf8_lossy(stderr), String::from_utf8_lossy(stdout));
    let gutter = |c: char| c.is_whitespace() || "│╭╰─▶×·┬┴├┤╮╯".contains(c);
    let joined = text
        .lines()
        .map(|l| l.trim_matches(gutter))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if joined.chars().count() > MAX_SUMMARY {
        let cut: String = joined.chars().take(MAX_SUMMARY).collect();
        format!("{cut}…")
    } else if joined.is_empty() {
        "no output".to_owned()
    } else {
        joined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_program_is_reported_not_raised() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        assert_eq!(generate(dir.path(), "ops-test-no-such-dist"), Generated::NoDist);
        std::fs::create_dir_all(dir.path().join(".github/workflows")).expect("dirs");
        std::fs::write(dir.path().join(RELEASE_YML), "name: Release\n").expect("yml");
        assert_eq!(plan_drift(dir.path(), "ops-test-no-such-dist"), None, "no dist-workspace.toml");
        std::fs::write(dir.path().join(DIST), "[dist]\n").expect("dist");
        let drift = plan_drift(dir.path(), "ops-test-no-such-dist").expect("drift");
        assert_eq!(drift.location, RELEASE_YML);
        assert!(drift.message.starts_with("not checked"), "{drift:?}");
    }

    #[test]
    fn a_failing_program_is_summarised() {
        let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join(".github/workflows")).expect("dirs");
        std::fs::write(dir.path().join(RELEASE_YML), "name: Release\n").expect("yml");
        std::fs::write(dir.path().join(DIST), "[dist]\n").expect("dist");
        // `false` ignores its arguments and fails, like a dist plan that rejects the file.
        let drift = plan_drift(dir.path(), "false").expect("drift");
        assert!(drift.message.contains("`false plan` fails: no output"), "{drift:?}");
        assert!(matches!(generate(dir.path(), "false"), Generated::Failed(_)));
        assert_eq!(plan_drift(dir.path(), "true"), None);
    }

    #[test]
    fn the_summary_drops_the_gutter_and_is_bounded() {
        let err = "  × out of date\n  │\n  ╰─▶ run 'dist init'\n";
        assert_eq!(summary(b"", err.as_bytes()), "out of date run 'dist init'");
        let long = "x".repeat(1000);
        assert_eq!(summary(long.as_bytes(), b"").chars().count(), MAX_SUMMARY + 1);
    }
}
