//! Shared `go.mod` parser used by identity and modules providers.

use std::path::Path;

use crate::go_syntax::{
    is_block_opener, is_block_terminator, strip_line_comment, strip_verb, unquote_token,
};

/// Which block-form directive is currently open.
#[derive(Clone, Copy)]
enum Block {
    Replace,
    Module,
    Go,
}

/// Parsed contents of a `go.mod` file.
#[derive(Debug, Default)]
pub struct GoMod {
    /// Module path from the `module` directive; `None` when absent.
    pub module: Option<String>,
    /// Toolchain version from the `go` directive; `None` when absent.
    pub go_version: Option<String>,
}

/// Parse the `go.mod` in `dir` for module path and toolchain version.
pub fn parse(dir: &Path) -> Option<GoMod> {
    let path = dir.join("go.mod");
    let content = ops_about::manifest_io::read_optional_text(&path, dir, "go.mod")?;
    Some(parse_content(&content, &path))
}

/// Parse `go.mod` text for module path and toolchain version.
fn parse_content(content: &str, path: &Path) -> GoMod {
    let mut out = GoMod::default();
    let mut block: Option<Block> = None;
    // Snapshot taken when a block opens; an unterminated block is rolled back
    // to it at EOF.
    let mut block_snapshot: Option<(Option<String>, Option<String>)> = None;

    for raw in content.lines() {
        let line = strip_line_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(open) = block {
            if is_block_terminator(line) {
                block = None;
                block_snapshot = None;
                continue;
            }
            match open {
                // Replace entries are consumed but never read.
                Block::Replace => {}
                // A block-form `module (` / `go (` holds a single entry; keep
                // the first, matching cmd/go's "only one such directive".
                Block::Module => set_module(&mut out, line),
                Block::Go => set_go_version(&mut out, line),
            }
            continue;
        }
        // Block openers must be tested before the verb matcher: `module (`
        // otherwise parses as the module path `(`.
        let opener = if is_block_opener(line, "replace") {
            Some(Block::Replace)
        } else if is_block_opener(line, "module") {
            Some(Block::Module)
        } else if is_block_opener(line, "go") {
            Some(Block::Go)
        } else {
            None
        };
        if let Some(verb) = opener {
            block_snapshot = Some((out.module.clone(), out.go_version.clone()));
            block = Some(verb);
        } else if let Some(rest) = strip_verb(line, "module") {
            set_module(&mut out, rest);
        } else if let Some(rest) = strip_verb(line, "go") {
            set_go_version(&mut out, rest);
        }
    }

    // An unterminated block has no boundary between entries and prose: warn
    // once and roll back what it absorbed.
    if let Some(open) = block {
        let directive = match open {
            Block::Replace => "replace",
            Block::Module => "module",
            Block::Go => "go",
        };
        tracing::warn!(
            manifest = "go.mod",
            path = ?path,
            directive = directive,
            "go.mod: unterminated block directive at end of file; dropping values absorbed by the block"
        );
        if let Some((module, go_version)) = block_snapshot {
            out.module = module;
            out.go_version = go_version;
        }
    }

    out
}

/// Shared `module`/`go` setter: the first directive wins, the token is
/// unquoted, and an empty value stays `None` so the directory-name fallback applies.
fn set_first_wins_unquoted_nonempty(slot: &mut Option<String>, rest: &str) {
    if slot.is_some() {
        return;
    }
    let value = unquote_token(rest.trim());
    if !value.is_empty() {
        *slot = Some(value.into_owned());
    }
}

fn set_module(out: &mut GoMod, rest: &str) {
    set_first_wins_unquoted_nonempty(&mut out.module, rest);
}

