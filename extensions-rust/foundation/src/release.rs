//! The release config a forge-released Rust repo carries: `cog.toml`,
//! `dist-workspace.toml`, the dist profile and metadata in `Cargo.toml`, and the
//! wrapper workflows that call forge's bump and `.deb` publish jobs, plus the
//! `.ops.toml` `[lint_actions] allow` entry those wrappers need.
//!
//! [`scaffold_release`] writes them (`ops init --rust --release`). One rule set
//! checks them two ways. The static rules catch what a release would
//! otherwise fail on only after the bump has tagged; they run alone as
//! `ops release-check`, in the Rust stack's `qa`. `ops init --rust --release --check`
//! runs the same rules plus the comparison with the templates.

use std::io::ErrorKind;
use std::path::Path;

use anyhow::Context;
use toml::Value;

use crate::compare::{self, Drift, Rule};

pub mod dist_cli;
use crate::{
    append_block, get_path, parse_failure, split_location, template_value, write_file, ConfigFile,
    Outcome, Written, MANIFEST, MISE,
};

const COG: &str = "cog.toml";
const DIST: &str = "dist-workspace.toml";
const CARGO_CONFIG: &str = ".cargo/config.toml";
const PROFILE_LOCATION: &str = "Cargo.toml:profile.dist";
const METADATA_LOCATION: &str = "Cargo.toml:package.metadata.dist";
const SCAFFOLD_HINT: &str = "`ops init --rust --release` writes it";
const SCAFFOLD_FLAGS: &str = "--rust --release";
/// The mise tool key the scaffold pins cargo-dist under.
const DIST_MISE_KEY: &str = "github:axodotdev/cargo-dist";
const OPS_TOML: &str = ".ops.toml";
pub const LINT_ALLOW_LOCATION: &str = ".ops.toml:lint_actions.allow";

/// The `[lint_actions] allow` entry the scaffold adds: forge's reusable
/// workflows are version-pinned by decision, not SHA-pinned, so
/// `ops lint-actions` rejects the wrapper workflows without it.
const FORGE_LINT_ALLOW: &str = "rsvalerio/forge/";

/// The TOML release templates, written whole and compared as baselines.
pub const RELEASE_FILES: [ConfigFile; 2] = [
    ConfigFile { path: COG, template: include_str!("../templates/cog.toml") },
    ConfigFile { path: DIST, template: include_str!("../templates/dist-workspace.toml") },
];

/// Keys the baseline comparison skips, because a rule checks them instead:
/// the cog hooks by what they run, and the dist pin against mise's.
const RULE_KEYS: [(&str, &[&str]); 4] = [
    (COG, &["pre_bump_hooks"]),
    (COG, &["post_bump_hooks"]),
    (DIST, &["dist", "cargo-dist-version"]),
    // The pins move with each action release; `ops lint-actions` checks them
    // in the generated release.yml.
    (DIST, &["dist", "github-action-commits"]),
];

/// The steps dist's release.yml runs before `dist build`, which
/// `github-build-setup` in the dist template points at. The repo may extend
/// them, so only their presence is checked.
pub const BUILD_SETUP: ConfigFile = ConfigFile {
    path: ".github/dist-build-setup.yml",
    template: include_str!("../templates/dist-build-setup.yml"),
};

/// `[profile.dist]` as `dist init` writes it, appended to the root manifest.
pub const PROFILE_TEMPLATE: &str = include_str!("../templates/profile-dist.toml");

/// A wrapper workflow around one of forge's reusable workflows.
#[derive(Debug, Clone, Copy)]
pub struct Workflow {
    /// Where the workflow lives, relative to the repo root.
    pub path: &'static str,
    /// The embedded workflow [`scaffold_release`] writes.
    pub template: &'static str,
    /// The reusable workflow it must call, without its `@ref`.
    pub calls: &'static str,
    /// The path an earlier ops wrote it to, so the check can tell a repo
    /// that still has it there to rename it.
    pub formerly: Option<&'static str>,
}

