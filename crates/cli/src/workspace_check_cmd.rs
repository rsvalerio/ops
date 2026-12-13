//! `ops check-workspaces`: the nested workspaces in `[cargo] workspaces`
//! agree with the root one.
//!
//! A nested workspace (e.g. cargo-fuzz's `fuzz/`) resolves its own lockfile and
//! copies the root lints by hand; nothing keeps either in step. Two read-only
//! checks: shared crates must pin the root's `(name, version, source)` and edges,
//! and nested `[lints]` must equal root `[workspace.lints]` modulo
//! `[cargo] lint_exemptions`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context as _;

use ops_core::config::CargoSection;

/// Reads until two consecutive reads agree, so a concurrent cargo rewrite
/// becomes a retry rather than phantom drift.
const SNAPSHOT_ATTEMPTS: usize = 3;

/// The shared scan skip policy, so a vendored copy is never mapped as an
/// ambiguous package-name claim.
fn skip_dirs() -> Vec<&'static str> {
    ops_core::stack::scan_skip_dirs()
}

/// One `[[package]]` record of a lockfile.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct LockPkg {
    name: String,
    version: String,
    /// `None` is a path dependency; a different source is a different crate.
    source: Option<String>,
    /// As the lockfile spells them (`"toml"` or `"toml 0.8.23"`).
    deps: BTreeSet<String>,
}

impl LockPkg {
    fn triple(&self) -> (&str, &str, &str) {
        (self.name.as_str(), self.version.as_str(), self.source.as_deref().unwrap_or("local"))
    }
}

/// Read `path` until two consecutive reads agree. A symlink is refused unread.
fn snapshot(path: &Path) -> anyhow::Result<String> {
    let is_symlink = std::fs::symlink_metadata(path)
        .with_context(|| format!("reading {}", path.display()))?
        .file_type()
        .is_symlink();
    anyhow::ensure!(!is_symlink, "{}: is a symlink; refusing to follow it", path.display());
    for _ in 0..SNAPSHOT_ATTEMPTS {
        let a =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let b =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        if a == b {
            return Ok(a);
        }
    }
    anyhow::bail!("{}: changed under every read (is a cargo command running?)", path.display());
}

fn parse_toml(text: &str, path: &Path) -> anyhow::Result<toml::Table> {
    text.parse().with_context(|| format!("parsing {}", path.display()))
}

