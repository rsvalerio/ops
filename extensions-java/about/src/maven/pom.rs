//! Line-based `pom.xml` parser for the Maven `project_identity` provider.
//!
//! A line-oriented extractor, not a real XML parser (it avoids `quick-xml`). Limits:
//! XML comments are stripped; no CDATA; scalars must open and close on one line;
//! tags with attributes or namespace prefixes are not recognised; only direct
//! children of `<project>` fill project fields (`SKIP_SECTIONS` containers are
//! skipped), so a version inherited from `<parent>` is not reported.

use std::path::Path;

#[derive(Default)]
#[non_exhaustive]
pub(super) struct PomData {
    /// Maven `<artifactId>`; scalar fields are first-write-wins (see [`try_set_once`]).
    pub(super) artifact_id: Option<String>,
    /// Maven `<name>`; the provider prefers it over `artifact_id`.
    pub(super) name: Option<String>,
    pub(super) version: Option<String>,
    pub(super) description: Option<String>,
    pub(super) license: Option<String>,
    pub(super) modules: Vec<String>,
    pub(super) developers: Vec<String>,
    /// `<scm><url>`, the repository URL.
    pub(super) scm_url: Option<String>,
    /// Top-level `<url>`, the project homepage (distinct from `scm_url`).
    pub(super) project_url: Option<String>,
}

/// Tracks which POM section we're currently inside.
#[derive(PartialEq)]
enum PomSection {
    TopLevel,
    Modules,
    Developers {
        in_developer: bool,
    },
    Scm,
    Licenses {
        in_license: bool,
    },
    /// A skipped container ([`SKIP_SECTIONS`]), waiting for its closing tag.
    Skip {
        close: &'static str,
    },
}

impl PomSection {
    fn unterminated_name(&self) -> Option<&'static str> {
        match self {
            Self::TopLevel => None,
            Self::Modules => Some("modules"),
            Self::Developers { .. } => Some("developers"),
            Self::Scm => Some("scm"),
            Self::Licenses { .. } => Some("licenses"),
            Self::Skip { close } => Some(close.trim_matches(['<', '>', '/'])),
        }
    }
}

/// Outcome of matching a top-level line against the section openers.
/// `Consumed` must not fall through to `parse_top_level`, or a single-line
/// container would leak its children into project fields.
enum SectionOutcome {
    Entered(PomSection),
    Consumed,
    NotASection,
}

/// Containers whose children never belong to the project. None nests an
/// element of its own name, so the bare closing tag finds the end.
const SKIP_SECTIONS: &[(&str, &str)] = &[
    ("<organization>", "</organization>"),
    ("<parent>", "</parent>"),
    ("<issueManagement>", "</issueManagement>"),
    ("<ciManagement>", "</ciManagement>"),
    ("<distributionManagement>", "</distributionManagement>"),
    ("<dependencies>", "</dependencies>"),
    ("<dependencyManagement>", "</dependencyManagement>"),
    ("<build>", "</build>"),
    ("<reporting>", "</reporting>"),
    ("<repositories>", "</repositories>"),
    ("<pluginRepositories>", "</pluginRepositories>"),
    ("<profiles>", "</profiles>"),
    ("<properties>", "</properties>"),
    ("<contributors>", "</contributors>"),
    ("<mailingLists>", "</mailingLists>"),
    ("<prerequisites>", "</prerequisites>"),
];

/// Parse `<project_root>/pom.xml`, contained within `project_root`.
pub(super) fn parse_pom_xml(project_root: &Path) -> Option<PomData> {
    parse_pom_xml_within(project_root, project_root)
}

/// Parse `<dir>/pom.xml`, read only if it resolves inside `workspace_root`
/// (a module dir symlinked out of the workspace is not read).
pub(super) fn parse_pom_xml_within(dir: &Path, workspace_root: &Path) -> Option<PomData> {
    let path = dir.join("pom.xml");
    let content = ops_about::manifest_io::read_optional_text(&path, workspace_root, "pom.xml")?;
    Some(parse_pom_content(&content))
}

fn parse_pom_content(content: &str) -> PomData {
    let mut data = PomData::default();
    let mut started = false;
    let mut opener_pending = false;
    let mut section = PomSection::TopLevel;
    // Commented-out regions are stripped before any tag matching.
    let mut in_comment = false;

    for raw_line in content.lines() {
        let cleaned = strip_xml_comments(raw_line, &mut in_comment);
        let line = cleaned.trim();
        if line.is_empty() {
            continue;
        }

        if !started {
            if let Some(remainder) = accept_project_opener(line, &mut started, &mut opener_pending)
                && dispatch_opener_remainder(remainder, &mut section, &mut data)
            {
                break;
            }
            continue;
        }
        if dispatch_started_line(line, &mut section, &mut data) {
            break;
        }
    }

    warn_unterminated(in_comment, opener_pending, &section);

    data
}

