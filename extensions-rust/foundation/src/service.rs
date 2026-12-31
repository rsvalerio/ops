//! The service config built on the release config: the service `.deb`, and
//! the container image for a repo that asks for one. [`collect`] checks them
//! by rule, not by value: once written, the files are the repo's own.

use std::path::Path;

use anyhow::Context;
use toml::Value;

use crate::compare::Drift;
use crate::gates::Scope;
use crate::package::{self, Package, Shipped};
use crate::release::{self, AptRepository, Workflow};
use crate::{
    gates, read_inside, split_location, waiver_covers, write_file, Outcome, Written, MISE,
};

const FLAGS: &str = "--rust --service";
const SCAFFOLD_HINT: &str = "`ops init --rust --service` writes it";
const CONTAINER_FLAGS: &str = "--rust --service --container";
const CONTAINER_HINT: &str = "`ops init --rust --service --container` writes it";

const DOCKERFILE: &str = "Dockerfile";
const DOCKERIGNORE: &str = ".dockerignore";
const DOCKER_WORKFLOW: &str = ".github/workflows/docker.yml";
const CI_WORKFLOW: &str = ".github/workflows/ci.yml";
const PUBLISH_DEB: &str = ".github/workflows/publish-deb-dist.yml";
const DIST: &str = "dist-workspace.toml";
const DEB_DIR: &str = "packaging/deb/";
const SPEC: &str = "packaging/deb/package.yml";

const DOCKERFILE_RUST_LOCATION: &str = "Dockerfile:rust";
const DOCKERFILE_DIGEST_LOCATION: &str = "Dockerfile:digest";
const DOCKERFILE_BINARY_LOCATION: &str = "Dockerfile:binary";
const GHCR_BINARY_LOCATION: &str = ".github/workflows/publish-ghcr.yml:binary";
const PUBLISH_JOB_LOCATION: &str = "dist-workspace.toml:dist.publish-jobs.publish-ghcr";
const SPEC_LOCATION: &str = ".github/workflows/publish-deb-dist.yml:spec";
const DEB_JOB_LOCATION: &str = ".github/workflows/ci.yml:jobs.deb";

const GHCR_PUBLISH_JOB: &str = "./publish-ghcr";

/// Selects the Dockerfile's binary stage: forge's publish-ghcr, given
/// `binary: dist`, fills `dist-bin/` and passes `BINARY=dist`.
const BINARY_ARG: &str = "BINARY";
const BINARY_STAGES: [&str; 2] = ["binary-source", "binary-dist"];
const BINARY_SELECTION: [&str; 2] = ["binary-${BINARY}", "binary-$BINARY"];
const DIST_BIN: &str = "dist-bin/";

/// What the service's publish-deb wrapper passes in place of the package's fields.
pub const SPEC_INPUT: &str = "      # The package's fields, shared with the CI deb job (ci.yml).\n      spec: packaging/deb/package.yml\n";

/// The port the service listens on when `--port` is not given.
pub const DEFAULT_PORT: u16 = 8080;

/// The wrapper around forge's publish-ghcr.
pub const GHCR_WORKFLOW: Workflow = Workflow {
    path: ".github/workflows/publish-ghcr.yml",
    template: include_str!("../templates/service/publish-ghcr.yml"),
    calls: "rsvalerio/forge/.github/workflows/publish-ghcr.yml",
    formerly: None,
};

const DOCKERFILE_TEMPLATE: &str = include_str!("../templates/service/Dockerfile");
const DOCKERIGNORE_TEMPLATE: &str = include_str!("../templates/service/dockerignore");
const DOCKER_WORKFLOW_TEMPLATE: &str = include_str!("../templates/service/docker.yml");
const SPEC_TEMPLATE: &str = include_str!("../templates/service/package.yml");
const UNIT_TEMPLATE: &str = include_str!("../templates/service/app.service");
const ENV_TEMPLATE: &str = include_str!("../templates/service/app.env");
const DEB_JOB_TEMPLATE: &str = include_str!("../templates/service/ci-deb-job.yml");

const IMAGE_MARKER: &str = "      # ops:image-metadata\n";
const PACKAGE_MARKER: &str = "# ops:package-metadata\n";