fn set_go_version(out: &mut GoMod, rest: &str) {
    set_first_wins_unquoted_nonempty(&mut out.go_version, rest);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(content: &str) -> GoMod {
        parse_content(content, Path::new("go.mod"))
    }

    #[test]
    fn parses_module_and_go_version() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module example.com/m\n\ngo 1.22\n").unwrap();
        let m = parse(dir.path()).unwrap();
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn strips_trailing_comments() {
        let content = "module example.com/m // toolchain note\n\ngo 1.22 // toolchain hint\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn replace_directives_are_skipped() {
        let content = "module example.com/m\n\ngo 1.22\n\nreplace example.com/m/api => ./api\n\nreplace (\n\texample.com/m/sdk => ./sdk\n\texample.com/m/x => github.com/fork/x v1.0.0\n)\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn replace_block_opener_accepts_trailing_comment() {
        let content = "module example.com/m\n\nreplace ( // local fork pins\n\texample.com/m/api => ./api\n)\n\ngo 1.22\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn replace_block_opener_accepts_no_space_before_paren() {
        let content =
            "module example.com/m\n\nreplace(\n\texample.com/m/api => ./api\n)\n\ngo 1.22\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn missing_file_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(parse(dir.path()).is_none());
    }

    #[test]
    fn no_go_version_yields_none_field() {
        let content = "module example.com/foo\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/foo"));
        assert!(m.go_version.is_none());
    }

    #[test]
    fn whitespace_handling() {
        let content = "  module   example.com/ws  \n\n  go   1.23  \n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/ws"));
        assert_eq!(m.go_version.as_deref(), Some("1.23"));
    }

    #[test]
    fn empty_file_yields_empty_struct() {
        let content = "";
        let m = parse_str(content);
        assert!(m.module.is_none());
        assert!(m.go_version.is_none());
    }

    #[test]
    fn no_module_line_yields_none_module() {
        let content = "go 1.21\n";
        let m = parse_str(content);
        assert!(m.module.is_none());
        assert_eq!(m.go_version.as_deref(), Some("1.21"));
    }

    #[test]
    fn module_path_with_literal_double_slash_is_preserved() {
        let content = "module example.com/foo//bar\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/foo//bar"));
    }

    #[test]
    fn replace_block_with_inline_comment_no_whitespace_is_skipped() {
        let content = "module example.com/m\n\nreplace(//local-pins\n\texample.com/m/api => ./api\n)\n\ngo 1.22\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn parses_quoted_module_directives() {
        let content = "module \"example.com/m\"\n\ngo \"1.22\"\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
        assert_eq!(m.module.as_deref().and_then(crate::modules::last_segment), Some("m"));
    }

    #[test]
    fn parses_tab_separated_directives() {
        let content = "module\texample.com/m\n\ngo\t1.22\n\nreplace\tex.com/m => ./api\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn parses_block_form_module_and_go_directives() {
        let content = "module (\n\texample.com/m\n)\n\ngo (\n\t1.22\n)\n";
        let m = parse_str(content);
        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn replace_block_terminator_accepts_trailing_comment() {
        let content =
            "module example.com/m\n\nreplace (\n\tex.com/a => ./api\n) // local pins\n\ngo 1.22\n";
        let m = parse_str(content);
        assert_eq!(m.go_version.as_deref(), Some("1.22"));
    }

    #[test]
    fn unterminated_replace_block_warns_once_and_rolls_back_absorbed_values() {
        let content = "module example.com/m\n\nreplace ex.com/a => ./api\n\nreplace (\n\tex.com/sdk => ./sdk\ngo 1.22\n";

        let (m, warn_count) = ops_core::test_utils::count_warnings(|| parse_str(content));

        assert_eq!(m.module.as_deref(), Some("example.com/m"));
        assert!(m.go_version.is_none());
        assert_eq!(warn_count, 1);
    }

    #[test]
    fn unterminated_replace_block_warn_names_manifest_and_directive() {
        let content = "module example.com/m\n\nreplace (\n\tex.com/sdk => ./sdk\n";
        let rendered = ops_core::test_utils::capture_warn(|| {
            parse_content(content, Path::new("svc/go.mod"));
        });
        assert!(rendered.contains("svc/go.mod"), "warn should name the manifest path: {rendered}");
        assert!(rendered.contains("unterminated"), "warn should say what is wrong: {rendered}");
        assert!(rendered.contains("replace"), "warn should name the directive: {rendered}");
    }
}