/// Advance the `<project` opener state machine (an opener may span lines).
/// Returns the text after its closing `>` once the document has started.
fn accept_project_opener<'a>(
    line: &'a str,
    started: &mut bool,
    opener_pending: &mut bool,
) -> Option<&'a str> {
    if *opener_pending {
        let (_, after_gt) = line.split_once('>')?;
        *opener_pending = false;
        *started = true;
        return Some(after_gt.trim());
    }
    match classify_project_opener(line) {
        ProjectOpener::Complete(remainder) => {
            *started = true;
            Some(remainder)
        }
        ProjectOpener::Pending => {
            *opener_pending = true;
            None
        }
        ProjectOpener::NotOpener => None,
    }
}

/// Dispatch the text after the opener's `>`, split into pretty-printed pieces so a
/// compact one-line POM drives the same section state machine. `true` at `</project>`.
fn dispatch_opener_remainder(
    remainder: &str,
    section: &mut PomSection,
    data: &mut PomData,
) -> bool {
    split_glued_elements(remainder).any(|piece| dispatch_started_line(piece, section, data))
}

/// Split glued XML elements into the pieces a pretty-printer would put one per
/// line; text outside any tag stays its own piece.
fn split_glued_elements(line: &str) -> impl Iterator<Item = &str> {
    let mut rest = line.trim_start();
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = glued_piece_end(rest);
        let (piece, tail) = rest.split_at(end);
        rest = tail.trim_start();
        Some(piece.trim_end())
    })
}

fn glued_piece_end(rest: &str) -> usize {
    if !rest.starts_with('<') {
        return rest.find('<').unwrap_or(rest.len());
    }
    let Some(gt) = rest.find('>') else {
        return rest.len();
    };
    let tag_end = gt.saturating_add(1);
    let tag = rest.get(..tag_end).unwrap_or(rest);
    if tag.starts_with("</") || tag.ends_with("/>") {
        return tag_end;
    }
    let after = rest.get(tag_end..).unwrap_or("");
    match after.find('<') {
        Some(lt) if after.get(lt..).is_some_and(|t| t.starts_with("</")) => {
            after.get(lt..).and_then(|t| t.find('>')).map_or(rest.len(), |close_gt| {
                tag_end.saturating_add(lt).saturating_add(close_gt).saturating_add(1)
            })
        }
        _ => tag_end,
    }
}

/// Report every construct still open at end of input, so a truncated pom.xml
/// is not silently treated as an empty POM.
fn warn_unterminated(in_comment: bool, opener_pending: bool, section: &PomSection) {
    if in_comment {
        tracing::warn!(
            manifest = "pom.xml",
            construct = "comment",
            "pom.xml: unterminated XML comment at end of file; every line after the `<!--` was dropped"
        );
    }
    if opener_pending {
        tracing::warn!(
            manifest = "pom.xml",
            construct = "project",
            "pom.xml: unterminated <project ...> opener at end of file; no fields were parsed"
        );
    }
    if let Some(section_name) = section.unterminated_name() {
        tracing::warn!(
            manifest = "pom.xml",
            construct = section_name,
            "pom.xml: unterminated section at end of file; top-level fields after it were dropped"
        );
    }
}

/// How a not-yet-started line relates to the `<project>` opener.
#[derive(Debug, PartialEq)]
enum ProjectOpener<'a> {
    Complete(&'a str),
    Pending,
    NotOpener,
}

/// Classify a not-yet-started line against the `<project>` opener; the tag name
/// must end right after `project` (rejects `<projectInfo>`).
fn classify_project_opener(line: &str) -> ProjectOpener<'_> {
    let Some(rest) = line.strip_prefix("<project") else {
        return ProjectOpener::NotOpener;
    };
    if let Some(after_gt) = rest.strip_prefix('>') {
        return ProjectOpener::Complete(after_gt.trim());
    }
    if !rest.starts_with(char::is_whitespace) {
        return ProjectOpener::NotOpener;
    }
    match rest.split_once('>') {
        Some((_, after_gt)) => ProjectOpener::Complete(after_gt.trim()),
        None => ProjectOpener::Pending,
    }
}

/// Process a line inside `<project>`; returns `true` at `</project>`.
fn dispatch_started_line(line: &str, section: &mut PomSection, data: &mut PomData) -> bool {
    if line == "</project>" {
        return true;
    }
    if matches!(section, PomSection::TopLevel) {
        match match_section_open(line, data) {
            SectionOutcome::Entered(new_section) => *section = new_section,
            SectionOutcome::Consumed => {}
            SectionOutcome::NotASection => parse_top_level(line, data),
        }
        return false;
    }
    if handle_section_line(section, line, data) {
        *section = PomSection::TopLevel;
    }
    false
}