fn parse_lock(text: &str, path: &Path) -> anyhow::Result<Vec<LockPkg>> {
    let table = parse_toml(text, path)?;
    let Some(packages) = table.get("package").and_then(toml::Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(packages.len());
    for pkg in packages {
        let Some(pkg) = pkg.as_table() else { continue };
        let (Some(name), Some(version)) = (
            pkg.get("name").and_then(toml::Value::as_str),
            pkg.get("version").and_then(toml::Value::as_str),
        ) else {
            anyhow::bail!("{}: a package record without a name or version", path.display());
        };
        let deps = pkg.get("dependencies").and_then(toml::Value::as_array).map_or_default(|deps| {
            deps.iter()
                .filter_map(toml::Value::as_str)
                .filter_map(|d| d.split_whitespace().next())
                .map(str::to_owned)
                .collect()
        });
        out.push(LockPkg {
            name: name.to_owned(),
            version: version.to_owned(),
            source: pkg.get("source").and_then(toml::Value::as_str).map(str::to_owned),
            deps,
        });
    }
    Ok(out)
}

fn package_name(manifest: &toml::Table) -> Option<&str> {
    manifest.get("package")?.get("name")?.as_str()
}

/// Required (non-optional, non-dev) dependency names, renames resolved to the
/// real crate name. Dev tables are skipped: lockfiles record them only for
/// a workspace's own members.
fn required_deps(manifest: &toml::Table, workspace_deps: Option<&toml::Table>) -> Vec<String> {
    let mut out = Vec::new();
    let mut visit = |table: &toml::Table| {
        for (key, spec) in table {
            let entry = spec.as_table();
            let optional = entry
                .is_some_and(|t| t.get("optional").and_then(toml::Value::as_bool) == Some(true));
            if optional {
                continue;
            }
            // Edges are recorded under the real name; an inherited entry renames only
            // if the workspace dependency does.
            let renamed =
                entry.and_then(|t| t.get("package")).and_then(toml::Value::as_str).or_else(|| {
                    let inherited =
                        entry?.get("workspace").and_then(toml::Value::as_bool) == Some(true);
                    if !inherited {
                        return None;
                    }
                    workspace_deps
                        .and_then(|w| w.get(key))
                        .and_then(toml::Value::as_table)?
                        .get("package")
                        .and_then(toml::Value::as_str)
                });
            out.push(renamed.unwrap_or(key).to_owned());
        }
    };
    if let Some(deps) = manifest.get("dependencies").and_then(toml::Value::as_table) {
        visit(deps);
    }
    if let Some(deps) = manifest.get("build-dependencies").and_then(toml::Value::as_table) {
        visit(deps);
    }
    if let Some(targets) = manifest.get("target").and_then(toml::Value::as_table) {
        for target in targets.values() {
            let Some(target) = target.as_table() else { continue };
            for table in ["dependencies", "build-dependencies"] {
                if let Some(deps) = target.get(table).and_then(toml::Value::as_table) {
                    visit(deps);
                }
            }
        }
    }
    out
}

/// `<group>.<key>` → normalised policy, so `"deny"` and `{ level = "deny" }`
/// compare equal.
fn lints_of(lints: Option<&toml::Value>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(lints) = lints.and_then(toml::Value::as_table) else { return out };
    for (key, value) in lints {
        match value {
            // A stray entry outside a group is compared as written, not ignored.
            toml::Value::Table(t) => {
                for (lint, value) in t {
                    out.insert(format!("{key}.{lint}"), policy(value));
                }
            }
            value => {
                out.insert(key.clone(), policy(value));
            }
        }
    }
    out
}

/// Level and priority at cargo's defaults; extra fields such as `check-cfg`
/// are part of the policy.
fn policy(value: &toml::Value) -> String {
    match value {
        toml::Value::String(level) => format!("{level} (priority 0)"),
        toml::Value::Table(t) => {
            let level = t.get("level").and_then(toml::Value::as_str).unwrap_or_default();
            let priority = t.get("priority").and_then(toml::Value::as_integer).unwrap_or(0);
            let mut extra: Vec<String> = t
                .iter()
                .filter(|(key, _)| key.as_str() != "level" && key.as_str() != "priority")
                .map(|(key, value)| format!("{key}={}", normalise(value)))
                .collect();
            extra.sort();
            let extra =
                if extra.is_empty() { String::new() } else { format!(" {}", extra.join(" ")) };
            format!("{level} (priority {priority}){extra}")
        }
        other => normalise(other),
    }
}

fn normalise(value: &toml::Value) -> String {
    match value {
        toml::Value::String(s) => format!("\"{s}\""),
        toml::Value::Table(t) => {
            let mut parts: Vec<String> =
                t.iter().map(|(k, v)| format!("{k}={}", normalise(v))).collect();
            parts.sort();
            format!("{{{}}}", parts.join(","))
        }
        toml::Value::Array(a) => {
            let mut parts: Vec<String> = a.iter().map(normalise).collect();
            parts.sort();
            format!("[{}]", parts.join(","))
        }
        other => other.to_string(),
    }
}

/// Every manifest under `root`, by package name. Symlinks are skipped unread;
/// a name with several claims is ambiguous and the caller skips it.
fn manifests_in(root: &Path) -> anyhow::Result<BTreeMap<String, Vec<PathBuf>>> {
    fn walk(
        dir: &Path,
        skip: &[&'static str],
        out: &mut BTreeMap<String, Vec<PathBuf>>,
    ) -> anyhow::Result<()> {
        let reading = || format!("reading {}", dir.display());
        for entry in std::fs::read_dir(dir).with_context(reading)? {
            let entry = entry.with_context(reading)?;
            let path = entry.path();
            let file_type =
                entry.file_type().with_context(|| format!("reading {}", path.display()))?;
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if file_type.is_dir() {
                if name.starts_with('.') || skip.contains(&name.as_ref()) {
                    continue;
                }
                walk(&path, skip, out)?;
            } else if name == "Cargo.toml" {
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading {}", path.display()))?;
                if let Ok(manifest) = text.parse::<toml::Table>() {
                    if let Some(name) = package_name(&manifest) {
                        out.entry(name.to_owned()).or_default().push(path);
                    }
                }
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    walk(root, &skip_dirs(), &mut out).with_context(|| format!("walking {}", root.display()))?;
    Ok(out)
}

/// Root lockfile indexes, repo manifests and root workspace deps, built once
/// for every nested workspace.
struct LockCtx<'a> {
    root_triples: BTreeSet<(&'a str, &'a str, &'a str)>,
    root_by_triple: BTreeMap<(&'a str, &'a str, &'a str), &'a LockPkg>,
    root_versions: BTreeMap<&'a str, Vec<&'a str>>,
    manifests: &'a BTreeMap<String, Vec<PathBuf>>,
    workspace_deps: Option<&'a toml::Table>,
}

fn check_lock(
    root: &Path,
    entry: &str,
    ctx: &LockCtx<'_>,
    out: &mut Vec<String>,
) -> anyhow::Result<()> {
    let nested_path = root.join(entry).join("Cargo.lock");
    let nested_pkgs = parse_lock(&snapshot(&nested_path)?, &nested_path)?;

    let root_triples = &ctx.root_triples;
    let root_by_triple = &ctx.root_by_triple;
    let root_versions = &ctx.root_versions;

    // Versions, one-directional: crates absent from the root are allowed.
    for pkg in &nested_pkgs {
        let Some(root_pins) = root_versions.get(pkg.name.as_str()) else { continue };
        if !root_triples.contains(&pkg.triple()) {
            let pins = root_pins.join(", ");
            out.push(format!(
                "{}: pins {} {} ({}), root Cargo.lock pins {}",
                entry,
                pkg.name,
                pkg.version,
                pkg.source.as_deref().unwrap_or("local"),
                pins
            ));
        }
    }

    let nested_by_triple: BTreeMap<(&str, &str, &str), &LockPkg> =
        nested_pkgs.iter().map(|p| (p.triple(), p)).collect();

    // No extra edge. Root-only edges are allowed: dev and inactive optional
    // deps are recorded only on the root side.
    for pkg in &nested_pkgs {
        let Some(root_pkg) = root_by_triple.get(&pkg.triple()) else { continue };
        for dep in &pkg.deps {
            if !root_pkg.deps.contains(dep) {
                out.push(format!(
                    "{}: {} {} records a dependency on {dep}, root does not",
                    entry, pkg.name, pkg.version
                ));
            }
        }
    }

    // No missing edge: a required dep of an in-repo crate must be an edge in
    // both lockfiles.
    for pkg in &nested_pkgs {
        if pkg.source.is_some() {
            continue;
        }
        if !root_triples.contains(&pkg.triple()) {
            continue;
        }
        let [manifest_path] = ctx.manifests.get(pkg.name.as_str()).map_or(&[][..], Vec::as_slice)
        else {
            continue;
        };
        let text = std::fs::read_to_string(manifest_path)
            .with_context(|| format!("reading {}", manifest_path.display()))?;
        let manifest = parse_toml(&text, manifest_path)?;
        for dep in required_deps(&manifest, ctx.workspace_deps) {
            let Some(root_record) = root_by_triple.get(&pkg.triple()) else { continue };
            if !root_record.deps.contains(&dep) {
                out.push(format!(
                    "{}: {} requires {dep}, root Cargo.lock records no such edge",
                    manifest_path.display(),
                    pkg.name
                ));
            }
            if !nested_by_triple.get(&pkg.triple()).is_some_and(|r| r.deps.contains(&dep)) {
                out.push(format!(
                    "{}: {} requires {dep}, {entry}/Cargo.lock records no such edge",
                    manifest_path.display(),
                    pkg.name
                ));
            }
        }
    }
    Ok(())
}

fn check_lints(
    root_lints: &BTreeMap<String, String>,
    root: &Path,
    entry: &str,
    exemptions: &BTreeMap<String, String>,
    out: &mut Vec<String>,
) -> anyhow::Result<()> {
    let nested_path = root.join(entry).join("Cargo.toml");
    let nested_manifest = parse_toml(&snapshot(&nested_path)?, &nested_path)?;
    let nested_lints = lints_of(nested_manifest.get("lints"));

    // An exemption licenses omitting the lint, not diverging from it.
    for (key, value) in root_lints {
        let nested_value = nested_lints.get(key);
        if let Some(reason) = exemptions.get(key) {
            if let Some(nested) = nested_value {
                out.push(format!(
                    "{entry}: {key} is exempt (\"{reason}\"), but its [lints] sets it to {nested} \
                     — drop the lint, or drop the exemption"
                ));
            }
            continue;
        }
        match nested_value {
            None => {
                out.push(format!(
                    "{entry}: root sets {key} = {value}, its [lints] does not set it"
                ));
            }
            Some(nested) if nested != value => {
                out.push(format!("{entry}: root sets {key} = {value}, its [lints] sets {nested}"));
            }
            Some(_) => {}
        }
    }

    // Exemptions do not apply here: that would license keeping a lint the
    // root dropped.
    for (key, value) in &nested_lints {
        if !root_lints.contains_key(key) {
            out.push(format!("{entry}: its [lints] sets {key} = {value}, root does not set it"));
        }
    }
    Ok(())
}

/// Runs `ops check-workspaces` in `root`, or describes it under `dry_run`.
///
/// # Errors
///
/// A lockfile or manifest cannot be read or parsed.
pub fn run_workspace_check(
    root: &Path,
    cargo: &CargoSection,
    w: &mut dyn Write,
) -> anyhow::Result<ExitCode> {
    let entries: Vec<&str> =
        cargo.workspaces().iter().map(String::as_str).filter(|e| *e != ".").collect();
    if entries.is_empty() {
        writeln!(w, "[cargo] workspaces names no extra workspace; nothing to check")?;
        return Ok(ExitCode::SUCCESS);
    }
    let mut findings = Vec::new();
    let root_lock = root.join("Cargo.lock");
    let root_pkgs = parse_lock(
        &snapshot(&root_lock).context(
            "the root Cargo.lock is the baseline every nested lockfile is checked against",
        )?,
        &root_lock,
    )?;
    let root_manifest_path = root.join("Cargo.toml");
    let root_manifest = parse_toml(&snapshot(&root_manifest_path)?, &root_manifest_path)?;
    let workspace_deps = root_manifest
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(toml::Value::as_table);
    let root_lints = lints_of(root_manifest.get("workspace").and_then(|w| w.get("lints")));
    let manifests = manifests_in(root)?;
    let root_triples: BTreeSet<(&str, &str, &str)> =
        root_pkgs.iter().map(LockPkg::triple).collect();
    let root_by_triple: BTreeMap<(&str, &str, &str), &LockPkg> =
        root_pkgs.iter().map(|p| (p.triple(), p)).collect();
    let root_versions: BTreeMap<&str, Vec<&str>> = {
        let mut map: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for pkg in &root_pkgs {
            map.entry(pkg.name.as_str()).or_default().push(&pkg.version);
        }
        map
    };
    let ctx = LockCtx {
        root_triples,
        root_by_triple,
        root_versions,
        manifests: &manifests,
        workspace_deps,
    };
    for &entry in &entries {
        check_lock(root, entry, &ctx, &mut findings)?;
        let exemptions: BTreeMap<String, String> = cargo
            .lint_exemptions
            .as_ref()
            .and_then(|map| map.get(entry))
            .map_or_default(|map| map.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
        check_lints(&root_lints, root, entry, &exemptions, &mut findings)?;
    }
    if findings.is_empty() {
        for entry in entries {
            writeln!(
                w,
                "{entry}/Cargo.lock agrees with Cargo.lock, and its [lints] with [workspace.lints]"
            )?;
        }
        return Ok(ExitCode::SUCCESS);
    }
    writeln!(w, "nested workspace drift:")?;
    for finding in &findings {
        writeln!(w, "  {finding}")?;
    }
    writeln!(w)?;
    writeln!(
        w,
        "Re-seed a lockfile:  cp Cargo.lock <workspace>/Cargo.lock, then run any cargo command \
         inside it. Copy a [lints] table across, or record the exemption under [cargo] \
         lint_exemptions with its reason."
    )?;
    Ok(ExitCode::FAILURE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::IndexMap;

    fn section(workspaces: &[&str], exemptions: &[(&str, &str, &str)]) -> CargoSection {
        CargoSection {
            workspaces: Some(workspaces.iter().map(|s| (*s).to_owned()).collect()),
            lint_exemptions: if exemptions.is_empty() {
                None
            } else {
                let mut map: IndexMap<String, IndexMap<String, String>> = IndexMap::new();
                for (ws, lint, reason) in exemptions {
                    map.entry((*ws).to_owned())
                        .or_default()
                        .insert((*lint).to_owned(), (*reason).to_owned());
                }
                Some(map)
            },
            ..CargoSection::default()
        }
    }

    /// Root crate `app` depends on `rand`; nested `fuzz-target` depends on `app`
    /// by path, so `rand` is shared.
    fn repo(dir: &Path, root_lock: &str, nested_lock: &str, nested_lints: &str) {
        std::fs::write(
            dir.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n\
             [workspace.lints.rust]\nunsafe_code = \"forbid\"\n\
             [workspace.lints.clippy]\nall = { level = \"deny\", priority = -1 }\n",
        )
        .unwrap();
        std::fs::write(dir.join("Cargo.lock"), root_lock).unwrap();
        std::fs::create_dir_all(dir.join("crates/app")).unwrap();
        std::fs::write(
            dir.join("crates/app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nrand = \"0.8\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("fuzz")).unwrap();
        std::fs::write(
            dir.join("fuzz/Cargo.toml"),
            format!("[workspace]\n\n[lints.rust]\n{nested_lints}"),
        )
        .unwrap();
        std::fs::write(dir.join("fuzz/Cargo.lock"), nested_lock).unwrap();
    }

    fn root_lock() -> String {
        "[[package]]\nname = \"app\"\nversion = \"0.1.0\"\ndependencies = [\"rand\"]\n\n\
         [[package]]\nname = \"rand\"\nversion = \"0.8.7\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\ndependencies = [\"rand_core\"]\n\n\
         [[package]]\nname = \"rand_core\"\nversion = \"0.6.4\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
            .to_owned()
    }

    fn agreeing_nested_lock() -> String {
        "[[package]]\nname = \"app\"\nversion = \"0.1.0\"\ndependencies = [\"rand\"]\n\n\
         [[package]]\nname = \"fuzz-target\"\nversion = \"0.1.0\"\n\n\
         [[package]]\nname = \"libfuzzer-sys\"\nversion = \"4.0.0\"\n\n\
         [[package]]\nname = \"rand\"\nversion = \"0.8.7\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\ndependencies = [\"rand_core\"]\n\n\
         [[package]]\nname = \"rand_core\"\nversion = \"0.6.4\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
            .to_owned()
    }

    fn agreeing_nested_lints() -> String {
        "unsafe_code = \"forbid\"\n".to_owned()
            + "[lints.clippy]\nall = { level = \"deny\", priority = -1 }\n"
    }

    fn run(dir: &Path, cargo: &CargoSection) -> (ExitCode, String) {
        let mut out = Vec::new();
        let code = run_workspace_check(dir, cargo, &mut out).unwrap();
        (code, String::from_utf8(out).unwrap())
    }

    #[test]
    fn an_agreeing_workspace_passes_and_names_it() {
        let dir = tempfile::tempdir().unwrap();
        repo(dir.path(), &root_lock(), &agreeing_nested_lock(), &agreeing_nested_lints());
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
        assert!(out.contains("fuzz/Cargo.lock agrees"), "{out}");
    }

    #[test]
    fn an_unparsable_nested_manifest_names_its_path() {
        let dir = tempfile::tempdir().unwrap();
        repo(dir.path(), &root_lock(), &agreeing_nested_lock(), &agreeing_nested_lints());
        std::fs::write(dir.path().join("fuzz/Cargo.toml"), "[workspace\n").unwrap();
        let mut out = Vec::new();
        let err =
            run_workspace_check(dir.path(), &section(&[".", "fuzz"], &[]), &mut out).unwrap_err();
        let expected = dir.path().join("fuzz").join("Cargo.toml");
        assert!(format!("{err:#}").contains(&expected.display().to_string()), "{err:#}");
    }

    #[test]
    fn an_unparsable_nested_lockfile_names_its_path() {
        let dir = tempfile::tempdir().unwrap();
        repo(dir.path(), &root_lock(), "[[package]\n", &agreeing_nested_lints());
        let mut out = Vec::new();
        let err =
            run_workspace_check(dir.path(), &section(&[".", "fuzz"], &[]), &mut out).unwrap_err();
        let expected = dir.path().join("fuzz").join("Cargo.lock");
        assert!(format!("{err:#}").contains(&expected.display().to_string()), "{err:#}");
    }

    #[test]
    fn no_extra_workspace_is_a_clean_no_op() {
        let dir = tempfile::tempdir().unwrap();
        let (code, out) = run(dir.path(), &section(&["."], &[]));
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
        assert!(out.contains("nothing to check"), "{out}");
    }

    #[test]
    fn a_shared_crate_at_another_version_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut nested = agreeing_nested_lock();
        nested = nested.replace(
            "name = \"rand\"\nversion = \"0.8.7\"",
            "name = \"rand\"\nversion = \"0.8.8\"",
        );
        repo(dir.path(), &root_lock(), &nested, &agreeing_nested_lints());
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::FAILURE, "{out}");
        assert!(out.contains("pins rand 0.8.8"), "{out}");
        assert!(out.contains("root Cargo.lock pins 0.8.7"), "{out}");
    }

    #[test]
    fn a_nested_only_edge_on_a_shared_crate_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let nested = agreeing_nested_lock().replace(
            "dependencies = [\"rand_core\"]",
            "dependencies = [\"rand_core\", \"getrandom\"]",
        );
        repo(dir.path(), &root_lock(), &nested, &agreeing_nested_lints());
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::FAILURE, "{out}");
        assert!(out.contains("records a dependency on getrandom, root does not"), "{out}");
    }

    #[test]
    fn a_required_dependency_missing_from_a_lockfile_edge_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        // Root `app` lost its manifest's `rand` edge; versions all agree.
        let root = root_lock().replace(
            "name = \"app\"\nversion = \"0.1.0\"\ndependencies = [\"rand\"]",
            "name = \"app\"\nversion = \"0.1.0\"",
        );
        repo(dir.path(), &root, &agreeing_nested_lock(), &agreeing_nested_lints());
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::FAILURE, "{out}");
        assert!(out.contains("app requires rand, root Cargo.lock records no such edge"), "{out}");
    }

    #[test]
    fn a_missing_lint_a_changed_lint_and_an_extra_lint_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let lints = "unsafe_code = \"allow\"\nmissing_docs = \"warn\"\n[lints.clippy]\nall = { level = \"deny\", priority = -1 }\n".to_owned();
        repo(dir.path(), &root_lock(), &agreeing_nested_lock(), &lints);
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::FAILURE, "{out}");
        assert!(
            out.contains("root sets rust.unsafe_code = forbid (priority 0), its [lints] sets allow (priority 0)"),
            "{out}"
        );
        assert!(out.contains("its [lints] sets rust.missing_docs"), "{out}");
    }

    #[test]
    fn a_lint_the_nested_tables_drop_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let lints = "unsafe_code = \"forbid\"\n".to_owned();
        repo(dir.path(), &root_lock(), &agreeing_nested_lock(), &lints);
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::FAILURE, "{out}");
        assert!(out.contains("clippy.all"), "{out}");
        assert!(out.contains("does not set it"), "{out}");
    }

    #[test]
    fn an_exemption_licenses_omitting_a_lint_but_not_setting_it() {
        let dir = tempfile::tempdir().unwrap();
        let lints = "unsafe_code = \"forbid\"\n".to_owned();
        repo(dir.path(), &root_lock(), &agreeing_nested_lock(), &lints);
        let cargo = section(&[".", "fuzz"], &[("fuzz", "clippy.all", "the reason")]);
        let (code, out) = run(dir.path(), &cargo);
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
        let lints = "unsafe_code = \"forbid\"\ndeprecated = \"allow\"\n[lints.clippy]\nall = { level = \"deny\", priority = -1 }\n".to_owned();
        repo(dir.path(), &root_lock(), &agreeing_nested_lock(), &lints);
        let (code, out) = run(dir.path(), &cargo);
        assert_eq!(code, ExitCode::FAILURE, "{out}");
        assert!(
            out.contains("clippy.all is exempt (\"the reason\"), but its [lints] sets it to"),
            "{out}"
        );
        assert!(out.contains("its [lints] sets rust.deprecated"), "{out}");
    }

    #[test]
    fn a_lint_the_root_dropped_is_reported_even_when_exempt() {
        let dir = tempfile::tempdir().unwrap();
        // An exemption licenses omitting, never keeping.
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Cargo.lock"), "version = 4\n").unwrap();
        std::fs::create_dir_all(dir.path().join("crates/app")).unwrap();
        std::fs::write(
            dir.path().join("crates/app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[workspace]\n\n[lints.rust]\nunsafe_code = \"forbid\"\nmissing_docs = \"warn\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("fuzz/Cargo.lock"), "version = 4\n").unwrap();
        let cargo = section(&[".", "fuzz"], &[("fuzz", "rust.missing_docs", "kept on purpose")]);
        let (code, out) = run(dir.path(), &cargo);
        assert_eq!(code, ExitCode::FAILURE, "{out}");
        assert!(
            out.contains(
                "its [lints] sets rust.missing_docs = warn (priority 0), root does not set it"
            ),
            "{out}"
        );
    }

    #[test]
    fn a_reflowed_lint_table_is_the_same_policy() {
        let dir = tempfile::tempdir().unwrap();
        let lints =
            "unsafe_code = \"forbid\"\n[lints.clippy]\nall = { priority = -1, level = \"deny\" }\n"
                .to_owned();
        repo(dir.path(), &root_lock(), &agreeing_nested_lock(), &lints);
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
    }

    #[test]
    fn a_shorthand_lint_and_its_table_form_are_the_same_policy() {
        let dir = tempfile::tempdir().unwrap();
        let lints = "unsafe_code = { level = \"forbid\" }\n[lints.clippy]\nall = { level = \"deny\", priority = -1 }\n".to_owned();
        repo(dir.path(), &root_lock(), &agreeing_nested_lock(), &lints);
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
    }

    #[test]
    fn a_renamed_dependency_is_required_under_its_crate_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("crates/app")).unwrap();
        std::fs::create_dir_all(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("crates/app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmy-serde = { package = \"serde\", version = \"1\" }\n",
        )
        .unwrap();
        let lock = "[[package]]\nname = \"app\"\nversion = \"0.1.0\"\ndependencies = [\"serde\"]\n"
            .to_owned();
        std::fs::write(dir.path().join("Cargo.lock"), &lock).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[workspace]\n\n[lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("fuzz/Cargo.lock"), &lock).unwrap();
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
    }

    #[test]
    fn a_symlinked_manifest_is_skipped_unread() {
        let dir = tempfile::tempdir().unwrap();
        // The walk must skip `decoy/Cargo.toml`, a symlink out of the repo.
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Cargo.lock"), "version = 4\n").unwrap();
        std::fs::create_dir_all(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[workspace]\n\n[lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("fuzz/Cargo.lock"), "version = 4\n").unwrap();
        std::fs::create_dir_all(dir.path().join("decoy")).unwrap();
        std::os::unix::fs::symlink("/", dir.path().join("decoy/Cargo.toml")).unwrap();
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
    }

    #[test]
    fn a_symlinked_lockfile_is_refused_unread() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Cargo.lock"), "version = 4\n").unwrap();
        std::fs::create_dir_all(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[workspace]\n\n[lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::os::unix::fs::symlink("/outside/Cargo.lock", dir.path().join("fuzz/Cargo.lock"))
            .unwrap();
        let mut out = Vec::new();
        let err = run_workspace_check(dir.path(), &section(&[".", "fuzz"], &[]), &mut out)
            .expect_err("a symlinked lockfile must be refused");
        assert!(err.to_string().contains("is a symlink"), "{err:#}");
    }

    #[test]
    fn lint_policies_differing_in_an_extra_field_are_drift() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n[workspace.lints.rust]\nunexpected_cfgs = { level = \"warn\", check-cfg = [\"ops_dev\"] }\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Cargo.lock"), "version = 4\n").unwrap();
        std::fs::create_dir_all(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[workspace]\n\n[lints.rust]\nunexpected_cfgs = { level = \"warn\", check-cfg = [\"other\"] }\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("fuzz/Cargo.lock"), "version = 4\n").unwrap();
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::FAILURE, "{out}");
        assert!(out.contains("rust.unexpected_cfgs"), "{out}");
    }

    #[test]
    fn a_reordered_check_cfg_list_is_the_same_policy() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n[workspace.lints.rust]\nunexpected_cfgs = { level = \"warn\", check-cfg = [\"cfg(ops_dev)\", \"cfg(ops_ci)\"] }\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Cargo.lock"), "version = 4\n").unwrap();
        std::fs::create_dir_all(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[workspace]\n\n[lints.rust]\nunexpected_cfgs = { level = \"warn\", check-cfg = [\"cfg(ops_ci)\", \"cfg(ops_dev)\"] }\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("fuzz/Cargo.lock"), "version = 4\n").unwrap();
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
    }

    #[test]
    fn an_ambiguous_package_name_skips_the_missing_edge_rule() {
        let dir = tempfile::tempdir().unwrap();
        // `app` is claimed twice (`fixtures/` is not skipped), so its missing edge
        // is not reported.
        std::fs::create_dir_all(dir.path().join("crates/app")).unwrap();
        std::fs::create_dir_all(dir.path().join("fixtures/app")).unwrap();
        std::fs::create_dir_all(dir.path().join("fuzz")).unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("crates/app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nleft-out = \"1\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("fixtures/app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let lock = "[[package]]\nname = \"app\"\nversion = \"0.1.0\"\n".to_owned();
        std::fs::write(dir.path().join("Cargo.lock"), &lock).unwrap();
        std::fs::write(
            dir.path().join("fuzz/Cargo.toml"),
            "[workspace]\n\n[lints.rust]\nunsafe_code = \"forbid\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("fuzz/Cargo.lock"), &lock).unwrap();
        let (code, out) = run(dir.path(), &section(&[".", "fuzz"], &[]));
        assert_eq!(code, ExitCode::SUCCESS, "{out}");
    }
}