const DEB_JOB_PARTS: [(&str, &str); 2] = [
    ("rsvalerio/forge/actions/deb-from-dist", "build the package"),
    ("rsvalerio/forge/actions/deb-service-smoke", "install and start it"),
];

/// `ops init --rust --service` settings that do not come from `Cargo.toml`.
#[derive(Debug, Clone, Copy)]
pub struct ServiceOptions {
    /// The port the service listens on, in the `.deb` and the image.
    pub port: u16,
    /// Ship a container image beside the `.deb`.
    pub container: bool,
}

impl ServiceOptions {
    const fn scope(self) -> Scope {
        if self.container {
            Scope::Container
        } else {
            Scope::Service
        }
    }
}

impl Default for ServiceOptions {
    fn default() -> Self {
        Self { port: DEFAULT_PORT, container: false }
    }
}

/// Whether a waiver key names a service location.
pub fn is_service_location(key: &str) -> bool {
    let (file, _) = split_location(key);
    is_container_location(key)
        || file.starts_with(DEB_DIR)
        || [SPEC_LOCATION, DEB_JOB_LOCATION].iter().any(|location| waiver_covers(location, key))
}

/// Whether a waiver key names a location only a repo with an image has.
pub fn is_container_location(key: &str) -> bool {
    let (file, _) = split_location(key);
    [DOCKERFILE, DOCKERIGNORE, DOCKER_WORKFLOW, GHCR_WORKFLOW.path].contains(&file)
        || waiver_covers(PUBLISH_JOB_LOCATION, key)
}

struct Identity {
    /// The binary, the `.deb` package, the system user and the unit.
    app: String,
    /// The settings' prefix: `app` upper-cased, `-` as `_`.
    env: String,
    /// `--package <name> ` when the binary is a workspace member's.
    select: String,
    port: u16,
    /// `ghcr.io/<owner>/<repo>` when `repository` is a GitHub URL.
    image: Option<String>,
    license: Option<String>,
    description: Option<String>,
    maintainer: Option<String>,
    homepage: Option<String>,
}

impl Identity {
    fn read(root: &Path, package: &Package, options: ServiceOptions) -> anyhow::Result<Self> {
        let app = binary_name(root, package)?;
        let field = |key: &str| package.str_field(key).map(str::to_owned);
        let maintainer = package.first_author().map(str::to_owned);
        let repository = field("repository");
        Ok(Self {
            env: app.to_ascii_uppercase().replace('-', "_"),
            app,
            select: package.select_flag(),
            port: options.port,
            image: repository.as_deref().and_then(ghcr_image),
            license: field("license").filter(|l| is_spdx_expression(l)),
            description: field("description"),
            maintainer,
            homepage: field("homepage").or(repository),
        })
    }

    fn render(&self, template: &str) -> String {
        template
            .replace("__SELECT__", &self.select)
            .replace("__APP__", &self.app)
            .replace("__ENV__", &self.env)
            .replace("__PORT__", &self.port.to_string())
    }

    fn render_ghcr_wrapper(&self) -> String {
        let image = self.image.as_ref().map(|image| format!("      image: {image}\n"));
        let labels = self.license.as_ref().map(|license| {
            format!("      labels: |\n        org.opencontainers.image.licenses={license}\n")
        });
        let lines: String = image.into_iter().chain(labels).collect();
        GHCR_WORKFLOW.template.replacen(IMAGE_MARKER, &lines, 1)
    }

    fn render_spec(&self) -> String {
        let description =
            self.description.clone().unwrap_or_else(|| format!("{} service", self.app));
        let maintainer = self.maintainer.as_ref().map_or_else(
            || {
                "# Required by deb-from-dist; Cargo.toml names no authors.\n\
                 # maintainer: Your Name <you@example.com>\n"
                    .to_owned()
            },
            |m| format!("maintainer: {}\n", release::yaml_quoted(m)),
        );
        let homepage =
            self.homepage.as_ref().map(|h| format!("homepage: {}\n", release::yaml_quoted(h)));
        let lines: String =
            [format!("description: {}\n", release::yaml_quoted(&description)), maintainer]
                .into_iter()
                .chain(homepage)
                .collect();
        self.render(SPEC_TEMPLATE).replacen(PACKAGE_MARKER, &lines, 1)
    }
}

