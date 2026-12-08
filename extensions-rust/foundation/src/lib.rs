//! The Rust foundation: the shared config every Rust repo starts from.
//!
//! ops is the single source for `clippy.toml`, `deny.toml`, `rustfmt.toml`,
//! `.config/nextest.toml`, the `mise.toml` tool pins, the
//! `[workspace.lints]` policy and the `ci.yml` wrapper around forge's
//! rust-ci. The
//! templates are embedded in the binary, [`scaffold`] writes them into a repo
//! (`ops init --rust`), and [`check`] reports where the repo has drifted from
//! the running ops version's copy (`ops init --rust --check`). Updates ship
//! with ops releases.
//!
//! The check is semantic: a template is a baseline, so
//! additions such as `advisories.ignore` entries are the repo's own, while a
//! changed or missing baseline key is drift unless a waiver in `.ops.toml`
//! records why.
//!
//! The release config (`cog.toml`, `dist-workspace.toml`, the dist profile
//! forge's wrapper workflows and the dist build setup) is opt-in: [`scaffold_release`] writes it
//! (`ops init --rust --release`), [`check_with_release`] adds it to the
//! check, and [`check_release`] runs only its static rules (`ops
//! release-check`).
//!
//! The service config (the container image and the service `.deb`) builds
//! on the release config: [`scaffold_service`] writes both (`ops init --rust
//! --service`) and [`check_with_service`] checks all three.

#![forbid(unsafe_code)]

mod ci;
mod compare;
mod gates;
mod gitignore;
mod release;
mod service;

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::Path;

use anyhow::Context;
use indexmap::IndexMap;
use ops_core::config::{atomic_write, fields_used, mise_ops_pin, OpsVersion};
use toml::Value;

pub use ci::CI_WORKFLOW;
pub use compare::{Drift, Rule};
pub use gates::GATES_TEMPLATE;
pub use gitignore::GITIGNORE_TEMPLATE;
pub use release::dist_cli::{self, Generated, RELEASE_YML};
pub use release::{
    has_release_config, scaffold_release, Workflow, BUILD_SETUP, PROFILE_TEMPLATE, RELEASE_FILES,
    WORKFLOWS,
};
pub use service::{scaffold_service, ServiceOptions, DEFAULT_PORT, GHCR_WORKFLOW};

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

/// The running ops, which the scaffold pins in `mise.toml`.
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

/// One line of the scaffold report: `target` is repo-relative, with a
/// `:<table>` suffix for a manifest edit.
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

/// The root manifest, read once and shared by scaffold and check.
struct Root {
    text: String,
    shape: Shape,
    rust_version: Option<String>,
    /// Workspace members relative to the root, including the root itself
    /// (once) when it is also a package.
    members: Vec<String>,
}

impl Root {
    fn load(root: &Path) -> anyhow::Result<Self> {
        let path = root.join(MANIFEST);
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!("reading {} (run from the root of a Rust project)", path.display())
        })?;
        let value: toml::Table =
            toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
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

/// Resolve members through the same glob expander the about providers use,
/// dropping any entry that would escape the workspace. A root that
/// is also a package is its own member and opts in like any other; it is
/// listed once even when the manifest names it too.
///
/// # Errors
///
/// If the manifest parses as TOML but not as a cargo manifest, so its
/// workspace members cannot be resolved.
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

