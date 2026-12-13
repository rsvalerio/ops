//! Tests for the crate-root surface: registration, the `has_issues` gate, schema and
//! the tool probe.

use super::*;

/// Drives `run_deps`, `ensure_tools` and `DepsProvider::provide` end to end, with a
/// shell script standing in for `$CARGO` and a stub provider in the registry.
mod command_path_tests {
    use super::*;
    use crate::test_support::{CwdGuard, EnvVarGuard};
    use ops_extension::{DataProviderSchema, DataRegistry};
    use serial_test::serial;

    /// A `$CARGO` stand-in running `body`; `exit 0` reports every tool installed.
    #[cfg(unix)]
    fn fake_cargo(dir: &std::path::Path, body: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let path = dir.join("fake-cargo");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write fake cargo");
        let mut perms = std::fs::metadata(&path).expect("metadata").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    }

    /// Yields a fixed JSON payload and records whether it ran in refresh mode.
    struct StubProvider {
        payload: serde_json::Value,
        saw_refresh: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl DataProvider for StubProvider {
        fn name(&self) -> &'static str {
            DATA_PROVIDER_NAME
        }

        fn provide(&self, ctx: &mut Context) -> Result<serde_json::Value, DataProviderError> {
            self.saw_refresh.store(ctx.is_refreshing(), std::sync::atomic::Ordering::SeqCst);
            Ok(self.payload.clone())
        }

        fn schema(&self) -> DataProviderSchema {
            DataProviderSchema::new("stub", vec![])
        }
    }

    /// Registry carrying a stub `deps` provider plus the flag it sets.
    fn stub_registry(
        payload: serde_json::Value,
    ) -> (DataRegistry, std::sync::Arc<std::sync::atomic::AtomicBool>) {
        let saw_refresh = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut registry = DataRegistry::new();
        let _ = registry.register(
            DATA_PROVIDER_NAME,
            Box::new(StubProvider { payload, saw_refresh: std::sync::Arc::clone(&saw_refresh) }),
        );
        (registry, saw_refresh)
    }

    fn clean_report_json() -> serde_json::Value {
        serde_json::to_value(DepsReport::default()).expect("serialize default report")
    }

    fn advisory_report_json() -> serde_json::Value {
        serde_json::to_value(DepsReport {
            deny: DenyResult {
                advisories: vec![AdvisoryEntry {
                    id: "RUSTSEC-2024-0001".into(),
                    package: "openssl".into(),
                    severity: "error".into(),
                    title: "buffer overflow".into(),
                }],
                ..Default::default()
            },
            ..Default::default()
        })
        .expect("serialize advisory report")
    }

    #[cfg(unix)]
    #[test]
    #[serial]
    fn run_deps_returns_ok_for_a_clean_report() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), "exit 0"));
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        let (registry, _) = stub_registry(clean_report_json());
        run_deps(&registry, &DepsOptions::new(false)).expect("clean report must return Ok");
    }

    /// `--check` must run `cargo deny` fresh: the stub payload carries an actionable
    /// advisory, and `upgrade` reports as not installed.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn run_deps_check_needs_no_cargo_edit_and_bypasses_the_provider() {
        let dir = tempfile::tempdir().expect("tempdir");
        let log = dir.path().join("calls");
        let script = format!(
            r#"echo "$*" >> '{}'
case "$1" in
  upgrade) exit 101 ;;
  deny) exit 0 ;;
  machete) exit 101 ;;
  *) exit 0 ;;