fn plan(root: &Path, force: bool, options: ServiceOptions) -> anyhow::Result<Identity> {
    let package = service_package(root)?;
    let id = Identity::read(root, &package, options)?;
    anyhow::ensure!(
        !force || options.container || !ships_image(root)?,
        "the repo ships an image, and --force without --container would stop publishing it; add \
         --container, or delete {} and its publish-jobs entry first",
        GHCR_WORKFLOW.path
    );
    Ok(id)
}

/// What stops the service scaffold, checked before it or the foundation's writes a file.
///
/// # Errors
///
/// If no one binary is the service, its name fits no `.deb`, `force` would drop the image, or
/// `ci.yml` or `.ops.toml` cannot take the scaffold's entries.
pub fn plan_service(root: &Path, force: bool, options: ServiceOptions) -> anyhow::Result<()> {
    let id = plan(root, force, options)?;
    release::plan_release(root, force, options.scope())?;
    // Under `force` the foundation replaces ci.yml first.
    if !force {
        plan_deb_job(root, &id)?;
    }
    Ok(())
}

fn service_package(root: &Path) -> anyhow::Result<Package> {
    match package::shipped(root)? {
        Shipped::One(package) => Ok(*package),
        Shipped::Nothing => anyhow::bail!("--service needs a package with a binary"),
        Shipped::Unresolved(members) => anyhow::bail!(
            "--service cannot find the service: these workspace members have no Cargo.toml at \
             their path (only <dir>/* globs are expanded), so list them one by one: {}",
            members.join(", ")
        ),
        Shipped::Unclear { members, .. } => anyhow::bail!(
            "--service cannot tell which binary is the service; set [package.metadata.dist] \
             dist = true on its package and dist = false on any other dist would release: {}",
            members.join(", ")
        ),
    }
}

/// The service's binary; it also names the `.deb`, user and unit.
fn binary_name(root: &Path, package: &Package) -> anyhow::Result<String> {
    let name = package.service_binary(root)?;
    let valid = name.len() >= 2
        && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    anyhow::ensure!(
        valid,
        "--service names the .deb, its system user and its unit after the binary, so \
         `{name}` must be two or more lowercase letters, digits and hyphens"
    );
    Ok(name)
}

fn ghcr_image(repository: &str) -> Option<String> {
    let rest = repository
        .strip_prefix("https://github.com/")?
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let (owner, repo) = rest.split_once('/')?;
    let plain = |s: &str| {
        !s.is_empty()
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    (plain(owner) && plain(repo)).then(|| format!("ghcr.io/{owner}/{repo}").to_ascii_lowercase())
}

/// Only what an SPDX expression holds reaches the image label.
fn is_spdx_expression(license: &str) -> bool {
    !license.is_empty()
        && license
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '+' | ' ' | '(' | ')'))
}

/// Write the service and release config into `root`, keeping files unless `force`.
///
/// # Errors
///
/// As [`crate::scaffold_release`], or if the binary cannot name a `.deb` or ci.yml takes no deb job.
pub fn scaffold_service(
    root: &Path,
    force: bool,
    options: ServiceOptions,
    apt: Option<&AptRepository>,
) -> anyhow::Result<Vec<Written>> {
    let id = plan(root, force, options)?;
    let deb_job = plan_deb_job(root, &id)?;
    let scope = options.scope();
    let mut written = release::scaffold_release_for(root, force, scope, apt)?;
    let mut files = Vec::new();
    if options.container {
        files.extend([
            (DOCKERFILE.to_owned(), id.render(DOCKERFILE_TEMPLATE)),
            (DOCKERIGNORE.to_owned(), DOCKERIGNORE_TEMPLATE.to_owned()),
            (DOCKER_WORKFLOW.to_owned(), id.render(DOCKER_WORKFLOW_TEMPLATE)),
            (GHCR_WORKFLOW.path.to_owned(), id.render_ghcr_wrapper()),
        ]);
    }
    files.extend([
        (SPEC.to_owned(), id.render_spec()),
        (format!("{DEB_DIR}{}.service", id.app), id.render(UNIT_TEMPLATE)),
        (format!("{DEB_DIR}{}.env", id.app), id.render(ENV_TEMPLATE)),
    ]);
    for (path, content) in files {
        let outcome = write_file(root, &path, &content, force)?;
        written.push(Written { target: path, outcome });
    }
    if let Some((text, outcome)) = deb_job {
        if outcome != Outcome::Kept {
            ops_core::config::atomic_write(&root.join(CI_WORKFLOW), text.as_bytes())
                .with_context(|| format!("writing {CI_WORKFLOW}"))?;
        }
        written.push(Written { target: DEB_JOB_LOCATION.to_owned(), outcome });
    }
    Ok(written)
}