/// Only digits and dots reach the rendered `msrv = "..."` line, so a hostile
/// `rust-version` cannot inject TOML into `clippy.toml`.
fn is_plain_version(v: &str) -> bool {
    !v.is_empty()
        && v.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

/// The bytes written for `file`: the template, plus `msrv` for clippy when
/// the root declares a `rust-version`, and with the running ops as the
/// `mise.toml` ops pin in place of the template's floor. `msrv` and the
/// ops pin are the repo's own values, so neither is part of the baseline the
/// check compares exactly.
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

/// `template` with its `[tools] ops` floor replaced by [`OPS_VERSION`], so a
/// repo's CI runs the ops that scaffolded it, never one older than its gates.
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

/// Write the foundation into the Rust project at `root`.
///
/// Existing files, an existing lint table and existing member `[lints]`
/// tables are kept unless `force` is set; with `force` the files and the
/// lint table are replaced by the templates (member opt-ins are only ever
/// added, never rewritten). `.ops.toml` is only ever added to:
/// `"rsvalerio/forge/"` is appended to `[lint_actions] allow` unless an entry
/// already exempts forge's rust-ci, which `ci.yml` calls by tag.
///
/// # Errors
///
/// If `root` has no parseable `Cargo.toml`, its workspace members cannot be
/// resolved, `.config` or `.github/workflows` is a symlink, a member manifest
/// resolves outside `root` (through a symlinked member directory, say),
/// `.ops.toml` does not parse or its `[lint_actions] allow` is not an array,
/// or any write fails. Members and `.ops.toml` are checked before anything
/// is written.
pub fn scaffold(root: &Path, force: bool) -> anyhow::Result<Vec<Written>> {
    let manifest = Root::load(root)?;
    let canonical_root =
        root.canonicalize().with_context(|| format!("resolving {}", root.display()))?;
    for member in &manifest.members {
        ensure_inside(root, &canonical_root, &member_manifest(member))?;
    }
    let lint_allow = ci::plan_lint_allow(root)?;
    gates::plan(root, gates::Scope::Foundation)?;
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
    written.extend(gates::scaffold(root, force, gates::Scope::Foundation)?);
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
    // `create_new` is the existence check: it fails on anything already at
    // the path, a dangling symlink included, so nothing is clobbered.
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

/// Create `dir` if needed, refusing a symlink so a write cannot be steered
/// out of the workspace through it.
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

/// Refuse a repo-relative path that resolves outside `canonical_root`, so a
/// symlinked member directory cannot steer a manifest write out of the repo.
/// A path that does not resolve has nothing to write through.
fn ensure_inside(root: &Path, canonical_root: &Path, rel: &str) -> anyhow::Result<()> {
    match root.join(rel).canonicalize() {
        Ok(resolved) if resolved.starts_with(canonical_root) => Ok(()),
        Ok(resolved) => anyhow::bail!(
            "{rel} resolves to {}, outside the repo; refusing to write through it",
            resolved.display()
        ),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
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

/// Add `[lints] workspace = true` to a member that has no `[lints]` at all.
/// A member with its own `[lints]` is left for the check to report.
fn scaffold_member_opt_in(root: &Path, member: &str) -> anyhow::Result<Option<Written>> {
    let rel = member_manifest(member);
    let path = root.join(&rel);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {rel}")),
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

/// Append `block` after one blank line, whatever the file ended with.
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

/// Compare the project at `root` with the embedded templates.
///
/// `waivers` maps a drift location (or a prefix of one: a file, or a table
/// such as `Cargo.toml:workspace.lints.clippy`) to the reason the divergence
/// is deliberate.
///
/// `workspaces` is `.ops.toml`'s `[cargo] workspaces` list, compared with
/// the cargo workspaces nested in the tree (see `check_workspaces`).
///
/// # Errors
///
/// If `root` has no parseable `Cargo.toml`, its workspace members cannot be
/// resolved, or a file exists but cannot be read. A file that is missing or
/// does not parse is drift, not an error, and so is a member manifest that
/// does not parse; a member manifest that is missing is skipped.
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

/// [`check`] plus the release config: the comparison with the release
/// templates and the static rules of [`check_release`]. Every waiver is in
/// scope, so an unused one is reported whichever half it names.
///
/// With `dist` set, release.yml is checked by running `<dist> plan`, which
/// fails when the file is not what dist would generate ([`dist_cli`]).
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
    gates::check(root, gates::Scope::Release, &mut drift)?;
    drift.extend(dist.and_then(|program| release::dist_cli::plan_drift(root, program)));
    Ok(apply_waivers(drift, waivers, |key| !service::is_service_location(key)))
}

/// [`check_with_release`] plus the service config: the container files and
/// the service `.deb`, checked by the rules in `service`. Every waiver is in
/// scope.
///
/// # Errors
///
/// As [`check_with_release`], and if a service file exists but cannot be
/// read.
pub fn check_with_service(
    root: &Path,
    waivers: &IndexMap<String, String>,
    workspaces: &[String],
    dist: Option<&str>,
) -> anyhow::Result<Report> {
    let mut drift = gate_drift(root, workspaces)?;
    drift.extend(release::collect(root, true)?);
    drift.extend(dist.and_then(|program| release::dist_cli::plan_drift(root, program)));
    drift.extend(service::collect(root)?);
    gates::check(root, gates::Scope::Service, &mut drift)?;
    Ok(apply_waivers(drift, waivers, |_| true))
}

/// The static release rules alone, for `ops release-check`.
///
/// Each rule is a failure a release would otherwise hit only after the bump
/// has tagged. Waivers apply, and only those naming a release location are
/// reported as unused. One the template comparison of
/// [`check_with_release`] needs is not unused: removing it would fail
/// `ops init --rust --release --check`.
///
/// # Errors
///
/// If `root` has no parseable `Cargo.toml`, or a release file exists but
/// cannot be read. A release file that does not parse is drift.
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
    gates::check(root, gates::Scope::Foundation, &mut drift)?;
    check_lints(&manifest, &mut drift)?;
    for member in &manifest.members {
        check_member_opt_in(root, member, &mut drift)?;
    }
    check_workspaces(root, workspaces, &mut drift);
    check_config_against_pin(root, &mut drift);
    Ok(drift)
}

/// Report each field of the project's config that its own `ops` pin would
/// reject, at `<file>:<field>`: CI runs the pin, so those fail every step
/// there. A pin naming no release is already [`check_ops_pin`]'s drift, and
/// a `mise.toml` that does not parse is [`check_file`]'s. The other mise
/// locations only the pin lookup reads are this check's to report: their
/// parse failure leaves no pin to compare against, and passing silently
/// would hide the very fields it exists to flag.
fn check_config_against_pin(root: &Path, out: &mut Vec<Drift>) {
    let pin = match mise_ops_pin(root) {
        Ok(Some(pin)) => pin,
        Ok(None) => return,
        Err(e) => {
            // An unversioned winning pin in `mise.toml` is already the
            // floor check's drift, one row for one cause; only locations
            // the floor check never reads are reported here.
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

/// Where `[cargo] workspaces` drift is reported, one location per directory
/// so a waiver can leave out a single nested workspace on purpose.
const WORKSPACES_LOCATION: &str = ".ops.toml:cargo.workspaces";

/// Compare `[cargo] workspaces` with the cargo workspaces nested in the tree.
///
/// A nested workspace the list leaves out is drift, because the Rust
/// built-ins skip it — whether or not the list is set at all. So is a
/// listed directory that is no separate workspace: one without a
/// `Cargo.toml`, or a member of the root workspace, which
/// `--manifest-path` would only run over the root again.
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
    let text = match std::fs::read_to_string(root.join(file.path)) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            out.push(Drift::new(file.path, "missing"));
            return Ok(());
        }
        Err(e) => return Err(e).with_context(|| format!("reading {}", file.path)),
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

/// The drift message for a hand-edited file that is not valid TOML: the
/// reason plus the line and column it was found at, on one line.
fn parse_failure(text: &str, err: &toml::de::Error) -> String {
    let reason = err.message();
    let Some(before) = err.span().and_then(|span| text.get(..span.start)) else {
        return format!("does not parse: {reason}");
    };
    let line = before.matches('\n').count().saturating_add(1);
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()).saturating_add(1);
    format!("does not parse at line {line}, column {column}: {reason}")
}

/// The ops pin is a floor, not an equality: the template names the oldest ops
/// that runs every gate the scaffold writes, and the ops running the check is
/// the one the repo pins, so a repo on a newer release must pass. Takes the
/// pin out of `expected` so the exact comparison skips it.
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
    let version = |v: &Value| {
        v.as_str().or_else(|| v.get("version")?.as_str()).and_then(|v| v.parse::<OpsVersion>().ok())
    };
    if version(pin).zip(version(&floor)).is_none_or(|(have, want)| have < want) {
        out.push(Drift::new(
            location,
            format!(
                "expected {floor} or later, found {pin}: an older ops cannot run the gates \
                 `ops init --rust` scaffolds"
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
    let text = match std::fs::read_to_string(root.join(&rel)) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("reading {rel}")),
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

/// A waiver covers a location when its file part names the location's file
/// exactly and its key part, if any, is a whole-segment prefix of the
/// location's key path. A file name's own dots are never a boundary.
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

/// `<file>[:<dotted.key>]` split into its file and key parts.
fn split_location(location: &str) -> (&str, Option<&str>) {
    match location.split_once(':') {
        Some((file, key)) => (file, Some(key)),
        None => (location, None),
    }
}

/// `in_scope` picks the waivers this check reports as unused, so a waiver for
/// the half a check does not look at is not called stale.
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
