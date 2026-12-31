//! The CI wrapper every Rust repo carries: `.github/workflows/ci.yml`, a thin
//! caller of forge's rust-ci at its moving `@v1` tag, so the gates follow
//! forge's releases. Jobs a repo adds are its own.

use std::io::ErrorKind;
use std::path::Path;

use anyhow::Context;

use crate::compare::Drift;
use crate::release::{self, Workflow, LINT_ALLOW_LOCATION};
use crate::{write_file, Outcome, Written};

/// The wrapper around forge's rust-ci.
pub const CI_WORKFLOW: Workflow = Workflow {
    path: ".github/workflows/ci.yml",
    template: include_str!("../templates/ci.yml"),
    calls: "rsvalerio/forge/.github/workflows/rust-ci.yml",
    formerly: None,
};

/// The wrapper around forge's commit checks, written by [`scaffold_commits`] and checked by nothing:
/// a repo opts in.
const COMMITS_WORKFLOW: Workflow = Workflow {
    path: ".github/workflows/commits.yml",
    template: include_str!("../templates/commits.yml"),
    calls: "rsvalerio/forge/.github/workflows/commits.yml",
    formerly: None,
};

/// The ref `ci.yml` must call rust-ci at: forge's moving major tag.
pub const FORGE_REF: &str = "v1";

/// `.ops.toml` with forge's allow entry added, or `None` when one already
/// covers rust-ci. Planned before any write, so a bad merge writes nothing.
pub type LintAllow = Option<(toml_edit::DocumentMut, Outcome)>;

/// Plan the allow entry for rust-ci's call, through the release scaffold's merge.
pub fn plan_lint_allow(root: &Path) -> anyhow::Result<LintAllow> {
    release::plan_lint_allow(root, &[CI_WORKFLOW.calls])
}

/// Write `ci.yml` (kept unless `force`) and the planned allow entry.
pub fn scaffold(root: &Path, force: bool, lint_allow: LintAllow) -> anyhow::Result<Vec<Written>> {
    write_wrapper(root, &CI_WORKFLOW, force, lint_allow)
}

fn write_wrapper(
    root: &Path,
    workflow: &Workflow,
    force: bool,
    lint_allow: LintAllow,
) -> anyhow::Result<Vec<Written>> {
    let outcome = write_file(root, workflow.path, workflow.template, force)?;
    let mut written = vec![Written { target: workflow.path.to_owned(), outcome }];
    if let Some((doc, outcome)) = lint_allow {
        ops_core::config::write_ops_toml(&root.join(".ops.toml"), &doc)?;
        written.push(Written { target: LINT_ALLOW_LOCATION.to_owned(), outcome });
    }
    Ok(written)
}

/// Write `commits.yml` (kept unless `force`), with its allow entry when none covers it.
///
/// # Errors
///
/// If `.ops.toml` cannot take the entry, or a file cannot be written.
pub fn scaffold_commits(root: &Path, force: bool) -> anyhow::Result<Vec<Written>> {
    let lint_allow = release::plan_lint_allow(root, &[COMMITS_WORKFLOW.calls])?;
    write_wrapper(root, &COMMITS_WORKFLOW, force, lint_allow)
}

/// The refs each uncommented `uses:` line calls `calls` at.
fn call_refs<'a>(text: &'a str, calls: &str) -> Vec<&'a str> {
    let call = format!("{calls}@");
    text.lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#') && line.contains("uses:"))
        .filter_map(|line| {
            let (_, rest) = line.split_once(call.as_str())?;
            rest.split(|c: char| c.is_whitespace() || matches!(c, '#' | '"' | '\'')).next()
        })
        .collect()
}

/// Drift unless `ci.yml` calls forge's rust-ci at [`FORGE_REF`].
pub fn check(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let path = CI_WORKFLOW.path;
    let text = match std::fs::read_to_string(root.join(path)) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            out.push(Drift::new(path, "missing; `ops init --rust` writes it"));
            return Ok(());
        }
        Err(e) => return Err(e).with_context(|| format!("reading {path}")),
    };
    let refs = call_refs(&text, CI_WORKFLOW.calls);
    if refs.is_empty() {
        out.push(Drift::new(
            path,
            format!(
                "does not call forge's {}, so nothing runs the gates in CI; \
                 `ops init --rust --force` rewrites it",
                CI_WORKFLOW.calls
            ),
        ));
    } else if !refs.contains(&FORGE_REF) {
        out.push(Drift::new(
            path,
            format!(
                "calls forge's rust-ci at @{}, not @{FORGE_REF}, so its gates stop following \
                 forge's releases; call {}@{FORGE_REF}",
                refs.join(", @"),
                CI_WORKFLOW.calls
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