/// `ci.yml` with the deb job appended unless present; `None` without a `ci.yml`.
fn plan_deb_job(root: &Path, id: &Identity) -> anyhow::Result<Option<(String, Outcome)>> {
    let Some(mut text) = read_inside(root, CI_WORKFLOW)? else {
        return Ok(None);
    };
    if release::calls_workflow(&text, DEB_JOB_PARTS[0].0) {
        return Ok(Some((text, Outcome::Kept)));
    }
    anyhow::ensure!(
        last_top_level_key(&text) == Some("jobs") && !has_job(&text, "deb"),
        "cannot add the deb job to {CI_WORKFLOW}: `jobs:` is not its last top-level key, or a \
         job named `deb` exists; add the job by hand (docs/foundation.md, \"Service\")"
    );
    let trimmed = text.trim_end_matches('\n').len();
    text.truncate(trimmed);
    text.push('\n');
    text.push_str(&id.render(DEB_JOB_TEMPLATE));
    Ok(Some((text, Outcome::Added)))
}

/// The last unindented `key:` of a YAML file, comments skipped.
fn last_top_level_key(text: &str) -> Option<&str> {
    text.lines()
        .rfind(|l| !l.is_empty() && !l.starts_with([' ', '\t', '#', '-']))
        .and_then(|l| l.split_once(':'))
        .map(|(key, _)| key.trim())
}

fn has_job(text: &str, name: &str) -> bool {
    let line = format!("  {name}:");
    text.lines().any(|l| l.trim_end() == line || l.starts_with(&format!("{line} ")))
}

/// Ensure `"./publish-ghcr"` is in `dist-workspace.toml`'s `publish-jobs`.
///
/// # Errors
///
/// If the file cannot be read or parsed, or `publish-jobs` is not an array.
pub fn scaffold_publish_job(root: &Path) -> anyhow::Result<Written> {
    let path = root.join(DIST);
    let text = read_inside(root, DIST)?.with_context(|| format!("no {DIST}"))?;
    let mut doc: toml_edit::DocumentMut =
        text.parse().with_context(|| format!("parsing {DIST}"))?;
    let dist = doc
        .entry("dist")
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .with_context(|| format!("[dist] is not a table in {DIST}"))?;
    let jobs = dist
        .entry("publish-jobs")
        .or_insert_with(|| toml_edit::value(toml_edit::Array::new()))
        .as_array_mut()
        .with_context(|| format!("dist.publish-jobs is not an array in {DIST}"))?;
    let target = format!("{DIST}:dist.publish-jobs");
    if jobs.iter().any(|j| j.as_str() == Some(GHCR_PUBLISH_JOB)) {
        return Ok(Written { target, outcome: Outcome::Kept });
    }
    jobs.push(GHCR_PUBLISH_JOB);
    ops_core::config::atomic_write(&path, doc.to_string().as_bytes())
        .with_context(|| format!("writing {DIST}"))?;
    Ok(Written { target, outcome: Outcome::Added })
}