/// The wrapper workflows, in the order they are written and checked.
pub const WORKFLOWS: [Workflow; 2] = [
    Workflow {
        path: ".github/workflows/bump.yml",
        template: include_str!("../templates/bump.yml"),
        calls: "rsvalerio/forge/.github/workflows/bump.yml",
        formerly: None,
    },
    // Named as forge's canonical release.yml calls it, from its
    // `custom-publish-deb-dist` job. `publish-deb.yml` is left to a repo's
    // own package build.
    Workflow {
        path: ".github/workflows/publish-deb-dist.yml",
        template: include_str!("../templates/publish-deb-dist.yml"),
        calls: "rsvalerio/forge/.github/workflows/publish-deb-dist.yml",
        formerly: Some(".github/workflows/publish-deb.yml"),
    },
];

/// The line in the publish-deb template that the package's metadata replaces.
const DEB_METADATA_MARKER: &str = "      # ops:package-metadata\n";

/// Whether the repo has release config for `ops release-check` to check.
#[must_use]
pub fn has_release_config(root: &Path) -> bool {
    [COG, DIST].iter().any(|f| root.join(f).symlink_metadata().is_ok())
}

/// Whether a waiver key names a release location, so the gate check and the
/// release check each report only their own waivers as unused.
pub fn is_release_location(key: &str) -> bool {
    if crate::service::is_service_location(key) {
        return false;
    }
    let (file, rest) = split_location(key);
    if file == COG
        || file == DIST
        || file == CARGO_CONFIG
        || file == BUILD_SETUP.path
        || file == dist_cli::RELEASE_YML
        || WORKFLOWS.iter().any(|w| w.path == file)
    {
        return true;
    }
    file == MANIFEST
        && rest.is_some_and(|rest| {
            let segments = compare::key_segments(rest);
            segments.starts_with(&["profile", "dist"])
                || segments.starts_with(&["package", "metadata", "dist"])
        })
}

/// A release file as read from the repo.
pub enum Loaded {
    Missing,
    /// Present but not TOML; the parse failure is already drift.
    Broken,
    Parsed(Value),
}

impl Loaded {
    pub const fn value(&self) -> Option<&Value> {
        match self {
            Self::Parsed(v) => Some(v),
            Self::Missing | Self::Broken => None,
        }
    }

    const fn exists(&self) -> bool {
        !matches!(self, Self::Missing)
    }
}

pub fn load(root: &Path, rel: &str, out: &mut Vec<Drift>) -> anyhow::Result<Loaded> {
    let text = match std::fs::read_to_string(root.join(rel)) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Loaded::Missing),
        Err(e) => return Err(e).with_context(|| format!("reading {rel}")),
    };
    match toml::from_str::<toml::Table>(&text) {
        Ok(t) => Ok(Loaded::Parsed(Value::Table(t))),
        Err(e) => {
            out.push(Drift::new(rel, parse_failure(&text, &e)));
            Ok(Loaded::Broken)
        }
    }
}

pub fn read_manifest(root: &Path) -> anyhow::Result<(String, Value)> {
    let path = root.join(MANIFEST);
    let text = std::fs::read_to_string(&path).with_context(|| {
        format!("reading {} (run from the root of a Rust project)", path.display())
    })?;
    let value = toml::from_str::<toml::Table>(&text)
        .with_context(|| format!("parsing {}", path.display()))?;
    Ok((text, Value::Table(value)))
}

