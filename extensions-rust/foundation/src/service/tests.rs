use super::*;
use crate::{check, check_release, check_with_service, Outcome, FILES};
use indexmap::IndexMap;

const PACKAGE: &str = "[package]\nname = \"web-app\"\nversion = \"0.1.0\"\n\
description = \"A web app\"\nauthors = [\"Ann <ann@example.com>\"]\n\
license = \"Apache-2.0\"\nrepository = \"https://github.com/Acme/Web-App\"\n";

/// `ops init --rust`'s ci.yml: the `jobs:` table is last.
const CI: &str =
    "name: CI\non:\n  push:\n    branches: [main]\n\npermissions:\n  contents: read\n\n\
jobs:\n  rust:\n    uses: rsvalerio/forge/.github/workflows/rust-ci.yml@v1\n";

const WITH_IMAGE: ServiceOptions = ServiceOptions { port: 3001, container: true };

fn project(manifest: &str) -> tempfile::TempDir {
    let dir = ops_core::test_utils::canonical_tempdir().expect("tempdir");
    std::fs::write(dir.path().join(crate::MANIFEST), manifest).expect("manifest");
    put(&dir, CI_WORKFLOW, CI);
    let mise = FILES.iter().find(|f| f.path == MISE).expect("mise template");
    put(&dir, MISE, &crate::pin_running_ops(mise.template));
    put(&dir, "src/main.rs", "");
    dir
}

fn put(dir: &tempfile::TempDir, rel: &str, text: &str) {
    let path = dir.path().join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent dir");
    }
    std::fs::write(path, text).expect("write");
}

fn read(dir: &tempfile::TempDir, rel: &str) -> String {
    std::fs::read_to_string(dir.path().join(rel)).expect("read")
}

fn scaffolded() -> tempfile::TempDir {
    let dir = project(PACKAGE);
    scaffold_service(dir.path(), false, WITH_IMAGE, None).expect("scaffold");
    dir
}

fn drift(dir: &tempfile::TempDir) -> Vec<Drift> {
    collect(dir.path(), true).expect("collect")
}

fn at<'a>(drift: &'a [Drift], location: &str) -> Vec<&'a str> {
    drift.iter().filter(|d| d.location == location).map(|d| d.message.as_str()).collect()
}

#[test]
fn the_dockerfile_template_builds_with_the_mise_rust_pin_from_digests() {
    let dir = project(PACKAGE);
    let mut out = Vec::new();
    let pin = mise_rust_pin(dir.path()).expect("mise.toml");
    check_dockerfile(pin.as_deref(), DOCKERFILE_TEMPLATE, &mut out);
    assert!(out.is_empty(), "{out:?}");
    assert!(GHCR_WORKFLOW.template.contains(&format!("uses: {}@v1", GHCR_WORKFLOW.calls)));
}

#[test]
fn scaffold_writes_every_file_then_the_check_is_clean() {
    let dir = project(PACKAGE);
    let written = scaffold_service(dir.path(), false, WITH_IMAGE, None).expect("scaffold");
    let outcome =
        |target: &str| written.iter().find(|w| w.target == target).map(|w| w.outcome.clone());
    for target in [
        DOCKERFILE,
        DOCKERIGNORE,
        DOCKER_WORKFLOW,
        GHCR_WORKFLOW.path,
        SPEC,
        "packaging/deb/web-app.service",
        "packaging/deb/web-app.env",
        PUBLISH_DEB,
    ] {
        assert_eq!(outcome(target), Some(Outcome::Created), "{target}: {written:?}");
    }
    assert_eq!(outcome("dist-workspace.toml:dist.publish-jobs"), Some(Outcome::Added));
    assert_eq!(outcome(DEB_JOB_LOCATION), Some(Outcome::Added));
    for rel in [DOCKERFILE, DOCKER_WORKFLOW, GHCR_WORKFLOW.path, SPEC, CI_WORKFLOW, PUBLISH_DEB] {
        let text = read(&dir, rel);
        for leftover in ["__APP__", "__ENV__", "__PORT__", "# ops:"] {
            assert!(!text.contains(leftover), "{rel} left {leftover}: {text}");
        }
    }
    assert!(drift(&dir).is_empty(), "{:?}", drift(&dir));
    crate::scaffold(dir.path(), false).expect("foundation");
    // What `dist generate --mode=ci` leaves behind.
    std::fs::write(dir.path().join(crate::RELEASE_YML), "name: Release\n").expect("release.yml");
    let report = check_with_service(dir.path(), &IndexMap::new(), &[], None, true)
        .expect("check_with_service");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
}