/// Dispatch to the active section's handler; `true` when its closing tag was seen.
fn handle_section_line(section: &mut PomSection, line: &str, data: &mut PomData) -> bool {
    match section {
        PomSection::Modules => handle_modules(line, data),
        PomSection::Developers { in_developer } => handle_developers(line, in_developer, data),
        PomSection::Scm => handle_scm(line, data),
        PomSection::Licenses { in_license } => handle_licenses(line, in_license, data),
        PomSection::Skip { close } => line == *close,
        // Unreachable: the caller handles `TopLevel` first.
        PomSection::TopLevel => false,
    }
}

fn handle_modules(line: &str, data: &mut PomData) -> bool {
    if line == "</modules>" {
        return true;
    }
    if let Some(val) = extract_xml_value(line, "<module>", "</module>") {
        data.modules.push(val.to_string());
    }
    false
}

fn handle_developers(line: &str, in_developer: &mut bool, data: &mut PomData) -> bool {
    match line {
        "</developers>" => return true,
        "<developer>" => *in_developer = true,
        "</developer>" => *in_developer = false,
        _ => {
            if *in_developer && let Some(val) = extract_xml_value(line, "<name>", "</name>") {
                data.developers.push(val.to_string());
            }
        }
    }
    false
}

/// Collect each `<developer>`'s `<name>` from a collapsed one-line `<developers>`;
/// stops at the first unclosed entry.
fn extract_collapsed_developers(line: &str, data: &mut PomData) {
    let mut rest = line;
    while let Some(start) = rest.find("<developer>") {
        let Some(after) = rest.get(start.saturating_add("<developer>".len())..) else {
            break;
        };
        let Some(end) = after.find("</developer>") else {
            break;
        };
        if let Some(entry) = after.get(..end)
            && let Some(val) = extract_xml_value(entry, "<name>", "</name>")
        {
            data.developers.push(val.to_string());
        }
        let Some(next) = after.get(end.saturating_add("</developer>".len())..) else {
            break;
        };
        rest = next;
    }
}

fn handle_scm(line: &str, data: &mut PomData) -> bool {
    if line == "</scm>" {
        return true;
    }
    try_set_once(&mut data.scm_url, line, "<url>", "</url>");
    false
}

/// Write `field` from a `<tag>value</tag>` line iff still empty: the single home
/// of the first-writer-wins rule.
fn try_set_once(field: &mut Option<String>, line: &str, open: &str, close: &str) {
    if field.is_none()
        && let Some(val) = extract_xml_value(line, open, close)
    {
        *field = Some(val.to_string());
    }
}

fn handle_licenses(line: &str, in_license: &mut bool, data: &mut PomData) -> bool {
    match line {
        "</licenses>" => return true,
        "<license>" => *in_license = true,
        "</license>" => *in_license = false,
        _ => {
            if *in_license {
                try_set_once(&mut data.license, line, "<name>", "</name>");
            }
        }
    }
    false
}

/// Match section openers. Single-line `<scm>`, `<licenses>` and `<developers>`
/// blocks are extracted in place as [`SectionOutcome::Consumed`], so their
/// `<name>`/`<url>` never reach `parse_top_level`.
fn match_section_open(line: &str, data: &mut PomData) -> SectionOutcome {
    if line == "<modules>" {
        return SectionOutcome::Entered(PomSection::Modules);
    }
    if line == "<developers>" {
        return SectionOutcome::Entered(PomSection::Developers { in_developer: false });
    }
    if line == "<scm>" {
        return SectionOutcome::Entered(PomSection::Scm);
    }
    if line == "<licenses>" {
        return SectionOutcome::Entered(PomSection::Licenses { in_license: false });
    }

    // A duplicated `<scm>` opener on one line is malformed and rejected.
    if line.starts_with("<scm>") && line.ends_with("</scm>") && line.matches("<scm>").count() == 1 {
        try_set_once(&mut data.scm_url, line, "<url>", "</url>");
        return SectionOutcome::Consumed;
    }
    // Multiple `<license>` children are accepted; the first `<name>` wins, as in
    // `handle_licenses`.
    if line.starts_with("<licenses>")
        && line.ends_with("</licenses>")
        && line.matches("<licenses>").count() == 1
    {
        try_set_once(&mut data.license, line, "<name>", "</name>");
        return SectionOutcome::Consumed;
    }

    if line.starts_with("<developers>")
        && line.ends_with("</developers>")
        && line.matches("<developers>").count() == 1
    {
        extract_collapsed_developers(line, data);
        return SectionOutcome::Consumed;
    }

    for (open, close) in SKIP_SECTIONS {
        if line == *open {
            return SectionOutcome::Entered(PomSection::Skip { close });
        }
        if line.starts_with(*open) && line.ends_with(*close) {
            return SectionOutcome::Consumed;
        }
    }

    SectionOutcome::NotASection
}

/// Parse top-level simple elements (artifactId, version, description, name, url).
fn parse_top_level(line: &str, data: &mut PomData) {
    try_set_once(&mut data.artifact_id, line, "<artifactId>", "</artifactId>");
    try_set_once(&mut data.version, line, "<version>", "</version>");
    try_set_once(&mut data.description, line, "<description>", "</description>");
    try_set_once(&mut data.name, line, "<name>", "</name>");
    try_set_once(&mut data.project_url, line, "<url>", "</url>");
}