/// Collect the release drift at `root`: the static rules, plus the template
/// comparison when `templates` is set.
///
/// # Errors
///
/// If `root` has no parseable `Cargo.toml`, or a release file exists but
/// cannot be read. A release file that does not parse is drift.
pub fn collect(root: &Path, templates: bool) -> anyhow::Result<Vec<Drift>> {
    let mut out = Vec::new();
    let (_, manifest) = read_manifest(root)?;
    let cog = load(root, COG, &mut out)?;
    let dist = load(root, DIST, &mut out)?;
    if templates {
        for file in &RELEASE_FILES {
            compare_baseline(file, if file.path == COG { &cog } else { &dist }, &mut out)?;
        }
        if let Some(cog) = cog.value() {
            check_set_version_hook(cog, &mut out);
        }
        for workflow in &WORKFLOWS {
            check_workflow(root, workflow, SCAFFOLD_FLAGS, &mut out)?;
        }
        for (path, hint) in [
            (BUILD_SETUP.path, SCAFFOLD_HINT),
            (dist_cli::RELEASE_YML, "`dist generate --mode=ci` writes it"),
        ] {
            if root.join(path).symlink_metadata().is_err() {
                out.push(Drift::new(path, format!("missing; {hint}")));
            }
        }
        if let Some(dist) = dist.value() {
            check_allow_dirty(dist, &mut out);
        }
    }
    if let Some(cog) = cog.value() {
        check_hook_wrapper(root, cog, &mut out)?;
        check_push_hooks(cog, &mut out);
    }
    if templates || dist.exists() {
        check_dist_profile(&manifest, &mut out)?;
        check_dist_metadata(&manifest, &mut out);
    }
    if let Some(dist) = dist.value() {
        check_dist_pin(root, dist, &mut out);
        check_cargo_wrapper(root, &mut out)?;
    }
    Ok(out)
}

fn compare_baseline(
    file: &ConfigFile,
    loaded: &Loaded,
    out: &mut Vec<Drift>,
) -> anyhow::Result<()> {
    let actual = match loaded {
        Loaded::Missing => {
            out.push(Drift::new(file.path, format!("missing; {SCAFFOLD_HINT}")));
            return Ok(());
        }
        Loaded::Broken => return Ok(()),
        Loaded::Parsed(v) => v,
    };
    let mut expected = template_value(file.template)?;
    for (_, path) in RULE_KEYS.iter().filter(|(f, _)| *f == file.path) {
        remove_key(&mut expected, path);
    }
    compare::compare(&expected, Some(actual), file.path, Rule::Includes, out);
    Ok(())
}

fn remove_key(value: &mut Value, path: &[&str]) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    let table = parents.iter().try_fold(value, |v, key| v.get_mut(key));
    if let Some(Value::Table(table)) = table {
        table.remove(*last);
    }
}

fn hooks<'a>(cog: &'a Value, key: &str) -> impl Iterator<Item = &'a str> {
    cog.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
}

fn runs(hook: &str, program: &str) -> bool {
    hook.split_whitespace().any(|t| t == program || t.ends_with(&format!("/{program}")))
}

/// The template's hook: without it the tag is cut from an unbumped manifest.
fn check_set_version_hook(cog: &Value, out: &mut Vec<Drift>) {
    let bumps = hooks(cog, "pre_bump_hooks").any(|hook| {
        let tokens: Vec<&str> = hook.split_whitespace().collect();
        tokens.windows(2).any(|w| w == ["cargo", "set-version"])
    });
    if !bumps {
        out.push(Drift::new(
            format!("{COG}:pre_bump_hooks"),
            "no hook runs `cargo set-version {{version}}`, so the release builds the version \
             Cargo.toml already had; add it",
        ));
    }
}

/// `RUSTC_WRAPPER=` with an empty value overrides `build.rustc-wrapper`; unsetting
/// the variable does not, because the config file still applies.
fn clears_wrapper(hook: &str) -> bool {
    hook.split_whitespace()
        .any(|t| matches!(t, "RUSTC_WRAPPER=" | "RUSTC_WRAPPER=\"\"" | "RUSTC_WRAPPER=''"))
}