#[test]
fn the_release_gate_checks_the_service_config() {
    let dir = scaffolded();
    crate::scaffold(dir.path(), false).expect("foundation");
    std::fs::write(
        dir.path().join(crate::RELEASE_YML),
        "name: Release
",
    )
    .expect("release.yml");
    let ops: toml::Table = toml::from_str(&read(&dir, ".ops.toml")).expect(".ops.toml parses");
    let args: Vec<&str> = ops["commands"]["foundation-release"]["args"]
        .as_array()
        .expect("args")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(args, ["init", "--rust", "--service", "--container", "--check"]);
    let report = check_with_service(dir.path(), &IndexMap::new(), &[], None, true).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);

    std::fs::remove_file(dir.path().join(DOCKERFILE)).expect("rm Dockerfile");
    let report = check_with_service(dir.path(), &IndexMap::new(), &[], None, true).expect("check");
    let locations: Vec<&str> = report.drift.iter().map(|d| d.location.as_str()).collect();
    assert_eq!(locations, [DOCKERFILE], "{:?}", report.drift);
}

#[test]
fn a_second_scaffold_keeps_everything() {
    let dir = scaffolded();
    let ci = read(&dir, CI_WORKFLOW);
    let written = scaffold_service(dir.path(), false, WITH_IMAGE, None).expect("again");
    let changed: Vec<_> = written.iter().filter(|w| w.outcome != Outcome::Kept).collect();
    assert!(changed.is_empty(), "{changed:?}");
    assert_eq!(read(&dir, CI_WORKFLOW), ci);
}