/// Collect the service drift at `root`, with the image's files if `container`.
///
/// # Errors
///
/// If a service file exists but cannot be read.
pub fn collect(root: &Path, container: bool) -> anyhow::Result<Vec<Drift>> {
    let mut out = Vec::new();
    if container {
        check_container(root, &mut out)?;
    } else if ships_image(root)? {
        out.push(Drift::new(
            gates::ARGS_LOCATION,
            format!(
                "the repo ships an image, whose files only `--container` checks; \
                 `ops init {CONTAINER_FLAGS}` adds the flag, or, to stop shipping it, delete {} \
                 and its publish-jobs entry",
                GHCR_WORKFLOW.path
            ),
        ));
    }
    match read_inside(root, SPEC)? {
        Some(text) => {
            check_spec(&text, &mut out);
            check_spec_app(root, &text, &mut out)?;
        }
        None => out.push(Drift::new(SPEC, format!("missing; {SCAFFOLD_HINT}"))),
    }
    if let Some(text) = read_inside(root, PUBLISH_DEB)? {
        if !passes(&text, "spec", SPEC) {
            out.push(Drift::new(
                SPEC_LOCATION,
                format!(
                    "does not pass `spec: {SPEC}`, so the release builds the package from \
                     other fields than the CI deb job tests; replace the package's fields with \
                     it (`ops init {FLAGS} --force` rewrites the wrapper)"
                ),
            ));
        }
    }
    check_deb_job(root, &mut out)?;
    Ok(out)
}

/// Whether the release publishes an image, or has the workflow to and lost the job.
fn ships_image(root: &Path) -> anyhow::Result<bool> {
    let wrapper = read_inside(root, GHCR_WORKFLOW.path)?
        .is_some_and(|text| release::calls_workflow(&text, GHCR_WORKFLOW.calls));
    Ok(wrapper || publishes_image(root)? == Some(true))
}

fn check_container(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    match read_inside(root, DOCKERFILE)? {
        Some(text) => check_dockerfile(mise_rust_pin(root)?.as_deref(), &text, out),
        None => out.push(Drift::new(DOCKERFILE, format!("missing; {CONTAINER_HINT}"))),
    }
    for path in [DOCKERIGNORE, DOCKER_WORKFLOW] {
        if root.join(path).symlink_metadata().is_err() {
            out.push(Drift::new(path, format!("missing; {CONTAINER_HINT}")));
        }
    }
    release::check_workflow(root, &GHCR_WORKFLOW, CONTAINER_FLAGS, out)?;
    if let Some(text) = read_inside(root, GHCR_WORKFLOW.path)? {
        if release::calls_workflow(&text, GHCR_WORKFLOW.calls) && !passes(&text, "binary", "dist") {
            out.push(Drift::new(
                GHCR_BINARY_LOCATION,
                format!(
                    "does not pass `binary: dist`, so the release compiles the service again \
                     in the image instead of shipping the binary dist built; add it \
                     (`ops init {CONTAINER_FLAGS} --force` rewrites the wrapper)"
                ),
            ));
        }
    }
    check_publish_job(root, out)
}

/// A `FROM` line's image and stage name, `--platform` and the like skipped.
fn from_lines(text: &str) -> impl Iterator<Item = (&str, Option<&str>)> {
    text.lines().filter_map(|line| {
        let mut tokens = line.split_whitespace();
        if !tokens.next()?.eq_ignore_ascii_case("FROM") {
            return None;
        }
        let mut tokens = tokens.skip_while(|t| t.starts_with("--"));
        let image = tokens.next()?;
        let stage = match (tokens.next(), tokens.next()) {
            (Some(kw), Some(name)) if kw.eq_ignore_ascii_case("AS") => Some(name),
            _ => None,
        };
        Some((image, stage))
    })
}

fn image_tag(image: &str) -> Option<&str> {
    let name = image.split('@').next()?;
    // The last path segment, so a registry's `host:port/` is not a tag.
    let last = name.rsplit('/').next()?;
    last.split_once(':').map(|(_, tag)| tag)
}

fn is_rust_image(image: &str) -> bool {
    let name = image.split(['@', ':']).next().unwrap_or(image);
    name == "rust" || name.ends_with("/rust")
}

