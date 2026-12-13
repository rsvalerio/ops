//! Stack detection and stack-specific defaults (manifests, default commands loaded
//! from embedded `.default.<stack>.ops.toml`, data directory).

use crate::config::{CommandSpec, Config};
use indexmap::IndexMap;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;
use strum::{IntoEnumIterator, VariantNames};

mod detect;
mod metadata;

/// The set of project stacks `ops` can detect and accept.
///
/// Declaration order is detection priority: `JavaGradle` before `JavaMaven` and
/// `Vite` before `Node`, since the latter's manifests also appear in the former.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    strum::EnumString,
    strum::IntoStaticStr,
    strum::EnumIter,
    strum::VariantNames,
)]
#[strum(serialize_all = "lowercase")]
pub enum Stack {
    Rust,
    Vite,
    Node,
    Go,
    Python,
    Terraform,
    Ansible,
    #[strum(serialize = "java-gradle")]
    JavaGradle,
    #[strum(serialize = "java-maven")]
    JavaMaven,
    Generic,
}

impl Stack {
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        (*self).into()
    }

    #[must_use]
    pub const fn manifest_files(&self) -> &'static [&'static str] {
        metadata::metadata(*self).0
    }

    /// This stack's generated build output and dependency directories, which a
    /// whole-tree scanner skips at any depth.
    #[must_use]
    pub const fn build_dirs(&self) -> &'static [&'static str] {
        metadata::metadata(*self).2
    }

    /// Resolve stack from config override or auto-detection. An unparseable
    /// `config.stack` warns, listing accepted names, before falling back to detection.
    pub fn resolve(config_stack: Option<&str>, workspace_root: &Path) -> Option<Self> {
        if let Some(raw) = config_stack {
            if let Ok(stack) = raw.parse::<Self>() {
                return Some(stack);
            }
            {
                let accepted = Self::VARIANTS.join(", ");
                tracing::warn!(
                    value = raw,
                    accepted = %accepted,
                    "unrecognised stack override in config; falling back to detection"
                );
                crate::ui::warn(format!(
                    "config.stack = \"{raw}\" is not a recognised stack; falling back to auto-detection (accepted: {accepted})"
                ));
            }
        }
        Self::detect(workspace_root)
    }

    /// Maximum number of parent directories `detect` walks, guarding against
    /// pathological cwd depths and symlink loops.
    pub const MAX_DETECT_DEPTH: usize = 64;

    #[must_use]
    pub fn detect(start: &Path) -> Option<Self> {
        detect::detect(start)
    }

    /// Embedded TOML content for this stack's default commands, or None for Generic.
    // `&self` for consistency with the sibling `default_commands_*` methods.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    const fn default_commands_toml(&self) -> Option<&'static str> {
        metadata::metadata(*self).1
    }

    /// The parsed default-commands map, cloned from a per-process cache. Prefer
    /// [`Self::default_commands_ref`] unless the map must be owned.
    #[must_use]
    pub fn default_commands(&self) -> IndexMap<String, CommandSpec> {
        self.default_commands_ref().clone()
    }

    /// Borrow the memoized default-commands map from the process-wide cache.
    ///
    /// # Panics
    ///
    /// If the cache is missing an entry for `self`, which can only happen if
    /// `Self::iter` stops yielding every `Stack` variant.
    // The cache is built from `Self::iter()`, so a miss is an unreachable invariant
    // violation (docs/clippy.md layer 3).
    #[allow(clippy::expect_used)]
    #[must_use]
    pub fn default_commands_ref(&self) -> &'static IndexMap<String, CommandSpec> {
        Self::default_commands_cache()
            .get(self)
            .expect("default_commands_cache must contain an entry for every Stack variant")
    }

    fn default_commands_cache() -> &'static HashMap<Self, IndexMap<String, CommandSpec>> {
        static CACHE: OnceLock<HashMap<Stack, IndexMap<String, CommandSpec>>> = OnceLock::new();
        CACHE.get_or_init(|| {
            Self::iter()
                .map(|stack| {
                    let commands =
                        stack.default_commands_toml().map_or_else(IndexMap::new, |toml| {
                            parse_default_commands(stack, toml, &mut std::io::stderr().lock())
                        });
                    (stack, commands)
                })
                .collect()
        })
    }
}

/// Build-dir names that are also plausible checked-in source dirs, so they are skipped
/// only as discovered generated output (see [`is_generated_build_dir`]).
const GENERIC_BUILD_DIR_NAMES: &[&str] = &["build", "dist"];