#[test]
fn the_files_carry_the_name_port_and_settings_prefix() {
    let dir = scaffolded();
    let dockerfile = read(&dir, DOCKERFILE);
    assert!(
        dockerfile.contains("cargo build --profile dist --locked --bin web-app"),
        "{dockerfile}"
    );
    assert!(dockerfile.contains("COPY dist-bin/web-app /usr/local/bin/web-app\n"), "{dockerfile}");
    let docker = read(&dir, DOCKER_WORKFLOW);
    assert!(docker.contains("cp target/dist/web-app dist-bin/web-app\n"), "{docker}");
    assert!(docker.contains("build-args: BINARY=dist\n"), "{docker}");
    assert!(dockerfile.contains("WEB_APP_LISTEN=0.0.0.0:3001"), "{dockerfile}");
    assert!(dockerfile.contains("/dev/tcp/127.0.0.1/3001"), "{dockerfile}");
    let env = read(&dir, "packaging/deb/web-app.env");
    assert!(env.contains("WEB_APP_LISTEN=127.0.0.1:3001\n"), "{env}");
    assert!(env.contains("WEB_APP_DATA_DIR=/var/lib/web-app\n"), "{env}");
    let unit = read(&dir, "packaging/deb/web-app.service");
    assert!(unit.contains("Type=exec\nUser=web-app\n"), "{unit}");
    assert!(unit.contains("EnvironmentFile=/etc/web-app/web-app.env\n"), "{unit}");
    assert!(unit.contains("\nCapabilityBoundingSet=\n"), "{unit}");
    let ghcr = read(&dir, GHCR_WORKFLOW.path);
    assert!(ghcr.contains("      image: ghcr.io/acme/web-app\n"), "{ghcr}");
    assert!(ghcr.contains("      binary: dist\n"), "{ghcr}");
    assert!(ghcr.contains("org.opencontainers.image.licenses=Apache-2.0\n"), "{ghcr}");
    let spec = read(&dir, SPEC);
    assert!(spec.contains("app: web-app\n"), "{spec}");
    assert!(spec.contains("description: \"A web app\"\n"), "{spec}");
    assert!(spec.contains("maintainer: \"Ann <ann@example.com>\"\n"), "{spec}");
    assert!(spec.contains("homepage: \"https://github.com/Acme/Web-App\"\n"), "{spec}");
    let ci = read(&dir, CI_WORKFLOW);
    assert!(ci.starts_with(CI), "the existing jobs are kept: {ci}");
    assert!(ci.contains("health-url: http://127.0.0.1:3001/healthz\n"), "{ci}");
    assert!(ci.contains("--bin web-app\n"), "{ci}");
    let deb = read(&dir, PUBLISH_DEB);
    assert!(deb.contains("      spec: packaging/deb/package.yml\n"), "{deb}");
    assert!(!deb.contains("description:"), "the spec holds the fields: {deb}");
    let dist = read(&dir, DIST);
    assert!(dist.contains(r#"publish-jobs = ["./publish-deb-dist", "./publish-ghcr"]"#), "{dist}");
}

#[test]
fn a_single_bin_target_names_the_service() {
    let dir = project(
        "[package]\nname = \"web\"\nversion = \"0.1.0\"\n\n[[bin]]\nname = \"webd\"\npath = \"src/main.rs\"\n",
    );
    scaffold_service(dir.path(), false, WITH_IMAGE, None).expect("scaffold");
    assert!(dir.path().join("packaging/deb/webd.service").is_file());
    assert!(read(&dir, DOCKERFILE).contains("WEBD_LISTEN=0.0.0.0:3001"));
    let spec = read(&dir, SPEC);
    assert!(spec.contains("description: \"webd service\"\n"), "{spec}");
    assert!(spec.contains("# maintainer: "), "{spec}");
    assert_eq!(at(&drift(&dir), &format!("{SPEC}:maintainer")).len(), 1);
    assert!(!read(&dir, GHCR_WORKFLOW.path).contains("      image: "), "forge's default image");
}

#[test]
fn a_name_no_deb_can_carry_is_refused_before_anything_is_written() {
    let dir = project("[package]\nname = \"Web_App\"\nversion = \"0.1.0\"\n");
    let err = scaffold_service(dir.path(), false, WITH_IMAGE, None).expect_err("name");
    assert!(format!("{err:#}").contains("lowercase letters, digits and hyphens"), "{err:#}");
    assert!(!dir.path().join(DOCKERFILE).exists());
    assert!(!dir.path().join(DIST).exists());
}

#[test]
fn a_ci_yml_the_job_cannot_be_appended_to_is_refused_before_anything_is_written() {
    let dir = project(PACKAGE);
    put(&dir, CI_WORKFLOW, &format!("{CI}\nenv:\n  X: y\n"));
    let err = scaffold_service(dir.path(), false, WITH_IMAGE, None).expect_err("ci");
    assert!(format!("{err:#}").contains("add the job by hand"), "{err:#}");
    assert!(!dir.path().join(DOCKERFILE).exists());
}

#[test]
fn the_check_reports_a_rust_tag_other_than_the_mise_pin() {
    let dir = scaffolded();
    let text = read(&dir, DOCKERFILE).replace("FROM rust:1.100.1-", "FROM rust:1.99.0-");
    put(&dir, DOCKERFILE, &text);
    let drift = drift(&dir);
    let messages = at(&drift, DOCKERFILE_RUST_LOCATION);
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("rust:1.99.0-slim-trixie"), "{}", messages[0]);
    assert!(messages[0].contains("pins rust 1.100.1"), "{}", messages[0]);
}

#[test]
fn the_check_reports_a_base_image_without_a_digest_but_not_a_stage() {
    let dir = scaffolded();
    let text = read(&dir, DOCKERFILE);
    let unpinned: String = text
        .lines()
        .map(|l| if l.starts_with("FROM debian") { "FROM debian:trixie-slim" } else { l })
        .collect::<Vec<_>>()
        .join("\n");
    put(&dir, DOCKERFILE, &format!("{unpinned}\nFROM builder AS again\nFROM scratch\n"));
    let drift = drift(&dir);
    let messages = at(&drift, DOCKERFILE_DIGEST_LOCATION);
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("`FROM debian:trixie-slim`"), "{}", messages[0]);
}

