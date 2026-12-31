//! The Rust foundation: shared config every Rust repo starts from, written by
//! [`scaffold`] and checked for semantic drift by [`check`].

#![forbid(unsafe_code)]

mod ci;
mod compare;
mod gates;
mod gitignore;
mod package;
mod release;
mod service;

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::Context;
use indexmap::IndexMap;
use ops_core::config::{atomic_write, fields_used, mise_ops_pin, OpsVersion};
use toml::Value;

pub use ci::{scaffold_commits, CI_WORKFLOW};
pub use compare::{Drift, Rule};
pub use gates::GATES_TEMPLATE;
pub use gitignore::GITIGNORE_TEMPLATE;
pub use release::dist_cli::{self, Generated, RELEASE_YML};
pub use release::{
    has_release_config, plan_release_scaffold, releases_with_cog, scaffold_release, AptRepository,
    Workflow, BUILD_SETUP, PROFILE_TEMPLATE, RELEASE_FILES, WORKFLOWS,
};
pub use service::{plan_service, scaffold_service, ServiceOptions, DEFAULT_PORT, GHCR_WORKFLOW};

/// A foundation config file written verbatim at a fixed repo-relative path.
#[derive(Debug, Clone, Copy)]
pub struct ConfigFile {
    /// Where the file lives, relative to the repo root.
    pub path: &'static str,
    /// The embedded baseline: the bytes [`scaffold`] writes and [`check`] compares.
    pub template: &'static str,
}

/// The whole-file templates, in the order they are written and checked.
pub const FILES: [ConfigFile; 5] = [
    ConfigFile { path: "clippy.toml", template: include_str!("../templates/clippy.toml") },
    ConfigFile { path: "deny.toml", template: include_str!("../templates/deny.toml") },
    ConfigFile { path: "rustfmt.toml", template: include_str!("../templates/rustfmt.toml") },
    ConfigFile {
        path: ".config/nextest.toml",
        template: include_str!("../templates/nextest.toml"),
    },
    ConfigFile { path: "mise.toml", template: include_str!("../templates/mise.toml") },
];

/// The lint policy, written with `[lints.*]` headers. [`scaffold`] rewrites
/// them to `[workspace.lints.*]` for a workspace root.
pub const LINTS_TEMPLATE: &str = include_str!("../templates/lints.toml");

const MANIFEST: &str = "Cargo.toml";
const MISE: &str = "mise.toml";

const OPS_VERSION: &str = env!("CARGO_PKG_VERSION");

/// What [`scaffold`] did with one target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The file did not exist and was written.
    Created,
    /// `--force` replaced what was there.
    Replaced,
    /// Already present and left alone (no `--force`).
    Kept,
    /// The lint policy or a member's opt-in was added to a manifest.
    Added,
}

/// One line of the scaffold report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The repo-relative file, plus `:<table>` when a manifest table was edited.
    pub target: String,
    /// What [`scaffold`] did with `target`.
    pub outcome: Outcome,
}

/// The result of [`check`].
#[derive(Debug, Default)]
pub struct Report {
    /// Unwaived drift: the check fails when this is non-empty.
    pub drift: Vec<Drift>,
    /// Drift covered by a waiver, with the waiver's reason.
    pub waived: Vec<(Drift, String)>,
    /// Waivers that matched nothing: stale, and hiding nothing today.
    pub unused_waivers: Vec<String>,
}

/// Where the lint policy lives in the root manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// `[workspace.lints]`, with every member opting in.
    Workspace,
    /// A single package: `[lints]` directly.
    Package,
}

impl Shape {
    const fn lints_path(self) -> &'static [&'static str] {
        match self {
            Self::Workspace => &["workspace", "lints"],
            Self::Package => &["lints"],
        }
    }

    const fn lints_location(self) -> &'static str {
        match self {
            Self::Workspace => "Cargo.toml:workspace.lints",
            Self::Package => "Cargo.toml:lints",
        }
    }
}

struct Root {
    text: String,
    shape: Shape,
    rust_version: Option<String>,
    /// Members relative to the root, the root included once when it is a package.
    members: Vec<String>,
}

