//! What makes a commit message acceptable: it parses, and its type is allowed.

use std::fmt;

use git_conventional::Commit;
use ops_core::config::BumpSection;

/// The types every project allows, on top of the keys of `[bump.types]`, with their changelog
/// titles and in the changelog's order. Both are cocogitto's.
pub const DEFAULT_TYPES: [(&str, &str); 11] = [
    ("feat", "Features"),
    ("fix", "Bug Fixes"),
    ("perf", "Performance Improvements"),
    ("revert", "Revert"),
    ("docs", "Documentation"),
    ("test", "Tests"),
    ("build", "Build system"),
    ("ci", "Continuous Integration"),
    ("refactor", "Refactoring"),
    ("chore", "Miscellaneous Chores"),
    ("style", "Style"),
];

/// Why a commit message is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The subject does not start with `type:` or `type(scope):`.
    NoType,
    /// The type is neither a default nor a key of `[bump.types]`.
    UnknownType(String),
    /// The parentheses after the type do not hold a scope.
    InvalidScope,
    /// The summary follows the colon directly, or after some other whitespace.
    NoSpace,
    /// Nothing follows the colon.
    EmptySummary,
    /// The body starts on the line right after the subject.
    NoBlankLine,
    /// A footer has no value, which the parser refuses.
    EmptyFooter,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoType => f.write_str("no type"),
            Self::UnknownType(name) => write!(f, "unknown type \"{name}\""),
            Self::InvalidScope => f.write_str("invalid scope"),
            Self::NoSpace => f.write_str("no space after the colon"),
            Self::EmptySummary => f.write_str("empty summary"),
            Self::NoBlankLine => f.write_str("no blank line after the subject"),
            Self::EmptyFooter => f.write_str("footer without a value"),
        }
    }
}

/// The first line of `message`.
pub fn subject(message: &str) -> &str {
    message.lines().next().unwrap_or_default().trim_end()
}

/// What an accepted message says about its commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub kind: String,
    pub scope: Option<String>,
    pub summary: String,
    /// The names of its `Co-authored-by` footers.
    pub co_authors: Vec<String>,
    pub breaking: bool,
}

/// Check `message` against the conventional commit format and the allowed types.
///
/// # Errors
///
/// The first [`Problem`] found.
pub fn check(message: &str, config: &BumpSection) -> Result<(), Problem> {
    parse(message, config).map(|_| ())
}

/// Read `message`, which [`check`] must accept.
///
/// # Errors
///
/// As [`check`].
pub fn parse(message: &str, config: &BumpSection) -> Result<Parsed, Problem> {
    // The subject is parsed on its own first: in a whole message the parser skips newlines
    // after the colon and takes the body for the summary.
    let subject = subject(message);
    let parsed = Commit::parse(subject).map_err(|_| subject_problem(subject))?;
    // The parser takes any whitespace after the colon, or none; the spec wants a space.
    let head = subject.strip_suffix(parsed.description()).unwrap_or(subject);
    // The separator is the last colon of `head`, because a scope can hold colons too.
    if !head.strip_prefix(head.trim_end()).is_some_and(|gap| gap.starts_with(' ')) {
        return Err(Problem::NoSpace);
    }
    let kind = parsed.type_();
    let name = kind.as_str();
    let is_default = DEFAULT_TYPES.iter().any(|(default, _)| *default == name);
    if !is_default && !config.types.contains_key(name) {
        return Err(Problem::UnknownType(name.to_owned()));
    }
    let whole = Commit::parse(message).map_err(|_| {
        if message.lines().nth(1).is_some_and(|line| !line.is_empty()) {
            Problem::NoBlankLine
        } else {
            Problem::EmptyFooter
        }
    })?;
    let co_authors = whole
        .footers()
        .iter()
        .filter(|footer| footer.token().as_str().eq_ignore_ascii_case("co-authored-by"))
        .map(|footer| footer.value().split('<').next().unwrap_or_default().trim().to_owned())
        .collect();
    Ok(Parsed {
        kind: name.to_owned(),
        scope: whole.scope().map(|scope| scope.as_str().to_owned()),
        summary: whole.description().to_owned(),
        co_authors,
        breaking: whole.breaking(),
    })
}

/// Why `subject` does not parse. Read off the text, because the parser reports every
/// unparseable subject as a missing type.
fn subject_problem(subject: &str) -> Problem {
    let parses = |text: &str| Commit::parse(text).is_ok();
    if subject.strip_suffix(':').is_some_and(|head| parses(&format!("{head}: x"))) {
        return Problem::EmptySummary;
    }
    let scoped = subject
        .split_once('(')
        .is_some_and(|(kind, rest)| parses(&format!("{kind}: x")) && rest.contains(':'));
    if scoped { Problem::InvalidScope } else { Problem::NoType }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(toml: &str) -> BumpSection {
        toml::from_str(toml).expect("bump section")
    }

    fn reason(message: &str) -> Option<String> {
        check(message, &BumpSection::default()).err().map(|p| p.to_string())
    }

    #[test]
    fn conventional_messages_pass() {
        for message in [
            "feat: add login",
            "feat(cli): add login",
            "feat:  add login: twice",
            "fix(api:v2): handle response",
            "feat(cli)!: add login\n",
            "revert: feat: add login",
            "fix: a\n\nbody\n\nBREAKING CHANGE: b\nRefs: #1\n",
            "fix: a\r\n\r\nbody\r\n",
            "chore: Merge pull request #21 from a/b",
        ] {
            assert_eq!(reason(message), None, "{message:?}");
        }
    }

    #[test]
    fn every_default_type_is_allowed() {
        for (name, _) in DEFAULT_TYPES {
            assert_eq!(reason(&format!("{name}: x")), None, "{name}");
        }
    }

    #[test]
    fn each_refusal_names_its_reason() {
        for (message, expected) in [
            ("", "no type"),
            ("add login", "no type"),
            (": add login", "no type"),
            ("Merge branch 'main' into feat/x", "no type"),
            ("fixup! feat: add login", "no type"),
            ("feature: add login", "unknown type \"feature\""),
            ("Feat: add login", "unknown type \"Feat\""),
            ("wave12: add login", "unknown type \"wave12\""),
            ("feat:", "empty summary"),
            ("feat: ", "empty summary"),
            ("feat(cli)!:", "empty summary"),
            ("feat:\n\nthe body is not a summary", "empty summary"),
            ("feat:add login", "no space after the colon"),
            ("feat:\tadd login", "no space after the colon"),
            ("fix(api: v2):handle response", "no space after the colon"),
            ("feat: add login\n\nRefs:", "footer without a value"),
            ("feat(): add login", "invalid scope"),
            ("feat(a(b)): add login", "invalid scope"),
            ("add login (cli): x", "no type"),
            ("feat: add login\nand more", "no blank line after the subject"),
        ] {
            assert_eq!(reason(message).as_deref(), Some(expected), "{message:?}");
        }
    }

    #[test]
    fn bump_types_add_to_the_defaults_even_when_hidden() {
        let config = config("[types]\ndoc = \"Documentation\"\nwip = false\n");
        for message in ["doc: x", "wip: x", "feat: x"] {
            assert_eq!(check(message, &config), Ok(()), "{message}");
        }
        assert_eq!(
            check("doc: x", &BumpSection::default()),
            Err(Problem::UnknownType("doc".into()))
        );
    }
}
