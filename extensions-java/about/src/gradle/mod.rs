//! Gradle `project_identity` provider: parses `settings.gradle` + `gradle.properties`.
//!
//! The parsers are line-oriented: comments and triple-quoted strings are recognised,
//! slashy strings are not, and a directive must fit on one line.

mod lexer;

use std::path::Path;

use ops_about::cards::format_unit_name;
use ops_about::identity::{ParsedManifest, provide_identity_from_manifest};
use ops_core::project_identity::{AboutFieldDef, ProjectUnit};
use ops_core::text::for_each_trimmed_line;
use ops_extension::{Context, DataProvider, DataProviderError};

use super::gradle_about_fields;
use lexer::{
    MultilineStripper, brace_delta, extract_quoted, extract_quoted_list,
    split_at_unquoted_close_paren, strip_properties_comment, strip_trailing_comment,
};

pub struct GradleIdentityProvider;

impl DataProvider for GradleIdentityProvider {
    fn about_fields(&self) -> Vec<AboutFieldDef> {
        gradle_about_fields()
    }

    fn name(&self) -> &'static str {
        crate::DATA_PROVIDER_NAME
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        provide_identity_from_manifest(ctx.working_directory(), |root| {
            let settings = parse_gradle_settings(root);
            let props = parse_gradle_properties(root);
            let build = parse_gradle_build(root);

            let (name, module_count) = match settings {
                Some(GradleSettings { root_project_name, includes }) => {
                    let count = (!includes.is_empty()).then_some(includes.len());
                    (root_project_name, count)
                }
                None => (None, None),
            };
            let version = props.and_then(|GradleProperties { version }| version);
            let description = build.and_then(|GradleBuild { description }| description);

            ParsedManifest::build(|m| {
                m.name = name;
                m.version = version;
                m.description = description;
                m.stack_label = "Java";
                m.stack_detail = Some("Gradle".to_string());
                m.module_label = "subprojects";
                m.module_count = module_count;
            })
        })
    }
}

struct GradleSettings {
    root_project_name: Option<String>,
    includes: Vec<String>,
}

struct GradleProperties {
    version: Option<String>,
}

struct GradleBuild {
    description: Option<String>,
}

/// Parse `settings.gradle` (or `.kts`) for the root project name and `include`d subprojects.
///
/// `rootProject.name` and `include` count only at brace depth 0, since a block may
/// never execute. Duplicates resolve first writer wins, like Maven's `try_set_once`;
/// includes dedup on [`normalise_include`] because Gradle treats `include` as
/// idempotent on the project path.
fn parse_gradle_settings(project_root: &Path) -> Option<GradleSettings> {
    let mut root_project_name: Option<String> = None;
    let mut includes = Vec::new();
    let mut depth = 0_i32;
    let mut stripper = MultilineStripper::default();

    let mut scan = |line: &str| {
        let line = stripper.strip(line);
        let line = line.trim();
        if depth == 0 {
            if root_project_name.is_none() {
                root_project_name = extract_assignment(line, "rootProject.name");
            }
            parse_include_line(line, &mut includes);
        }
        depth = depth.saturating_add(brace_delta(line)).max(0);
    };

    for_each_trimmed_line(&project_root.join("settings.gradle"), &mut scan)
        .or_else(|| for_each_trimmed_line(&project_root.join("settings.gradle.kts"), &mut scan))?;
    warn_unterminated(&stripper, "settings.gradle");

    let mut seen = std::collections::HashSet::new();
    let mut deduped = Vec::with_capacity(includes.len());
    for include in includes {
        if seen.insert(normalise_include(&include)) {
            deduped.push(include);
        }
    }

    Some(GradleSettings { root_project_name, includes: deduped })
}

/// Include dedup key: Gradle's leading `:` is optional and `/` or `\` spellings
/// collapse onto the `:` form.
fn normalise_include(entry: &str) -> String {
    entry.trim().trim_start_matches(':').replace(['\\', '/'], ":")
}

/// Parse `gradle.properties` for the project `version`.
///
/// Last writer wins, unlike the DSL parsers, matching `java.util.Properties::load`.
fn parse_gradle_properties(project_root: &Path) -> Option<GradleProperties> {
    let mut version = None;

    for_each_trimmed_line(&project_root.join("gradle.properties"), |line| {
        if let Some(rest) = line.strip_prefix("version") {
            // Accepts `key = value` and `key:value`; a trailing `#` / `!` is a comment.
            let rest = rest.trim_start();
            let Some(rest) = rest.strip_prefix('=').or_else(|| rest.strip_prefix(':')) else {
                return;
            };
            let value = strip_properties_comment(rest).trim();
            if !value.is_empty() {
                version = Some(value.to_string());
            }
        }
    })?;

    Some(GradleProperties { version })
}

