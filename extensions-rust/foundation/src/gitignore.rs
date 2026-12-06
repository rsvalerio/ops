//! The `.gitignore` baseline `ops init --rust` writes. It is taste, not
//! policy, so nothing checks it: the scaffold only appends the template's
//! entries the file lacks (`cargo new` already writes one with `/target`)
//! and never removes or reorders a line.

use std::path::Path;

use anyhow::Context;

use crate::{append_block, Outcome, Written};

const GITIGNORE: &str = ".gitignore";

/// The entries a Rust repo ignores: build output at any depth, local
/// environment files, editor and OS debris, coverage data and reports.
pub const GITIGNORE_TEMPLATE: &str = include_str!("../templates/gitignore");

/// `text` with the template's missing entries appended under one comment,
/// or `None` when every entry is already there. Entries compare as trimmed
/// lines, so `/target` and `target/` are different entries.
fn merge(text: &str) -> Option<String> {
    let have: Vec<&str> = text.lines().map(str::trim).collect();
    let missing: Vec<&str> = GITIGNORE_TEMPLATE
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !have.contains(line))
        .collect();
    if missing.is_empty() {
        return None;
    }
    if text.is_empty() {
        return Some(GITIGNORE_TEMPLATE.to_owned());
    }
    let mut out = text.to_owned();
    let mut block = String::from("# Rust foundation baseline, added by `ops init --rust`\n");
    for line in missing {
        block.push_str(line);
        block.push('\n');
    }
    append_block(&mut out, &block);
    Some(out)
}

/// Write `.gitignore` from the template, or append the entries it lacks.
///
/// # Errors
///
/// If `.gitignore` exists but cannot be read, or the write fails.
pub fn scaffold(root: &Path) -> anyhow::Result<Written> {
    let path = root.join(GITIGNORE);
    let (text, existed) = match std::fs::read_to_string(&path) {
        Ok(text) => (text, true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), false),
        Err(e) => return Err(e).context("reading .gitignore"),
    };
    let outcome = match merge(&text) {
        None => Outcome::Kept,
        Some(merged) => {
            ops_core::config::atomic_write(&path, merged.as_bytes())
                .context("writing .gitignore")?;
            if existed {
                Outcome::Added
            } else {
                Outcome::Created
            }
        }
    };
    Ok(Written { target: GITIGNORE.to_owned(), outcome })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_gets_the_whole_template() {
        assert_eq!(merge("").as_deref(), Some(GITIGNORE_TEMPLATE));
    }

    #[test]
    fn only_missing_entries_are_appended_and_nothing_is_removed() {
        let merged = merge("/target\n.env\nmy-own\n").expect("entries are missing");
        assert!(merged.starts_with("/target\n.env\nmy-own\n\n# Rust foundation"), "{merged}");
        assert!(merged.contains("\ntarget/\n"), "{merged}");
        assert_eq!(merged.matches("\n.env\n").count(), 1, "{merged}");
    }

    #[test]
    fn a_complete_file_is_left_alone() {
        assert_eq!(merge(GITIGNORE_TEMPLATE), None);
        let merged = merge("x\n").expect("entries are missing");
        assert_eq!(merge(&merged), None);
    }

    #[test]
    fn scaffold_creates_then_keeps() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(scaffold(dir.path()).expect("scaffold").outcome, Outcome::Created);
        assert_eq!(scaffold(dir.path()).expect("scaffold").outcome, Outcome::Kept);
    }
}