/// A pre-bump hook that runs cargo inherits `.cargo/config.toml`'s rustc wrapper,
/// and the bump runner installs only what the bump needs: the hook fails
/// there with the wrapper missing, after CI has passed.
fn check_hook_wrapper(root: &Path, cog: &Value, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let offending: Vec<&str> =
        hooks(cog, "pre_bump_hooks").filter(|h| runs(h, "cargo") && !clears_wrapper(h)).collect();
    if offending.is_empty() {
        return Ok(());
    }
    let config = load(root, CARGO_CONFIG, out)?;
    let Some(wrapper) = config
        .value()
        .and_then(|c| c.get("build")?.get("rustc-wrapper")?.as_str())
        .filter(|w| !w.is_empty())
    else {
        return Ok(());
    };
    for hook in offending {
        out.push(Drift::new(
            format!("{COG}:pre_bump_hooks"),
            format!(
                "`{hook}` runs cargo while {CARGO_CONFIG} sets build.rustc-wrapper = \
                 \"{wrapper}\", which the bump runner does not install; prefix the hook with \
                 `env RUSTC_WRAPPER=`, or set the wrapper in mise.toml [env] instead"
            ),
        ));
    }
    Ok(())
}

/// dist's release runners install no rustc wrapper and its release.yml
/// cannot override one, so a wrapper in `.cargo/config.toml` fails
/// `dist plan` and `dist build` there. mise.toml's `[env]` does not reach
/// them: runners do not load mise.
fn check_cargo_wrapper(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let config = load(root, CARGO_CONFIG, out)?;
    let wrapper = config
        .value()
        .and_then(|c| c.get("build")?.get("rustc-wrapper")?.as_str())
        .filter(|w| !w.is_empty());
    if let Some(wrapper) = wrapper {
        out.push(Drift::new(
            format!("{CARGO_CONFIG}:build.rustc-wrapper"),
            format!(
                "\"{wrapper}\" wraps rustc on dist's release runners too, which do not \
                 install it, so the release fails in `dist plan`; set RUSTC_WRAPPER in \
                 mise.toml [env] instead, which the runners do not load"
            ),
        ));
    }
    Ok(())
}

/// `allow-dirty = ["ci"]` stops `dist plan` comparing release.yml with what
/// dist would generate, the comparison the release check relies on.
fn check_allow_dirty(dist: &Value, out: &mut Vec<Drift>) {
    let dirty = get_value(dist, &["dist", "allow-dirty"])
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().any(|v| v.as_str() == Some("ci")));
    if dirty {
        out.push(Drift::new(
            format!("{DIST}:dist.allow-dirty"),
            "\"ci\" stops `dist plan` checking release.yml against dist's own output; \
             configure the changes in dist-workspace.toml, remove it, and regenerate with \
             `dist generate --mode=ci`",
        ));
    }
}

/// forge's bump publishes cog's local commit and tag itself, through the
/// GitHub API so they land Verified, and rejects a cog.toml that pushes.
fn check_push_hooks(cog: &Value, out: &mut Vec<Drift>) {
    for hook in hooks(cog, "post_bump_hooks").filter(|h| runs(h, "push")) {
        out.push(Drift::new(
            format!("{COG}:post_bump_hooks"),
            format!(
                "`{hook}` pushes, and forge's bump rejects a cog.toml with push hooks: it \
                 publishes the commit and tag itself; remove the hook"
            ),
        ));
    }
}

fn check_dist_profile(manifest: &Value, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let actual = manifest.get("profile").and_then(|p| p.get("dist"));
    if actual.is_none() {
        out.push(Drift::new(
            PROFILE_LOCATION,
            format!(
                "missing, so `dist build` fails once the tag exists; add [profile.dist] with \
                 inherits = \"release\" ({SCAFFOLD_HINT})"
            ),
        ));
        return Ok(());
    }
    // Only `inherits` is baseline: the template's `lto` is what `dist init`
    // writes, and a repo may trade it for build time or size.
    let template = template_value(PROFILE_TEMPLATE)?;
    let expected = get_value(&template, &["profile", "dist", "inherits"])
        .context("dist profile template has no profile.dist.inherits")?;
    compare::compare(
        expected,
        actual.and_then(|p| p.get("inherits")),
        &format!("{PROFILE_LOCATION}.inherits"),
        Rule::Exact,
        out,
    );
    Ok(())
}