/// Every base image is pinned by digest, and the Rust builder's tag names
/// mise.toml's toolchain, so the image builds what the gates tested.
fn check_dockerfile(pin: Option<&str>, text: &str, out: &mut Vec<Drift>) {
    let mut stages: Vec<&str> = Vec::new();
    let mut rust_tags: Vec<&str> = Vec::new();
    for (image, stage) in from_lines(text) {
        let is_stage = stages.iter().any(|s| s.eq_ignore_ascii_case(image))
            || BINARY_SELECTION.contains(&image);
        if !is_stage && image != "scratch" && !image.contains("@sha256:") {
            out.push(Drift::new(
                DOCKERFILE_DIGEST_LOCATION,
                format!(
                    "`FROM {image}` is not pinned by digest, so a rebuild can pull another \
                     image; append @sha256:<digest>"
                ),
            ));
        }
        if is_rust_image(image) {
            rust_tags.extend(image_tag(image));
        }
        stages.extend(stage);
    }
    check_binary_switch(text, out);
    let Some(pin) = pin else {
        return;
    };
    let pin = pin.trim_start_matches('v');
    if rust_tags.is_empty() {
        out.push(Drift::new(
            DOCKERFILE_RUST_LOCATION,
            format!("no stage builds FROM rust:{pin}, the toolchain {MISE} pins"),
        ));
    }
    for tag in rust_tags {
        let version = tag.split('-').next().unwrap_or(tag);
        if version != pin {
            out.push(Drift::new(
                DOCKERFILE_RUST_LOCATION,
                format!(
                    "builds with rust:{tag}, but {MISE} pins rust {pin}; the image would build \
                     with another toolchain than the gates ran, so move the tag and its digest \
                     to {pin}"
                ),
            ));
        }
    }
}

/// The `BINARY` switch: `ARG BINARY`, `binary-*` stages and `FROM binary-${BINARY}`.
fn check_binary_switch(text: &str, out: &mut Vec<Drift>) {
    let mut lacking: Vec<String> = Vec::new();
    let global = text.lines().map(str::trim).take_while(|l| !is_instruction(l, "FROM"));
    if !global.filter_map(|l| instruction_args(l, "ARG")).any(|a| arg_name(a) == BINARY_ARG) {
        lacking.push(format!("`ARG {BINARY_ARG}=source` before the first FROM"));
    }
    let stages: Vec<(&str, Option<&str>)> = from_lines(text).collect();
    let [source, dist] = BINARY_STAGES;
    if !stages.iter().any(|(_, s)| s.is_some_and(|s| s.eq_ignore_ascii_case(source))) {
        lacking.push(format!("a `{source}` stage"));
    }
    if !copies_dist_bin(text) {
        lacking.push(format!("a `{dist}` stage that copies the binary from {DIST_BIN}"));
    }
    if !stages.iter().any(|(image, _)| BINARY_SELECTION.contains(image)) {
        lacking.push(format!("a stage built `FROM {}`", BINARY_SELECTION[0]));
    }
    if !lacking.is_empty() {
        out.push(Drift::new(
            DOCKERFILE_BINARY_LOCATION,
            format!(
                "cannot take the binary dist built, so the release compiles the service again: \
                 it needs {}; `ops init {CONTAINER_FLAGS} --force` rewrites the Dockerfile",
                lacking.join(", ")
            ),
        ));
    }
}

fn is_instruction(line: &str, name: &str) -> bool {
    instruction_args(line, name).is_some()
}

fn instruction_args<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let (word, rest) = line.split_once(char::is_whitespace)?;
    word.eq_ignore_ascii_case(name).then_some(rest.trim())
}

fn arg_name(args: &str) -> &str {
    args.split(['=', ' ']).next().unwrap_or(args)
}

fn copies_dist_bin(text: &str) -> bool {
    let mut in_stage = false;
    text.lines().map(str::trim).any(|line| {
        if is_instruction(line, "FROM") {
            in_stage = from_lines(line)
                .any(|(_, s)| s.is_some_and(|s| s.eq_ignore_ascii_case(BINARY_STAGES[1])));
            return false;
        }
        let Some(args) = instruction_args(line, "COPY").filter(|_| in_stage) else {
            return false;
        };
        let mut tokens = args.split_whitespace();
        !args.contains("--from") && tokens.any(|t| t.trim_start_matches("./").starts_with(DIST_BIN))
    })
}

/// mise.toml's rust version; a missing or broken file is the gate check's.
fn mise_rust_pin(root: &Path) -> anyhow::Result<Option<String>> {
    let mise = release::load(root, MISE, &mut Vec::new())?;
    Ok(mise.value().and_then(|mise| {
        let spec = mise.get("tools")?.get("rust")?;
        spec.as_str().or_else(|| spec.get("version")?.as_str()).map(str::to_owned)
    }))
}