esac"#,
            log.display()
        );
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), &script));
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        let (registry, _) = stub_registry(advisory_report_json());
        run_deps(&registry, &DepsOptions::new(false).with_check(true))
            .expect("a clean cargo deny must pass the check without cargo-edit");

        let calls = std::fs::read_to_string(&log).expect("cargo must have been invoked");
        assert!(
            !calls.lines().any(|l| l.starts_with("upgrade")),
            "check mode must never invoke cargo upgrade: {calls}"
        );
        assert!(
            calls.lines().any(|l| l.starts_with("deny ") && l.ends_with(" check")),
            "check mode must run cargo deny check: {calls}"
        );
    }

    /// One check per `[cargo] workspaces` entry, each in its own directory.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn run_deps_check_runs_in_every_configured_workspace() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().canonicalize().expect("canonicalize tempdir");
        std::fs::create_dir(root.join("fuzz")).expect("mkdir fuzz");
        std::fs::write(root.join(".ops.toml"), "[cargo]\nworkspaces = [\".\", \"fuzz\"]\n")
            .expect("write .ops.toml");
        let log = root.join("calls");
        let script = format!(
            r#"case "$1" in
  deny) echo "$(pwd)" >> '{}'; exit 0 ;;
  machete) exit 101 ;;
  *) exit 0 ;;
