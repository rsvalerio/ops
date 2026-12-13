//! Parse-only YAML validation via the `saphyr` event parser.
//!
//! Events, not `Yaml::load_from_str`, for security: the loader clones every
//! alias, so a few hundred bytes of nested anchors ("billion laughs") abort the
//! process. The event walk materialises nothing and rejects documents past
//! [`MAX_EXPANDED_NODES`] or [`MAX_NESTING_DEPTH`].

use std::collections::HashMap;

use saphyr_parser::{Event, Parser};

use crate::MAX_NESTING_DEPTH;
use crate::error::{CheckError, LimitExceeded};

/// Maximum number of nodes the **stream** would hold once every alias is
/// expanded.
///
/// Sized above what a 16 MiB file can reach without aliases. Stream-wide, not
/// per document: a per-document reset would let each `---` multiply the
/// ceiling.
pub const MAX_EXPANDED_NODES: u64 = 20_000_000;

/// `saphyr` numbers anchors from 1; 0 means "this node has no anchor".
const NO_ANCHOR: usize = 0;

/// Validate that `bytes` parses as YAML (one or more documents).
///
/// # Errors
/// Returns [`CheckError::InvalidUtf8`] when the bytes are not UTF-8, or
/// [`CheckError::Parse`] when the YAML parser rejects the input or the
/// document exceeds [`MAX_NESTING_DEPTH`] / [`MAX_EXPANDED_NODES`].
pub fn check_yaml(bytes: &[u8]) -> Result<(), CheckError> {
    let text = std::str::from_utf8(bytes).map_err(CheckError::InvalidUtf8)?;
    let mut parser = Parser::new_from_str(text);
    let mut budget = ExpansionBudget::default();
    while let Some(event) = parser.next_event() {
        let (event, _span) = event.map_err(CheckError::parse)?;
        if matches!(event, Event::StreamEnd) {
            break;
        }
        budget.observe(&event)?;
    }
    Ok(())
}

/// Tracks what the event stream would cost if a loader expanded it: a node
/// counts one, an alias what its anchor expands to. Never reset between
/// documents.
#[derive(Default)]
struct ExpansionBudget {
    level_cost: u64,
    /// For each open collection: its anchor id and the enclosing level's cost.
    open: Vec<(usize, u64)>,
    anchors: HashMap<usize, u64>,
}

impl ExpansionBudget {
    fn observe(&mut self, event: &Event<'_>) -> Result<(), CheckError> {
        match *event {
            Event::Scalar(_, _, anchor, _) => self.add(anchor, 1)?,
            Event::SequenceStart(anchor, _) | Event::MappingStart(anchor, _) => {
                self.open.push((anchor, self.level_cost));
                if u64::try_from(self.open.len()).unwrap_or(u64::MAX) > MAX_NESTING_DEPTH {
                    return Err(limit_exceeded("nesting depth", MAX_NESTING_DEPTH));
                }
                // The collection node itself; children accumulate on top.
                self.level_cost = 1;
            }
            Event::SequenceEnd | Event::MappingEnd => {
                if let Some((anchor, enclosing)) = self.open.pop() {
                    let cost = self.level_cost;
                    self.level_cost = enclosing;
                    self.add(anchor, cost)?;
                }
            }
            // A recursive alias has no recorded cost yet; the loader rejects
            // it, so charge one node.
            Event::Alias(id) => {
                let cost = self.anchors.get(&id).copied().unwrap_or(1);
                self.add(NO_ANCHOR, cost)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn add(&mut self, anchor: usize, cost: u64) -> Result<(), CheckError> {
        if anchor != NO_ANCHOR {
            self.anchors.insert(anchor, cost);
        }
        self.level_cost = self.level_cost.saturating_add(cost);
        if self.level_cost > MAX_EXPANDED_NODES {
            return Err(limit_exceeded("expanded node count", MAX_EXPANDED_NODES));
        }
        Ok(())
    }
}

fn limit_exceeded(what: &'static str, limit: u64) -> CheckError {
    CheckError::parse(LimitExceeded { what, limit })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_yaml_passes() {
        assert!(check_yaml(b"a: 1\nb:\n  - 2\n  - 3\n").is_ok());
    }

    #[test]
    fn multi_doc_yaml_passes() {
        assert!(check_yaml(b"a: 1\n---\nb: 2\n").is_ok());
    }

    #[test]
    fn invalid_yaml_fails() {
        let err = check_yaml(b"a: : :\n").unwrap_err();
        assert!(matches!(err, CheckError::Parse(_)), "expected Parse, got {err:?}");
        assert!(!err.to_string().is_empty(), "expected non-empty: {:?}", err.to_string());
    }

    #[test]
    fn modest_alias_use_is_still_accepted() {
        let doc = b"base: &b { a: 1, b: 2 }\nuse1: *b\nuse2: *b\n";
        assert!(check_yaml(doc).is_ok());
    }

    #[test]
    fn nested_anchor_bomb_is_rejected_instead_of_aborting_the_process() {
        use std::fmt::Write as _;

        // Nine levels, each aliasing the previous one nine times.
        let mut doc = String::from("a0: &a0 \"lol\"\n");
        for level in 1..=9 {
            let aliases = (0..9).map(|_| format!("*a{}", level - 1)).collect::<Vec<_>>().join(",");
            writeln!(doc, "a{level}: &a{level} [{aliases}]").unwrap();
        }
        assert!(doc.len() < 500, "bomb should stay tiny: {} bytes", doc.len());

        let err = check_yaml(doc.as_bytes()).unwrap_err();
        assert_eq!(err.to_string(), "input exceeds the expanded node count limit of 20000000");
    }

    #[test]
    fn deeply_nested_yaml_is_rejected() {
        let depth = usize::try_from(MAX_NESTING_DEPTH).unwrap() + 10;
        let doc = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let err = check_yaml(doc.as_bytes()).unwrap_err();
        assert_eq!(err.to_string(), "input exceeds the nesting depth limit of 128");
    }

    #[test]
    fn non_utf8_input_reports_invalid_utf8() {
        let err = check_yaml(b"a: \xff\n").unwrap_err();
        assert!(matches!(err, CheckError::InvalidUtf8(_)), "expected InvalidUtf8, got {err:?}");
        assert!(err.to_string().starts_with("invalid UTF-8: "));
    }

    #[test]
    fn invalid_utf8_exposes_the_utf8_error_as_its_source() {
        use std::error::Error as _;

        let err = check_yaml(b"a: \xff\n").unwrap_err();
        let source = err.source().expect("InvalidUtf8 must keep its cause");
        assert!(source.downcast_ref::<std::str::Utf8Error>().is_some());
    }
}
