//! Rust-aware line classification via `proc_macro2` (lexing) and `syn`
//! (structure).
//!
//! The lexer discards comments, so anything between two tokens is whitespace
//! or a comment; raw strings and nested block comments need no handling here.
//! `syn` parses `#[cfg(...)]` predicates, so `cfg(all(test, unix))` counts as
//! test and `cfg_attr(test, ..)` does not.
//!
//! Known limits: macro-generated tests count as main code; only top-level and
//! inline-`mod` items are checked for test gates; unlexable, unparseable or
//! over-nested files fall back to blank-vs-non-blank counting.

use std::path::Path;
use std::str::FromStr;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;

/// Maximum delimiter nesting depth the token walkers will descend.
///
/// The walkers recurse per nesting level, and a stack overflow aborts the
/// process rather than panicking, so deeper input falls back instead.
pub(crate) const MAX_NESTING_DEPTH: usize = 128;

/// How a single source line is classified.
///
/// Ordered so that `max` gives precedence: code with a trailing comment is code.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LineKind {
    /// A line holding only whitespace.
    Blank,
    /// A line holding only a comment.
    Comment,
    /// A line holding only a doc comment (`///` or `//!`).
    Doc,
    /// A line holding executable code.
    Code,
}

/// Which bucket a line's counts land in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Region {
    /// Production code: every line not in another region.
    Main,
    /// Test code: test directories, `tests.rs`, and `#[cfg(test)]` items.
    Test,
    /// Examples: files under an `examples/` directory.
    Example,
}

impl Region {
    /// The region's lowercased name, as stored in the `region` column.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Test => "test",
            Self::Example => "example",
        }
    }
}

/// Line counts for one [`Region`] of one file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Locs {
    /// Executable code lines.
    pub code: u64,
    /// Doc-comment lines (`///`, `//!`).
    pub docs: u64,
    /// Non-doc comment lines.
    pub comments: u64,
    /// Whitespace-only lines.
    pub blanks: u64,
}

impl Locs {
    /// Total lines across the four buckets for this region.
    #[must_use]
    pub const fn lines(&self) -> u64 {
        self.code
            .saturating_add(self.docs)
            .saturating_add(self.comments)
            .saturating_add(self.blanks)
    }

    /// Whether every bucket is zero (the region has no counted lines).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.lines() == 0
    }

    const fn add(&mut self, kind: LineKind) {
        match kind {
            LineKind::Code => self.code = self.code.saturating_add(1),
            LineKind::Doc => self.docs = self.docs.saturating_add(1),
            LineKind::Comment => self.comments = self.comments.saturating_add(1),
            LineKind::Blank => self.blanks = self.blanks.saturating_add(1),
        }
    }
}

/// Per-file counts, split by region.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FileCounts {
    /// Counts for production code: lines in neither of the other regions.
    pub main: Locs,
    /// Counts for test code.
    pub test: Locs,
    /// Counts for examples: files under `examples/`.
    pub example: Locs,
}

impl FileCounts {
    const fn bucket_mut(&mut self, region: Region) -> &mut Locs {
        match region {
            Region::Main => &mut self.main,
            Region::Test => &mut self.test,
            Region::Example => &mut self.example,
        }
    }

    /// Record one line of blank-vs-non-blank fallback counting, for callers
    /// that stream an over-cap file instead of holding it in memory.
    pub const fn add_fallback_line(&mut self, region: Region, blank: bool) {
        let bucket = self.bucket_mut(region);
        if blank {
            bucket.blanks = bucket.blanks.saturating_add(1);
        } else {
            bucket.code = bucket.code.saturating_add(1);
        }
    }

    /// Iterate the non-empty regions, for row emission.
    pub fn non_empty(&self) -> impl Iterator<Item = (Region, Locs)> {
        [(Region::Main, self.main), (Region::Test, self.test), (Region::Example, self.example)]
            .into_iter()
            .filter(|(_, locs)| !locs.is_empty())
    }
}

/// Classify a file's base region from its path.
///
/// Covers `src/tests.rs`, which `syn` cannot see is gated by its parent's `mod`.
#[must_use]
pub fn region_from_path(path: &Path) -> Region {
    for component in path.components() {
        let std::path::Component::Normal(name) = component else {
            continue;
        };
        if name == "examples" {
            return Region::Example;
        }
        if name == "tests" || name == "benches" || name == "tests.rs" {
            return Region::Test;
        }
    }
    Region::Main
}