esac"#,
            log.display()
        );
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(&root, &script));
        let _cwd = CwdGuard::new(&root).expect("CwdGuard");

        let (registry, _) = stub_registry(clean_report_json());
        run_deps(&registry, &DepsOptions::new(false).with_check(true))
            .expect("clean workspaces must pass");

        let dirs: Vec<std::path::PathBuf> = std::fs::read_to_string(&log)
            .expect("cargo deny must have run")
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| std::path::Path::new(l).canonicalize().expect("logged dir"))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        assert_eq!(dirs, [root.clone(), root.join("fuzz")]);
    }

    /// Every workspace is reported before the gate fails naming those with issues.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn run_deps_names_every_failing_workspace() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(dir.path().join("fuzz")).expect("mkdir fuzz");
        std::fs::write(dir.path().join(".ops.toml"), "[cargo]\nworkspaces = [\".\", \"fuzz\"]\n")
            .expect("write .ops.toml");
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), "exit 0"));
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        let (registry, _) = stub_registry(advisory_report_json());
        let err = run_deps(&registry, &DepsOptions::new(false))
            .expect_err("advisories in both workspaces must fail the gate");
        assert_eq!(err.to_string(), "dependency issues found in ., fuzz");
    }

    /// Guards the only path from `has_issues` to a non-zero exit.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn run_deps_errs_when_the_report_carries_an_actionable_advisory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), "exit 0"));
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        let (registry, _) = stub_registry(advisory_report_json());
        let err = run_deps(&registry, &DepsOptions::new(false))
            .expect_err("an actionable advisory must fail the gate");
        assert!(
            err.to_string().contains("dependency issues"),
            "expected the gate's bail, got: {err}"
        );
    }

    /// Without this, `--refresh` would silently serve the cached payload.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn run_deps_propagates_refresh_to_the_provider_context() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), "exit 0"));
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        let (registry, saw_refresh) = stub_registry(clean_report_json());
        run_deps(&registry, &DepsOptions::new(false)).expect("clean report must return Ok");
        assert!(
            !saw_refresh.load(std::sync::atomic::Ordering::SeqCst),
            "refresh must default to false"
        );

        let (registry, saw_refresh) = stub_registry(clean_report_json());
        run_deps(&registry, &DepsOptions::new(true)).expect("clean report must return Ok");
        assert!(
            saw_refresh.load(std::sync::atomic::Ordering::SeqCst),
            "opts.refresh must reach ctx.is_refreshing() at the provider"
        );
    }

    /// A cache from an older `ops` must fail naming the `--refresh` remedy, not with
    /// serde's missing-field error.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn run_deps_stale_cached_payload_names_the_report_and_refresh() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), "exit 0"));
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        // Persisted before `upgrades` existed.
        let stale = serde_json::json!({ "deny": DenyResult::default() });
        let (registry, _) = stub_registry(stale);

        let err = run_deps(&registry, &DepsOptions::new(false))
            .expect_err("an undecodable cached payload must surface");
        let chain = format!("{err:#}");
        assert!(
            chain.contains("dependency report payload"),
            "error must name the deps report payload; got: {chain}"
        );
        assert!(
            chain.contains("data cache"),
            "error must say the payload may come from the data cache; got: {chain}"
        );
        assert!(chain.contains("--refresh"), "error must point at --refresh; got: {chain}");
        assert!(
            chain.contains("upgrades"),
            "serde's own diagnosis must be preserved in the chain; got: {chain}"
        );
    }

    /// A registry failure names the provider being resolved.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn run_deps_provider_failure_names_the_deps_provider() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), "exit 0"));
        let _cwd = CwdGuard::new(dir.path()).expect("CwdGuard");

        // Empty registry: `get_or_provide` fails with `NotFound`.
        let registry = DataRegistry::new();
        let err = run_deps(&registry, &DepsOptions::new(false))
            .expect_err("a missing provider must surface");
        let chain = format!("{err:#}");
        assert!(
            chain.contains(DATA_PROVIDER_NAME) && chain.contains("data provider"),
            "error must name the deps data provider; got: {chain}"
        );
    }

    /// A non-zero probe exit reports the tool missing with its `cargo install` hint.
    /// The probe dir is an argument, so no `CwdGuard` is needed.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn ensure_tools_reports_the_missing_tool_with_an_install_hint() {
        let dir = tempfile::tempdir().expect("tempdir");
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), "exit 101"));

        let err =
            ensure_tools(dir.path()).expect_err("a failing probe must report the tool as missing");
        let msg = err.to_string();
        assert!(
            msg.contains("cargo upgrade is not installed"),
            "must name the first missing tool: {msg}"
        );
        assert!(msg.contains("cargo install cargo-edit"), "must carry the install hint: {msg}");
    }

    /// The process stays in the crate dir while the probe targets a tempdir, so a probe
    /// resolved against the CWD fails here.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn ensure_tools_probes_in_the_directory_it_is_given() {
        let dir = tempfile::tempdir().expect("tempdir");
        let probe_dir = dir.path().canonicalize().expect("canonicalize tempdir");
        let record = dir.path().join("probe-cwd");
        let _cargo = EnvVarGuard::set(
            "CARGO",
            fake_cargo(dir.path(), &format!("pwd >> '{}'\nexit 0", record.display())),
        );

        ensure_tools(&probe_dir).expect("probes exiting 0 report every tool as installed");

        let logged = std::fs::read_to_string(&record).expect("the probe must have run");
        assert!(
            logged.lines().count() == REQUIRED_CARGO_TOOLS.len()
                && logged.lines().all(|line| std::path::Path::new(line) == probe_dir),
            "every probe must run in {}; got: {logged}",
            probe_dir.display()
        );
    }

    /// The real `DepsProvider::provide` output must decode as `run_deps` decodes it,
    /// which hand-built reports in `types/tests.rs` cannot check.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn deps_provider_output_round_trips_into_a_deps_report() {
        let dir = tempfile::tempdir().expect("tempdir");
        // Dispatch on the subcommand, which `run_cargo` passes first.
        let script = r#"case "$1" in
  upgrade)
    printf 'name   old req compatible latest  new req note\n'
    printf '====   ======= ========== ======  ======= ====\n'
    printf 'clap   3.0.0   3.2.25     4.6.0   3.2.25  incompatible\n'
    printf 'serde  1.0.100 1.0.228    1.0.228 1.0.228\n'
    exit 0 ;;
  deny) exit 0 ;;
  machete)
    # Real cargo-machete misparses its args when CARGO_PKG_NAME is set.
    [ -n "$CARGO_PKG_NAME" ] && exit 2
    [ "$2" = "--version" ] && exit 0
    printf 'cargo-machete found the following unused dependencies in this directory:\n'
    printf 'app -- ./Cargo.toml:\n\tserde\n'
    exit 1 ;;
  *) exit 0 ;;