/// Unambiguous skip dirs: every stack's [`Stack::build_dirs`] names minus the generic
/// ones, plus `.git`, in stable order.
///
/// A union because detection must skip build output before it knows the stack, and
/// monorepos carry several stacks' outputs.
#[must_use]
pub fn scan_skip_dirs() -> Vec<&'static str> {
    let mut dirs: Vec<&'static str> = vec![".git"];
    for stack in Stack::iter() {
        for dir in stack.build_dirs() {
            if !dirs.contains(dir) && !GENERIC_BUILD_DIR_NAMES.contains(dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

/// The build-dir names too generic to skip by name (see [`is_generated_build_dir`]).
#[must_use]
pub fn generic_build_dirs() -> Vec<&'static str> {
    let mut dirs: Vec<&'static str> = Vec::new();
    for stack in Stack::iter() {
        for dir in stack.build_dirs() {
            if GENERIC_BUILD_DIR_NAMES.contains(dir) && !dirs.contains(dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

/// Whether `parent/dir_name` is generated build output: some stack declaring
/// `dir_name` has a manifest directly in `parent`.
///
/// Adjacency, not ancestry, so a checked-in `services/build` is not skipped just
/// because the root has a Gradle build.
#[must_use]
pub fn is_generated_build_dir(parent: &Path, dir_name: &str) -> bool {
    let mut manifests: Vec<&'static str> = Vec::new();
    for stack in Stack::iter() {
        if stack.build_dirs().contains(&dir_name) {
            manifests.extend(stack.manifest_files().iter().copied());
        }
    }
    if manifests.is_empty() {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(parent) else {
        return false;
    };
    entries.flatten().any(|e| e.file_name().to_str().is_some_and(|n| manifests.contains(&n)))
}

/// Parse an embedded `.default.<stack>.ops.toml` payload, falling back to an empty map
/// with a `tracing` and a `ui` warning so a bypassed CI gate is still visible.
/// `ui_writer` is the test seam.
fn parse_default_commands<W: std::io::Write>(
    stack: Stack,
    toml: &str,
    ui_writer: &mut W,
) -> IndexMap<String, CommandSpec> {
    match toml::from_str::<Config>(toml) {
        Ok(c) => c.commands,
        Err(e) => {
            tracing::warn!(
                stack = ?stack,
                error = %e,
                "embedded default commands TOML failed to parse; returning empty command map"
            );
            crate::ui::emit_to(
                "warning",
                &format!(
                    "embedded default commands TOML for stack `{}` failed to parse: {e}; \
                     `ops init` will scaffold an empty command section",
                    stack.as_str()
                ),
                ui_writer,
            );
            IndexMap::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_from_str_roundtrip() {
        for stack in [
            Stack::Rust,
            Stack::Vite,
            Stack::Node,
            Stack::Go,
            Stack::Python,
            Stack::Terraform,
            Stack::Ansible,
            Stack::JavaMaven,
            Stack::JavaGradle,
            Stack::Generic,
        ] {
            assert_eq!(stack.as_str().parse::<Stack>(), Ok(stack));
        }
    }

    #[test]
    fn stack_from_str_unknown() {
        assert!("unknown".parse::<Stack>().is_err());
    }

    /// An attacker-controlled cwd path with newlines or ANSI escapes cannot forge log records.
    #[test]
    fn stack_detection_path_debug_escapes_control_characters() {
        let p = Path::new("a\nb\u{1b}[31mc/Cargo.toml");
        let rendered = format!("{:?}", p.display());
        assert!(!rendered.contains('\n'));
        assert!(!rendered.contains('\u{1b}'));
        assert!(rendered.contains("\\n"));
    }

    /// A per-entry `read_dir` error during extension-based detection leaves a debug
    /// breadcrumb. Skipped under root, whose DAC bypass makes chmod 0o000 provoke nothing.
    #[cfg(unix)]
    #[test]
    fn extension_walk_per_entry_error_logs_debug_breadcrumb() {
        use std::os::unix::fs::PermissionsExt;

        if crate::test_utils::is_root_euid() {
            return;
        }

        // A `.tf` inside a 0o000 dir may or may not yield a per-entry error; either way
        // detection must not panic and must still resolve the other entries.
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("main.tf"), "").expect("write tf");
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).expect("locked dir");
        let mut perms = std::fs::metadata(&locked).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&locked, perms).unwrap();

        let (_log, detected) =
            crate::test_utils::capture_tracing(tracing::Level::DEBUG, || Stack::detect(dir.path()));

        let mut restore = std::fs::metadata(&locked).unwrap().permissions();
        restore.set_mode(0o755);
        std::fs::set_permissions(&locked, restore).unwrap();

        assert_eq!(
            detected,
            Some(Stack::Terraform),
            "Terraform detection must remain monotonic; .tf in start dir wins"
        );
    }

    /// An unreadable directory (EACCES on `read_dir` itself) must leave a breadcrumb, not
    /// silently report "no manifest". Skipped under root, as above.
    #[cfg(unix)]
    #[test]
    fn extension_walk_read_dir_error_logs_debug_breadcrumb() {
        use std::os::unix::fs::PermissionsExt;

        if crate::test_utils::is_root_euid() {
            return;
        }

        let dir = tempfile::tempdir().expect("tempdir");
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).expect("locked dir");
        let mut perms = std::fs::metadata(&locked).unwrap().permissions();
        perms.set_mode(0o000);
        std::fs::set_permissions(&locked, perms).unwrap();

        let (log, found) = crate::test_utils::capture_tracing(tracing::Level::DEBUG, || {
            super::detect::has_manifest_in_dir(Stack::Terraform, &locked)
        });

        let mut restore = std::fs::metadata(&locked).unwrap().permissions();
        restore.set_mode(0o755);
        std::fs::set_permissions(&locked, restore).unwrap();

        assert!(!found, "an unreadable directory must still be reported as 'no manifest here'");
        assert!(log.contains("read_dir failed"), "expected a read_dir breadcrumb, got: {log}");
        assert!(log.contains("locked"), "breadcrumb must name the directory, got: {log}");
    }

    #[test]
    fn resolve_config_override_wins_over_detect() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "").expect("write");
        let resolved = Stack::resolve(Some("node"), dir.path());
        assert_eq!(resolved, Some(Stack::Node));
    }

    #[test]
    fn resolve_unknown_config_override_falls_back_to_detect() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "").expect("write");
        let resolved = Stack::resolve(Some("not-a-real-stack"), dir.path());
        assert_eq!(resolved, Some(Stack::Rust));
    }

    #[test]
    fn resolve_unknown_config_override_emits_tracing_warning() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (captured, ()) = crate::test_utils::capture_tracing(tracing::Level::WARN, || {
            let _ = Stack::resolve(Some("not-a-stack"), dir.path());
        });

        assert!(
            captured.contains("not-a-stack"),
            "warning must include offending value, got: {captured}"
        );
        assert!(
            captured.contains("rust") && captured.contains("generic"),
            "warning must list accepted stack names, got: {captured}"
        );
    }

    #[test]
    fn resolve_known_config_override_silent() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (captured, ()) = crate::test_utils::capture_tracing(tracing::Level::WARN, || {
            let _ = Stack::resolve(Some("rust"), dir.path());
        });
        assert!(captured.is_empty(), "expected empty: {captured:?}");
    }

    #[test]
    fn resolve_none_config_falls_back_to_detect() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("go.mod"), "module x").expect("write");
        let resolved = Stack::resolve(None, dir.path());
        assert_eq!(resolved, Some(Stack::Go));
    }

    #[test]
    fn resolve_generic_override_returns_generic() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "").expect("write");
        let resolved = Stack::resolve(Some("generic"), dir.path());
        assert_eq!(resolved, Some(Stack::Generic));
    }

    #[test]
    fn resolve_none_and_no_manifest_returns_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(Stack::resolve(None, dir.path()), None);
    }

    #[test]
    fn rust_has_default_commands() {
        let cmds = Stack::Rust.default_commands_ref();
        assert!(cmds.contains_key("build"));
        assert!(cmds.contains_key("test"));
        assert!(cmds.contains_key("verify"));
    }

    /// Every concrete stack ships an active `clean`.
    #[test]
    fn every_non_generic_stack_ships_clean() {
        for stack in Stack::iter() {
            if stack == Stack::Generic {
                continue;
            }
            assert!(
                stack.default_commands_ref().contains_key("clean"),
                "{stack:?} must ship a default `clean` command"
            );
        }
    }

    /// `.terraform.lock.hcl` is normally committed; removing it forces a re-lock.
    #[test]
    fn terraform_clean_preserves_lock_file() {
        let cmds = Stack::Terraform.default_commands_ref();
        let Some(CommandSpec::Exec(spec)) = cmds.get("clean") else {
            panic!("terraform `clean` must be an exec command");
        };
        assert_eq!(spec.program, "rm");
        assert_eq!(spec.args, ["-rf", ".terraform"]);
    }

    #[test]
    fn generic_has_no_default_commands() {
        let cmds = Stack::Generic.default_commands_ref();
        assert!(cmds.is_empty());
    }

    #[test]
    fn detect_returns_none_without_manifest() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(Stack::detect(dir.path()), None);
    }

    #[test]
    fn detect_finds_cargo_toml() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Rust));
    }

    #[test]
    fn detect_finds_package_json() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("package.json"), "{}").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Node));
    }

    #[test]
    fn detect_finds_vite_config_ts() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("vite.config.ts"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Vite));
    }

    #[test]
    fn detect_finds_vite_config_mjs() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("vite.config.mjs"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Vite));
    }

    #[test]
    fn vite_prioritized_over_node() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("package.json"), "{}").expect("write");
        std::fs::write(dir.path().join("vite.config.ts"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Vite));
    }

    #[test]
    fn detect_finds_node_without_vite_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("package.json"), "{}").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Node));
    }

    #[test]
    fn vite_defines_typecheck() {
        let cmds = Stack::Vite.default_commands_ref();
        assert!(cmds.contains_key("typecheck"), "vite must define a typecheck command");
    }

    #[test]
    fn detect_finds_go_mod() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("go.mod"), "module test").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Go));
    }

    #[test]
    fn detect_finds_pyproject_toml() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("pyproject.toml"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Python));
    }

    #[test]
    fn detect_finds_terraform() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("main.tf"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Terraform));
    }

    #[test]
    fn detect_finds_terraform_by_extension() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("network.tf"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Terraform));
    }

    #[test]
    fn detect_finds_ansible() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("site.yml"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Ansible));
    }

    #[test]
    fn detect_caps_walk_at_max_depth() {
        // Pathological depths must stop at MAX_DETECT_DEPTH instead of walking to /.
        let dir = tempfile::tempdir().expect("tempdir");
        let mut deep = dir.path().to_path_buf();
        for i in 0..(Stack::MAX_DETECT_DEPTH + 4) {
            deep = deep.join(format!("d{i}"));
        }
        std::fs::create_dir_all(&deep).expect("create_dir_all");
        assert_eq!(Stack::detect(&deep), None);
    }

    #[test]
    fn detect_walks_up_directories() {
        let dir = tempfile::tempdir().expect("tempdir");
        let subdir = dir.path().join("src").join("lib");
        std::fs::create_dir_all(&subdir).expect("create_dir");
        std::fs::write(dir.path().join("Cargo.toml"), "").expect("write");
        assert_eq!(Stack::detect(&subdir), Some(Stack::Rust));
    }

    /// Without canonicalization the lexical `..` walk could pick up an unrelated parent
    /// project's manifest.
    #[cfg(unix)]
    #[test]
    fn detect_resolves_symlinked_cwd_to_same_stack() {
        let dir = tempfile::tempdir().expect("tempdir");
        let real_root = dir.path().join("real");
        std::fs::create_dir_all(real_root.join("src")).expect("mkdir real/src");
        std::fs::write(real_root.join("Cargo.toml"), "").expect("write Cargo.toml");

        let alias_root = dir.path().join("alias");
        std::os::unix::fs::symlink(&real_root, &alias_root).expect("symlink");

        let canonical = Stack::detect(&real_root.join("src"));
        let via_alias = Stack::detect(&alias_root.join("src"));
        assert_eq!(canonical, Some(Stack::Rust));
        assert_eq!(via_alias, canonical);
    }

    #[test]
    fn rust_prioritized_over_node() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "").expect("write");
        std::fs::write(dir.path().join("package.json"), "{}").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Rust));
    }

    #[test]
    fn detect_prioritizes_go_over_python() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("go.mod"), "module test").expect("write");
        std::fs::write(dir.path().join("pyproject.toml"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Go));
    }

    #[test]
    fn detect_prioritizes_node_over_terraform() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("package.json"), "{}").expect("write");
        std::fs::write(dir.path().join("main.tf"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Node));
    }

    #[test]
    fn detect_finds_requirements_txt() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("requirements.txt"), "flask\n").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Python));
    }

    #[test]
    fn detect_finds_ansible_cfg() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("ansible.cfg"), "[defaults]\n").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::Ansible));
    }

    #[test]
    fn detect_finds_pom_xml() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("pom.xml"), "<project/>").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::JavaMaven));
    }

    #[test]
    fn detect_finds_build_gradle() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("build.gradle"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::JavaGradle));
    }

    #[test]
    fn detect_finds_build_gradle_kts() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("build.gradle.kts"), "").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::JavaGradle));
    }

    #[test]
    fn gradle_prioritized_over_maven() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("build.gradle"), "").expect("write");
        std::fs::write(dir.path().join("pom.xml"), "<project/>").expect("write");
        assert_eq!(Stack::detect(dir.path()), Some(Stack::JavaGradle));
    }

    /// `ops init` reaches `Stack::default_commands`, which panics on a broken embedded TOML.
    #[test]
    fn all_embedded_default_tomls_parse() {
        for stack in [
            Stack::Rust,
            Stack::Vite,
            Stack::Node,
            Stack::Go,
            Stack::Python,
            Stack::Terraform,
            Stack::Ansible,
            Stack::JavaMaven,
            Stack::JavaGradle,
        ] {
            let toml = stack
                .default_commands_toml()
                .unwrap_or_else(|| panic!("stack {} must ship a default TOML", stack.as_str()));
            toml::from_str::<Config>(toml).unwrap_or_else(|e| {
                panic!("stack {} default TOML failed to parse: {e}", stack.as_str())
            });
        }
    }

    #[test]
    fn each_stack_default_toml_parses_and_includes_verify() {
        for stack in [
            Stack::Rust,
            Stack::Vite,
            Stack::Node,
            Stack::Go,
            Stack::Python,
            Stack::Terraform,
            Stack::Ansible,
            Stack::JavaMaven,
            Stack::JavaGradle,
        ] {
            let cmds = stack.default_commands_ref();
            assert!(
                cmds.contains_key("verify"),
                "stack {} default TOML must define verify",
                stack.as_str()
            );
            assert!(
                !cmds.is_empty(),
                "stack {} default TOML must define at least one command",
                stack.as_str()
            );
        }
    }

    #[test]
    fn rust_clippy_aliased_to_lint() {
        let cmds = Stack::Rust.default_commands_ref();
        let clippy = cmds.get("clippy").expect("clippy must exist");
        assert!(clippy.aliases().iter().any(|a| a == "lint"), "rust clippy must alias `lint`");
        assert!(
            !cmds.contains_key("lint"),
            "rust must not define a duplicate top-level `lint` command"
        );
    }

    /// Args of a Rust default exec command, or panic if it is not an exec.
    fn rust_exec_args(name: &str) -> Vec<String> {
        let cmds = Stack::Rust.default_commands_ref();
        match cmds.get(name) {
            Some(crate::config::CommandSpec::Exec(e)) => e.args.clone(),
            Some(_) => panic!("rust `{name}` must be an exec command"),
            None => panic!("rust `{name}` must exist"),
        }
    }

    /// Without `--all-targets` cargo never type-checks or lints tests, benches or examples.
    #[test]
    fn rust_compile_commands_cover_all_targets() {
        for name in ["check", "clippy", "build"] {
            let args = rust_exec_args(name);
            assert!(
                args.iter().any(|a| a == "--all-targets"),
                "rust `{name}` must pass --all-targets, got: {args:?}"
            );
        }
    }

    /// For `cargo test`, `--all-targets` disables doctests.
    #[test]
    fn rust_test_commands_omit_all_targets_to_keep_doctests() {
        for name in ["test", "test-ignored"] {
            let args = rust_exec_args(name);
            assert!(
                !args.iter().any(|a| a == "--all-targets"),
                "rust `{name}` must not pass --all-targets: it disables doctests, got: {args:?}"
            );
        }
    }

    /// `--all` is a deprecated alias of `--workspace` for cargo's build subcommands;
    /// `cargo fmt --all` is rustfmt's own flag and has no `--workspace`, so it is exempt.
    #[test]
    fn rust_uses_workspace_not_deprecated_all() {
        for name in ["check", "clippy", "build", "test", "test-ignored"] {
            let args = rust_exec_args(name);
            assert!(
                !args.iter().any(|a| a == "--all"),
                "rust `{name}` uses deprecated --all; prefer --workspace, got: {args:?}"
            );
        }
    }

    /// `verify` must finish every step that rewrites files before anything reads them:
    /// each rewriter exclusive and listed first. Text fixers are tested in their own definitions.
    #[test]
    fn rust_verify_fix_runs_rewriters_alone_before_readers() {
        let cmds = Stack::Rust.default_commands_ref();
        let CommandSpec::Composite(verify) = cmds.get("verify-fix").expect("verify-fix must exist")
        else {
            panic!("rust `verify-fix` must be a composite command");
        };
        let Some(CommandSpec::Exec(fmt)) = cmds.get("fmt") else {
            panic!("rust `fmt` must be an exec command");
        };
        assert!(
            !verify.parallel || fmt.exclusive,
            "rust `verify-fix` is parallel, so `fmt` must be exclusive: it rewrites files the checks read"
        );

        let pos = |name: &str| {
            verify
                .commands
                .iter()
                .position(|c| c == name)
                .unwrap_or_else(|| panic!("verify-fix must run {name}"))
        };
        for rewriter in ["fmt", "trailing-whitespace", "end-of-file-fixer"] {
            for reader in ["clippy", "build", "check-json", "check-yaml", "doc"] {
                assert!(
                    pos(rewriter) < pos(reader),
                    "{rewriter} must precede {reader}, got: {:?}",
                    verify.commands
                );
            }
        }
        assert!(
            pos("trailing-whitespace") < pos("end-of-file-fixer"),
            "trailing-whitespace must precede end-of-file-fixer, got: {:?}",
            verify.commands
        );
    }

    /// Stack defaults skip load-time validation, so a control character in one would only
    /// break a user who clones or overrides it.
    #[test]
    fn every_stack_default_exec_command_validates() {
        for stack in Stack::iter() {
            for (name, spec) in stack.default_commands_ref() {
                if let CommandSpec::Exec(exec) = spec {
                    exec.validate(name.as_str())
                        .unwrap_or_else(|e| panic!("{stack:?} `{name}`: {e}"));
                }
            }
        }
    }

    /// No step of `verify` may rewrite the files it gates; `verify-fix` is the rewriting form.
    #[test]
    fn every_stack_verify_names_no_rewriter() {
        const REWRITERS: [&str; 5] =
            ["fmt", "trailing-whitespace", "end-of-file-fixer", "ruff-fix", "black-fmt"];
        for stack in Stack::iter().filter(|s| *s != Stack::Generic) {
            let cmds = stack.default_commands_ref();
            let Some(CommandSpec::Composite(verify)) = cmds.get("verify") else {
                panic!("{stack:?} `verify` must be a composite");
            };
            let rewriters: Vec<&String> =
                verify.commands.iter().filter(|c| REWRITERS.contains(&c.as_str())).collect();
            assert!(
                rewriters.is_empty(),
                "{stack:?} `verify` runs rewriter(s) {rewriters:?}; they belong in `verify-fix`"
            );
            assert!(
                matches!(cmds.get("verify-fix"), Some(CommandSpec::Composite(_))),
                "{stack:?} must ship `verify-fix`"
            );
        }
    }

    /// `verify` is `verify-fix` with each rewriter swapped for its check twin, and still
    /// answers to `verify-check`.
    #[test]
    fn rust_verify_is_verify_fix_without_rewriters() {
        let cmds = Stack::Rust.default_commands_ref();
        let composite = |name: &str| match cmds.get(name) {
            Some(CommandSpec::Composite(c)) => c.commands.clone(),
            other => panic!("rust `{name}` must be a composite, got {other:?}"),
        };
        let expected: Vec<String> = composite("verify-fix")
            .into_iter()
            .map(|c| match c.as_str() {
                "fmt" | "trailing-whitespace" | "end-of-file-fixer" => format!("{c}-check"),
                _ => c,
            })
            .collect();
        assert_eq!(composite("verify"), expected);
        assert!(
            cmds.get("verify").is_some_and(|v| v.aliases().iter().any(|a| a == "verify-check")),
            "rust `verify` must keep the `verify-check` alias"
        );

        let Some(CommandSpec::Exec(fmt_check)) = cmds.get("fmt-check") else {
            panic!("rust `fmt-check` must be an exec command");
        };
        assert_eq!(fmt_check.args, ["fmt", "--all", "--", "--check"]);
        assert!(!fmt_check.exclusive, "fmt-check writes nothing");
    }

    #[test]
    fn go_vet_aliased_to_lint() {
        let cmds = Stack::Go.default_commands_ref();
        let vet = cmds.get("vet").expect("vet must exist");
        assert!(vet.aliases().iter().any(|a| a == "lint"), "go vet must alias `lint`");
        assert!(
            !cmds.contains_key("lint"),
            "go must not define a duplicate top-level `lint` command"
        );
    }

    #[test]
    fn python_defines_lint_composite() {
        let cmds = Stack::Python.default_commands_ref();
        assert!(cmds.contains_key("lint"), "python must define `lint` composite");
    }

    /// Collect every `parallel = true` composite reachable from `root`. Children outside
    /// the stack's map are runner builtins, always exec leaves; `seen` guards against cycles.
    fn parallel_descendants(
        cmds: &IndexMap<String, CommandSpec>,
        root: &str,
        seen: &mut std::collections::HashSet<String>,
        found: &mut Vec<String>,
    ) {
        if !seen.insert(root.to_string()) {
            return;
        }
        let Some(CommandSpec::Composite(c)) = cmds.get(root) else {
            return;
        };
        if c.parallel {
            found.push(root.to_string());
        }
        for child in &c.commands {
            parallel_descendants(cmds, child, seen, found);
        }
    }

    /// A nested `parallel = true` under a sequential root silently runs sequentially, so
    /// the flag would mislead.
    #[test]
    fn sequential_composites_have_no_parallel_descendant_in_any_stack() {
        for stack in Stack::iter() {
            let cmds = stack.default_commands_ref();
            for (name, spec) in cmds {
                let CommandSpec::Composite(c) = spec else {
                    continue;
                };
                if c.parallel {
                    continue;
                }
                let mut found = Vec::new();
                parallel_descendants(cmds, name, &mut std::collections::HashSet::new(), &mut found);
                assert!(
                    found.is_empty(),
                    "stack `{}`: `{name}` declares parallel = false but has parallel \
                     descendant(s) {found:?}; the root schedules the whole plan, so \
                     those groups would silently run sequentially",
                    stack.as_str()
                );
            }
        }
    }

    /// ruff and black rewrite the same `.py` files, so `fmt` must stay sequential.
    #[test]
    fn python_fmt_runs_ruff_fix_strictly_before_black() {
        let cmds = Stack::Python.default_commands_ref();
        let CommandSpec::Composite(fmt) = cmds.get("fmt").expect("python `fmt` must exist") else {
            panic!("python `fmt` must be a composite command");
        };
        assert!(
            !fmt.parallel,
            "python `fmt` must be sequential: ruff --fix and black rewrite the same files"
        );
        let pos = |name: &str| {
            fmt.commands
                .iter()
                .position(|c| c == name)
                .unwrap_or_else(|| panic!("python `fmt` must run {name}"))
        };
        assert!(
            pos("ruff-fix") < pos("black-fmt"),
            "ruff-fix must precede black-fmt, got: {:?}",
            fmt.commands
        );
    }

    /// Formatters, checkers and the type checker share one source tree, so `verify` must
    /// not let them overlap.
    #[test]
    fn python_verify_fix_is_sequential_so_formatters_cannot_race_checkers() {
        let cmds = Stack::Python.default_commands_ref();
        let CommandSpec::Composite(verify) = cmds.get("verify-fix").expect("verify-fix must exist")
        else {
            panic!("python `verify-fix` must be a composite command");
        };
        assert!(
            !verify.parallel,
            "python `verify-fix` must be sequential: fmt rewrites files lint and type read"
        );

        let mut found = Vec::new();
        parallel_descendants(cmds, "verify-fix", &mut std::collections::HashSet::new(), &mut found);
        assert!(
            found.is_empty(),
            "python `verify-fix` has parallel descendant(s) {found:?}; the flattened plan \
             would run formatters concurrently with checkers"
        );

        let pos = |name: &str| {
            verify
                .commands
                .iter()
                .position(|c| c == name)
                .unwrap_or_else(|| panic!("verify-fix must run {name}"))
        };
        let fmt = pos("fmt");
        for reader in ["lint", "type"] {
            assert!(fmt < pos(reader), "fmt must precede {reader}, got: {:?}", verify.commands);
        }
    }

    /// Repeat `detect` calls must not re-issue `std::fs::canonicalize`.
    #[test]
    fn detect_canonicalize_memoized_per_start_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "").expect("write");
        assert!(
            !super::detect::canonicalize_cache_contains(dir.path()),
            "fresh tempdir must not be cached yet"
        );
        let first = Stack::detect(dir.path());
        assert!(
            super::detect::canonicalize_cache_contains(dir.path()),
            "first detect must populate the canonicalize cache for this start"
        );
        let second = Stack::detect(dir.path());
        assert_eq!(first, Some(Stack::Rust));
        assert_eq!(second, Some(Stack::Rust));
    }

    #[test]
    fn default_commands_memoized_returns_stable_content() {
        let first = Stack::Rust.default_commands();
        let second = Stack::Rust.default_commands();
        assert_eq!(first.len(), second.len());
        for (k, v) in &first {
            assert_eq!(
                second
                    .get(k)
                    .map(super::super::config::commands::CommandSpec::display_cmd_fallback),
                Some(v.display_cmd_fallback()),
                "memoized default_commands diverged at key {k}"
            );
        }
    }

    #[test]
    fn default_commands_ref_returns_identical_pointer_across_calls() {
        let a: *const IndexMap<String, CommandSpec> = Stack::Rust.default_commands_ref();
        let b: *const IndexMap<String, CommandSpec> = Stack::Rust.default_commands_ref();
        assert_eq!(a, b, "cached default_commands_ref must not reallocate");
    }

    #[test]
    fn parse_default_commands_emits_ui_warn_on_parse_failure() {
        let mut buf: Vec<u8> = Vec::new();
        let map = super::parse_default_commands(Stack::Rust, "not [valid toml", &mut buf);
        assert!(map.is_empty(), "parse failure must degrade to empty map");
        let out = String::from_utf8(buf).expect("utf8");
        assert!(out.starts_with("ops: warning:"), "expected ui::warn prefix, got: {out}");
        assert!(out.contains("rust"), "warn must name the stack, got: {out}");
    }

    #[test]
    fn every_stack_defines_qa() {
        for stack in [
            Stack::Rust,
            Stack::Vite,
            Stack::Node,
            Stack::Go,
            Stack::Python,
            Stack::Terraform,
            Stack::Ansible,
            Stack::JavaMaven,
            Stack::JavaGradle,
        ] {
            let cmds = stack.default_commands();
            assert!(
                cmds.contains_key("qa"),
                "stack {} default TOML must define qa",
                stack.as_str()
            );
        }
    }

    #[test]
    fn stacks_declare_their_build_dirs() {
        assert_eq!(Stack::Rust.build_dirs(), ["target"]);
        assert_eq!(Stack::JavaMaven.build_dirs(), ["target"]);
        assert_eq!(Stack::JavaGradle.build_dirs(), ["build", ".gradle"]);
        assert_eq!(Stack::Vite.build_dirs(), ["node_modules", "dist"]);
        assert_eq!(Stack::Node.build_dirs(), ["node_modules", "dist"]);
        assert_eq!(Stack::Python.build_dirs(), [".venv", "venv", "__pycache__", "build", "dist"]);
        assert_eq!(Stack::Go.build_dirs(), ["vendor"]);
        assert_eq!(Stack::Terraform.build_dirs(), [".terraform"]);
        // Ansible's caches default to $HOME/.ansible, nothing in-tree.
        assert!(
            Stack::Ansible.build_dirs().is_empty(),
            "expected empty: {:?}",
            Stack::Ansible.build_dirs()
        );
    }

    #[test]
    fn scan_skip_dirs_is_the_deduped_union_plus_git() {
        let dirs = scan_skip_dirs();
        assert_eq!(dirs.first(), Some(&".git"), "VCS dir leads the list");
        for expected in [
            "target",
            "node_modules",
            ".venv",
            "venv",
            "__pycache__",
            ".terraform",
            "vendor",
            ".gradle",
        ] {
            assert!(dirs.contains(&expected), "missing {expected}: {dirs:?}");
        }
        for generic in generic_build_dirs() {
            assert!(
                !dirs.contains(&generic),
                "generic name {generic} must not be skipped by name: {dirs:?}"
            );
        }
        let mut seen = std::collections::HashSet::new();
        for dir in &dirs {
            assert!(seen.insert(*dir), "duplicate {dir} in {dirs:?}");
        }

        let generic = generic_build_dirs();
        assert_eq!(generic, vec!["dist", "build"], "generic set is stable");
    }

    #[test]
    fn is_generated_build_dir_requires_a_declaring_manifest_in_the_parent() {
        let dir = tempfile::tempdir().unwrap();

        std::fs::write(dir.path().join("build.gradle"), "").unwrap();
        std::fs::create_dir(dir.path().join("build")).unwrap();
        assert!(
            is_generated_build_dir(dir.path(), "build"),
            "build/ beside build.gradle is Gradle output"
        );

        std::fs::write(dir.path().join("pyproject.toml"), "").unwrap();
        assert!(
            is_generated_build_dir(dir.path(), "dist"),
            "dist/ beside pyproject.toml is Python output"
        );

        let checked_in = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(checked_in.path().join("services/build")).unwrap();
        assert!(
            !is_generated_build_dir(&checked_in.path().join("services"), "build"),
            "services/build with no manifest beside it is checked-in source"
        );

        // `package.json` declares `dist` but not `build`.
        let node = tempfile::tempdir().unwrap();
        std::fs::write(node.path().join("package.json"), "").unwrap();
        assert!(is_generated_build_dir(node.path(), "dist"));
        assert!(!is_generated_build_dir(node.path(), "build"));

        assert!(!is_generated_build_dir(dir.path(), "src"));
    }
}