fn binary_drift(dockerfile: &str) -> Vec<String> {
    let dir = scaffolded();
    put(&dir, DOCKERFILE, dockerfile);
    at(&drift(&dir), DOCKERFILE_BINARY_LOCATION).into_iter().map(str::to_owned).collect()
}

fn template_dockerfile() -> String {
    read(&scaffolded(), DOCKERFILE)
}

#[test]
fn the_dockerfile_template_takes_a_prebuilt_binary_and_its_context_keeps_it() {
    let messages = binary_drift(&template_dockerfile());
    assert!(messages.is_empty(), "{messages:?}");
    assert!(!DOCKERIGNORE_TEMPLATE.contains("dist-bin"), "{DOCKERIGNORE_TEMPLATE}");
}

#[test]
fn the_check_reports_a_dockerfile_without_the_binary_arg() {
    let text = template_dockerfile().replace("ARG BINARY=source\n", "");
    let messages = binary_drift(&text);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("`ARG BINARY=source` before the first FROM"), "{}", messages[0]);
    assert!(messages[0].contains("compiles the service again"), "{}", messages[0]);
    assert!(messages[0].contains("--rust --service --container --force"), "{}", messages[0]);
}

#[test]
fn an_arg_declared_inside_a_stage_does_not_reach_from() {
    let text = template_dockerfile()
        .replace("ARG BINARY=source\n", "")
        .replace("WORKDIR /src\n", "WORKDIR /src\nARG BINARY=source\n");
    let messages = binary_drift(&text);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("`ARG BINARY=source`"), "{}", messages[0]);
}

#[test]
fn the_check_reports_a_dockerfile_without_the_dist_stage_or_its_copy() {
    let text = template_dockerfile().replace("FROM scratch AS binary-dist\n", "");
    let messages = binary_drift(&text);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(
        messages[0].contains("a `binary-dist` stage that copies the binary from dist-bin/"),
        "{}",
        messages[0]
    );

    let text = template_dockerfile().replace("COPY dist-bin/web-app", "COPY target/web-app");
    let messages = binary_drift(&text);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("copies the binary from dist-bin/"), "{}", messages[0]);
}

#[test]
fn the_check_reports_a_dockerfile_without_the_source_stage_or_the_selection() {
    let text = template_dockerfile()
        .replace("FROM builder AS binary-source\n", "")
        .replace("FROM binary-${BINARY} AS binary\n", "FROM builder AS binary\n");
    let messages = binary_drift(&text);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("a `binary-source` stage"), "{}", messages[0]);
    assert!(messages[0].contains("a stage built `FROM binary-${BINARY}`"), "{}", messages[0]);
    assert!(!messages[0].contains("binary-dist"), "{}", messages[0]);
}

#[test]
fn the_check_reports_a_ghcr_wrapper_that_does_not_pass_the_dist_binary() {
    let dir = scaffolded();
    let wrapper = read(&dir, GHCR_WORKFLOW.path).replace("binary: dist", "# binary: dist");
    put(&dir, GHCR_WORKFLOW.path, &wrapper);
    let drift = drift(&dir);
    let messages = at(&drift, GHCR_BINARY_LOCATION);
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("does not pass `binary: dist`"), "{}", messages[0]);
    assert!(at(&drift, GHCR_WORKFLOW.path).is_empty(), "{drift:?}");
}

#[test]
fn the_check_reports_missing_files_and_a_ghcr_wrapper_that_does_not_call_forge() {
    let dir = scaffolded();
    put(&dir, GHCR_WORKFLOW.path, "jobs:\n  image:\n    runs-on: ubuntu-latest\n");
    std::fs::remove_file(dir.path().join(DOCKERIGNORE)).expect("rm");
    let drift = drift(&dir);
    let ghcr = at(&drift, GHCR_WORKFLOW.path);
    assert_eq!(ghcr.len(), 1, "{drift:?}");
    assert!(ghcr[0].contains("does not call forge's"), "{}", ghcr[0]);
    assert!(ghcr[0].contains("--rust --service --container --force"), "{}", ghcr[0]);
    assert!(at(&drift, GHCR_BINARY_LOCATION).is_empty(), "{drift:?}");
    assert_eq!(at(&drift, DOCKERIGNORE).len(), 1, "{drift:?}");
}