/// A field of the root `[package]`, following `field.workspace = true` to
/// `[workspace.package]`.
pub fn package_field<'a>(manifest: &'a Value, key: &str) -> Option<&'a Value> {
    let value = manifest.get("package")?.get(key)?;
    if value.get("workspace").and_then(Value::as_bool) == Some(true) {
        return manifest.get("workspace")?.get("package")?.get(key);
    }
    Some(value)
}

/// `publish = false` (or an empty registry list) on the root package.
fn root_unpublished(manifest: &Value) -> bool {
    match package_field(manifest, "publish") {
        Some(Value::Boolean(false)) => true,
        Some(Value::Array(registries)) => registries.is_empty(),
        _ => false,
    }
}

fn dist_opted_in(manifest: &Value) -> bool {
    get_value(manifest, &["package", "metadata", "dist", "dist"]).and_then(Value::as_bool)
        == Some(true)
}

pub fn get_value<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(value, |v, key| v.get(key))
}

fn check_dist_metadata(manifest: &Value, out: &mut Vec<Drift>) {
    if root_unpublished(manifest) && !dist_opted_in(manifest) {
        out.push(Drift::new(
            format!("{METADATA_LOCATION}.dist"),
            format!(
                "the root package sets publish = false, so dist skips it and finds nothing to \
                 release; add [package.metadata.dist] with dist = true ({SCAFFOLD_HINT})"
            ),
        ));
    }
}

/// The name a mise tool key installs: the last path segment of a backend
/// key such as `aqua:axodotdev/cargo-dist`, through `[tool_alias]`.
fn mise_cargo_dist_pin(mise: &Value) -> Option<(&str, &str)> {
    let aliases = mise.get("tool_alias");
    mise.get("tools")?.as_table()?.iter().find_map(|(key, spec)| {
        let target = aliases.and_then(|a| a.get(key)).and_then(Value::as_str).unwrap_or(key);
        let name = target.rsplit([':', '/']).next().unwrap_or(target);
        if name != "cargo-dist" && key != "dist" {
            return None;
        }
        let version = spec.as_str().or_else(|| spec.get("version")?.as_str())?;
        Some((key.as_str(), version))
    })
}

/// release.yml installs `cargo-dist-version` while `dist plan` on a laptop runs
/// mise's pin, so a mismatch passes locally and fails in the release. With
/// no pin at all, CI (which installs only what mise.toml pins) has no `dist`
/// and the `foundation-release` gate fails there. A `mise.toml` that is
/// missing or broken is the gate check's to report.
fn check_dist_pin(root: &Path, dist: &Value, out: &mut Vec<Drift>) {
    let Some(want) = get_value(dist, &["dist", "cargo-dist-version"]).and_then(Value::as_str)
    else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(root.join(MISE)) else {
        return;
    };
    let Ok(mise) = toml::from_str::<toml::Table>(&text).map(Value::Table) else {
        return;
    };
    let Some((key, have)) = mise_cargo_dist_pin(&mise) else {
        out.push(Drift::new(
            format!("{DIST}:dist.cargo-dist-version"),
            format!(
                "{DIST} pins cargo-dist {want}, but {MISE} pins no cargo-dist, so CI, which \
                 installs only what {MISE} pins, has no `dist` for `dist plan`; add \
                 \"{DIST_MISE_KEY}\" = \"{want}\" to its [tools] (`ops init {SCAFFOLD_FLAGS}` \
                 adds it)"
            ),
        ));
        return;
    };
    if have.trim_start_matches('v') != want.trim_start_matches('v') {
        out.push(Drift::new(
            format!("{DIST}:dist.cargo-dist-version"),
            format!(
                "{DIST} pins cargo-dist {want}, but {MISE} pins {have} at tools.{}; release.yml \
                 installs the first and a local `dist` runs the second, so set both to one \
                 version",
                compare::key_segment(key)
            ),
        ));
    }
}

/// Whether a workflow's text has a `uses:` line, not commented out, that
/// calls `calls` at some ref.
pub fn calls_workflow(text: &str, calls: &str) -> bool {
    let call = format!("{calls}@");
    text.lines().any(|line| {
        let line = line.trim_start();
        !line.starts_with('#') && line.contains("uses:") && line.contains(&call)
    })
}