/// Whether dist runs the image's publish job; `None` where `dist-workspace.toml` is missing or
/// broken, which is the release check's drift.
fn publishes_image(root: &Path) -> anyhow::Result<Option<bool>> {
    let mut ignored = Vec::new();
    let dist = release::load(root, DIST, &mut ignored)?;
    Ok(dist.value().map(|dist| {
        release::get_value(dist, &["dist", "publish-jobs"])
            .and_then(Value::as_array)
            .is_some_and(|jobs| jobs.iter().any(|j| j.as_str() == Some(GHCR_PUBLISH_JOB)))
    }))
}

fn check_publish_job(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    if publishes_image(root)? == Some(false) {
        out.push(Drift::new(
            PUBLISH_JOB_LOCATION,
            format!(
                "publish-jobs lacks \"{GHCR_PUBLISH_JOB}\", so the release never publishes the \
                 image; add it, and the custom-publish-ghcr job in release.yml"
            ),
        ));
    }
    Ok(())
}

/// Top-level spec keys: deb-from-dist takes only scalars and `|` blocks.
fn spec_keys(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter(|l| !l.starts_with([' ', '\t', '#']))
        .filter_map(|l| l.split_once(':').map(|(key, _)| key.trim()))
}

/// A spec still naming the binary of before a rename: CI builds the old one, and the release's
/// archive no longer has it.
fn check_spec_app(root: &Path, text: &str, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let shipped = package::shipped(root)?;
    let Some(package) = shipped.package() else {
        return Ok(());
    };
    let binaries = package.binaries(root)?;
    if binaries.is_empty() {
        out.push(Drift::new(
            format!("{SPEC}:app"),
            format!("{} builds no binary, so there is nothing to package", package.path),
        ));
        return Ok(());
    }
    let app = text
        .lines()
        .find_map(|line| line.strip_prefix("app:"))
        .and_then(|value| value.split('#').next())
        .map(|value| value.trim().trim_matches(['"', '\'']));
    let unknown = |app: &&str| !binaries.iter().any(|name| name == app);
    if let Some(app) = app.filter(unknown) {
        out.push(Drift::new(
            format!("{SPEC}:app"),
            format!(
                "packages `{app}`, but the release ships {}; name one here, in the spec's \
                 other fields and in the unit, the env file and the CI deb job",
                binaries.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
            ),
        ));
    }
    Ok(())
}

/// deb-from-dist fails the CI job and the release without these.
fn check_spec(text: &str, out: &mut Vec<Drift>) {
    for key in ["description", "maintainer"] {
        if !spec_keys(text).any(|k| k == key) {
            out.push(Drift::new(
                format!("{SPEC}:{key}"),
                "missing, and deb-from-dist requires it: the CI deb job and the release fail \
                 without it",
            ));
        }
    }
}

fn passes(text: &str, key: &str, value: &str) -> bool {
    text.lines().any(|line| {
        let line = line.split(" #").next().unwrap_or(line).trim();
        line.strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(':'))
            .map(|v| v.trim().trim_matches(['"', '\'']))
            .is_some_and(|v| v == value)
    })
}

/// The CI deb job: deb-from-dist builds from the spec, deb-service-smoke tests it.
fn check_deb_job(root: &Path, out: &mut Vec<Drift>) -> anyhow::Result<()> {
    let Some(text) = read_inside(root, CI_WORKFLOW)? else {
        out.push(Drift::new(
            DEB_JOB_LOCATION,
            format!("missing with {CI_WORKFLOW}; `ops init {FLAGS}` adds it"),
        ));
        return Ok(());
    };
    let mut lacking: Vec<String> = DEB_JOB_PARTS
        .iter()
        .filter(|(uses, _)| !release::calls_workflow(&text, uses))
        .map(|(uses, what)| format!("{uses} to {what}"))
        .collect();
    if !passes(&text, "spec", SPEC) {
        lacking.push(format!("`spec: {SPEC}`, the spec the release builds from"));
    }
    if !lacking.is_empty() {
        out.push(Drift::new(
            DEB_JOB_LOCATION,
            format!(
                "no job tests the package the release ships: it needs {}; `ops init {FLAGS}` \
                 adds the job to a ci.yml that has none",
                lacking.join(", ")
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