/// Strip `<!-- … -->` regions from `line`, carrying open-comment state across
/// lines in `in_comment`. Each region becomes a single space.
fn strip_xml_comments(line: &str, in_comment: &mut bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    loop {
        if *in_comment {
            match rest.split_once("-->") {
                Some((_, after)) => {
                    rest = after;
                    *in_comment = false;
                }
                None => return out,
            }
        }
        if let Some((before, after)) = rest.split_once("<!--") {
            out.push_str(before);
            // A space keeps `foo<!--x-->bar` from gluing into `foobar`.
            out.push(' ');
            rest = after;
            *in_comment = true;
        } else {
            out.push_str(rest);
            return out;
        }
    }
}

/// Extract the entity-decoded value of `<tag>value</tag>` on one line; borrows
/// when no entity is present.
fn extract_xml_value<'a>(
    line: &'a str,
    open: &str,
    close: &str,
) -> Option<std::borrow::Cow<'a, str>> {
    let start = line.find(open)?;
    let end = line.find(close)?;
    let val_start = start.saturating_add(open.len());
    if val_start < end {
        // `get` cannot fail here; `None` is the safe degradation.
        line.get(val_start..end).map(|val| decode_xml_entities(val.trim()))
    } else {
        None
    }
}

/// Minimal XML-1.0 predefined-entity and numeric-character-reference decoder.
fn decode_xml_entities(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains('&') {
        return std::borrow::Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after_amp)) = rest.split_once('&') {
        out.push_str(before);
        // No recognised entity name is longer than 8 bytes.
        let Some((entity, tail)) = after_amp.split_once(';').filter(|(e, _)| e.len() <= 8) else {
            // Stray `&` or runaway entity: leave verbatim and continue.
            out.push('&');
            rest = after_amp;
            continue;
        };
        let decoded: Option<char> = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            other if other.starts_with("#x") || other.starts_with("#X") => other
                .get(2..)
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .and_then(char::from_u32),
            other if other.starts_with('#') => {
                other.get(1..).and_then(|dec| dec.parse::<u32>().ok()).and_then(char::from_u32)
            }
            _ => None,
        };
        if let Some(c) = decoded {
            out.push(c);
        } else {
            // Unknown entity: keep verbatim (`&entity;`).
            out.push('&');
            out.push_str(entity);
            out.push(';');
        }
        rest = tail;
    }
    out.push_str(rest);
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_xml_value_basic() {
        assert_eq!(
            extract_xml_value("<artifactId>camel</artifactId>", "<artifactId>", "</artifactId>")
                .as_deref(),
            Some("camel")
        );
    }

    #[test]
    fn extract_xml_value_with_whitespace() {
        assert_eq!(
            extract_xml_value("    <version>1.0</version>  ", "<version>", "</version>").as_deref(),
            Some("1.0")
        );
    }

    #[test]
    fn extract_xml_value_decodes_predefined_entities() {
        assert_eq!(
            extract_xml_value(
                "<description>Foo &amp; Bar &lt;v2&gt; &quot;ok&quot;</description>",
                "<description>",
                "</description>"
            )
            .as_deref(),
            Some(r#"Foo & Bar <v2> "ok""#)
        );
        assert_eq!(
            extract_xml_value(
                "<description>It&apos;s &#39;a&#39; test &#x26;</description>",
                "<description>",
                "</description>"
            )
            .as_deref(),
            Some("It's 'a' test &")
        );
    }

    #[test]
    fn extract_xml_value_passes_through_unknown_entities() {
        assert_eq!(
            extract_xml_value(
                "<description>weird &custom; thing</description>",
                "<description>",
                "</description>"
            )
            .as_deref(),
            Some("weird &custom; thing")
        );
    }

    #[test]
    fn extract_xml_value_no_match() {
        assert_eq!(extract_xml_value("<name>foo</name>", "<version>", "</version>"), None);
    }

    #[test]
    fn parse_pom_basic() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r#"<?xml version="1.0"?>
<project>
    <artifactId>myapp</artifactId>
    <version>2.0.0</version>
    <name>My App</name>
    <description>A cool app</description>
    <modules>
        <module>core</module>
        <module>web</module>
    </modules>
    <developers>
        <developer>
            <name>Alice</name>
        </developer>
    </developers>
    <scm>
        <url>https://github.com/user/myapp</url>
    </scm>
    <licenses>
        <license>
            <name>Apache-2.0</name>
        </license>
    </licenses>
</project>"#,
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("myapp".to_string()));
        assert_eq!(pom.name, Some("My App".to_string()));
        assert_eq!(pom.version, Some("2.0.0".to_string()));
        assert_eq!(pom.description, Some("A cool app".to_string()));
        assert_eq!(pom.modules, vec!["core", "web"]);
        assert_eq!(pom.developers, vec!["Alice"]);
        assert_eq!(pom.scm_url, Some("https://github.com/user/myapp".to_string()));
        assert_eq!(pom.license, Some("Apache-2.0".to_string()));
    }

    #[test]
    fn parse_pom_single_line_licenses_with_multiple_children_keeps_first() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n<licenses><license><name>Apache-2.0</name></license><license><name>MIT</name></license></licenses>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.license, Some("Apache-2.0".to_string()));
    }

    #[test]
    fn parse_pom_artifact_id_without_name_kept() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n    <artifactId>foo</artifactId>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("foo".to_string()));
        assert!(pom.name.is_none());
    }

    #[test]
    fn parse_pom_minimal() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n    <artifactId>simple</artifactId>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("simple".to_string()));
        assert!(pom.version.is_none());
        assert!(pom.modules.is_empty(), "expected empty: {:?}", pom.modules);
    }

    #[test]
    fn parse_pom_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(parse_pom_xml(dir.path()).is_none());
    }

    #[test]
    fn parse_pom_top_level_url_is_the_project_homepage() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n    <artifactId>mylib</artifactId>\n    <url>https://example.com</url>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.project_url, Some("https://example.com".to_string()));
        assert_eq!(pom.scm_url, None);
    }

    #[test]
    fn parse_pom_url_and_scm_url_are_captured_independently_in_either_order() {
        for (label, pom_xml) in [
            (
                "scm first, url second",
                r"<project>
    <artifactId>mylib</artifactId>
    <scm>
        <url>https://github.com/user/mylib</url>
    </scm>
    <url>https://example.com</url>
</project>",
            ),
            (
                "url first, scm second",
                r"<project>
    <artifactId>mylib</artifactId>
    <url>https://example.com</url>
    <scm>
        <url>https://github.com/user/mylib</url>
    </scm>
</project>",
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("pom.xml"), pom_xml).unwrap();

            let pom = parse_pom_xml(dir.path()).unwrap();
            assert_eq!(
                pom.project_url,
                Some("https://example.com".to_string()),
                "homepage source must come from the top-level <url> ({label})"
            );
            assert_eq!(
                pom.scm_url,
                Some("https://github.com/user/mylib".to_string()),
                "repository source must come from <scm><url> ({label})"
            );
        }
    }

    #[test]
    fn parse_pom_multiple_developers() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r"<project>
    <artifactId>multi</artifactId>
    <developers>
        <developer>
            <name>Alice</name>
        </developer>
        <developer>
            <name>Bob</name>
        </developer>
    </developers>