/// The message for a wrapper that is not at its path: a rename when the
/// wrapper an earlier ops wrote is still at its old path, the scaffold
/// otherwise. An old path that holds something else is the repo's own file.
fn missing_workflow(root: &Path, workflow: &Workflow, flags: &str) -> String {
    let old = workflow.formerly.filter(|old| {
        std::fs::read_to_string(root.join(old))
            .is_ok_and(|text| calls_workflow(&text, workflow.calls))
    });
    old.map_or_else(
        || format!("missing; `ops init {flags}` writes it"),
        |old| {
            format!(
                "missing: forge's release.yml calls the wrapper at this path, and it is still \
                 at {old}; rename it, and its name in {DIST} publish-jobs and release.yml"
            )
        },
    )
}

/// `flags` are the `ops init` flags that write `workflow`, for the hint.
pub fn check_workflow(
    root: &Path,
    workflow: &Workflow,
    flags: &str,
    out: &mut Vec<Drift>,
) -> anyhow::Result<()> {
    let text = match std::fs::read_to_string(root.join(workflow.path)) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            out.push(Drift::new(workflow.path, missing_workflow(root, workflow, flags)));
            return Ok(());
        }
        Err(e) => return Err(e).with_context(|| format!("reading {}", workflow.path)),
    };
    if !calls_workflow(&text, workflow.calls) {
        out.push(Drift::new(
            workflow.path,
            format!(
                "does not call forge's {}; `ops init {flags} --force` rewrites it",
                workflow.calls
            ),
        ));
    }
    Ok(())
}

/// Write the release config into the Rust project at `root`.
///
/// Existing files and an existing `[profile.dist]` are kept unless `force` is
/// set. `.ops.toml` is only ever added to: `"rsvalerio/forge/"` is appended
/// to `[lint_actions] allow` unless an entry already exempts forge. `[package.metadata.dist] dist = true` is added only when the root
/// package sets `publish = false`, the one case dist needs it.
///
/// # Errors
///
/// If `root` has no parseable `Cargo.toml`, `.ops.toml` does not parse or its
/// `[lint_actions] allow` is not an array (both checked before anything is
/// written), a directory on the way to a file is a symlink, or any write fails.
pub fn scaffold_release(root: &Path, force: bool) -> anyhow::Result<Vec<Written>> {
    scaffold_release_for(root, force, false)
}

/// [`scaffold_release`], shaped for a service when `service` is set: the
/// publish-deb wrapper reads `packaging/deb/package.yml` instead of
/// carrying the package's fields, and `publish-jobs` gets the ghcr job.
pub fn scaffold_release_for(
    root: &Path,
    force: bool,
    service: bool,
) -> anyhow::Result<Vec<Written>> {
    let (text, manifest) = read_manifest(root)?;
    // Planned before any write, so a `.ops.toml` the merge cannot handle
    // fails the scaffold with nothing written.
    let lint_allow = plan_lint_allow(root, &WORKFLOWS.map(|w| w.calls))?;
    let gates = if service { crate::gates::Scope::Service } else { crate::gates::Scope::Release };
    crate::gates::plan(root, gates)?;
    let mut written = Vec::new();
    for file in &RELEASE_FILES {
        let outcome = write_file(root, file.path, file.template, force)?;
        written.push(Written { target: file.path.to_owned(), outcome });
    }
    written.extend(scaffold_dist_pin(root)?);
    if service {
        written.push(crate::service::scaffold_publish_job(root)?);
    }
    for workflow in &WORKFLOWS {
        let outcome =
            write_file(root, workflow.path, &render_workflow(workflow, &manifest, service), force)?;
        written.push(Written { target: workflow.path.to_owned(), outcome });
    }
    let outcome = write_file(root, BUILD_SETUP.path, BUILD_SETUP.template, force)?;
    written.push(Written { target: BUILD_SETUP.path.to_owned(), outcome });
    written.extend(scaffold_manifest(root, &text, &manifest, force)?);
    if let Some((doc, outcome)) = lint_allow {
        ops_core::config::write_ops_toml(&root.join(OPS_TOML), &doc)?;
        written.push(Written { target: LINT_ALLOW_LOCATION.to_owned(), outcome });
    }
    written.extend(crate::gates::scaffold(root, force, gates)?);
    Ok(written)
}

