//! External binaries a resolved step needs on `PATH`, for the `tools` list
//! of `ops explain --json`. Derived statically from each step's expanded
//! program and args; only the opt-in [`installed_version`] spawns anything.
//! A program given as a path is not reported, and a shell script is opaque:
//! only `sh` is.

use std::process::Command;
use std::time::Duration;

use ops_core::config::ExecCommandSpec;

/// One external binary a step needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    /// The executable looked up on `PATH`.
    pub name: String,
    /// How to install it, when ops knows.
    pub install: Option<String>,
    /// The step still runs without it, skipping only what the tool backs.
    pub optional: bool,
}

impl Tool {
    fn required(name: impl Into<String>, install: Option<&str>) -> Self {
        Self { name: name.into(), install: install.map(str::to_string), optional: false }
    }
}

/// Cargo's own subcommands and aliases, which need no `cargo-<sub>` binary.
/// `clippy` and `fmt` are absent: they are binaries of rustup components.
const CARGO_BUILTINS: &[&str] = &[
    "add",
    "b",
    "bench",
    "build",
    "c",
    "check",
    "clean",
    "config",
    "d",
    "doc",
    "fetch",
    "fix",
    "generate-lockfile",
    "help",
    "info",
    "init",
    "install",
    "locate-project",
    "login",
    "logout",
    "metadata",
    "new",
    "owner",
    "package",
    "pkgid",
    "publish",
    "r",
    "read-manifest",
    "remove",
    "report",
    "rm",
    "run",
    "rustc",
    "rustdoc",
    "search",
    "t",
    "test",
    "tree",
    "uninstall",
    "update",
    "vendor",
    "verify-project",
    "version",
    "yank",
];

/// The tools one exec spec needs, given its expanded program and args.
pub fn exec_tools(spec: &ExecCommandSpec, program: &str, args: &[String]) -> Vec<Tool> {
    if spec.display_program.as_deref() == Some("ops") || program == "ops" {
        return args.first().map_or_else(Vec::new, |sub| ops_subcommand_tools(sub));
    }
    if program.contains(['/', '\\']) {
        return Vec::new();
    }
    let mut tools = vec![Tool::required(program, None)];
    if program == "cargo" {
        if let Some(plugin) = cargo_plugin(args) {
            tools.push(plugin);
        }
    }
    tools
}

/// The `cargo-<sub>` binary `cargo <args>` dispatches to, if any.
fn cargo_plugin(args: &[String]) -> Option<Tool> {
    let mut rest = args.iter().map(String::as_str);
    let mut sub = rest.next()?;
    if sub.starts_with('+') {
        sub = rest.next()?;
    }
    if sub.is_empty() || sub.starts_with('-') || CARGO_BUILTINS.contains(&sub) {
        return None;
    }
    let install = match sub {
        "clippy" => Some("rustup component add clippy"),
        "fmt" => Some("rustup component add rustfmt"),
        _ => None,
    };
    Some(Tool::required(format!("cargo-{sub}"), install))
}

/// Tools an `ops` subcommand spawns.
fn ops_subcommand_tools(sub: &str) -> Vec<Tool> {
    match sub {
        "sec" => vec![Tool::required("trivy", Some(crate::sec_cmd::TRIVY_INSTALL))],
        "secrets" => vec![
            Tool::required("git", None),
            Tool::required("gitleaks", Some(crate::secrets_cmd::GITLEAKS_INSTALL)),
        ],
        "bump" | "lint-commits" => vec![Tool::required("git", None)],
        // `rustup run <rust-version> cargo check …`.
        "msrv" => vec![
            Tool::required("rustup", Some("https://rustup.rs")),
            // `cargo metadata`, in a workspace whose root declares no `rust-version`. Which one this
            // is, the plan does not know, and an install list must not miss it.
            Tool::required("cargo", Some("https://rustup.rs")),
        ],
        "semver" => cargo_check_tools(&crate::cargo_check_cmd::SEMVER),
        "feature-matrix" => cargo_check_tools(&crate::cargo_check_cmd::FEATURE_MATRIX),
        #[cfg(feature = "stack-rust")]
        "deps" => ops_deps::external_tools()
            .into_iter()
            .map(|t| Tool { name: t.binary, install: Some(t.install), optional: t.optional })
            .collect(),
        _ => Vec::new(),
    }
}

fn cargo_check_tools(check: &crate::cargo_check_cmd::CargoCheck) -> Vec<Tool> {
    vec![
        Tool::required("cargo", None),
        Tool::required(check.binary(), Some(&check.install_command())),
    ]
}

/// Bounds a wedged tool (or cargo waiting on a lock) so it cannot hang
/// `explain`. `OPS_SUBPROCESS_TIMEOUT_SECS` overrides it.
const VERSION_PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Caps a first line that is not a version banner.
const MAX_VERSION_LEN: usize = 200;