</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.developers, vec!["Alice", "Bob"]);
    }

    #[test]
    fn parse_pom_organization_url_not_captured_as_scm() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r"<project>
    <organization>
        <name>Acme</name>
        <url>https://acme.example</url>
    </organization>
    <scm>
        <url>https://github.com/user/myapp</url>
    </scm>
</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.scm_url, Some("https://github.com/user/myapp".to_string()));
    }

    #[test]
    fn parse_pom_single_line_scm() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n    <scm><url>https://example.com</url></scm>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.scm_url, Some("https://example.com".to_string()));
        assert_eq!(pom.name, None);
    }

    #[test]
    fn parse_pom_single_line_parent_does_not_leak_coordinates() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r"<project>
    <parent><artifactId>parent-pom</artifactId><version>9.9.9</version></parent>
    <artifactId>child</artifactId>
    <version>1.0.0</version>
</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("child".to_string()));
        assert_eq!(pom.version, Some("1.0.0".to_string()));
    }

    #[test]
    fn parse_pom_single_line_organization_ignored_entirely() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r"<project>
    <organization><name>Acme</name><url>https://acme.example</url></organization>
    <artifactId>real</artifactId>
</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.name, None);
        assert_eq!(pom.scm_url, None);
        assert_eq!(pom.artifact_id, Some("real".to_string()));
    }

    #[test]
    fn parse_pom_single_line_licenses() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n    <licenses><license><name>MIT</name></license></licenses>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.license, Some("MIT".to_string()));
        assert_eq!(pom.name, None);
    }

    #[test]
    fn parse_pom_stray_name_in_licenses_ignored() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r"<project>
    <licenses>
        <name>stray</name>
        <license>
            <name>Apache-2.0</name>
        </license>
    </licenses>
</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.license, Some("Apache-2.0".to_string()));
    }

    #[test]
    fn parse_pom_leading_project_info_does_not_open() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<projectInfo>noise</projectInfo>\n<project>\n    <artifactId>real</artifactId>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("real".to_string()));
    }

    #[test]
    fn parse_pom_duplicate_scm_opener_deterministic() {
        // Two `<scm>` openers is malformed: the scm detector rejects it and the
        // top-level scanner reads the `<url>` as the homepage.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n    <scm><url>https://first.example</url></scm><scm><url>https://second.example</url></scm>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.project_url, Some("https://first.example".to_string()));
        assert_eq!(pom.scm_url, None);
    }

    #[test]
    fn parse_pom_multiline_project_opener() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r#"<project xmlns="http://maven.apache.org/POM/4.0.0"
         xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
         xsi:schemaLocation="http://maven.apache.org/POM/4.0.0 https://maven.apache.org/xsd/maven-4.0.0.xsd">
    <artifactId>multiline</artifactId>