#[test]
fn the_check_reports_a_release_that_does_not_publish_the_image() {
    let dir = scaffolded();
    let text = read(&dir, DIST).replace(r#", "./publish-ghcr""#, "");
    put(&dir, DIST, &text);
    assert_eq!(at(&drift(&dir), PUBLISH_JOB_LOCATION).len(), 1);
}

#[test]
fn the_check_reports_a_wrapper_and_a_ci_job_that_do_not_use_the_spec() {
    let dir = scaffolded();
    let wrapper = read(&dir, PUBLISH_DEB)
        .replace("spec: packaging/deb/package.yml", "description: \"A web app\"");
    put(&dir, PUBLISH_DEB, &wrapper);
    let ci = read(&dir, CI_WORKFLOW).replace("spec: packaging/deb/package.yml", "app: web-app");
    put(&dir, CI_WORKFLOW, &ci);
    let drift = drift(&dir);
    assert_eq!(at(&drift, SPEC_LOCATION).len(), 1, "{drift:?}");
    let job = at(&drift, DEB_JOB_LOCATION);
    assert_eq!(job.len(), 1, "{drift:?}");
    assert!(job[0].contains("`spec: packaging/deb/package.yml`"), "{}", job[0]);
    assert!(!job[0].contains("deb-from-dist"), "{}", job[0]);
}

#[test]
fn the_check_reports_a_ci_yml_without_the_smoke_test() {
    let dir = scaffolded();
    put(&dir, CI_WORKFLOW, CI);
    let job = at(&drift(&dir), DEB_JOB_LOCATION).join("\n");
    assert!(job.contains("deb-from-dist to build the package"), "{job}");
    assert!(job.contains("deb-service-smoke to install and start it"), "{job}");
}

#[test]
fn a_capability_the_service_adds_is_not_drift() {
    let dir = scaffolded();
    let unit = read(&dir, "packaging/deb/web-app.service").replace(
        "CapabilityBoundingSet=\n",
        "AmbientCapabilities=CAP_NET_RAW\nCapabilityBoundingSet=CAP_NET_RAW\n",
    );
    put(&dir, "packaging/deb/web-app.service", &unit);
    assert!(drift(&dir).is_empty(), "{:?}", drift(&dir));
}

#[test]
fn service_waivers_are_only_unused_to_the_service_check() {
    let dir = scaffolded();
    let waivers = IndexMap::from([
        (DOCKERFILE_RUST_LOCATION.to_owned(), "r".to_owned()),
        (SPEC_LOCATION.to_owned(), "s".to_owned()),
        (DEB_JOB_LOCATION.to_owned(), "d".to_owned()),
    ]);
    let gate = check(dir.path(), &waivers, &[]).expect("check");
    assert!(gate.unused_waivers.is_empty(), "{:?}", gate.unused_waivers);
    let release = check_release(dir.path(), &waivers).expect("release");
    assert!(release.unused_waivers.is_empty(), "{:?}", release.unused_waivers);
    let service = check_with_service(dir.path(), &waivers, &[], None, true).expect("service");
    assert_eq!(service.unused_waivers.len(), 3, "{:?}", service.unused_waivers);
}

#[test]
fn image_references_split_into_tag_and_name() {
    assert_eq!(image_tag("rust:1.100.0-slim@sha256:ab"), Some("1.100.0-slim"));
    assert_eq!(image_tag("localhost:5000/rust:1.9"), Some("1.9"));
    assert_eq!(image_tag("localhost:5000/rust"), None);
    assert!(is_rust_image("docker.io/library/rust:1.100.0"));
    assert!(!is_rust_image("rustlang/other:1"));
    assert_eq!(ghcr_image("https://github.com/Acme/App.git"), Some("ghcr.io/acme/app".into()));
    assert_eq!(ghcr_image("https://gitlab.com/acme/app"), None);
}

#[test]
fn without_the_container_flag_a_service_ships_no_image() {
    let dir = project(PACKAGE);
    let options = ServiceOptions { container: false, ..WITH_IMAGE };
    scaffold_service(dir.path(), false, options, None).expect("scaffold");
    for rel in [DOCKERFILE, DOCKERIGNORE, DOCKER_WORKFLOW, GHCR_WORKFLOW.path] {
        assert!(!dir.path().join(rel).exists(), "{rel}");
    }
    assert!(!read(&dir, DIST).contains(&format!("\"{GHCR_PUBLISH_JOB}\"")));
    crate::scaffold(dir.path(), false).expect("foundation");
    std::fs::write(dir.path().join(crate::RELEASE_YML), "name: Release\n").expect("release.yml");
    let report = check_with_service(dir.path(), &IndexMap::new(), &[], None, false).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);

    // Asking for the image later adds it and widens the gate.
    scaffold_service(dir.path(), false, WITH_IMAGE, None).expect("scaffold");
    let report = check_with_service(dir.path(), &IndexMap::new(), &[], None, true).expect("check");
    assert!(report.drift.is_empty(), "{:?}", report.drift);
}