impl Root {
    fn load(root: &Path) -> anyhow::Result<Self> {
        let text = read_root_manifest(root)?;
        let value: toml::Table =
            toml::from_str(&text).with_context(|| format!("parsing {MANIFEST}"))?;
        let shape = if value.contains_key("workspace") { Shape::Workspace } else { Shape::Package };
        let rust_version = value
            .get("workspace")
            .and_then(|w| w.get("package")?.get("rust-version"))
            .or_else(|| value.get("package")?.get("rust-version"))
            .and_then(Value::as_str)
            .filter(|v| is_plain_version(v))
            .map(str::to_owned);
        let members = if shape == Shape::Workspace {
            workspace_members(root, &text, value.contains_key("package"))?
        } else {
            Vec::new()
        };
        Ok(Self { text, shape, rust_version, members })
    }
}

/// Resolve members with the about providers' glob expander, dropping escapees.
fn workspace_members(
    root: &Path,
    text: &str,
    root_is_package: bool,
) -> anyhow::Result<Vec<String>> {
    let manifest = ops_cargo_toml::CargoToml::parse(text)
        .with_context(|| format!("resolving workspace members in {MANIFEST}"))?;
    let mut members: Vec<String> = ops_about_rust::resolved_workspace_members(&manifest, root)
        .into_iter()
        .filter(|m| ops_about_rust::member_path_is_workspace_safe_or_warn(m, "rust-foundation"))
        .collect();
    if root_is_package && !members.iter().any(|m| m == ops_about_rust::ROOT_MEMBER) {
        members.insert(0, ops_about_rust::ROOT_MEMBER.to_owned());
    }
    Ok(members)
}

/// Digits and dots only, so `rust-version` cannot inject TOML into `clippy.toml`.
fn is_plain_version(v: &str) -> bool {
    !v.is_empty()
        && v.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

fn render(file: &ConfigFile, rust_version: Option<&str>) -> String {
    if file.path == MISE {
        return pin_running_ops(file.template);
    }
    let mut out = file.template.to_owned();
    if file.path == "clippy.toml" {
        if let Some(version) = rust_version {
            out.push_str(
                "\n# Keep equal to `rust-version` in the root Cargo.toml so\n\
                 # `clippy::incompatible_msrv` fails on any standard-library call newer than\n\
                 # the declared floor. This key is the repo's own, not part of the baseline.\n\
                 msrv = \"",
            );
            out.push_str(version);
            out.push_str("\"\n");
        }
    }
    out
}

/// `template` with its ops floor raised to [`OPS_VERSION`], never older than its gates.
fn pin_running_ops(template: &str) -> String {
    let floor = template_value(template)
        .ok()
        .and_then(|t| t.get("tools")?.get("ops")?.as_str().map(str::to_owned));
    floor.map_or_else(
        || template.to_owned(),
        |floor| {
            template.replacen(&format!("ops = \"{floor}\""), &format!("ops = \"{OPS_VERSION}\""), 1)
        },
    )
}

fn render_lints(shape: Shape) -> String {
    match shape {
        Shape::Package => LINTS_TEMPLATE.to_owned(),
        Shape::Workspace => LINTS_TEMPLATE.replace("\n[lints.", "\n[workspace.lints."),
    }
}

/// Write the foundation into `root`, keeping existing files unless `force`.
///
/// # Errors
///
/// If a manifest does not parse, a target dir is a symlink or escapes `root`, or a write fails.
pub fn scaffold(root: &Path, force: bool) -> anyhow::Result<Vec<Written>> {
    let manifest = Root::load(root)?;
    let canonical_root =
        root.canonicalize().with_context(|| format!("resolving {}", root.display()))?;
    for member in &manifest.members {
        ensure_inside(root, &canonical_root, &member_manifest(member))?;
    }
    // Before any write, so a config that cannot take the scaffold fails with nothing changed.
    read_inside(root, gitignore::GITIGNORE)?;
    let mut lint_allow = ci::plan_lint_allow(root)?;
    let locked = if force { gates::repair_locked(root)? } else { None };
    if locked.is_some() {
        // The plan holds the text of `.ops.toml` from before the repair.
        lint_allow = ci::plan_lint_allow(root)?;
    }
    let mut written = Vec::new();
    for file in &FILES {
        let outcome =
            write_file(root, file.path, &render(file, manifest.rust_version.as_deref()), force)?;
        written.push(Written { target: file.path.to_owned(), outcome });
    }
    written.push(scaffold_lints(root, &manifest, force)?);
    for member in &manifest.members {
        if let Some(w) = scaffold_member_opt_in(root, member)? {
            written.push(w);
        }
    }
    written.extend(ci::scaffold(root, force, lint_allow)?);
    written.extend(locked);
    written.push(gitignore::scaffold(root)?);
    Ok(written)
}

fn write_file(root: &Path, rel: &str, content: &str, force: bool) -> anyhow::Result<Outcome> {
    let path = root.join(rel);
    if let Some(parent) = Path::new(rel).parent() {
        let mut dir = root.to_path_buf();
        for component in parent.components() {
            dir.push(component);
            ensure_real_dir(&dir)?;
        }
    }
    if force {
        let existed = path.symlink_metadata().is_ok();
        atomic_write(&path, content.as_bytes()).with_context(|| format!("writing {rel}"))?;
        return Ok(if existed { Outcome::Replaced } else { Outcome::Created });
    }
    // `create_new` fails on anything at the path, a dangling symlink included.
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut f) => {
            f.write_all(content.as_bytes()).with_context(|| format!("writing {rel}"))?;
            f.sync_all().with_context(|| format!("syncing {rel}"))?;
            Ok(Outcome::Created)
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(Outcome::Kept),
        Err(e) => Err(e).with_context(|| format!("creating {rel}")),
    }
}