</project>"#,
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("multiline".to_string()));
    }

    #[test]
    fn parse_pom_multiline_project_opener_trailing_element_on_same_line() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project xmlns=\"http://maven.apache.org/POM/4.0.0\"\n         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n         xsi:schemaLocation=\"http://maven.apache.org/POM/4.0.0 https://maven.apache.org/xsd/maven-4.0.0.xsd\"><artifactId>x</artifactId>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("x".to_string()));
    }

    #[test]
    fn parse_pom_single_line_attributed_opener_keeps_glued_element() {
        let pom = parse_pom_str(
            "<project xmlns=\"http://maven.apache.org/POM/4.0.0\"><artifactId>x</artifactId>\n<version>2.0</version>\n</project>",
        );
        assert_eq!(pom.artifact_id.as_deref(), Some("x"));
        assert_eq!(pom.version.as_deref(), Some("2.0"));
    }

    #[test]
    fn parse_pom_bare_opener_keeps_glued_element() {
        let pom =
            parse_pom_str("<project><artifactId>x</artifactId>\n<name>Glued</name>\n</project>");
        assert_eq!(pom.artifact_id.as_deref(), Some("x"));
        assert_eq!(pom.name.as_deref(), Some("Glued"));
    }

    #[test]
    fn parse_pom_compact_one_line_pom_yields_scalars() {
        let pom = parse_pom_str(
            "<project><artifactId>x</artifactId><version>1.0</version><description>d</description></project>",
        );
        assert_eq!(pom.artifact_id.as_deref(), Some("x"));
        assert_eq!(pom.version.as_deref(), Some("1.0"));
        assert_eq!(pom.description.as_deref(), Some("d"));
    }

    #[test]
    fn parse_pom_compact_one_line_pom_stops_at_project_close() {
        let pom =
            parse_pom_str("<project><artifactId>x</artifactId></project>\n<version>9</version>");
        assert_eq!(pom.artifact_id.as_deref(), Some("x"));
        assert_eq!(pom.version, None);
    }

    #[test]
    fn parse_pom_compact_one_line_parent_version_not_captured() {
        let pom = parse_pom_str(
            "<project><parent><groupId>g</groupId><artifactId>p</artifactId><version>9</version></parent><artifactId>x</artifactId></project>",
        );
        assert_eq!(pom.artifact_id.as_deref(), Some("x"));
        assert_eq!(pom.version, None);
    }

    #[test]
    fn parse_pom_compact_one_line_scm_url_is_not_the_homepage() {
        let pom = parse_pom_str(
            "<project><scm><url>https://scm.example</url></scm><artifactId>x</artifactId></project>",
        );
        assert_eq!(pom.scm_url.as_deref(), Some("https://scm.example"));
        assert_eq!(pom.project_url, None);
        assert_eq!(pom.artifact_id.as_deref(), Some("x"));
    }

    #[test]
    fn parse_pom_compact_one_line_developer_name_not_the_project_name() {
        let pom = parse_pom_str(
            "<project><developers><developer><name>Ada</name></developer></developers><artifactId>x</artifactId></project>",
        );
        assert_eq!(pom.developers, vec!["Ada".to_string()]);
        assert_eq!(pom.name, None);
    }

    #[test]
    fn parse_pom_container_opened_on_opener_line_spans_lines() {
        let pom = parse_pom_str(
            "<project><dependencies><dependency><version>2</version>\n</dependency>\n</dependencies>\n<version>1</version>\n</project>",
        );
        assert_eq!(pom.version.as_deref(), Some("1"));
    }

    #[test]
    fn split_glued_elements_yields_pretty_printed_pieces() {
        let pieces: Vec<&str> =
            split_glued_elements("<parent> <version>9</version></parent><x/>txt<a></a></project>")
                .collect();
        assert_eq!(
            pieces,
            [
                "<parent>",
                "<version>9</version>",
                "</parent>",
                "<x/>",
                "txt",
                "<a></a>",
                "</project>"
            ]
        );
        assert_eq!(split_glued_elements("").count(), 0);
        assert_eq!(split_glued_elements("<unterminated").collect::<Vec<_>>(), ["<unterminated"]);
    }

    #[test]
    fn classify_project_opener_rejects_lookalike_tags() {
        assert_eq!(classify_project_opener("<project/>"), ProjectOpener::NotOpener);
        assert_eq!(classify_project_opener("<projectInfo>"), ProjectOpener::NotOpener);
        assert_eq!(classify_project_opener("<project"), ProjectOpener::NotOpener);
        assert_eq!(classify_project_opener("<project xmlns=\"a\""), ProjectOpener::Pending);
        assert_eq!(classify_project_opener("<project>"), ProjectOpener::Complete(""));
    }

    #[test]
    fn parse_pom_commented_artifact_id_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r"<project>
    <!-- <artifactId>fake-snapshot</artifactId> -->
    <artifactId>real-release</artifactId>
