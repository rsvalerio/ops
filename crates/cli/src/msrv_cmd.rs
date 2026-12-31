//! `ops msrv`: build the workspace on its declared `rust-version`.
//!
//! `clippy::incompatible_msrv` misses language features, so only compiling on the floor
//! covers both; `clippy.toml`'s `msrv` must agree with `Cargo.toml`.

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;

use anyhow::{bail, Context};

/// `--all-targets` so test and bench code is type-checked too.
const CHECK_ARGS: &[&str] = &["cargo", "check", "--workspace", "--all-features", "--all-targets"];

/// `ops msrv`: check clippy's `msrv` matches `rust-version`, then `cargo check` on that toolchain.
/// Passes when no `Cargo.toml` declares a `rust-version`.
///
/// # Errors
///
/// A `rust-version` that is malformed or that only a workspace member declares, a missing or
/// mismatched clippy `msrv`, or cargo or rustup failed to spawn.
pub fn run_msrv(root: &Path, install: bool, dry_run: bool) -> anyhow::Result<ExitCode> {
    let Some(version) = checked_msrv(root)? else {
        let mut out = std::io::stdout().lock();
        writeln!(out, "Cargo.toml declares no rust-version ([workspace.package] or [package])")?;
        if !is_workspace(root)? {
            writeln!(out, "nothing to check")?;
        } else if dry_run {
            let cargo = ops_core::subprocess::resolve_cargo_bin();
            writeln!(out, "{}", render(&cargo, &os(METADATA_ARGS)))?;
            writeln!(out, "then fails if a workspace member declares one")?;
        } else {
            refuse_member_rust_version(root)?;
            writeln!(out, "no workspace member declares one either; nothing to check")?;
        }
        return Ok(ExitCode::SUCCESS);
    };
    let rustup = ops_core::subprocess::resolve_rustup_bin();
    let mut steps: Vec<Vec<OsString>> = Vec::new();
    if install {
        steps.push(os(&["toolchain", "install", &version, "--profile", "minimal"]));
    }
    let mut check = os(&["run", &version]);
    check.extend(os(CHECK_ARGS));
    steps.push(check);

    let mut out = std::io::stdout().lock();
    writeln!(out, "rust-version {version} matches clippy.toml msrv; checking on {version}")?;
    for args in steps {
        if dry_run {
            writeln!(out, "{}", render(&rustup, &args))?;
            continue;
        }
        out.flush()?;
        let status = ops_core::subprocess::status_locked(
            Command::new(&rustup)
                .args(&args)
                .current_dir(root)
                // A parent cargo context would point the nested cargo at the wrong toolchain.
                .env_remove("CARGO")
                .env_remove("RUSTC"),
        )
        .with_context(|| format!("failed to spawn {}", render(&rustup, &args)))?;
        if !status.success() {
            writeln!(out, "{} failed ({status})", render(&rustup, &args))?;
            return Ok(ExitCode::FAILURE);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The declared floor, if any, after checking `clippy.toml` agrees with it.
fn checked_msrv(root: &Path) -> anyhow::Result<Option<String>> {
    let manifest_path = root.join("Cargo.toml");
    let manifest = std::fs::read_to_string(&manifest_path)
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let Some(declared) = declared_rust_version(&manifest)? else {
        return Ok(None);
    };
    let (clippy_file, configured) = clippy_msrv(root)?;
    match configured {
        Some(configured) if same_version(&declared, &configured) => Ok(Some(declared)),
        Some(configured) => bail!(
            "MSRV mismatch: Cargo.toml rust-version is {declared:?} but {clippy_file} msrv is \
             {configured:?}; set them equal"
        ),
        None => bail!(
            "{clippy_file} sets no msrv; add `msrv = {declared:?}` so clippy::incompatible_msrv \
             gates the same floor as the build"
        ),
    }
}

fn is_workspace(root: &Path) -> anyhow::Result<bool> {
    let manifest =
        std::fs::read_to_string(root.join("Cargo.toml")).context("reading Cargo.toml")?;
    let manifest: toml::Table = toml::from_str(&manifest).context("parsing Cargo.toml")?;
    Ok(manifest.contains_key("workspace"))
}

const METADATA_ARGS: &[&str] = &["metadata", "--no-deps", "--format-version", "1"];

/// Bound on `cargo metadata --no-deps`, which resolves nothing.
const METADATA_TIMEOUT: Duration = Duration::from_secs(60);

/// A `rust-version` only a member declares would go unchecked, so it is no pass.
fn refuse_member_rust_version(root: &Path) -> anyhow::Result<()> {
    let label = "cargo metadata --no-deps";
    let output = ops_core::subprocess::run_cargo(METADATA_ARGS, root, METADATA_TIMEOUT, label)
        .context("listing the workspace members")?;
    if !output.status.success() {
        bail!("{label} failed: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).with_context(|| {
            format!(
                "parsing {label}; if its output is over the capture cap, raise {}",
                ops_core::subprocess::OUTPUT_CAP_ENV
            )
        })?;
    let packages =
        metadata.get("packages").and_then(|p| p.as_array()).map_or(&[][..], Vec::as_slice);
    for package in packages {
        if let Some(version) = package.get("rust_version").and_then(|v| v.as_str()) {
            bail!(
                "{} declares rust-version {version:?}, but the root Cargo.toml declares none; \
                 set it in [workspace.package] and inherit it with `rust-version.workspace = true`",
                package.get("name").and_then(|n| n.as_str()).unwrap_or("a workspace member")
            );
        }
    }
    Ok(())
}

/// `rust-version` from `[workspace.package]`, else from `[package]`.
fn declared_rust_version(manifest: &str) -> anyhow::Result<Option<String>> {
    let doc: toml::Table = toml::from_str(manifest).context("parsing Cargo.toml")?;
    let rust_version = |table: Option<&toml::Value>| table?.get("rust-version").cloned();
    let Some(value) = rust_version(doc.get("workspace").and_then(|w| w.get("package")))
        .or_else(|| rust_version(doc.get("package")))
    else {
        return Ok(None);
    };
    let Some(version) = value.as_str() else {
        bail!("Cargo.toml rust-version must be a string such as \"1.85\", found {value}");
    };
    validate(version)?;
    Ok(Some(version.to_owned()))
}

/// The file clippy reads (`.clippy.toml` first, as clippy does) and its
/// `msrv`, if set.
fn clippy_msrv(root: &Path) -> anyhow::Result<(&'static str, Option<String>)> {
    for name in [".clippy.toml", "clippy.toml"] {
        let path = root.join(name);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        let doc: toml::Table = toml::from_str(&text).with_context(|| format!("parsing {name}"))?;
        let msrv = match doc.get("msrv") {
            None => None,
            Some(toml::Value::String(s)) => Some(s.clone()),
            Some(other) => bail!("{name} msrv must be a string such as \"1.85\", found {other}"),
        };
        return Ok((name, msrv));
    }
    Ok(("clippy.toml", None))
}

/// Only `digits(.digits){0,2}` reaches rustup as a toolchain name.
fn validate(version: &str) -> anyhow::Result<()> {
    let parts: Vec<&str> = version.split('.').collect();
    let well_formed = (1..=3).contains(&parts.len())
        && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if !well_formed {
        bail!("rust-version {version:?} is not a version such as \"1.85\" or \"1.85.1\"");
    }
    Ok(())
}

/// `1.85` and `1.85.0` name the same floor.
fn same_version(a: &str, b: &str) -> bool {
    let norm = |v: &str| {
        let mut parts: Vec<&str> = v.trim().split('.').collect();
        while parts.len() > 2 && parts.last() == Some(&"0") {
            parts.pop();
        }
        parts.join(".")
    };
    norm(a) == norm(b)
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn render(program: &OsString, args: &[OsString]) -> String {
    let words: Vec<String> =
        std::iter::once(program).chain(args).map(|a| a.to_string_lossy().into_owned()).collect();
    ops_core::subprocess::shell_join(&words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(cargo: &str, clippy: Option<(&str, &str)>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), cargo).unwrap();
        if let Some((name, text)) = clippy {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        dir
    }

    const WORKSPACE: &str = "[workspace.package]\nrust-version = \"1.85\"\n";

    #[test]
    fn reads_workspace_then_package_rust_version() {
        assert_eq!(declared_rust_version(WORKSPACE).unwrap().as_deref(), Some("1.85"));
        assert_eq!(
            declared_rust_version("[package]\nname = \"x\"\nrust-version = \"1.80.1\"\n")
                .unwrap()
                .as_deref(),
            Some("1.80.1")
        );
        let inherited = "[workspace.package]\nrust-version = \"1.90\"\n\
                         [package]\nrust-version.workspace = true\n";
        assert_eq!(declared_rust_version(inherited).unwrap().as_deref(), Some("1.90"));
    }

    #[test]
    fn no_rust_version_passes_without_reading_clippy_toml() {
        let dir = root("[package]\nname = \"x\"\n", None);
        assert_eq!(checked_msrv(dir.path()).unwrap(), None);
        assert_eq!(run_msrv(dir.path(), true, false).unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn a_rust_version_only_a_member_declares_is_an_error() {
        let dir = root("[workspace]\nresolver = \"2\"\nmembers = [\"crates/f*\"]\n", None);
        let member = dir.path().join("crates/foo");
        std::fs::create_dir_all(member.join("src")).unwrap();
        std::fs::write(member.join("src/lib.rs"), "").unwrap();
        let package = "[package]\nname = \"foo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
        std::fs::write(member.join("Cargo.toml"), package).unwrap();
        assert_eq!(run_msrv(dir.path(), false, false).unwrap(), ExitCode::SUCCESS);
        let declared = format!("{package}rust-version = \"1.85\"\n");
        std::fs::write(member.join("Cargo.toml"), declared).unwrap();
        let err = run_msrv(dir.path(), false, false).unwrap_err().to_string();
        assert!(err.contains("foo") && err.contains("[workspace.package]"), "{err}");
    }

    #[test]
    fn malformed_rust_version_is_an_error() {
        for bad in ["stable", "1.85; rm -rf /", "1..2", "1.2.3.4", ""] {
            let manifest = format!("[package]\nrust-version = {bad:?}\n");
            assert!(declared_rust_version(&manifest).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn matching_clippy_msrv_passes() {
        let dir = root(WORKSPACE, Some(("clippy.toml", "msrv = \"1.85.0\"\n")));
        assert_eq!(checked_msrv(dir.path()).unwrap().as_deref(), Some("1.85"));
    }

    #[test]
    fn dot_clippy_toml_takes_precedence() {
        let dir = root(WORKSPACE, Some((".clippy.toml", "msrv = \"1.85\"\n")));
        std::fs::write(dir.path().join("clippy.toml"), "msrv = \"1.70\"\n").unwrap();
        assert_eq!(checked_msrv(dir.path()).unwrap().as_deref(), Some("1.85"));
    }

    #[test]
    fn mismatched_clippy_msrv_fails() {
        let dir = root(WORKSPACE, Some(("clippy.toml", "msrv = \"1.84\"\n")));
        let err = checked_msrv(dir.path()).unwrap_err().to_string();
        assert!(err.contains("MSRV mismatch"), "{err}");
    }

    #[test]
    fn unset_clippy_msrv_fails() {
        for clippy in [None, Some(("clippy.toml", "too-many-lines-threshold = 80\n"))] {
            let dir = root(WORKSPACE, clippy);
            let err = checked_msrv(dir.path()).unwrap_err().to_string();
            assert!(err.contains("sets no msrv"), "{err}");
        }
    }

    #[test]
    fn same_version_ignores_trailing_zero_patch() {
        assert!(same_version("1.85", "1.85.0"));
        assert!(same_version("1.85.0", "1.85"));
        assert!(!same_version("1.85", "1.85.1"));
        assert!(!same_version("1.8", "1.80"));
    }

    #[test]
    fn dry_run_checks_agreement_without_spawning() {
        let dir = root(WORKSPACE, Some(("clippy.toml", "msrv = \"1.85\"\n")));
        assert_eq!(run_msrv(dir.path(), true, true).unwrap(), ExitCode::SUCCESS);
        let bad = root(WORKSPACE, Some(("clippy.toml", "msrv = \"1.84\"\n")));
        assert!(run_msrv(bad.path(), false, true).is_err());
    }
}
