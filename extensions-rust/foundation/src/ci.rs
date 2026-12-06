//! The CI wrapper every Rust repo carries: `.github/workflows/ci.yml`, a thin
//! caller of forge's rust-ci, which runs the repo's own `ops verify` and
//! `ops qa`. Without it a scaffolded repo has gates and nothing running them.
//!
//! `ops init --rust` writes it, with the `.ops.toml` `[lint_actions] allow`
//! entry its version-pinned forge call needs. The foundation check requires
//! that it calls rust-ci at forge's moving `@v1` tag, so the gates follow
//! forge's releases rather than a frozen copy of them; jobs a repo adds are
//! its own.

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

/// The ref `ci.yml` must call rust-ci at: forge's moving major tag, which
/// forge's bump repoints at every release.
pub const FORGE_REF: &str = "v1";

/// `.ops.toml` with forge's allow entry added, or `None` when an entry
/// already covers rust-ci. Planned before the scaffold writes anything, so an
/// `.ops.toml` the merge cannot handle fails it with nothing written.
pub type LintAllow = Option<(toml_edit::DocumentMut, Outcome)>;

/// Plan the allow entry for rust-ci's call, through the release scaffold's merge.
pub fn plan_lint_allow(root: &Path) -> anyhow::Result<LintAllow> {
    release::plan_lint_allow(root, &[CI_WORKFLOW.calls])
}

/// Write `ci.yml` (kept when present unless `force`) and the planned allow
/// entry.
pub fn scaffold(root: &Path, force: bool, lint_allow: LintAllow) -> anyhow::Result<Vec<Written>> {
    let outcome = write_file(root, CI_WORKFLOW.path, CI_WORKFLOW.template, force)?;
    let mut written = vec![Written { target: CI_WORKFLOW.path.to_owned(), outcome }];
    if let Some((doc, outcome)) = lint_allow {
        ops_core::config::write_ops_toml(&root.join(".ops.toml"), &doc)?;
        written.push(Written { target: LINT_ALLOW_LOCATION.to_owned(), outcome });
    }
    Ok(written)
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

/// Drift when `ci.yml` is missing, does not call forge's rust-ci, or calls
/// it at a ref other than [`FORGE_REF`].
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