/// The installed version of `tool`, from the first line of its `--version`, or
/// `None` when absent, failing, timed out or silent. A `cargo-<sub>` plugin is
/// probed as `cargo <sub> --version`, the way the plan invokes it.
pub fn installed_version(tool: &Tool) -> Option<String> {
    let mut cmd = tool.name.strip_prefix("cargo-").map_or_else(
        || {
            let mut cmd = Command::new(&tool.name);
            cmd.arg("--version");
            cmd
        },
        |sub| {
            let mut cmd = Command::new("cargo");
            cmd.args([sub, "--version"]).env_remove("CARGO_PKG_NAME");
            cmd
        },
    );
    let label = format!("{} --version", tool.name);
    let output = ops_core::subprocess::run_with_timeout(
        &mut cmd,
        ops_core::subprocess::default_timeout(VERSION_PROBE_TIMEOUT),
        &label,
    )
    .map_err(|e| tracing::debug!(tool = %tool.name, error = %e, "version probe failed"))
    .ok()?;
    if !output.status.success() {
        return None;
    }
    first_line(&output.stdout).or_else(|| first_line(&output.stderr))
}

fn first_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| l.chars().take(MAX_VERSION_LEN).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(program: &str, args: &[&str]) -> Vec<String> {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        let spec = ExecCommandSpec::new(program, args.clone());
        exec_tools(&spec, program, &args).into_iter().map(|t| t.name).collect()
    }

    #[test]
    fn cargo_plugins_are_reported_and_builtins_are_not() {
        assert_eq!(tools("cargo", &["build"]), ["cargo"]);
        assert_eq!(tools("cargo", &["t"]), ["cargo"]);
        assert_eq!(tools("cargo", &["nextest", "run"]), ["cargo", "cargo-nextest"]);
        assert_eq!(tools("cargo", &["+nightly", "fmt"]), ["cargo", "cargo-fmt"]);
        assert_eq!(tools("cargo", &["-q", "nextest"]), ["cargo"]);
        assert_eq!(tools("cargo", &[]), ["cargo"]);
    }

    #[test]
    fn path_programs_are_not_tools() {
        assert!(
            tools("./gradlew", &["build"]).is_empty(),
            "expected empty: {:?}",
            tools("./gradlew", &["build"])
        );
        assert!(
            tools("/usr/bin/env", &["true"]).is_empty(),
            "expected empty: {:?}",
            tools("/usr/bin/env", &["true"])
        );
        assert_eq!(tools("npm", &["test"]), ["npm"]);
    }

    #[test]
    fn ops_subcommands_report_what_they_spawn() {
        let spec = ExecCommandSpec::ops_subcommand("sec");
        let got = exec_tools(&spec, &spec.program, &spec.args);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, "trivy");
        assert!(got[0].install.as_deref().is_some_and(|i| i.contains("trivy")));
        assert!(
            tools("ops", &["end-of-file-fixer"]).is_empty(),
            "expected empty: {:?}",
            tools("ops", &["end-of-file-fixer"])
        );
        assert!(
            tools("ops", &["lint-actions"]).is_empty(),
            "expected empty: {:?}",
            tools("ops", &["lint-actions"])
        );
        assert_eq!(tools("ops", &["lint-commits"]), ["git"]);
        assert_eq!(tools("ops", &["secrets"]), ["git", "gitleaks"]);
        assert_eq!(tools("ops", &["bump", "--dry-run"]), ["git"]);
        assert_eq!(tools("ops", &["msrv"]), ["rustup", "cargo"]);
        assert_eq!(tools("ops", &["semver"]), ["cargo", "cargo-semver-checks"]);
        assert_eq!(tools("ops", &["feature-matrix"]), ["cargo", "cargo-hack"]);
        assert!(
            tools("ops", &["foundation"]).is_empty(),
            "expected empty: {:?}",
            tools("ops", &["foundation"])
        );
        assert!(
            tools("ops", &["doc-ids"]).is_empty(),
            "expected empty: {:?}",
            tools("ops", &["doc-ids"])
        );
        assert!(tools("ops", &[]).is_empty(), "expected empty: {:?}", tools("ops", &[]));
    }

    /// Serial: other tests swap the process cwd into temp dirs they then delete,
    /// and cargo fails to start from a vanished cwd.
    #[test]
    #[serial_test::serial]
    fn installed_version_reads_the_version_banner() {
        let cargo = installed_version(&Tool::required("cargo", None))
            .expect("cargo runs the test suite, so it is installed");
        assert!(cargo.starts_with("cargo "), "{cargo}");
        assert_eq!(installed_version(&Tool::required("ops-no-such-tool-2335", None)), None);
        assert_eq!(installed_version(&Tool::required("cargo-ops-no-such-plugin-2335", None)), None);
    }

    #[test]
    fn first_line_skips_blanks_and_caps_length() {
        assert_eq!(first_line(b"\n  trivy 0.58.1 \nextra").as_deref(), Some("trivy 0.58.1"));
        assert_eq!(first_line(b" \n"), None);
        let long = "v".repeat(MAX_VERSION_LEN * 2);
        assert_eq!(first_line(long.as_bytes()).map(|l| l.len()), Some(MAX_VERSION_LEN));
    }

    #[cfg(feature = "stack-rust")]
    #[test]
    fn deps_reports_its_cargo_plugins_with_machete_optional() {
        let spec = ExecCommandSpec::ops_subcommand("deps");
        let got = exec_tools(&spec, &spec.program, &spec.args);
        let machete = got.iter().find(|t| t.name == "cargo-machete").expect("machete listed");
        assert!(machete.optional);
        assert!(got.iter().any(|t| t.name == "cargo-deny" && !t.optional));
    }
}