/// Create `dir`, refusing a symlink that could steer writes out of the repo.
fn ensure_real_dir(dir: &Path) -> anyhow::Result<()> {
    match dir.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => {
            anyhow::bail!("{} is a symlink; refusing to write through it", dir.display())
        }
        Ok(_) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            std::fs::create_dir(dir).with_context(|| format!("creating {}", dir.display()))
        }
        Err(e) => Err(e).with_context(|| format!("inspecting {}", dir.display())),
    }
}

/// Read `rel`, or `None` when it does not exist.
///
/// # Errors
///
/// If it resolves outside the repo or cannot be read.
fn read_inside(root: &Path, rel: &str) -> anyhow::Result<Option<String>> {
    let canonical_root =
        root.canonicalize().with_context(|| format!("resolving {}", root.display()))?;
    let Some(resolved) = ensure_inside(root, &canonical_root, rel)? else {
        return Ok(None);
    };
    // ops's own config has its own cap, the one every other command applies.
    if rel == ".ops.toml" || rel.starts_with(".ops.d/") {
        return ops_core::config::read_capped_toml_file(&resolved);
    }
    // Refuses a FIFO or device, which would block, and an oversized file.
    ops_core::text::read_capped_to_string(&resolved)
        .map(Some)
        .with_context(|| format!("reading {rel}"))
}

/// The root `Cargo.toml`, which every command here needs.
fn read_root_manifest(root: &Path) -> anyhow::Result<String> {
    read_inside(root, MANIFEST)?.with_context(|| {
        format!("no {MANIFEST} in {} (run from the root of a Rust project)", root.display())
    })
}

/// `.ops.toml` for editing, empty when there is none.
fn edit_ops_toml(root: &Path) -> anyhow::Result<toml_edit::DocumentMut> {
    let canonical_root =
        root.canonicalize().with_context(|| format!("resolving {}", root.display()))?;
    ensure_inside(root, &canonical_root, ".ops.toml")?;
    ops_core::config::read_ops_toml(&root.join(".ops.toml"))
}