/// Pin cargo-dist in `mise.toml` at `dist-workspace.toml`'s
/// `cargo-dist-version`, so `mise install` (and CI's mise-action) puts the
/// `dist` that `foundation-release` runs on PATH. A pin already there is
/// kept, even one at another version: the check reports that mismatch.
/// `None` when there is nothing to pin from or into: no version in
/// `dist-workspace.toml`, or a `mise.toml` that is missing or does not parse,
/// which the gate check reports.
///
/// # Errors
///
/// If `mise.toml` exists but cannot be read or written, or its `[tools]` is
/// not a table.
fn scaffold_dist_pin(root: &Path) -> anyhow::Result<Option<Written>> {
    let Ok(dist) = std::fs::read_to_string(root.join(DIST)) else {
        return Ok(None);
    };
    let Some(version) = toml::from_str::<toml::Table>(&dist)
        .ok()
        .map(Value::Table)
        .and_then(|d| get_value(&d, &["dist", "cargo-dist-version"])?.as_str().map(str::to_owned))
    else {
        return Ok(None);
    };
    let path = root.join(MISE);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {MISE}")),
    };
    let (Ok(mut doc), Ok(mise)) =
        (text.parse::<toml_edit::DocumentMut>(), toml::from_str::<toml::Table>(&text))
    else {
        return Ok(None);
    };
    let target = format!("{MISE}:tools.{}", compare::key_segment(DIST_MISE_KEY));
    if mise_cargo_dist_pin(&Value::Table(mise)).is_some() {
        return Ok(Some(Written { target, outcome: Outcome::Kept }));
    }
    doc.entry("tools")
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .with_context(|| format!("[tools] is not a table in {MISE}"))?
        .insert(DIST_MISE_KEY, toml_edit::value(version));
    ops_core::config::atomic_write(&path, doc.to_string().as_bytes())
        .with_context(|| format!("writing {MISE}"))?;
    Ok(Some(Written { target, outcome: Outcome::Added }))
}

/// `.ops.toml` with [`FORGE_LINT_ALLOW`] appended to `[lint_actions] allow`,
/// or `None` when an existing entry already exempts every workflow in
/// `calls`. The rest of the file is kept as it is, even under `--force`: the
/// allow-list is the repo's own, and the scaffold only adds to it.
pub fn plan_lint_allow(
    root: &Path,
    calls: &[&str],
) -> anyhow::Result<Option<(toml_edit::DocumentMut, Outcome)>> {
    let path = root.join(OPS_TOML);
    let existed = path.symlink_metadata().is_ok();
    let mut doc = ops_core::config::read_ops_toml(&path)?;
    let table = ops_core::config::ensure_table(&mut doc, "lint_actions")?;
    let allow = table
        .entry("allow")
        .or_insert_with(|| toml_edit::value(toml_edit::Array::new()))
        .as_array_mut()
        .context("[lint_actions] allow is not an array in .ops.toml")?;
    let covered = calls.iter().all(|call| {
        allow
            .iter()
            .filter_map(toml_edit::Value::as_str)
            .any(|prefix| ops_core::config::LintActionsSection::prefix_allows(prefix, call))
    });
    if covered {
        return Ok(None);
    }
    allow.push(FORGE_LINT_ALLOW);
    Ok(Some((doc, if existed { Outcome::Added } else { Outcome::Created })))
}

