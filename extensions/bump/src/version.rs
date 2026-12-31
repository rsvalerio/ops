//! The version rule: which release a commit calls for, and the version that makes.

use std::fmt;

use semver::Version;

/// How far a release moves the version, lowest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Patch,
    Minor,
    Major,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        })
    }
}

/// The release a commit of type `kind` calls for on top of `base`.
///
/// On 0.x a breaking change is a minor release, because Cargo takes 0.2.3 to 0.2.4 as compatible.
pub fn level(kind: &str, breaking: bool, base: &Version) -> Option<Level> {
    match kind {
        _ if breaking => Some(if base.major > 0 { Level::Major } else { Level::Minor }),
        "feat" => Some(Level::Minor),
        "fix" => Some(Level::Patch),
        _ => None,
    }
}

/// The version `level` above `base`.
pub const fn next(base: &Version, level: Level) -> Version {
    match level {
        Level::Major => Version::new(base.major.saturating_add(1), 0, 0),
        Level::Minor => Version::new(base.major, base.minor.saturating_add(1), 0),
        Level::Patch => Version::new(base.major, base.minor, base.patch.saturating_add(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_breaking_change_is_minor_on_0_x_and_major_from_1_0() {
        for (base, kind, breaking, expected) in [
            ("0.4.2", "feat", false, Some("0.5.0")),
            ("0.4.2", "feat", true, Some("0.5.0")),
            ("0.4.2", "fix", false, Some("0.4.3")),
            ("0.4.2", "fix", true, Some("0.5.0")),
            ("0.4.2", "chore", true, Some("0.5.0")),
            ("1.4.2", "feat", false, Some("1.5.0")),
            ("1.4.2", "fix", false, Some("1.4.3")),
            ("1.4.2", "fix", true, Some("2.0.0")),
            ("1.4.2", "chore", true, Some("2.0.0")),
            ("1.4.2", "perf", false, None),
        ] {
            let base = Version::parse(base).expect("version");
            let version = level(kind, breaking, &base).map(|level| next(&base, level).to_string());
            assert_eq!(version.as_deref(), expected, "{base} {kind} {breaking}");
        }
    }
}