/// Where `rel` resolves to, or `None` when it does not exist. Refuses a path resolving outside
/// `canonical_root`, as through a symlinked member.
fn ensure_inside(root: &Path, canonical_root: &Path, rel: &str) -> anyhow::Result<Option<PathBuf>> {
    match root.join(rel).canonicalize() {
        Ok(resolved) if resolved.starts_with(canonical_root) => Ok(Some(resolved)),
        Ok(resolved) => anyhow::bail!(
            "{rel} resolves to {}, outside the repo; refusing to follow it",
            resolved.display()
        ),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("resolving {rel}")),
    }
}

fn scaffold_lints(root: &Path, manifest: &Root, force: bool) -> anyhow::Result<Written> {
    let target = manifest.shape.lints_location().to_owned();
    let mut doc: toml_edit::DocumentMut = manifest.text.parse().context("parsing Cargo.toml")?;
    let present = get_path(doc.as_item(), manifest.shape.lints_path()).is_some();
    if present && !force {
        return Ok(Written { target, outcome: Outcome::Kept });
    }
    if present {
        remove_path(&mut doc, manifest.shape.lints_path());
    }
    let mut text = doc.to_string();
    append_block(&mut text, &render_lints(manifest.shape));
    atomic_write(&root.join(MANIFEST), text.as_bytes()).context("writing Cargo.toml")?;
    Ok(Written { target, outcome: if present { Outcome::Replaced } else { Outcome::Added } })
}

/// Opt in a member with no `[lints]`; one with its own is left for the check.
fn scaffold_member_opt_in(root: &Path, member: &str) -> anyhow::Result<Option<Written>> {
    let rel = member_manifest(member);
    let path = root.join(&rel);
    let Some(text) = read_inside(root, &rel)? else {
        return Ok(None);
    };
    let doc: toml_edit::DocumentMut = text.parse().with_context(|| format!("parsing {rel}"))?;
    if doc.contains_key("lints") {
        return Ok(None);
    }
    let mut text = text;
    append_block(&mut text, "[lints]\nworkspace = true\n");
    atomic_write(&path, text.as_bytes()).with_context(|| format!("writing {rel}"))?;
    Ok(Some(Written { target: format!("{rel}:lints"), outcome: Outcome::Added }))
}

fn member_manifest(member: &str) -> String {
    if member == "." {
        MANIFEST.to_owned()
    } else {
        format!("{}/{MANIFEST}", member.trim_end_matches('/'))
    }
}

fn append_block(text: &mut String, block: &str) {
    let trimmed = text.trim_end_matches('\n').len();
    text.truncate(trimmed);
    if !text.is_empty() {
        text.push_str("\n\n");
    }
    text.push_str(block);
}

fn get_path<'a>(item: &'a toml_edit::Item, path: &[&str]) -> Option<&'a toml_edit::Item> {
    path.iter().try_fold(item, |item, key| item.get(key))
}

fn remove_path(doc: &mut toml_edit::DocumentMut, path: &[&str]) {
    match path {
        [key] => {
            doc.remove(key);
        }
        [parent, key] => {
            if let Some(table) = doc.get_mut(parent).and_then(toml_edit::Item::as_table_like_mut) {
                table.remove(key);
            }
        }
        _ => {}
    }
}

/// Compare the project at `root` with the embedded templates. `waivers` maps
/// a drift location, or a file or table prefix of one, to its reason.
///
/// # Errors
///
/// If `Cargo.toml` does not parse, members cannot be resolved, or a file cannot be read.
pub fn check(
    root: &Path,
    waivers: &IndexMap<String, String>,
    workspaces: &[String],
) -> anyhow::Result<Report> {
    let drift = gate_drift(root, workspaces)?;
    Ok(apply_waivers(drift, waivers, |key| {
        !release::is_release_location(key)
            && !service::is_service_location(key)
            && !gates::is_release_location(key)
    }))
}

/// [`check`] plus the release config, release.yml via `<dist> plan` when `dist` is set.
///
/// # Errors
///
/// As [`check`], and if a release file exists but cannot be read.
pub fn check_with_release(
    root: &Path,
    waivers: &IndexMap<String, String>,
    workspaces: &[String],
    dist: Option<&str>,
) -> anyhow::Result<Report> {
    let mut drift = gate_drift(root, workspaces)?;
    drift.extend(release::collect(root, true)?);
    if !releases_with_cog(root) {
        check_release_pin(root, &mut drift)?;
    }
    gates::check(root, gates::Scope::Release, &mut drift)?;
    drift.extend(dist.and_then(|program| release::dist_cli::plan_drift(root, program)));
    Ok(apply_waivers(drift, waivers, |key| !service::is_service_location(key)))
}