esac"#;
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), script));
        // Set as it is when cargo launched `ops`; machete must not see it.
        let _pkg = EnvVarGuard::set("CARGO_PKG_NAME", "ops");

        let mut ctx = Context::new(
            std::sync::Arc::new(ops_core::config::Config::empty()),
            dir.path().to_path_buf(),
        );
        let value = DepsProvider
            .provide(&mut ctx)
            .expect("provider must succeed against a well-formed cargo");

        let report: DepsReport =
            serde_json::from_value(value).expect("provider JSON must decode as a DepsReport");
        assert_eq!(report.upgrades.compatible.len(), 1);
        assert_eq!(report.upgrades.compatible[0].name, "serde");
        assert_eq!(report.upgrades.incompatible.len(), 1);
        assert_eq!(report.upgrades.incompatible[0].name, "clap");
        assert!(report.deny.advisories.is_empty(), "expected empty: {:?}", report.deny.advisories);
        let UnusedDepsResult::Checked { entries } = &report.unused else {
            panic!("an installed cargo-machete must run: {:?}", report.unused);
        };
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].dependency, "serde");
        assert!(!has_issues(&report), "a clean deny run must pass the gate, unused deps included");
    }

    /// A failing machete probe records the check as skipped and never spawns it.
    #[cfg(unix)]
    #[test]
    #[serial]
    fn deps_provider_skips_unused_check_when_machete_is_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let record = dir.path().join("machete-calls");
        let script = format!(
            r#"case "$1" in
  machete) echo "$@" >> '{}'; exit 101 ;;
  *) exit 0 ;;
esac"#,
            record.display()
        );
        let _cargo = EnvVarGuard::set("CARGO", fake_cargo(dir.path(), &script));

        let mut ctx = Context::new(
            std::sync::Arc::new(ops_core::config::Config::empty()),
            dir.path().to_path_buf(),
        );
        let value = DepsProvider
            .provide(&mut ctx)
            .expect("a missing optional tool must not fail the provider");
        let report: DepsReport = serde_json::from_value(value).expect("decode");
        assert_eq!(report.unused, UnusedDepsResult::NotInstalled);
        let calls = std::fs::read_to_string(&record).expect("probe ran");
        assert_eq!(calls.trim(), "machete --version", "only the probe may run");
    }
}

/// The reported tools are the probed ones — edit and deny
/// required, machete optional — plus cargo itself.
#[test]
fn external_tools_mirror_the_probed_tool_table() {
    let tools: Vec<(String, bool)> =
        external_tools().into_iter().map(|t| (t.binary, t.optional)).collect();
    assert_eq!(
        tools,
        [
            ("cargo".to_string(), false),
            ("cargo-upgrade".to_string(), false),
            ("cargo-deny".to_string(), false),
            ("cargo-machete".to_string(), true),
        ]
    );
    let upgrade = &external_tools()[1];
    assert_eq!(upgrade.install, "cargo install cargo-edit");
}

mod extension_tests {
    use super::*;

    /// Spawns the absolute `current_exe()` binary, renders as `ops deps`, non-exclusive.
    #[test]
    fn registered_deps_spawns_absolute_ops_and_displays_as_ops() {
        use ops_core::config::CommandSpec;
        use ops_extension::Extension as _;

        let mut registry = ops_extension::CommandRegistry::new();
        DepsExtension.register_commands(&mut registry);

        let Some(CommandSpec::Exec(exec)) = registry.get("deps") else {
            panic!("deps must be registered as an Exec spec");
        };
        assert!(
            std::path::Path::new(&exec.program).is_absolute(),
            "deps must spawn an absolute current_exe()-derived program, got {:?}",
            exec.program
        );
        assert_eq!(exec.display_cmd(), "ops deps");
        assert_eq!(exec.args, vec!["deps".to_string()]);
        assert!(!exec.exclusive, "deps only reads, so it may overlap other steps");
    }

    ops_extension::test_datasource_extension!(
        DepsExtension,
        name: "deps",
        data_provider: "deps"
    );
}

