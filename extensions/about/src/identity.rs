//! Shared `project_identity` builder used by stack `*IdentityProvider`s.

use std::path::Path;

use ops_core::project_identity::{LanguageStat, ProjectIdentity};
use ops_core::text::dir_name;
use ops_extension::DataProviderError;

/// Stack-agnostic projection of a parsed manifest; fields a stack lacks stay `Default`.
/// `#[non_exhaustive]`: out-of-crate providers construct it via [`ParsedManifest::build`].
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct ParsedManifest {
    /// Project display name from the manifest.
    pub name: Option<String>,
    /// Project version, as declared.
    pub version: Option<String>,
    /// Short project description.
    pub description: Option<String>,
    /// License identifier (e.g. `MIT` or `Apache-2.0`).
    pub license: Option<String>,
    /// Author entries, as written in the manifest.
    pub authors: Vec<String>,
    /// Project homepage URL.
    pub homepage: Option<String>,
    /// Repository URL.
    pub repository: Option<String>,
    /// Short label naming the stack (e.g. `Rust`).
    pub stack_label: &'static str,
    /// Extra stack context (e.g. toolchain or workspace shape).
    pub stack_detail: Option<String>,
    /// Label for what a module is in this stack (e.g. `crates`).
    pub module_label: &'static str,
    /// Number of modules found, when counted.
    pub module_count: Option<usize>,
    /// Total lines of code, when counted.
    pub loc: Option<i64>,
    /// Number of source files, when counted.
    pub file_count: Option<i64>,
    /// Minimum supported toolchain version, as declared.
    pub msrv: Option<String>,
    /// Number of direct dependencies, when counted.
    pub dependency_count: Option<usize>,
    /// Test coverage percentage, when measured.
    pub coverage_percent: Option<f64>,
    /// Per-language LOC breakdown.
    pub languages: Vec<LanguageStat>,
}

impl ParsedManifest {
    /// Build a `ParsedManifest` by mutating a default value through a closure.
    pub fn build(f: impl FnOnce(&mut Self)) -> Self {
        let mut m = Self::default();
        f(&mut m);
        m
    }
}

/// Run a stack's manifest parser against the working directory and serialise
/// the result via [`build_identity_value`].
///
/// # Errors
///
/// [`DataProviderError`] if the project root is not valid UTF-8, or if the
/// identity fails to serialize.
pub fn provide_identity_from_manifest<F>(
    cwd: &Path,
    parser: F,
) -> Result<serde_json::Value, DataProviderError>
where
    F: FnOnce(&Path) -> ParsedManifest,
{
    build_identity_value(parser(cwd), cwd)
}

/// Build a [`ProjectIdentity`] JSON value from a [`ParsedManifest`], falling back
/// to the cwd name and the git-remote repository URL.
///
/// # Errors
///
/// [`DataProviderError`] if the project root is not valid UTF-8, or if the
/// identity fails to serialize.
pub fn build_identity_value(
    manifest: ParsedManifest,
    cwd: &Path,
) -> Result<serde_json::Value, DataProviderError> {
    let ParsedManifest {
        name,
        version,
        description,
        license,
        authors,
        homepage,
        repository,
        stack_label,
        stack_detail,
        module_label,
        module_count,
        loc,
        file_count,
        msrv,
        dependency_count,
        coverage_percent,
        languages,
    } = manifest;

    let project_root = project_root_str(cwd)?;

    let name = name.unwrap_or_else(|| dir_name(cwd).to_string());
    let repository = ops_git::provider::resolve_repository_with_git_fallback(cwd, repository);

    let mut identity = ProjectIdentity::new(name, stack_label, project_root, module_label);
    identity.version = version;
    identity.description = description;
    identity.stack_detail = stack_detail;
    identity.license = license;
    identity.authors = authors;
    identity.repository = repository;
    identity.homepage = homepage;
    identity.module_count = module_count;
    identity.loc = loc;
    identity.file_count = file_count;
    identity.msrv = msrv;
    identity.dependency_count = dependency_count;
    identity.coverage_percent = coverage_percent;
    identity.languages = languages;

    serde_json::to_value(&identity).map_err(DataProviderError::from)
}

/// `cwd` as the UTF-8 `project_root` string every [`ProjectIdentity`] carries;
/// non-UTF-8 is rejected rather than rendered lossily with `U+FFFD`.
///
/// # Errors
///
/// [`DataProviderError::ComputationMessage`] when `cwd` is not valid UTF-8; the
/// message escapes invalid bytes via `Debug`.
#[allow(clippy::unnecessary_debug_formatting)]
pub(crate) fn project_root_str(cwd: &Path) -> Result<&str, DataProviderError> {
    cwd.to_str().ok_or_else(|| {
        DataProviderError::computation_failed(format!(
            "project_root path is not valid UTF-8: {:?}",
            cwd.as_os_str()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn build_identity_value_rejects_non_utf8_cwd() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let bad_cwd = Path::new(OsStr::from_bytes(b"/ws/\xff/proj"));
        let manifest = ParsedManifest::build(|m| {
            m.stack_label = "rust";
            m.module_label = "crate";
        });

        let err = build_identity_value(manifest, bad_cwd)
            .expect_err("non-UTF-8 cwd must yield a typed error");
        assert!(matches!(err, DataProviderError::ComputationMessage(_)));
        let msg = err.to_string();
        // No U+FFFD; the offending byte is escaped faithfully.
        assert!(!msg.contains('\u{FFFD}'), "error message embedded U+FFFD: {msg}");
        assert!(
            msg.to_ascii_lowercase().contains("\\xff"),
            "error message must encode the invalid 0xff byte via Debug escape: {msg}"
        );
    }
}