/// [`check_with_release`] plus the service config, and the image's files if `container`.
///
/// # Errors
///
/// As [`check_with_release`], and if a service file cannot be read.
pub fn check_with_service(
    root: &Path,
    waivers: &IndexMap<String, String>,
    workspaces: &[String],
    dist: Option<&str>,
    container: bool,
) -> anyhow::Result<Report> {
    let scope = if container { gates::Scope::Container } else { gates::Scope::Service };
    let mut drift = gate_drift(root, workspaces)?;
    drift.extend(release::collect(root, true)?);
    drift.extend(dist.and_then(|program| release::dist_cli::plan_drift(root, program)));
    drift.extend(service::collect(root, container)?);
    check_release_pin(root, &mut drift)?;
    gates::check(root, scope, &mut drift)?;
    Ok(apply_waivers(drift, waivers, |key| container || !service::is_container_location(key)))
}

/// The static release rules alone, for `ops release-check`.
///
/// # Errors
///
/// If `Cargo.toml` does not parse, or a release file exists but cannot be read.
pub fn check_release(root: &Path, waivers: &IndexMap<String, String>) -> anyhow::Result<Report> {
    let drift = release::collect(root, false)?;
    let mut report = apply_waivers(drift, waivers, release::is_release_location);
    if !report.unused_waivers.is_empty() {
        let with_templates =
            apply_waivers(release::collect(root, true)?, waivers, release::is_release_location);
        report.unused_waivers.retain(|key| with_templates.unused_waivers.contains(key));
    }
    Ok(report)
}

fn gate_drift(root: &Path, workspaces: &[String]) -> anyhow::Result<Vec<Drift>> {
    let manifest = Root::load(root)?;
    let mut drift = Vec::new();
    for file in &FILES {
        check_file(root, file, &mut drift)?;
    }
    ci::check(root, &mut drift)?;
    gates::check_locked(root, &mut drift)?;
    check_lints(&manifest, &mut drift)?;
    for member in &manifest.members {
        check_member_opt_in(root, member, &mut drift)?;
    }
    check_workspaces(root, workspaces, &mut drift);
    check_config_against_pin(root, &mut drift);
    Ok(drift)
}

/// Report config fields the `ops` pin CI runs would reject, including a mise
/// location only the pin lookup reads failing to parse.
fn check_config_against_pin(root: &Path, out: &mut Vec<Drift>) {
    let pin = match mise_ops_pin(root) {
        Ok(Some(pin)) => pin,
        Ok(None) => return,
        Err(e) => {
            // An unversioned pin in `mise.toml` is already the floor check's drift.
            if !out.iter().any(|d| d.location == format!("{MISE}:tools.ops")) {
                out.push(Drift::new(MISE, format!("{e:#}")));
            }
            return;
        }
    };
    match fields_used(root) {
        Ok(fields) => {
            out.extend(fields.iter().filter(|used| used.since > pin.version).map(|used| {
                Drift::new(
                    format!("{}:{}", used.file, used.field),
                    format!("needs ops {}, but {} pins {}", used.since, pin.file, pin.version),
                )
            }));
        }
        Err(e) => out.push(Drift::new(".ops.toml", format!("{e:#}"))),
    }
}

/// One location per directory, so a waiver can leave out one nested workspace.
const WORKSPACES_LOCATION: &str = ".ops.toml:cargo.workspaces";