/// Classify every line of `src`, attributing to `base` unless `syn`
/// marks a span as test-gated. Never fails: unparseable input degrades to
/// [`count_fallback`].
///
/// Drops the thread-local `span-locations` source map on entry, which would
/// otherwise retain every parsed file; spans never escape one call.
#[must_use]
pub(crate) fn count_source(src: &str, base: Region) -> FileCounts {
    // Must precede the parses: their spans must stay valid for the body.
    proc_macro2::extra::invalidate_current_thread_spans();

    let lines: Vec<&str> = src.lines().collect();
    let line_count = lines.len();
    if line_count == 0 {
        return FileCounts::default();
    }

    let Ok(stream) = TokenStream::from_str(src) else {
        return count_fallback(src, base);
    };

    let mut kinds = vec![LineKind::Blank; line_count];
    if mark_tokens(&stream, &lines, &mut kinds, 0) == Walk::DepthExceeded {
        tracing::warn!(
            max_depth = MAX_NESTING_DEPTH,
            "rust-loc: delimiter nesting exceeds the depth cap; counting blank vs non-blank only"
        );
        return count_fallback(src, base);
    }

    // Any line still Blank was not covered by a token, so it lies in a
    // gap: whitespace or a comment, nothing else is possible.
    for (kind, line) in kinds.iter_mut().zip(&lines) {
        if *kind == LineKind::Blank && !line.trim().is_empty() {
            *kind = LineKind::Comment;
        }
    }

    let mut regions = vec![base; line_count];
    if base == Region::Main
        && let Ok(file) = parse_file(src, stream)
    {
        mark_test_items(&file.items, &mut regions);
    }

    let mut counts = FileCounts::default();
    for (kind, region) in kinds.into_iter().zip(regions) {
        counts.bucket_mut(region).add(kind);
    }
    counts
}

/// Parse `src` with `syn::parse2`, reusing the already-lexed stream; only a
/// shebang file, which `parse2` would read as an inner attribute, is re-lexed.
fn parse_file(src: &str, stream: TokenStream) -> syn::Result<syn::File> {
    if has_shebang(src) { syn::parse_file(src) } else { syn::parse2(stream) }
}

/// Does `src` open with a `#!` shebang rather than `#![...]`?
fn has_shebang(src: &str) -> bool {
    src.strip_prefix("#!").is_some_and(|rest| !rest.trim_start().starts_with('['))
}

/// Degraded counting for input the lexer or parser rejects.
#[must_use]
pub(crate) fn count_fallback(src: &str, base: Region) -> FileCounts {
    let mut counts = FileCounts::default();
    for line in src.lines() {
        counts.add_fallback_line(base, line.trim().is_empty());
    }
    counts
}

/// Whether a recursive token walk ran to completion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Walk {
    Complete,
    DepthExceeded,
}

/// Mark every line touched by a token as [`LineKind::Code`], except doc
/// comments, which the lexer rewrites into `#[doc = "..."]` attributes
/// and which are reclassified as [`LineKind::Doc`].
fn mark_tokens(stream: &TokenStream, lines: &[&str], kinds: &mut [LineKind], depth: usize) -> Walk {
    if depth >= MAX_NESTING_DEPTH {
        return Walk::DepthExceeded;
    }
    let mut iter = stream.clone().into_iter().peekable();

    while let Some(tt) = iter.next() {
        // Doc comments arrive as `#[doc = ..]` carrying the comment's span,
        // so check the source text at the `#`.
        if let TokenTree::Punct(ref punct) = tt
            && punct.as_char() == '#'
            && starts_comment(punct.span(), lines)
        {
            let start = punct.span().start().line;
            if let Some(end) = consume_doc_attr(&mut iter) {
                mark_range(start, end, kinds, LineKind::Doc);
            } else {
                mark_span_line_range(punct.span(), kinds, LineKind::Code);
            }
            continue;
        }

        match tt {
            TokenTree::Group(group) => {
                // The group span covers its contents and would swallow
                // nested comments, so mark only the delimiters.
                mark_span_line_range(group.span_open(), kinds, LineKind::Code);
                if mark_tokens(&group.stream(), lines, kinds, depth.saturating_add(1))
                    == Walk::DepthExceeded
                {
                    return Walk::DepthExceeded;
                }
                mark_span_line_range(group.span_close(), kinds, LineKind::Code);
            }
            other => mark_span_line_range(other.span(), kinds, LineKind::Code),
        }
    }
    Walk::Complete
}

/// Does the source at `span` start a real comment, not a written `#[doc]`?
fn starts_comment(span: proc_macro2::Span, lines: &[&str]) -> bool {
    let start = span.start();
    let Some(line) = lines.get(start.line.saturating_sub(1)) else {
        return false;
    };
    // `LineColumn::column` counts characters, not bytes.
    let mut chars = line.chars().skip(start.column);
    chars.next() == Some('/') && matches!(chars.next(), Some('/' | '*'))
}

/// Consume the `[!] [ doc = "..." ]` tail of a doc-comment attribute,
/// returning the last line it covers.
fn consume_doc_attr(
    iter: &mut std::iter::Peekable<proc_macro2::token_stream::IntoIter>,
) -> Option<usize> {
    if let Some(TokenTree::Punct(punct)) = iter.peek()
        && punct.as_char() == '!'
    {
        iter.next();
    }
    match iter.peek() {
        Some(TokenTree::Group(group)) if group.delimiter() == proc_macro2::Delimiter::Bracket => {
            let end = group.span_close().end().line;
            iter.next();
            Some(end)
        }
        _ => None,
    }
}

fn mark_span_line_range(span: proc_macro2::Span, kinds: &mut [LineKind], kind: LineKind) {
    mark_range(span.start().line, span.end().line, kinds, kind);
}

