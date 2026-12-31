//! The release config of a forge-released Rust repo, checked by static rules
//! that catch what a release would otherwise fail on only after tagging.

use std::path::Path;

use anyhow::Context;
use toml::Value;

use crate::compare::{self, Drift, Rule};

pub mod dist_cli;
use crate::ci::CI_WORKFLOW;
use crate::package::{self, Package, Shipped};
use crate::{
    append_block, edit_ops_toml, ensure_inside, gates, get_path, parse_failure, read_inside,
    read_root_manifest, split_location, template_value, write_file, ConfigFile, Outcome, Written,
    MANIFEST, MISE,
};

const COG: &str = "cog.toml";
const DIST: &str = "dist-workspace.toml";
const CARGO_CONFIG: &str = ".cargo/config.toml";
const PROFILE_LOCATION: &str = "Cargo.toml:profile.dist";
const METADATA_KEY: &str = "package.metadata.dist.dist";
const SCAFFOLD_HINT: &str = "`ops init --rust --release` writes it";
const SCAFFOLD_FLAGS: &str = "--rust --release";
const BUMP_LOCATION: &str = ".ops.toml:bump";
const DIST_MISE_KEY: &str = "github:axodotdev/cargo-dist";
const OPS_TOML: &str = ".ops.toml";
pub const LINT_ALLOW_LOCATION: &str = ".ops.toml:lint_actions.allow";

/// forge's workflows are version-pinned, not SHA-pinned, so `ops lint-actions`
/// rejects the wrappers without this entry.
const FORGE_LINT_ALLOW: &str = "rsvalerio/forge/";

/// The TOML release templates, written whole and compared as baselines.
pub const RELEASE_FILES: [ConfigFile; 1] =
    [ConfigFile { path: DIST, template: include_str!("../templates/dist-workspace.toml") }];

/// What a `cog.toml` is held to. No longer written: a new repo releases with `ops bump`.
const COG_BASELINE: ConfigFile =
    ConfigFile { path: COG, template: include_str!("../templates/cog.toml") };

const INVALID_BUMP: &str = "not a table; write it as [bump]";

const BUMP_BLOCK: &str = "\
# `ops bump` releases this repo, run by forge's bump workflow. Its defaults are the house's:
# `v` tags from `main`, and CHANGELOG.md. `ops lint-commits` reads this table too.
[bump]
";

const RULE_KEYS: [(&str, &[&str]); 4] = [
    (COG, &["pre_bump_hooks"]),
    (COG, &["post_bump_hooks"]),
    (DIST, &["dist", "cargo-dist-version"]),
    // The action pins move with each release; `ops lint-actions` checks them.
    (DIST, &["dist", "github-action-commits"]),
];

/// The steps dist runs before `dist build`; only their presence is checked.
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
    /// An earlier ops's path for it, so the check can hint a rename.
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
    Workflow {
        path: ".github/workflows/publish-deb-dist.yml",
        template: include_str!("../templates/publish-deb-dist.yml"),
        calls: "rsvalerio/forge/.github/workflows/publish-deb-dist.yml",
        formerly: Some(".github/workflows/publish-deb.yml"),
    },
];

const DEB_METADATA_MARKER: &str = "      # ops:package-metadata\n";

/// Whether the repo has release config for `ops release-check` to check.
#[must_use]
pub fn has_release_config(root: &Path) -> bool {
    [COG, DIST].iter().any(|f| root.join(f).symlink_metadata().is_ok())
        // An unreadable or invalid one is for the check to report.
        || !matches!(bump_table(root), Ok(Bump::Missing | Bump::Unknown))
}

/// Whether cocogitto releases the repo: forge's bump runs it wherever there is a `cog.toml`.
#[must_use]
pub fn releases_with_cog(root: &Path) -> bool {
    root.join(COG).symlink_metadata().is_ok()
}

/// `[bump]` in `.ops.toml`, the one file forge's bump looks for it in.
enum Bump {
    Missing,
    /// `.ops.toml` does not parse, which the check of the ops pin reports.
    Unknown,
    /// `bump` is not a table, so no ops accepts the config.
    Invalid,
    Table(Value),
}