/// Compare `[cargo] workspaces` with the nested workspaces: the built-ins skip an
/// unlisted one, and a listed non-workspace directory would only rerun the root.
fn check_workspaces(root: &Path, configured: &[String], out: &mut Vec<Drift>) {
    let found = ops_cargo_toml::nested_workspaces(root);
    let listed: Vec<&str> = configured
        .iter()
        .map(|d| ops_cargo_toml::normalize_dir(d))
        .filter(|d| !d.is_empty() && *d != ".")
        .collect();
    for nested in &found {
        if !listed.contains(&nested.dir.as_str()) {
            out.push(Drift::new(
                format!("{WORKSPACES_LOCATION}.{}", compare::key_segment(&nested.dir)),
                format!(
                    "'{}' is a cargo workspace ({}) missing from [cargo] workspaces, so the \
                     Rust built-ins skip it",
                    nested.dir,
                    nested.reason()
                ),
            ));
        }
    }
    for dir in listed {
        if found.iter().any(|n| n.dir == dir) {
            continue;
        }
        let message = if root.join(dir).join("Cargo.toml").is_file() {
            format!("lists '{dir}', which is not a separate cargo workspace")
        } else {
            format!("lists '{dir}', which has no Cargo.toml")
        };
        out.push(Drift::new(
            format!("{WORKSPACES_LOCATION}.{}", compare::key_segment(dir)),
            message,
        ));
    }
}

fn check_file(root: &Path, file: &ConfigFile, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let Some(text) = read_inside(root, file.path)? else {
        out.push(Drift::new(file.path, "missing"));
        return Ok(());
    };
    let actual = match toml::from_str::<toml::Table>(&text) {
        Ok(t) => Value::Table(t),
        Err(e) => {
            out.push(Drift::new(file.path, parse_failure(&text, &e)));
            return Ok(());
        }
    };
    let mut expected = template_value(file.template)?;
    if file.path == MISE {
        check_ops_pin(&mut expected, &actual, out);
    }
    compare::compare(&expected, Some(&actual), file.path, Rule::Exact, out);
    Ok(())
}

fn parse_failure(text: &str, err: &toml::de::Error) -> String {
    let reason = err.message();
    let Some(before) = err.span().and_then(|span| text.get(..span.start)) else {
        return format!("does not parse: {reason}");
    };
    let line = before.matches('\n').count().saturating_add(1);
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()).saturating_add(1);
    format!("does not parse at line {line}, column {column}: {reason}")
}

/// The release whose Rust defaults have the gates the scaffold no longer writes.
const DEFAULT_GATES_SINCE: OpsVersion = OpsVersion::new(0, 111, 0);

/// The oldest pin that runs every gate: `template`'s, or [`DEFAULT_GATES_SINCE`] once `running`
/// is that release. A development build before it cannot ask for a version nobody can install.
fn ops_floor(template: OpsVersion, running: OpsVersion) -> OpsVersion {
    if running >= DEFAULT_GATES_SINCE {
        template.max(DEFAULT_GATES_SINCE)
    } else {
        template
    }
}

fn pinned_version(pin: &Value) -> Option<OpsVersion> {
    pin.as_str().or_else(|| pin.get("version")?.as_str())?.parse().ok()
}

/// The first release that checks a repo without `cog.toml`, or a service without its image.
const RELEASE_SCOPES_SINCE: OpsVersion = OpsVersion::new(0, 114, 0);

/// Drift when CI's ops is too old for the release checks. An unusable pin is
/// [`check_ops_pin`]'s drift.
fn check_release_pin(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let running = OPS_VERSION.parse::<OpsVersion>().ok();
    if running.is_none_or(|running| running < RELEASE_SCOPES_SINCE) {
        return Ok(());
    }
    let mise = release::load(root, MISE, &mut Vec::new())?;
    let pin = mise.value().and_then(|mise| pinned_version(mise.get("tools")?.get("ops")?));
    out.extend(pin.and_then(release_pin_drift));
    Ok(())
}

fn release_pin_drift(pin: OpsVersion) -> Option<Drift> {
    (pin < RELEASE_SCOPES_SINCE).then(|| {
        Drift::new(
            format!("{MISE}:tools.ops"),
            format!(
                "expected \"{RELEASE_SCOPES_SINCE}\" or later, found \"{pin}\": an older ops fails \
                 this repo's release gate in CI"
            ),
        )
    })
}