/// Apply `kind` to every line in the inclusive, 1-based range, keeping
/// the strongest classification already recorded.
fn mark_range(start_line: usize, end_line: usize, kinds: &mut [LineKind], kind: LineKind) {
    let (Some(start), Some(end)) = (start_line.checked_sub(1), end_line.checked_sub(1)) else {
        return;
    };
    let end = end.min(kinds.len().saturating_sub(1));
    for slot in kinds.iter_mut().take(end.saturating_add(1)).skip(start) {
        *slot = (*slot).max(kind);
    }
}

fn mark_test_items(items: &[syn::Item], regions: &mut [Region]) {
    for item in items {
        if item_is_test_gated(item) {
            if let Some((start, end)) = item_line_range(item) {
                let last = end.min(regions.len());
                for slot in regions.iter_mut().take(last).skip(start.saturating_sub(1)) {
                    *slot = Region::Test;
                }
            }
            continue;
        }
        // Not gated: an inner module may still hold gated items.
        if let syn::Item::Mod(module) = item
            && let Some((_, nested)) = &module.content
        {
            mark_test_items(nested, regions);
        }
    }
}

fn item_is_test_gated(item: &syn::Item) -> bool {
    item_attrs(item).is_some_and(|attrs| attrs.iter().any(attr_is_test_gate))
}

/// Is this attribute a test gate: `#[test]`, `#[tokio::test]`, or a `cfg`
/// whose predicate has a bare `test` ident outside `not(..)`?
///
/// `cfg(feature = "test")` is a literal, not an ident, so it does not match.
/// `cfg_attr(test, ..)` is not a gate: the item compiles in every build.
fn attr_is_test_gate(attr: &syn::Attribute) -> bool {
    let path = attr.path();
    if path.segments.last().is_some_and(|segment| segment.ident == "test") {
        return true;
    }
    if path.is_ident("cfg") {
        return stream_has_test_ident(&attr.to_token_stream(), 0);
    }
    false
}

/// Does `stream` mention the bare `test` ident outside a `not(..)`?
/// Past [`MAX_NESTING_DEPTH`] the answer is `false`.
fn stream_has_test_ident(stream: &TokenStream, depth: usize) -> bool {
    if depth >= MAX_NESTING_DEPTH {
        return false;
    }
    let mut iter = stream.clone().into_iter().peekable();
    while let Some(tt) = iter.next() {
        match tt {
            TokenTree::Ident(ident) => {
                if ident == "not" {
                    // Consume the inverted predicate wholesale.
                    if matches!(iter.peek(), Some(TokenTree::Group(_))) {
                        iter.next();
                    }
                } else if ident == "test" {
                    return true;
                }
            }
            TokenTree::Group(group)
                if stream_has_test_ident(&group.stream(), depth.saturating_add(1)) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Inclusive 1-based line range spanned by an item, attributes included.
/// Folds tokens rather than using `Spanned`, which depends on `Span::join`.
fn item_line_range(item: &syn::Item) -> Option<(usize, usize)> {
    let mut range: Option<(usize, usize)> = None;
    fold_span_range(&item.to_token_stream(), &mut range, 0);
    range
}

/// Fold every token's span into `range`. Past [`MAX_NESTING_DEPTH`] nested
/// spans are skipped; the group's delimiters still bound the range.
fn fold_span_range(stream: &TokenStream, range: &mut Option<(usize, usize)>, depth: usize) {
    if depth >= MAX_NESTING_DEPTH {
        return;
    }
    for tt in stream.clone() {
        match tt {
            TokenTree::Group(group) => {
                extend(range, group.span_open());
                fold_span_range(&group.stream(), range, depth.saturating_add(1));
                extend(range, group.span_close());
            }
            other => extend(range, other.span()),
        }
    }
}

fn extend(range: &mut Option<(usize, usize)>, span: proc_macro2::Span) {
    let (start, end) = (span.start().line, span.end().line);
    *range = Some(match *range {
        Some((lo, hi)) => (lo.min(start), hi.max(end)),
        None => (start, end),
    });
}

const fn item_attrs(item: &syn::Item) -> Option<&Vec<syn::Attribute>> {
    Some(match item {
        syn::Item::Const(i) => &i.attrs,
        syn::Item::Enum(i) => &i.attrs,
        syn::Item::ExternCrate(i) => &i.attrs,
        syn::Item::Fn(i) => &i.attrs,
        syn::Item::ForeignMod(i) => &i.attrs,
        syn::Item::Impl(i) => &i.attrs,
        syn::Item::Macro(i) => &i.attrs,
        syn::Item::Mod(i) => &i.attrs,
        syn::Item::Static(i) => &i.attrs,
        syn::Item::Struct(i) => &i.attrs,
        syn::Item::Trait(i) => &i.attrs,
        syn::Item::TraitAlias(i) => &i.attrs,
        syn::Item::Type(i) => &i.attrs,
        syn::Item::Union(i) => &i.attrs,
        syn::Item::Use(i) => &i.attrs,
        _ => return None,
    })
}