</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("real-release".to_string()));
    }

    #[test]
    fn parse_pom_multiline_comment_hides_inner_tags() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            r"<project>
    <!--
    <artifactId>commented-out</artifactId>
    <scm>
        <url>https://example.com/old</url>
    </scm>
    -->
    <artifactId>kept</artifactId>
    <scm>
        <url>https://example.com/new</url>
    </scm>
</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("kept".to_string()));
        assert_eq!(pom.scm_url, Some("https://example.com/new".to_string()));
    }

    #[test]
    fn strip_xml_comments_handles_inline_and_multiline() {
        let mut state = false;
        // Single-line comment is spliced out (one separator space inserted).
        assert_eq!(strip_xml_comments("a<!--c-->b", &mut state), "a b");
        assert!(!state);

        // Multi-line: opener leaves state=true and discards trailing.
        let mut state = false;
        let prefix = strip_xml_comments("keep <!-- start", &mut state);
        assert_eq!(prefix.trim(), "keep");
        assert!(state);
        let middle = strip_xml_comments("inside comment", &mut state);
        assert_eq!(middle, "");
        assert!(state);
        let close = strip_xml_comments("more --> tail", &mut state);
        assert_eq!(close.trim(), "tail");
        assert!(!state);
    }

    #[test]
    fn parse_pom_project_with_attributes() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n    <artifactId>attr</artifactId>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("attr".to_string()));
    }

    #[test]
    fn single_line_developers_does_not_become_the_project_name() {
        let mut data = PomData::default();
        let outcome = match_section_open(
            "<developers><developer><name>Jane Doe</name></developer></developers>",
            &mut data,
        );

        assert!(matches!(outcome, SectionOutcome::Consumed));
        assert_eq!(data.name, None, "developer name must not set project name");
        assert_eq!(data.developers, vec!["Jane Doe".to_string()]);
    }

    #[test]
    fn parse_pom_single_line_developers_does_not_hijack_the_project_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n<artifactId>camel</artifactId>\n<developers><developer><name>Jane Doe</name></developer></developers>\n</project>",
        )
        .unwrap();

        let pom = parse_pom_xml(dir.path()).unwrap();
        assert_eq!(pom.artifact_id, Some("camel".to_string()));
        assert!(pom.name.is_none(), "developer name leaked into the project name: {:?}", pom.name);
        assert_eq!(pom.developers, vec!["Jane Doe".to_string()]);
    }

    #[test]
    fn single_line_developers_keeps_every_developer() {
        let mut data = PomData::default();
        let outcome = match_section_open(
            "<developers><developer><name>Jane</name></developer>\
<developer><name>Ada</name></developer></developers>",
            &mut data,
        );

        assert!(matches!(outcome, SectionOutcome::Consumed));
        assert_eq!(data.name, None);
        assert_eq!(data.developers, vec!["Jane".to_string(), "Ada".to_string()]);
    }

    #[test]
    fn pom_with_unterminated_comment_warns_and_keeps_prefix_fields() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n<artifactId>kept</artifactId>\n<!-- swallowed\n<version>1.0</version>\n</project>\n</project>",
        )
        .unwrap();

        let (pom, warn_count) = ops_core::test_utils::count_warnings(|| parse_pom_xml(dir.path()));

        let pom = pom.unwrap();
        assert_eq!(pom.artifact_id, Some("kept".to_string()));
        assert_eq!(pom.version, None);
        assert_eq!(warn_count, 1);
    }

    #[test]
    fn pom_ending_inside_multiline_project_opener_warns() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project xmlns=\"http://maven.apache.org/POM/4.0.0\"\n         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n",
        )
        .unwrap();

        let (pom, warn_count) = ops_core::test_utils::count_warnings(|| parse_pom_xml(dir.path()));

        let pom = pom.unwrap();
        assert!(pom.artifact_id.is_none());
        assert_eq!(warn_count, 1);
    }

    #[test]
    fn pom_with_unclosed_parent_section_warns_and_reports_dropped_fields() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n<artifactId>before</artifactId>\n<parent>\n<groupId>com.example</groupId>\n<artifactId>child</artifactId>\n<version>1.0</version>\n",
        )
        .unwrap();

        let (pom, warn_count) = ops_core::test_utils::count_warnings(|| parse_pom_xml(dir.path()));

        let pom = pom.unwrap();
        // Parsed before the section opened: kept.
        assert_eq!(pom.artifact_id, Some("before".to_string()));
        // Parked inside `<parent>` at EOF: dropped, with exactly one warn.
        assert_eq!(pom.version, None);
        assert_eq!(warn_count, 1);
    }

    #[test]
    fn pom_with_unclosed_scm_section_warns_naming_manifest_and_construct() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pom.xml"),
            "<project>\n<artifactId>x</artifactId>\n<scm>\n<url>https://example.com/scm</url>\n<name>swallowed</name>\n",
        )
        .unwrap();

        let rendered = ops_core::test_utils::capture_warn(|| {
            parse_pom_xml(dir.path());
        });

        assert!(rendered.contains("pom.xml"), "warn should name the manifest: {rendered}");
        assert!(
            rendered.contains("scm"),
            "warn should name the unterminated construct: {rendered}"
        );
        assert!(rendered.contains("unterminated"), "warn should say what is wrong: {rendered}");
    }

    fn parse_pom_str(content: &str) -> PomData {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("pom.xml"), content).unwrap();
        parse_pom_xml(dir.path()).unwrap()
    }

    #[test]
    fn parse_pom_inherited_version_is_not_taken_from_dependencies_or_plugins() {
        let pom = parse_pom_str(
            r"<project>
    <parent>
        <groupId>com.example</groupId>
        <artifactId>parent-pom</artifactId>
        <version>9.9.9</version>
    </parent>
    <artifactId>child</artifactId>
    <dependencyManagement>
        <dependencies>
            <dependency>
                <artifactId>managed</artifactId>
                <version>1.1.1</version>
            </dependency>
        </dependencies>
    </dependencyManagement>
    <dependencies>
        <dependency>
            <artifactId>junit</artifactId>
            <version>4.13.2</version>
        </dependency>
    </dependencies>
    <build>
        <plugins>
            <plugin>
                <artifactId>maven-compiler-plugin</artifactId>
                <version>3.11.0</version>
                <dependencies>
                    <dependency>
                        <artifactId>plugin-dep</artifactId>
                        <version>2.2.2</version>
                    </dependency>
                </dependencies>
            </plugin>
        </plugins>
    </build>
</project>",
        );

        assert_eq!(pom.artifact_id, Some("child".to_string()));
        assert_eq!(pom.version, None);
    }

    #[test]
    fn parse_pom_fields_after_skipped_containers_are_captured() {
        let pom = parse_pom_str(
            r"<project>
    <dependencies>
        <dependency>
            <artifactId>junit</artifactId>
            <version>4.13.2</version>
        </dependency>
    </dependencies>
    <build>
        <plugins>
            <plugin>
                <artifactId>some-plugin</artifactId>
                <name>Plugin Name</name>
                <description>Plugin description</description>
            </plugin>
        </plugins>
    </build>
    <artifactId>app</artifactId>
    <version>1.0.0</version>
    <name>App</name>
    <description>The app</description>
</project>",
        );

        assert_eq!(pom.artifact_id, Some("app".to_string()));
        assert_eq!(pom.version, Some("1.0.0".to_string()));
        assert_eq!(pom.name, Some("App".to_string()));
        assert_eq!(pom.description, Some("The app".to_string()));
    }

    #[test]
    fn parse_pom_repository_url_is_not_the_project_homepage() {
        let pom = parse_pom_str(
            r"<project>
    <artifactId>app</artifactId>
    <repositories>
        <repository>
            <id>central</id>
            <name>Central</name>
            <url>https://repo.example/maven2</url>
        </repository>
    </repositories>
    <pluginRepositories>
        <pluginRepository>
            <id>plugins</id>
            <url>https://plugins.example/maven2</url>
        </pluginRepository>
    </pluginRepositories>
</project>",
        );

        assert_eq!(pom.project_url, None);
        assert_eq!(pom.name, None);
    }

    #[test]
    fn parse_pom_profile_modules_are_not_counted() {
        let pom = parse_pom_str(
            r"<project>
    <artifactId>app</artifactId>
    <modules>
        <module>core</module>
    </modules>
    <profiles>
        <profile>
            <id>extras</id>
            <modules>
                <module>extra-a</module>
                <module>extra-b</module>
            </modules>
            <dependencies>
                <dependency>
                    <artifactId>profile-dep</artifactId>
                    <version>7.7.7</version>
                </dependency>
            </dependencies>
            <repositories>
                <repository>
                    <url>https://profile.example/repo</url>
                </repository>
            </repositories>
            <build>
                <plugins>
                    <plugin>
                        <version>8.8.8</version>
                    </plugin>
                </plugins>
            </build>
        </profile>
    </profiles>
</project>",
        );

        assert_eq!(pom.modules, vec!["core"]);
        assert_eq!(pom.version, None);
        assert_eq!(pom.project_url, None);
    }

    #[test]
    fn parse_pom_properties_do_not_fill_project_fields() {
        let pom = parse_pom_str(
            r"<project>
    <artifactId>app</artifactId>
    <properties>
        <version>${revision}</version>
        <url>https://property.example</url>
    </properties>
</project>",
        );

        assert_eq!(pom.version, None);
        assert_eq!(pom.project_url, None);
    }
}