fn bump_table(root: &Path) -> anyhow::Result<Bump> {
    let mut ignored = Vec::new();
    Ok(match load(root, OPS_TOML, &mut ignored)? {
        Loaded::Broken => Bump::Unknown,
        loaded => {
            loaded.value().and_then(|ops| ops.get("bump")).map_or(
                Bump::Missing,
                |bump| match bump {
                    Value::Table(_) => Bump::Table(bump.clone()),
                    _ => Bump::Invalid,
                },
            )
        }
    })
}

/// Whether a waiver key names a release location.
pub fn is_release_location(key: &str) -> bool {
    if crate::service::is_service_location(key) {
        return false;
    }
    if crate::waiver_covers(BUMP_LOCATION, key) {
        return true;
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
    let manifest = file == MANIFEST || file.ends_with("/Cargo.toml");
    manifest
        && rest.is_some_and(|rest| {
            let segments = compare::key_segments(rest);
            (file == MANIFEST && segments.starts_with(&["profile", "dist"]))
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
    let Some(text) = read_inside(root, rel)? else {
        return Ok(Loaded::Missing);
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
    let text = read_root_manifest(root)?;
    let value =
        toml::from_str::<toml::Table>(&text).with_context(|| format!("parsing {MANIFEST}"))?;
    Ok((text, Value::Table(value)))
}

/// Collect the release drift at `root`, with the template comparison if `templates`.
///
/// # Errors
///
/// If `Cargo.toml` does not parse, or a release file cannot be read.
pub fn collect(root: &Path, templates: bool) -> anyhow::Result<Vec<Drift>> {
    let mut out = Vec::new();
    let (_, manifest) = read_manifest(root)?;
    let cog = load(root, COG, &mut out)?;
    let dist = load(root, DIST, &mut out)?;
    if templates {
        if cog.exists() {
            compare_baseline(&COG_BASELINE, &cog, &mut out)?;
        }
        for file in &RELEASE_FILES {
            compare_baseline(file, &dist, &mut out)?;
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
    if !cog.exists() {
        match bump_table(root)? {
            Bump::Table(bump) => check_bump_hooks(&bump, &mut out),
            Bump::Invalid => out.push(Drift::new(BUMP_LOCATION, INVALID_BUMP)),
            Bump::Missing if templates || bumped_by_forge(root)? => out.push(Drift::new(
                BUMP_LOCATION,
                format!("missing, so forge's bump does not release this repo; {SCAFFOLD_HINT}"),
            )),
            Bump::Missing | Bump::Unknown => {}
        }
    }
    if templates || dist.exists() {
        check_dist_profile(&manifest, &mut out)?;
        check_dist_metadata(root, &mut out)?;
    }
    if let Some(dist) = dist.value() {
        check_dist_pin(root, dist, &mut out)?;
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

fn sets_version(hook: &str) -> bool {
    let tokens: Vec<&str> = hook.split_whitespace().collect();
    tokens.windows(2).any(|w| w == ["cargo", "set-version"])
}

fn bumped_by_forge(root: &Path) -> anyhow::Result<bool> {
    let [bump, _] = &WORKFLOWS;
    Ok(read_inside(root, bump.path)?.is_some_and(|text| calls_workflow(&text, bump.calls)))
}

/// The hook cocogitto needs, carried over to a bump that has set the version already.
fn check_bump_hooks(bump: &Value, out: &mut Vec<Drift>) {
    for hook in hooks(bump, "pre_hooks").filter(|hook| sets_version(hook)) {
        out.push(Drift::new(
            format!("{BUMP_LOCATION}.pre_hooks"),
            format!(
                "`{hook}` fails on the bump runner, which installs no cargo-edit; `ops bump` \
                 sets the version itself, so remove the hook"
            ),
        ));
    }
}

/// The template's hook: without it the tag is cut from an unbumped manifest.
fn check_set_version_hook(cog: &Value, out: &mut Vec<Drift>) {
    if !hooks(cog, "pre_bump_hooks").any(sets_version) {
        out.push(Drift::new(
            format!("{COG}:pre_bump_hooks"),
            "no hook runs `cargo set-version {{version}}`, so the release builds the version \
             Cargo.toml already had; add it",
        ));
    }
}

/// An empty `RUSTC_WRAPPER=` overrides `build.rustc-wrapper`; unsetting it does not.
fn clears_wrapper(hook: &str) -> bool {
    hook.split_whitespace()
        .any(|t| matches!(t, "RUSTC_WRAPPER=" | "RUSTC_WRAPPER=\"\"" | "RUSTC_WRAPPER=''"))
}

/// The bump runner installs only what the bump needs, so a pre-bump cargo
/// hook inheriting a rustc wrapper fails there after CI has passed.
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

/// dist's release runners install no rustc wrapper and do not load mise, so
/// a wrapper in `.cargo/config.toml` fails `dist plan` and `dist build`.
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

/// `allow-dirty = ["ci"]` disables the release.yml comparison the check relies on.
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

/// forge's bump pushes cog's commit and tag itself, so they land Verified.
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
    // Only `inherits` is baseline: a repo may trade the template's `lto` away.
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

pub fn get_value<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(value, |v, key| v.get(key))
}

/// A package dist skips, so the release ships nothing.
fn check_dist_metadata(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    match package::shipped(root)? {
        Shipped::One(package) if package.needs_opt_in() => out.push(Drift::new(
            format!("{}:{METADATA_KEY}", package.path),
            format!(
                "dist skips the package (publish = false, or dist = false) and finds nothing to \
                 release; set dist = true in [package.metadata.dist] ({SCAFFOLD_HINT})"
            ),
        )),
        Shipped::Unclear { members, released: false } => out.push(Drift::new(
            format!("{MANIFEST}:{METADATA_KEY}"),
            format!(
                "dist skips every package with a binary (publish = false, or dist = false) and \
                 finds nothing to release; set dist = true in [package.metadata.dist] of the one \
                 to ship: {}",
                members.join(", ")
            ),
        )),
        Shipped::One(_) | Shipped::Nothing | Shipped::Unresolved(_) | Shipped::Unclear { .. } => {}
    }
    Ok(())
}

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

/// release.yml installs `cargo-dist-version` while a local `dist plan` runs
/// mise's pin, so a mismatch passes locally and fails in the release.
fn check_dist_pin(root: &Path, dist: &Value, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let Some(want) = get_value(dist, &["dist", "cargo-dist-version"]).and_then(Value::as_str)
    else {
        return Ok(());
    };
    let Some(text) = read_inside(root, MISE)? else {
        return Ok(());
    };
    let Ok(mise) = toml::from_str::<toml::Table>(&text).map(Value::Table) else {
        return Ok(());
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
        return Ok(());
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
    Ok(())
}

/// Whether an uncommented `uses:` line calls `calls` at some ref.
pub fn calls_workflow(text: &str, calls: &str) -> bool {
    let call = format!("{calls}@");
    text.lines().any(|line| {
        let line = line.trim_start();
        !line.starts_with('#') && line.contains("uses:") && line.contains(&call)
    })
}

/// The hint for a missing wrapper: a rename if an earlier ops's copy is at its old path.
fn missing_workflow(root: &Path, workflow: &Workflow, flags: &str) -> anyhow::Result<String> {
    let old = match workflow.formerly {
        Some(old) => read_inside(root, old)?
            .is_some_and(|text| calls_workflow(&text, workflow.calls))
            .then_some(old),
        None => None,
    };
    Ok(old.map_or_else(
        || format!("missing; `ops init {flags}` writes it"),
        |old| {
            format!(
                "missing: forge's release.yml calls the wrapper at this path, and it is still \
                 at {old}; rename it, and its name in {DIST} publish-jobs and release.yml"
            )
        },
    ))
}

/// `flags` are the `ops init` flags that write `workflow`, for the hint.
pub fn check_workflow(
    root: &Path,
    workflow: &Workflow,
    flags: &str,
    out: &mut Vec<Drift>,
) -> anyhow::Result<()> {
    let Some(text) = read_inside(root, workflow.path)? else {
        out.push(Drift::new(workflow.path, missing_workflow(root, workflow, flags)?));
        return Ok(());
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

/// Write the release config into `root`, keeping existing files unless `force`.
///
/// # Errors
///
/// If a manifest does not parse, a directory on the way is a symlink, or a write fails.
pub fn scaffold_release(
    root: &Path,
    force: bool,
    apt: Option<&AptRepository>,
) -> anyhow::Result<Vec<Written>> {
    scaffold_release_for(root, force, gates::Scope::Release, apt)
}

/// [`scaffold_release`], shaped for what `scope` ships.
pub fn scaffold_release_for(
    root: &Path,
    force: bool,
    scope: gates::Scope,
    apt: Option<&AptRepository>,
) -> anyhow::Result<Vec<Written>> {
    let (text, _) = read_manifest(root)?;
    let shipped = package::shipped(root)?;
    let package = shipped.package();
    if let Some(package) = package {
        let canonical_root =
            root.canonicalize().with_context(|| format!("resolving {}", root.display()))?;
        ensure_inside(root, &canonical_root, &package.path)?;
    }
    // Planned first, so a `.ops.toml` the merge cannot handle writes nothing.
    let lint_allow = plan_lint_allow(root, &WORKFLOWS.map(|w| w.calls))?;
    plan_release(root, force, scope)?;
    let service = scope != gates::Scope::Release;
    let mut written = Vec::new();
    for file in &RELEASE_FILES {
        let outcome = write_file(root, file.path, file.template, force)?;
        written.push(Written { target: file.path.to_owned(), outcome });
    }
    written.extend(scaffold_dist_pin(root)?);
    if scope == gates::Scope::Container {
        written.push(crate::service::scaffold_publish_job(root)?);
    }
    for workflow in &WORKFLOWS {
        let outcome = write_file(
            root,
            workflow.path,
            &render_workflow(workflow, package, service, apt),
            force,
        )?;
        written.push(Written { target: workflow.path.to_owned(), outcome });
    }
    let outcome = write_file(root, BUILD_SETUP.path, BUILD_SETUP.template, force)?;
    written.push(Written { target: BUILD_SETUP.path.to_owned(), outcome });
    written.push(scaffold_profile(root, &text, force)?);
    if let Some(package) = package.filter(|p| p.needs_opt_in()) {
        written.push(scaffold_dist_metadata(root, &package.path, force)?);
    }
    if let Some((doc, outcome)) = lint_allow {
        ops_core::config::write_ops_toml(&root.join(OPS_TOML), &doc)?;
        written.push(Written { target: LINT_ALLOW_LOCATION.to_owned(), outcome });
    }
    written.extend(gates::scaffold(root, force, scope)?);
    written.push(scaffold_bump(root)?);
    Ok(written)
}

/// What stops the release scaffold, checked before it or the foundation's writes a file.
///
/// # Errors
///
/// If a manifest cannot be read, or `.ops.toml` cannot take the scaffold's entries.
pub fn plan_release(root: &Path, force: bool, scope: gates::Scope) -> anyhow::Result<()> {
    package::shipped(root)?;
    let bump = bump_table(root)?;
    if matches!(bump, Bump::Invalid) {
        anyhow::bail!("{BUMP_LOCATION}: {INVALID_BUMP}");
    }
    // The edits of the foundation and the release, in the order they are written.
    let mut text = edit_ops_toml(root)?.to_string();
    for calls in [&[CI_WORKFLOW.calls][..], &WORKFLOWS.map(|w| w.calls)] {
        let mut doc: toml_edit::DocumentMut = text.parse()?;
        if allow_calls(&mut doc, calls)? {
            text = doc.to_string();
        }
    }
    text = gates::plan(&text, force, scope)?;
    if matches!(bump, Bump::Missing) {
        append_block(&mut text, BUMP_BLOCK);
    }
    ensure_fits(&text)
}

/// Refuse to write an `.ops.toml` that ops would then refuse to read.
fn ensure_fits(text: &str) -> anyhow::Result<()> {
    let cap = ops_core::config::ops_toml_max_bytes();
    anyhow::ensure!(
        u64::try_from(text.len())? <= cap,
        "the scaffold would grow {OPS_TOML} past the {cap} bytes ops reads; move some of it to \
         .ops.d/"
    );
    Ok(())
}

/// What stops the release scaffold, checked before the foundation's writes a file.
///
/// # Errors
///
/// If a manifest cannot be read, or `.ops.toml` cannot take the scaffold's entries.
pub fn plan_release_scaffold(root: &Path, force: bool) -> anyhow::Result<()> {
    plan_release(root, force, gates::Scope::Release)
}

/// Add `[bump]` to `.ops.toml`. Beside a `cog.toml` it changes no release yet.
fn scaffold_bump(root: &Path) -> anyhow::Result<Written> {
    let target = BUMP_LOCATION.to_owned();
    if !matches!(bump_table(root)?, Bump::Missing) {
        return Ok(Written { target, outcome: Outcome::Kept });
    }
    let path = root.join(OPS_TOML);
    let mut text = edit_ops_toml(root)?.to_string();
    append_block(&mut text, BUMP_BLOCK);
    ops_core::config::atomic_write(&path, text.as_bytes()).context("writing .ops.toml")?;
    Ok(Written { target, outcome: Outcome::Added })
}

/// Pin cargo-dist in `mise.toml` at `cargo-dist-version`, keeping an existing pin.
fn scaffold_dist_pin(root: &Path) -> anyhow::Result<Option<Written>> {
    let Some(dist) = read_inside(root, DIST)? else {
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
    let Some(text) = read_inside(root, MISE)? else {
        return Ok(None);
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
/// or `None` when an entry already exempts every workflow in `calls`.
pub fn plan_lint_allow(
    root: &Path,
    calls: &[&str],
) -> anyhow::Result<Option<(toml_edit::DocumentMut, Outcome)>> {
    let path = root.join(OPS_TOML);
    let existed = path.symlink_metadata().is_ok();
    let mut doc = edit_ops_toml(root)?;
    if !allow_calls(&mut doc, calls)? {
        return Ok(None);
    }
    ensure_fits(&doc.to_string())?;
    Ok(Some((doc, if existed { Outcome::Added } else { Outcome::Created })))
}

/// Add [`FORGE_LINT_ALLOW`] to `doc` unless its entries cover `calls`; whether it was added.
fn allow_calls(doc: &mut toml_edit::DocumentMut, calls: &[&str]) -> anyhow::Result<bool> {
    let table = ops_core::config::ensure_table(doc, "lint_actions")?;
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
    if !covered {
        allow.push(FORGE_LINT_ALLOW);
    }
    Ok(!covered)
}

/// Append `[profile.dist]` to the root manifest; under `force`, replace it.
fn scaffold_profile(root: &Path, text: &str, force: bool) -> anyhow::Result<Written> {
    let target = PROFILE_LOCATION.to_owned();
    let mut doc: toml_edit::DocumentMut = text.parse().context("parsing Cargo.toml")?;
    let exists = get_path(doc.as_item(), &["profile", "dist"]).is_some();
    if exists && !force {
        return Ok(Written { target, outcome: Outcome::Kept });
    }
    if let Some(p) = doc.get_mut("profile").and_then(toml_edit::Item::as_table_like_mut) {
        p.remove("dist");
    }
    let mut out = doc.to_string();
    append_block(&mut out, PROFILE_TEMPLATE);
    ops_core::config::atomic_write(&root.join(MANIFEST), out.as_bytes())
        .context("writing Cargo.toml")?;
    Ok(Written { target, outcome: if exists { Outcome::Replaced } else { Outcome::Added } })
}

/// Set `[package.metadata.dist] dist = true` in the manifest at `rel`.
fn scaffold_dist_metadata(root: &Path, rel: &str, force: bool) -> anyhow::Result<Written> {
    let target = format!("{rel}:{METADATA_KEY}");
    let path = root.join(rel);
    let text = read_inside(root, rel)?.with_context(|| format!("no {rel}"))?;
    let mut doc: toml_edit::DocumentMut = text.parse().with_context(|| format!("parsing {rel}"))?;
    // A header cannot extend an inline table.
    if let Some(metadata) = doc
        .get_mut("package")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|p| p.get_mut("metadata"))
        .and_then(toml_edit::Item::as_inline_table_mut)
    {
        if !metadata.contains_key("dist") {
            metadata.insert("dist", toml_edit::InlineTable::new().into());
        }
    }
    // `TableLike::get_mut`: `Item::get_mut` inserts an empty inline table that
    // the appended `[package.metadata.dist]` header would collide with.
    let table = doc
        .get_mut("package")
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|p| p.get_mut("metadata"))
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|m| m.get_mut("dist"))
        .and_then(toml_edit::Item::as_table_like_mut);
    let (out, outcome) = match table {
        Some(table) if table.contains_key("dist") && !force => {
            return Ok(Written { target, outcome: Outcome::Kept });
        }
        Some(table) => {
            let existed = table.contains_key("dist");
            table.insert("dist", toml_edit::value(true));
            let outcome = if existed { Outcome::Replaced } else { Outcome::Added };
            (doc.to_string(), outcome)
        }
        None => {
            let mut out = text;
            append_block(
                &mut out,
                "# The package sets publish = false, and dist releases only what it\n\
                 # would publish unless told otherwise.\n\
                 [package.metadata.dist]\ndist = true\n",
            );
            (out, Outcome::Added)
        }
    };
    ops_core::config::atomic_write(&path, out.as_bytes())
        .with_context(|| format!("writing {rel}"))?;
    Ok(Written { target, outcome })
}

/// The workflow's bytes, publish-deb filled with the package's metadata.
fn render_workflow(
    workflow: &Workflow,
    package: Option<&Package>,
    service: bool,
    apt: Option<&AptRepository>,
) -> String {
    let mut lines = if service {
        crate::service::SPEC_INPUT.to_owned()
    } else {
        package.map_or_else(String::new, deb_metadata)
    };
    if let Some(apt) = apt {
        lines.push_str(&apt.inputs());
    }
    workflow.template.replacen(DEB_METADATA_MARKER, &lines, 1)
}

fn deb_metadata(package: &Package) -> String {
    let homepage = package.str_field("homepage").or_else(|| package.str_field("repository"));
    [
        ("description", package.str_field("description")),
        ("maintainer", package.first_author()),
        ("homepage", homepage),
    ]
    .into_iter()
    .filter_map(|(key, value)| Some(format!("      {key}: {}\n", yaml_quoted(value?))))
    .collect()
}

/// The GitHub repository whose apt pool a release publishes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AptRepository {
    owner: String,
    name: String,
}

impl AptRepository {
    fn inputs(&self) -> String {
        let Self { owner, name } = self;
        format!(
            "      apt-repository: {}\n      owner: {}\n",
            yaml_quoted(&format!("{owner}/{name}")),
            yaml_quoted(owner)
        )
    }
}

impl std::str::FromStr for AptRepository {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let valid = |part: &str| {
            !matches!(part, "" | "." | "..")
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        };
        match text.split_once('/') {
            Some((owner, name)) if valid(owner) && valid(name) => {
                Ok(Self { owner: owner.to_owned(), name: name.to_owned() })
            }
            _ => Err("expected <owner>/<name>, such as rsvalerio/apt".to_owned()),
        }
    }
}

/// A YAML double-quoted scalar, control characters dropped so a Cargo.toml
/// value cannot start a new workflow line.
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