mod user_config_tests {
    use super::*;
    use serial_test::serial;

    /// `build_user_context` must read the user's `.ops.toml`, not `Config::empty()`.
    #[test]
    #[serial]
    fn build_user_context_loads_stack_from_local_ops_toml() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join(".ops.toml"), "stack = \"rust\"\n")
            .expect("write .ops.toml");
        let _cwd = crate::test_support::CwdGuard::new(dir.path()).expect("CwdGuard");
        // An ambient `OPS__STACK` would override the written `.ops.toml`.
        let _stack = crate::test_support::EnvVarGuard::unset("OPS__STACK");

        let ctx = build_user_context().expect("build_user_context");

        assert_eq!(
            ctx.config().stack.as_deref(),
            Some("rust"),
            "Context.config must carry stack from the loaded user config"
        );
    }
}

/// `warning` is actionable on the strict gate and not on the relaxed bans gate.
#[test]
fn has_issues_warning_is_actionable_only_on_strict_gate() {
    // Strict gate (advisories): warning => actionable.
    let strict = DepsReport {
        deny: DenyResult {
            advisories: vec![AdvisoryEntry {
                id: "X".into(),
                package: "a".into(),
                severity: "warning".into(),
                title: "t".into(),
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&strict), "strict gate: warning must be actionable");

    // Relaxed gate (bans): warning => not actionable.
    let relaxed = DepsReport {
        deny: DenyResult {
            bans: vec![BanEntry(DenyEntry {
                package: "a".into(),
                message: "duplicate".into(),
                severity: "warning".into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(!has_issues(&relaxed), "relaxed gate (bans): warning must be informational");
}

/// Gate and renderer must agree for every severity the crate can produce, including
/// the `<missing-severity>` sentinel and an unknown value.
#[test]
fn gate_and_renderer_agree_on_every_severity() {
    use crate::format::SeverityClass;
    use crate::parse::MISSING_SEVERITY_SENTINEL;
    use ops_core::report::ReportStatus;

    // (severity, actionable on the strict gate, actionable on the relaxed
    // bans gate, rendered status)
    let cases: &[(&str, bool, bool, ReportStatus)] = &[
        ("error", true, true, ReportStatus::Error),
        ("warning", true, false, ReportStatus::Warning),
        ("note", false, false, ReportStatus::Info),
        ("help", false, false, ReportStatus::Info),
        ("info", false, false, ReportStatus::Info),
        (MISSING_SEVERITY_SENTINEL, true, true, ReportStatus::Error),
        ("critical", true, true, ReportStatus::Error),
    ];

    for &(severity, strict, relaxed, status) in cases {
        assert_eq!(
            severity_is_actionable(severity, false, &mut false),
            strict,
            "strict gate disagreed for severity {severity:?}"
        );
        assert_eq!(
            severity_is_actionable(severity, true, &mut false),
            relaxed,
            "relaxed (bans) gate disagreed for severity {severity:?}"
        );
        assert_eq!(
            SeverityClass::classify(severity).report_status(),
            status,
            "renderer disagreed for severity {severity:?}"
        );
        // Rendered error must fail the strict gate; rendered info must not.
        if status == ReportStatus::Error {
            assert!(
                severity_is_actionable(severity, false, &mut false),
                "renderer says Error but the gate passes for severity {severity:?}"
            );
        }
        if status == ReportStatus::Info {
            assert!(
                !severity_is_actionable(severity, false, &mut false),
                "renderer says Info but the gate fails for severity {severity:?}"
            );
        }
    }
}

#[test]
fn has_issues_clean_report() {
    let report = DepsReport::default();
    assert!(!has_issues(&report));
}

#[test]
fn has_issues_advisory_error() {
    let report = DepsReport {
        deny: DenyResult {
            advisories: vec![AdvisoryEntry {
                id: "RUSTSEC-2024-0001".into(),
                package: "foo".into(),
                severity: "error".into(),
                title: "bad".into(),
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report));
}

#[test]
fn has_issues_advisory_warning() {
    let report = DepsReport {
        deny: DenyResult {
            advisories: vec![AdvisoryEntry {
                id: "RUSTSEC-2024-0002".into(),
                package: "bar".into(),
                severity: "warning".into(),
                title: "meh".into(),
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report));
}

#[test]
fn has_issues_advisory_info_not_actionable() {
    let report = DepsReport {
        deny: DenyResult {
            advisories: vec![AdvisoryEntry {
                id: "RUSTSEC-2024-0003".into(),
                package: "baz".into(),
                severity: "info".into(),
                title: "fyi".into(),
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(!has_issues(&report));
}

/// An unknown severity (e.g. a future `critical`) fails the gate.
#[test]
fn has_issues_unknown_severity_fails_closed() {
    let report = DepsReport {
        deny: DenyResult {
            advisories: vec![AdvisoryEntry {
                id: "RUSTSEC-2024-0099".into(),
                package: "x".into(),
                severity: "critical".into(),
                title: "future severity".into(),
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report), "unknown severities must be treated as actionable");
}

/// Drift across all four sections still yields a single warn line.
#[test]
fn has_issues_warns_once_across_unknown_severities() {
    let unknown = |package: &str| DenyEntry {
        package: package.to_string(),
        message: "unrecognised".to_string(),
        severity: "critical".to_string(),
    };
    let report = DepsReport {
        deny: DenyResult {
            advisories: (0..3)
                .map(|i| AdvisoryEntry {
                    id: format!("RUSTSEC-2024-000{i}"),
                    package: format!("adv-{i}"),
                    severity: "critical".into(),
                    title: "future severity".into(),
                })
                .collect(),
            licenses: vec![LicenseEntry(unknown("lic-a")), LicenseEntry(unknown("lic-b"))],
            bans: vec![BanEntry(unknown("ban-a")), BanEntry(unknown("ban-b"))],
            sources: vec![SourceEntry(unknown("src-a"))],
            ..Default::default()
        },
        ..Default::default()
    };

    let (logs, actionable) =
        crate::test_support::capture_tracing(tracing::Level::WARN, || has_issues(&report));

    assert!(actionable, "unknown severities must fail the gate");
    assert_eq!(
        logs.matches("unknown cargo-deny severity").count(),
        1,
        "one drift warn per has_issues call, not per entry; got: {logs}"
    );
}

#[test]
fn has_issues_license_error() {
    let report = DepsReport {
        deny: DenyResult {
            licenses: vec![LicenseEntry(DenyEntry {
                package: "evil".into(),
                message: "rejected".into(),
                severity: "error".into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report));
}

#[test]
fn has_issues_license_warning() {
    let report = DepsReport {
        deny: DenyResult {
            licenses: vec![LicenseEntry(DenyEntry {
                package: "sketchy".into(),
                message: "unclear".into(),
                severity: "warning".into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report));
}

/// Unused `[licenses]` allowances fail `--check` only at `error`.
#[test]
fn has_issues_unused_license_allowance_fails_only_at_error() {
    let report_at = |severity: &str| DepsReport {
        deny: DenyResult {
            unused_license_allowances: vec![LicenseEntry(DenyEntry {
                package: "0BSD".into(),
                message: "license was not encountered".into(),
                severity: severity.into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(!has_issues(&report_at("warning")));
    assert!(has_issues(&report_at("error")));
}

#[test]
fn has_issues_ban_error() {
    let report = DepsReport {
        deny: DenyResult {
            bans: vec![BanEntry(DenyEntry {
                package: "banned".into(),
                message: "not allowed".into(),
                severity: "error".into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report));
}

#[test]
fn has_issues_ban_warning_not_actionable() {
    let report = DepsReport {
        deny: DenyResult {
            bans: vec![BanEntry(DenyEntry {
                package: "dup".into(),
                message: "duplicate".into(),
                severity: "warning".into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(!has_issues(&report));
}

/// On the relaxed bans gate only `warning` is relaxed; unknown severities still fail.
#[test]
fn has_issues_ban_critical_severity_fails_closed() {
    let report = DepsReport {
        deny: DenyResult {
            bans: vec![BanEntry(DenyEntry {
                package: "dangerous".into(),
                message: "critical ban".into(),
                severity: "critical".into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report), "unknown ban severities must be treated as actionable");
}

#[test]
fn has_issues_source_error() {
    let report = DepsReport {
        deny: DenyResult {
            sources: vec![SourceEntry(DenyEntry {
                package: "untrusted".into(),
                message: "bad source".into(),
                severity: "error".into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report));
}

#[test]
fn has_issues_source_warning() {
    let report = DepsReport {
        deny: DenyResult {
            sources: vec![SourceEntry(DenyEntry {
                package: "sketchy".into(),
                message: "underspecified".into(),
                severity: "warning".into(),
            })],
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(has_issues(&report));
}

#[test]
fn schema_has_expected_fields() {
    use ops_extension::DataProvider;
    let schema = DepsProvider.schema();
    assert_eq!(schema.fields.len(), 8);
    let field_names: Vec<&str> = schema.fields.iter().map(|f| f.name).collect();
    assert!(field_names.contains(&"upgrades.compatible"));
    assert!(field_names.contains(&"upgrades.incompatible"));
    assert!(field_names.contains(&"deny.advisories"));
    assert!(field_names.contains(&"deny.licenses"));
    assert!(field_names.contains(&"deny.unused_license_allowances"));
    assert!(field_names.contains(&"deny.bans"));
    assert!(field_names.contains(&"deny.sources"));
    assert!(field_names.contains(&"unused"));
}

/// Unused dependencies are a warning row, never a gate failure.
#[test]
fn has_issues_ignores_unused_dependencies() {
    let report = DepsReport {
        unused: UnusedDepsResult::Checked {
            entries: vec![UnusedDepEntry {
                package: "app".into(),
                manifest_path: "./Cargo.toml".into(),
                dependency: "serde".into(),
            }],
        },
        ..Default::default()
    };
    assert!(!has_issues(&report));
}

/// A hung probe times out with a clear error instead of blocking.
#[cfg(unix)]
#[test]
#[serial_test::serial]
fn check_tool_in_times_out_on_hung_probe() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let fake = dir.path().join("cargo");
    // `exec` so SIGKILL reaches sleep; otherwise it holds the pipes open and masks the
    // timeout.
    std::fs::write(&fake, "#!/bin/sh\nexec sleep 30\n").unwrap();
    let mut perms = std::fs::metadata(&fake).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&fake, perms).unwrap();

    let tool = CargoTool {
        subcommand: "probe-test",
        install_crate: "cargo-probe-test",
        probe_args: &["probe-test", "--version"],
        strip_env: &[],
    };

    let _cargo = crate::test_support::EnvVarGuard::set("CARGO", &fake);
    let _timeout = crate::test_support::EnvVarGuard::set(ops_core::subprocess::TIMEOUT_ENV, "1");

    let err =
        check_tool_in(&tool, dir.path()).expect_err("hung probe must error rather than block");
    let msg = format!("{err}");
    assert!(
        msg.contains("timed out") || msg.contains("wedged"),
        "expected timeout-shaped error, got: {msg}"
    );
}

#[test]
fn provide_error_preserves_source_chain() {
    use ops_extension::DataProviderError;

    let root = std::io::Error::new(std::io::ErrorKind::NotFound, "cargo not found");
    let wrapped: anyhow::Error = anyhow::Error::from(root);
    let with_context: anyhow::Error = wrapped.context("cargo upgrade failed");
    let provider_err = DataProviderError::from(with_context);

    let err: &dyn std::error::Error = &provider_err;
    assert!(err.source().is_some(), "DataProviderError must preserve the error source chain");
}