fn scaffold_manifest(
    root: &Path,
    text: &str,
    manifest: &Value,
    force: bool,
) -> anyhow::Result<Vec<Written>> {
    let mut doc: toml_edit::DocumentMut = text.parse().context("parsing Cargo.toml")?;
    let mut written = Vec::new();
    let mut blocks = Vec::new();

    let profile = get_path(doc.as_item(), &["profile", "dist"]).is_some();
    let outcome = match (profile, force) {
        (true, false) => Outcome::Kept,
        (true, true) => {
            if let Some(p) = doc.get_mut("profile").and_then(toml_edit::Item::as_table_like_mut) {
                p.remove("dist");
            }
            blocks.push(PROFILE_TEMPLATE.to_owned());
            Outcome::Replaced
        }
        (false, _) => {
            blocks.push(PROFILE_TEMPLATE.to_owned());
            Outcome::Added
        }
    };
    written.push(Written { target: PROFILE_LOCATION.to_owned(), outcome });

    if root_unpublished(manifest) && !dist_opted_in(manifest) {
        // `TableLike::get_mut`, not `Item::get_mut`: the latter inserts an
        // empty inline table for a missing key, which the appended
        // `[package.metadata.dist]` header would then collide with.
        let table = doc
            .get_mut("package")
            .and_then(toml_edit::Item::as_table_like_mut)
            .and_then(|p| p.get_mut("metadata"))
            .and_then(toml_edit::Item::as_table_like_mut)
            .and_then(|m| m.get_mut("dist"))
            .and_then(toml_edit::Item::as_table_like_mut);
        match table {
            Some(table) if table.contains_key("dist") && !force => {
                written.push(Written {
                    target: format!("{METADATA_LOCATION}.dist"),
                    outcome: Outcome::Kept,
                });
            }
            Some(table) => {
                let existed = table.contains_key("dist");
                table.insert("dist", toml_edit::value(true));
                let outcome = if existed { Outcome::Replaced } else { Outcome::Added };
                written.push(Written { target: format!("{METADATA_LOCATION}.dist"), outcome });
            }
            None => {
                blocks.push(
                    "# The root package sets publish = false, and dist releases only what it\n\
                     # would publish unless told otherwise.\n\
                     [package.metadata.dist]\ndist = true\n"
                        .to_owned(),
                );
                written.push(Written {
                    target: format!("{METADATA_LOCATION}.dist"),
                    outcome: Outcome::Added,
                });
            }
        }
    }

    if written.iter().any(|w| w.outcome != Outcome::Kept) {
        let mut out = doc.to_string();
        for block in &blocks {
            append_block(&mut out, block);
        }
        ops_core::config::atomic_write(&root.join(MANIFEST), out.as_bytes())
            .context("writing Cargo.toml")?;
    }
    Ok(written)
}

/// The workflow's bytes: the publish-deb wrapper gets the package's
/// description, maintainer and homepage from `Cargo.toml`, each only when
/// it is declared there, or for a service the spec that holds them.
fn render_workflow(workflow: &Workflow, manifest: &Value, service: bool) -> String {
    if !workflow.template.contains(DEB_METADATA_MARKER) {
        return workflow.template.to_owned();
    }
    if service {
        return workflow.template.replacen(DEB_METADATA_MARKER, crate::service::SPEC_INPUT, 1);
    }
    let field = |key: &str| package_field(manifest, key).and_then(Value::as_str);
    let maintainer = package_field(manifest, "authors")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str);
    let homepage = field("homepage").or_else(|| field("repository"));
    let mut lines = String::new();
    for (key, value) in
        [("description", field("description")), ("maintainer", maintainer), ("homepage", homepage)]
    {
        if let Some(value) = value {
            lines.push_str("      ");
            lines.push_str(key);
            lines.push_str(": ");
            lines.push_str(&yaml_quoted(value));
            lines.push('\n');
        }
    }
    workflow.template.replacen(DEB_METADATA_MARKER, &lines, 1)
}

/// A YAML double-quoted scalar. Control characters are dropped so a value
/// read from Cargo.toml cannot start a new line in the workflow.
pub fn yaml_quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len().saturating_add(2));
    out.push('"');
    for c in value.chars().filter(|c| !c.is_control()) {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests;
