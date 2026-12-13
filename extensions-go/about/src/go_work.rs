//! Shared `go.work` parser used by identity and modules providers.
//!
//! When this returns `Some`, its directives are the project's modules and
//! take precedence over the root `go.mod`.

use std::path::Path;

use crate::go_syntax::{
    is_block_opener, is_block_terminator, strip_line_comment, strip_verb, unquote_token,
};

/// Parse the `go.work` in `root`, returning its `use` directive directories.
pub fn parse_use_dirs(root: &Path) -> Option<Vec<String>> {
    let path = root.join("go.work");
    let content = ops_about::manifest_io::read_optional_text(&path, root, "go.work")?;
    parse_use_dirs_content(&content, &path)
}

/// Parse `go.work` text for its `use` directive directories.
fn parse_use_dirs_content(content: &str, path: &Path) -> Option<Vec<String>> {
    let mut dirs = Vec::new();
    let mut open_block_line: Option<usize> = None;
    // Index into `dirs` where the open block started; an unterminated block is
    // truncated back to it at EOF.
    let mut block_start_mark = 0;

    for (raw, line_number) in content.lines().zip(1_usize..) {
        // Strip comments before any structural test, so a commented opener or
        // terminator is recognised and a comment-only line becomes empty.
        let line = strip_line_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if open_block_line.is_some() {
            if is_block_terminator(line) {
                open_block_line = None;
                continue;
            }
            // A nested opener is illegal go.work; warn and skip it.
            if is_block_opener(line, "use") {
                tracing::warn!(
                    path = ?path,
                    line_number,
                    line = ?line,
                    "go.work: nested `use(` opener inside an open block; skipping (cmd/go rejects this shape)"
                );
                continue;
            }
            let dir = unquote_token(line);
            if !dir.is_empty() {
                dirs.push(dir.into_owned());
            }
        } else if is_block_opener(line, "use") {
            open_block_line = Some(line_number);
            block_start_mark = dirs.len();
        } else if let Some(rest) = strip_verb(line, "use") {
            let dir = unquote_token(rest);
            if !dir.is_empty() && !dir.starts_with('(') {
                dirs.push(dir.into_owned());
            }
        }
    }

    // An unterminated block has no boundary between entries and prose: warn
    // once and drop what it absorbed.
    if let Some(opener_line) = open_block_line {
        tracing::warn!(
            manifest = "go.work",
            path = ?path,
            line_number = opener_line,
            directive = "use",
            "go.work: unterminated `use (` block at end of file; dropping directives absorbed by the block"
        );
        dirs.truncate(block_start_mark);
    }

    if dirs.is_empty() { None } else { Some(dirs) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(content: &str) -> Option<Vec<String>> {
        parse_use_dirs_content(content, Path::new("go.work"))
    }

    #[test]
    fn strips_inline_comment_in_use_block() {
        let content = "go 1.21\n\nuse (\n\t./api // legacy\n\t./cmd\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./api", "./cmd"]);
    }

    #[test]
    fn block_opener_accepts_trailing_comment_on_use() {
        let content = "go 1.21\n\nuse ( // ws-members\n\t./api\n\t./cmd\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./api", "./cmd"]);
    }

    #[test]
    fn block_opener_accepts_no_space_before_paren() {
        let content = "go 1.21\n\nuse(\n\t./api\n\t./cmd\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./api", "./cmd"]);
    }

    #[test]
    fn strips_inline_comment_in_single_line_use() {
        let content = "go 1.21\nuse ./mymod // note\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./mymod"]);
    }

    #[test]
    fn parses_multi_use_block() {
        let content = "go 1.21\n\nuse (\n\t./api\n\t./cmd\n\t./sdk\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./api", "./cmd", "./sdk"]);
    }

    #[test]
    fn parses_single_use_line() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.work"), "go 1.21\nuse ./mymod\n").unwrap();
        let dirs = parse_use_dirs(dir.path()).unwrap();
        assert_eq!(dirs, vec!["./mymod"]);
    }

    #[test]
    fn missing_file_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(parse_use_dirs(dir.path()).is_none());
    }

    #[test]
    fn empty_use_block_yields_none() {
        let content = "go 1.21\n\nuse (\n)\n";
        assert!(parse_str(content).is_none());
    }

    #[test]
    fn comments_only_in_use_block_yields_none() {
        let content = "go 1.21\n\nuse (\n\t// a comment\n\t./real\n\t// another\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./real"]);
    }

    #[test]
    fn empty_file_yields_none() {
        let content = "";
        assert!(parse_str(content).is_none());
    }

    #[test]
    fn blank_lines_in_use_block() {
        let content = "go 1.21\n\nuse (\n\n\t./a\n\n\t./b\n\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./a", "./b"]);
    }

    #[test]
    fn use_block_with_inline_comment_no_whitespace_populates_list() {
        let content = "go 1.21\n\nuse(//ws-members\n\t./api\n\t./cmd\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./api", "./cmd"]);
    }

    #[test]
    fn parse_use_dirs_warns_on_nested_block_opener() {
        let content = "go 1.21\n\nuse (\n\t./api\n\tuse (\n\t./cmd\n)\n";
        let (dirs, warn_count) = ops_core::test_utils::count_warnings(|| parse_str(content));
        assert_eq!(dirs, Some(vec!["./api".to_string(), "./cmd".to_string()]));
        assert_eq!(warn_count, 1);
    }

    #[test]
    fn nested_block_opener_warn_names_path_and_line() {
        let content = "go 1.21\n\nuse (\n\t./api\n\tuse (\n\t./cmd\n)\n";
        let rendered = ops_core::test_utils::capture_warn(|| {
            parse_use_dirs_content(content, Path::new("ws/go.work"));
        });
        assert!(rendered.contains("ws/go.work"), "warn should name the path: {rendered}");
        assert!(rendered.contains("line_number=5"), "warn should name the line: {rendered}");
    }

    #[test]
    fn block_terminator_with_trailing_comment_closes_the_block() {
        let content = "go 1.21\n\nuse (\n\t./api\n\t./cmd\n) // workspace members\n\ngo 1.22\n\nreplace (\n\tex.com/a => ./api\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./api", "./cmd"]);
    }

    #[test]
    fn block_terminator_variants_close_the_block() {
        for terminator in [")//members", "\t)", "\t) // members", ")\t// members"] {
            let content = format!("go 1.21\n\nuse (\n\t./api\n{terminator}\n\ngo 1.22\n");
            let dirs = parse_str(&content).unwrap();
            assert_eq!(dirs, vec!["./api"], "terminator {terminator:?}");
        }
    }

    #[test]
    fn parses_quoted_and_tab_separated_use_directives() {
        let content = "go 1.21\n\nuse\t./tabbed\n\nuse (\n\t\"./api\"\n\t\"./has space/sub\"\n)\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./tabbed", "./api", "./has space/sub"]);
    }

    #[test]
    fn multiple_single_line_uses() {
        let content = "go 1.21\nuse ./first\nuse ./second\n";
        let dirs = parse_str(content).unwrap();
        assert_eq!(dirs, vec!["./first", "./second"]);
    }

    #[test]
    fn unterminated_use_block_warns_once_and_drops_absorbed_directives() {
        let content = "go 1.21\n\nuse (\n\t./api\ngo 1.22\nreplace ex.com/a => ../b\n";

        let (dirs, warn_count) = ops_core::test_utils::count_warnings(|| parse_str(content));

        assert_eq!(dirs, None);
        assert_eq!(warn_count, 1);
    }

    #[test]
    fn unterminated_use_block_warn_names_manifest_and_directive() {
        let content = "go 1.21\n\nuse (\n\t./api\n";
        let rendered = ops_core::test_utils::capture_warn(|| {
            parse_use_dirs_content(content, Path::new("ws/go.work"));
        });
        assert!(rendered.contains("ws/go.work"), "warn should name the path: {rendered}");
        assert!(rendered.contains("line_number=3"), "warn should name the opener line: {rendered}");
        assert!(rendered.contains("unterminated"), "warn should say what is wrong: {rendered}");
        assert!(rendered.contains("use"), "warn should name the directive: {rendered}");
    }

    #[test]
    fn unterminated_block_after_closed_block_keeps_earlier_entries() {
        let content = "go 1.21\n\nuse (\n\t./api\n)\n\nuse (\n\t./sdk\ngo 1.22\n";

        let (dirs, warn_count) = ops_core::test_utils::count_warnings(|| parse_str(content));

        assert_eq!(dirs, Some(vec!["./api".to_string()]));
        assert_eq!(warn_count, 1);
    }
}