#[test]
fn a_gate_without_the_container_flag_fails_where_the_release_publishes_an_image() {
    let dir = scaffolded();
    let drift = collect(dir.path(), false).expect("collect");
    let messages = at(&drift, gates::ARGS_LOCATION);
    assert_eq!(messages.len(), 1, "{drift:?}");
    assert!(messages[0].contains("--rust --service --container"), "{messages:?}");
    assert_eq!(drift.len(), 1, "{drift:?}");
}

#[test]
fn a_virtual_workspaces_service_is_its_one_binary() {
    let dir = project("[workspace]\nmembers = [\"crates/*\"]\n");
    let member = |name: &str| {
        put(
            &dir,
            &format!("crates/{name}/Cargo.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
        );
        put(&dir, &format!("crates/{name}/src/main.rs"), "fn main() {}\n");
    };
    assert!(scaffold_service(dir.path(), false, WITH_IMAGE, None).is_err(), "no binary");
    member("web-app");
    scaffold_service(dir.path(), false, WITH_IMAGE, None).expect("scaffold");
    assert!(dir.path().join("packaging/deb/web-app.service").is_file());

    member("web-cli");
    let err = scaffold_service(dir.path(), false, WITH_IMAGE, None).expect_err("two binaries");
    let text = format!("{err:#}");
    assert!(text.contains("crates/web-app/Cargo.toml, crates/web-cli/Cargo.toml"), "{text}");
}

#[test]
fn an_image_that_lost_its_publish_job_still_needs_the_container_flag() {
    let dir = scaffolded();
    let dist = read(&dir, DIST).replace(", \"./publish-ghcr\"", "");
    assert!(!dist.contains("\"./publish-ghcr\""), "{dist}");
    put(&dir, DIST, &dist);
    let drift = collect(dir.path(), false).expect("collect");
    assert_eq!(at(&drift, gates::ARGS_LOCATION).len(), 1, "{drift:?}");
}

#[test]
fn a_forced_service_scaffold_does_not_drop_the_image() {
    let dir = scaffolded();
    let dist = read(&dir, DIST);
    let options = ServiceOptions { container: false, ..WITH_IMAGE };
    let err = scaffold_service(dir.path(), true, options, None).expect_err("refused");
    assert!(format!("{err:#}").contains("--container"), "{err:#}");
    assert_eq!(read(&dir, DIST), dist);
    scaffold_service(dir.path(), true, WITH_IMAGE, None).expect("scaffold --force");
}

#[test]
fn a_members_binary_is_built_by_package_and_the_roots_by_name_alone() {
    let build = |dir: &tempfile::TempDir, flags: &str| {
        for rel in [CI_WORKFLOW, DOCKERFILE, DOCKER_WORKFLOW] {
            let text = read(dir, rel);
            assert!(
                text.contains(&format!("cargo build --profile dist --locked {flags}")),
                "{rel}: {text}"
            );
        }
    };
    build(&scaffolded(), "--bin web-app");
    let dir = project("[workspace]\nmembers = [\"crates/web\"]\n");
    put(&dir, "crates/web/Cargo.toml", "[package]\nname = \"web\"\nversion = \"0.1.0\"\n");
    put(&dir, "crates/web/src/bin/webd.rs", "fn main() {}\n");
    scaffold_service(dir.path(), false, WITH_IMAGE, None).expect("scaffold");
    build(&dir, "--package web --bin webd");
}

#[cfg(unix)]
#[test]
fn an_image_wrapper_outside_the_repo_is_not_read() {
    let dir = project(PACKAGE);
    let outside = ops_core::test_utils::canonical_tempdir().expect("outside");
    std::fs::write(outside.path().join("w.yml"), GHCR_WORKFLOW.template).expect("write");
    std::os::unix::fs::symlink(outside.path().join("w.yml"), dir.path().join(GHCR_WORKFLOW.path))
        .expect("symlink");
    let err = collect(dir.path(), false).expect_err("refused");
    assert!(format!("{err:#}").contains("outside the repo"), "{err:#}");
}

#[test]
fn a_spec_for_another_binary_than_the_released_one_is_drift() {
    let dir = scaffolded();
    put(&dir, "src/main.rs", "");
    let manifest = read(&dir, crate::MANIFEST).replace("\"web-app\"", "\"web-next\"");
    put(&dir, crate::MANIFEST, &manifest);
    let found = drift(&dir);
    let messages = at(&found, "packaging/deb/package.yml:app");
    assert_eq!(messages.len(), 1, "{found:?}");
    assert!(messages[0].contains("`web-app`") && messages[0].contains("`web-next`"));
    put(&dir, SPEC, &read(&dir, SPEC).replace("app: web-app", "app: \"web-next\" # the binary"));
    let none: [&str; 0] = [];
    assert_eq!(at(&drift(&dir), "packaging/deb/package.yml:app"), none);

    // A second binary is in the archive too, so the spec may package it.
    put(&dir, "src/bin/web-worker.rs", "");
    put(&dir, SPEC, &read(&dir, SPEC).replace("\"web-next\"", "web-worker"));
    assert_eq!(at(&drift(&dir), "packaging/deb/package.yml:app"), none);
}

#[test]
fn a_spec_is_drift_when_the_package_builds_no_such_binary() {
    let dir = scaffolded();
    let manifest = read(&dir, crate::MANIFEST).replace("\"web-app\"", "\"web-core\"");
    put(&dir, crate::MANIFEST, &manifest);
    std::fs::remove_file(dir.path().join("src/main.rs")).expect("rm");
    assert_eq!(at(&drift(&dir), "packaging/deb/package.yml:app").len(), 1, "a library now");
    put(&dir, crate::MANIFEST, &manifest.replace("\"web-core\"", "\"web-app\""));
    assert_eq!(at(&drift(&dir), "packaging/deb/package.yml:app").len(), 1, "with its old name");

    let manifest = manifest.replace("[package]\n", "[package]\nautobins = false\n")
        + "\n[[bin]]\nname = \"web-next\"\npath = \"src/next.rs\"\n";
    put(&dir, crate::MANIFEST, &manifest);
    put(&dir, "src/bin/web-app.rs", "");
    assert_eq!(at(&drift(&dir), "packaging/deb/package.yml:app").len(), 1, "a leftover file");
}

#[cfg(unix)]
#[test]
fn a_ci_yml_outside_the_repo_is_not_read() {
    let dir = project(PACKAGE);
    let outside = ops_core::test_utils::canonical_tempdir().expect("outside");
    std::fs::rename(dir.path().join(CI_WORKFLOW), outside.path().join("ci.yml")).expect("move");
    std::os::unix::fs::symlink(outside.path().join("ci.yml"), dir.path().join(CI_WORKFLOW))
        .expect("symlink");
    let err = plan_service(dir.path(), false, WITH_IMAGE).expect_err("refused");
    assert!(format!("{err:#}").contains("outside the repo"), "{err:#}");
}