/// The ops pin is a floor, so a newer pin passes; it is taken out of `expected`.
fn check_ops_pin(expected: &mut Value, actual: &Value, out: &mut Vec<Drift>) {
    let Some(floor) = expected
        .get_mut("tools")
        .and_then(Value::as_table_mut)
        .and_then(|tools| tools.remove("ops"))
    else {
        return;
    };
    let location = format!("{MISE}:tools.ops");
    let Some(pin) = actual.get("tools").and_then(|tools| tools.get("ops")) else {
        out.push(Drift::new(location, "missing"));
        return;
    };
    let floor = pinned_version(&floor)
        .zip(OPS_VERSION.parse().ok())
        .map(|(template, running)| ops_floor(template, running));
    if pinned_version(pin).zip(floor).is_none_or(|(have, want)| have < want) {
        let floor = floor.map_or_else(|| OPS_VERSION.to_owned(), |floor| floor.to_string());
        out.push(Drift::new(
            location,
            format!(
                "expected {floor:?} or later, found {pin}: an older ops does not run every gate \
                 of the foundation"
            ),
        ));
    }
}

fn check_lints(manifest: &Root, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let expected = template_value(LINTS_TEMPLATE)?;
    let expected = expected.get("lints").context("lints template has no [lints] table")?;
    let actual = Value::Table(toml::from_str(&manifest.text).context("parsing Cargo.toml")?);
    let actual = manifest.shape.lints_path().iter().try_fold(&actual, |v, key| v.get(key));
    compare::compare(expected, actual, manifest.shape.lints_location(), Rule::LintLevel, out);
    Ok(())
}

fn check_member_opt_in(root: &Path, member: &str, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let rel = member_manifest(member);
    let Some(text) = read_inside(root, &rel)? else {
        return Ok(());
    };
    let manifest = match toml::from_str::<toml::Table>(&text) {
        Ok(t) => t,
        Err(e) => {
            out.push(Drift::new(rel, parse_failure(&text, &e)));
            return Ok(());
        }
    };
    let opted_in = manifest
        .get("lints")
        .and_then(|lints| lints.get("workspace"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !opted_in {
        out.push(Drift::new(
            format!("{rel}:lints.workspace"),
            "missing `[lints] workspace = true`, so the workspace lint policy does not apply",
        ));
    }
    Ok(())
}

fn template_value(template: &str) -> anyhow::Result<Value> {
    toml::from_str::<toml::Table>(template)
        .map(Value::Table)
        .context("embedded foundation template does not parse")
}

/// A waiver covers a location by exact file and whole-segment key prefix.
fn waiver_covers(waiver: &str, location: &str) -> bool {
    let (waiver_file, waiver_key) = split_location(waiver);
    let (file, key) = split_location(location);
    if waiver_file != file {
        return false;
    }
    let Some(waiver_key) = waiver_key else {
        return true;
    };
    let Some(key) = key else {
        return false;
    };
    let want = compare::key_segments(waiver_key);
    let have = compare::key_segments(key);
    have.starts_with(&want)
}

fn split_location(location: &str) -> (&str, Option<&str>) {
    match location.split_once(':') {
        Some((file, key)) => (file, Some(key)),
        None => (location, None),
    }
}

/// `in_scope` picks the waivers this check may report as unused.
fn apply_waivers(
    drift: Vec<Drift>,
    waivers: &IndexMap<String, String>,
    in_scope: impl Fn(&str) -> bool,
) -> Report {
    let mut report = Report::default();
    let mut used = vec![false; waivers.len()];
    for d in drift {
        let hit = waivers.iter().enumerate().find(|(_, (key, _))| waiver_covers(key, &d.location));
        match hit {
            Some((i, (_, reason))) => {
                if let Some(u) = used.get_mut(i) {
                    *u = true;
                }
                report.waived.push((d, reason.clone()));
            }
            None => report.drift.push(d),
        }
    }
    report.unused_waivers = waivers
        .keys()
        .zip(used)
        .filter(|(key, used)| !used && in_scope(key))
        .map(|(key, _)| key.clone())
        .collect();
    report
}

#[cfg(test)]
mod tests;