/// Parse `build.gradle` (or `.kts`) for the root project's `description`.
///
/// `description` is also a `Task` property, so only a depth-0 assignment counts;
/// first writer wins, like Maven's `try_set_once`.
fn parse_gradle_build(project_root: &Path) -> Option<GradleBuild> {
    let mut description: Option<String> = None;
    let mut depth = 0_i32;
    let mut stripper = MultilineStripper::default();

    let mut scan = |line: &str| {
        let line = stripper.strip(line);
        let line = line.trim();
        if depth == 0 && description.is_none() {
            description = extract_assignment(line, "description")
                .or_else(|| extract_bare_method(line, "description"));
        }
        // Depth updates after the match so `description = 'x'` … `foo {` stays top level;
        // `max(0)` stops a stray `}` from locking out later assignments.
        depth = depth.saturating_add(brace_delta(line)).max(0);
    };

    for_each_trimmed_line(&project_root.join("build.gradle"), &mut scan)
        .or_else(|| for_each_trimmed_line(&project_root.join("build.gradle.kts"), &mut scan))?;
    warn_unterminated(&stripper, "build.gradle");

    Some(GradleBuild { description })
}

/// Report a block comment or triple-quoted string still open at end of file, so
/// the truncation is surfaced instead of reading as a short script.
fn warn_unterminated(stripper: &MultilineStripper, manifest: &'static str) {
    if let Some(construct) = stripper.unterminated() {
        tracing::warn!(
            manifest,
            construct,
            "gradle script: unterminated construct at end of file; every line after its opener was dropped"
        );
    }
}

/// Collect project paths from every single-line `include` shape: Groovy bare or
/// multi-arg, Kotlin `include("a")`, and several Kotlin calls per line.
///
/// The Kotlin form splits on the structural `)`, so `include("legacy)module")`
/// survives. This is the only place the include path strips comments.
fn parse_include_line(line: &str, includes: &mut Vec<String>) {
    let stripped = strip_trailing_comment(line).trim_end();
    if stripped.starts_with("include(") {
        let mut remaining = stripped;
        while let Some(rest) = remaining.strip_prefix("include(") {
            if let Some((args, after)) = split_at_unquoted_close_paren(rest) {
                extract_quoted_list(args, includes);
                remaining = after.trim_start().trim_start_matches(';').trim_start();
            } else {
                extract_quoted_list(rest, includes);
                break;
            }
        }
    } else if let Some(rest) = stripped.strip_prefix("include ") {
        extract_quoted_list(rest, includes);
    }
}

/// Extract the value of `key = "value"` or `key='value'`, requiring a word boundary
/// after `key`; post-quote text such as a trailing comment is ignored.
fn extract_assignment(line: &str, key: &str) -> Option<String> {
    let line = line.trim();
    let rest = line.strip_prefix(key)?;
    if !rest.starts_with('=') && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('=')?;
    extract_quoted(rest.trim()).map(str::to_string)
}

/// Extract the value of the Groovy bare-method form `key "value"`.
///
/// `//` is not pre-stripped, since that would chop a quoted URL; [`extract_quoted`]
/// stops at the closing quote.
fn extract_bare_method(line: &str, key: &str) -> Option<String> {
    let line = line.trim();
    let rest = line.strip_prefix(key)?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    extract_quoted(rest).map(str::to_string)
}

/// Gradle `project_units` provider: one [`ProjectUnit`] per `include` entry, so the
/// units table matches the card's subproject count.
pub struct GradleUnitsProvider;

impl DataProvider for GradleUnitsProvider {
    fn name(&self) -> &'static str {
        ops_about::units::PROJECT_UNITS_PROVIDER
    }

    fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
        let units = collect_units(ctx.working_directory());
        serde_json::to_value(&units).map_err(DataProviderError::from)
    }
}

/// One [`ProjectUnit`] per `include` entry, with `:a:b` paths normalised to the
/// on-disk `a/b` spelling enrichment joins against.
fn collect_units(cwd: &Path) -> Vec<ProjectUnit> {
    let Some(GradleSettings { includes, .. }) = parse_gradle_settings(cwd) else {
        return Vec::new();
    };
    includes
        .into_iter()
        .map(|include| {
            let path = include.trim_start_matches(':').replace(':', std::path::MAIN_SEPARATOR_STR);
            ProjectUnit::new(format_unit_name(&path), path)
        })
        .collect()
}

#[cfg(test)]
mod tests;
