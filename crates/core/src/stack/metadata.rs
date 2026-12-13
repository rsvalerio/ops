//! Per-stack manifest list and embedded default-commands TOML.

use super::Stack;

/// Per-stack `(manifest_files, default_commands_toml, build_dirs)`, one match arm each.
/// `build_dirs` are generated output skipped at any depth by `ops sec`; Ansible's caches
/// live under `$HOME/.ansible`, so it declares none.
pub(super) const fn metadata(
    stack: Stack,
) -> (&'static [&'static str], Option<&'static str>, &'static [&'static str]) {
    macro_rules! meta {
        ($files:expr, $toml:literal, $build_dirs:expr) => {
            (
                $files,
                Some(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/", $toml))),
                $build_dirs,
            )
        };
    }
    match stack {
        Stack::Rust => meta!(&["Cargo.toml"], ".default.rust.ops.toml", &["target"]),
        Stack::Vite => meta!(
            &[
                "vite.config.ts",
                "vite.config.js",
                "vite.config.mjs",
                "vite.config.mts",
                "vite.config.cjs",
                "vite.config.cts",
            ],
            ".default.vite.ops.toml",
            &["node_modules", "dist"]
        ),
        Stack::Node => {
            meta!(&["package.json"], ".default.node.ops.toml", &["node_modules", "dist"])
        }
        Stack::Go => meta!(&["go.mod"], ".default.go.ops.toml", &["vendor"]),
        Stack::Python => meta!(
            &["pyproject.toml", "setup.py", "requirements.txt"],
            ".default.python.ops.toml",
            &[".venv", "venv", "__pycache__", "build", "dist"]
        ),
        Stack::Terraform => {
            meta!(&["main.tf", "terraform.tf"], ".default.terraform.ops.toml", &[".terraform"])
        }
        Stack::Ansible => {
            meta!(&["site.yml", "playbook.yml", "ansible.cfg"], ".default.ansible.ops.toml", &[])
        }
        Stack::JavaMaven => meta!(&["pom.xml"], ".default.java-maven.ops.toml", &["target"]),
        Stack::JavaGradle => meta!(
            &["build.gradle", "build.gradle.kts"],
            ".default.java-gradle.ops.toml",
            &["build", ".gradle"]
        ),
        Stack::Generic => (&[], None, &[]),
    }
}
