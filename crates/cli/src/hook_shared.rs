//! Shared logic for git hook install commands (run-before-commit, run-before-push).

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context;
use ops_core::config::{CommandSpec, Config};
use ops_core::stack::Stack;

use crate::tty::SelectOption;

/// Pre-flight predicate and the message used when it returns `Ok(false)`.
pub type HookPreflight = (fn() -> anyhow::Result<bool>, &'static str);

/// Gate run before every hook: `Some(reason)` skips with success. Infallible:
/// a gate that cannot decide must answer `None` (run) rather than fail.
pub type HookGate = fn() -> Option<&'static str>;

/// Hook-specific operations provided by each extension crate.
pub struct HookOps {
    pub hook_name: &'static str,
    pub find_git_dir: fn(&Path) -> Option<PathBuf>,
    pub install_hook: fn(&Path, &mut dyn Write) -> anyhow::Result<PathBuf>,
    pub ensure_config_command: fn(&Path, &[String], &mut dyn Write) -> anyhow::Result<()>,
    /// Install entry point used by `Action::Install`.
    pub install_fn: fn(&Config) -> anyhow::Result<()>,
    /// Env var that, when set, instructs the dispatcher to skip the hook.
    pub skip_env_var: &'static str,
    /// `true` when the hook should be skipped.
    pub should_skip: fn() -> bool,
    /// Optional pre-flight predicate. If `Some`, returning `Ok(false)` short-circuits
    /// the hook with the supplied skip message instead of executing the command.
    pub preflight: Option<HookPreflight>,
    /// Gate consulted on every run, unlike [`HookOps::preflight`] (only under
    /// `--changed-only`). `run-before-push` skips delete-only or empty pushes,
    /// which git describes only on the hook's stdin.
    pub gate: Option<HookGate>,
}

/// Source of the command list to install in the hook config.
#[derive(Clone, Copy)]
pub enum CommandSelector<'a> {
    /// Prompt with `inquire::MultiSelect`. Requires a TTY.
    Interactive,
    /// Use these names verbatim (test-only for now; the expectation below fails
    /// the build once a production caller appears).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "test-only seam until a scripted install caller lands")
    )]
    Fixed(&'a [String]),
}

/// Hard error if the user enabled extensions explicitly; UI warning otherwise.
fn load_hook_extensions(
    config: &Config,
    cwd: &Path,
    hook_name: &str,
) -> anyhow::Result<ops_extension::CommandRegistry> {
    let mut cmd_registry = ops_extension::CommandRegistry::new();
    let exts = match crate::registry::builtin_extensions(config, cwd) {
        Ok(exts) => exts,
        Err(e) => {
            if config.extensions.enabled.is_some() {
                anyhow::bail!("could not load extensions for {hook_name} install: {e:#}");
            }
            ops_core::ui::warn(format!(
                "could not load extensions for {hook_name} install: {e:#}\n  extension-provided commands will not appear in the selection list",
            ));
            Vec::new()
        }
    };
    let ext_refs = crate::registry::as_ext_refs(&exts);
    crate::registry::register_extension_commands(&ext_refs, &mut cmd_registry);
    Ok(cmd_registry)
}

/// Refuse where `core.hooksPath` makes git ignore the directory ops installs into.
fn refuse_hooks_path(cwd: &Path, hook_name: &str) -> anyhow::Result<()> {
    // Set but empty also turns the default directory off, so unset needs a value of its own.
    const UNSET: &str = "<unset>";
    let path =
        ops_backlog::cmd::git::run(cwd, ["config", "--default", UNSET, "--get", "core.hooksPath"])?;
    let path = path.trim();
    anyhow::ensure!(
        path == UNSET,
        "core.hooksPath is set to {path:?}, so git would not run a hook installed in \
         .git/hooks. Remove the setting (`git config --show-origin core.hooksPath` names its \
         file), then run `ops {hook_name} install` again"
    );
    Ok(())
}

/// Shared install orchestration for all hook types.
pub fn run_hook_install(
    config: &Config,
    ops: &HookOps,
    selector: CommandSelector<'_>,
    w: &mut dyn Write,
) -> anyhow::Result<()> {
    let cwd = std::env::current_dir().with_context(|| {
        format!("could not determine working directory while installing {} hook", ops.hook_name)
    })?;
    let git_dir = (ops.find_git_dir)(&cwd)
        .ok_or_else(|| anyhow::anyhow!("not inside a git repository (no .git found)"))?;
    refuse_hooks_path(&cwd, ops.hook_name)?;

    let selected = match selector {
        CommandSelector::Fixed(s) => s.to_vec(),
        // A new clone, or an upgrade of the scripts: there is nothing left to ask.
        CommandSelector::Interactive if config.commands.contains_key(ops.hook_name) => {
            (ops.install_hook)(&git_dir, w)?;
            return Ok(());
        }
        CommandSelector::Interactive => {
            crate::tty::require_tty(&format!("{} install", ops.hook_name))?;
            let stack = Stack::resolve(config.stack.as_deref(), &cwd);
            let cmd_registry = load_hook_extensions(config, &cwd, ops.hook_name)?;
            let options = gather_available_commands(config, stack, &cmd_registry, ops.hook_name);

            if options.is_empty() {
                ops_core::ui::note(
                    "no commands found. Install the hook anyway; configure commands in .ops.toml later.",
                );
                Vec::new()
            } else {
                let prompt = format!("Select commands to run in {} hook:", ops.hook_name);
                // Ctrl-C / Esc is a cancel, exiting like SIGINT with no error frame.
                crate::prompt::require_answer(
                    inquire::MultiSelect::new(&prompt, options).prompt(),
                    &format!("command selection for {} install", ops.hook_name),
                )?
                .into_iter()
                .map(|o| o.name)
                .collect()
            }
        }
    };

    (ops.install_hook)(&git_dir, w)?;
    (ops.ensure_config_command)(&cwd, &selected, w)?;

    Ok(())
}

/// Commands offered for hook selection, minus the hook's own: config, then
/// stack defaults, then extension commands, deduped in that order.
pub fn gather_available_commands(
    config: &Config,
    stack: Option<Stack>,
    cmd_registry: &ops_extension::CommandRegistry,
    exclude_name: &str,
) -> Vec<SelectOption> {
    let mut options: Vec<SelectOption> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut try_push = |name: &str, spec: &CommandSpec| {
        if name == exclude_name || seen.contains(name) {
            return;
        }
        let description = command_description(spec);
        let owned = name.to_string();
        seen.insert(owned.clone());
        options.push(SelectOption { name: owned, description });
    };

    for (name, spec) in &config.commands {
        try_push(name, spec);
    }
    if let Some(stack) = stack {
        for (name, spec) in stack.default_commands_ref() {
            try_push(name, spec);
        }
    }
    for (name, spec) in cmd_registry {
        try_push(name.as_ref(), spec);
    }

    options
}

/// The help text of `spec`, else its rendered command.
pub fn command_description(spec: &CommandSpec) -> String {
    spec.help().map_or_else(|| spec.display_cmd_fallback(), std::string::ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ops_core::config::{CommandSpec, CompositeCommandSpec, ExecCommandSpec};

    fn config_with_hook_and_build(hook_name: &str) -> Config {
        let mut config = Config::default();
        config.extensions.enabled = Some(vec![]);
        config.commands.insert(
            hook_name.to_string(),
            CommandSpec::Composite(CompositeCommandSpec::new(["verify"])),
        );
        config.commands.insert(
            "build".to_string(),
            CommandSpec::Exec(ExecCommandSpec::new("cargo", ["build"])),
        );
        config
    }

    #[test]
    fn command_description_exec_with_help() {
        let mut exec = ExecCommandSpec::new("cargo", ["build"]);
        exec.help = Some("Build the project".to_string());
        let spec = CommandSpec::Exec(exec);
        assert_eq!(command_description(&spec), "Build the project");
    }

    #[test]
    fn command_description_exec_without_help() {
        let spec = CommandSpec::Exec(ExecCommandSpec::new("cargo", ["build", "--release"]));
        let desc = command_description(&spec);
        assert!(desc.contains("cargo"), "got: {desc}");
        assert!(desc.contains("build"), "got: {desc}");
    }

    #[test]
    fn command_description_composite_with_help() {
        let mut comp = CompositeCommandSpec::new(["build", "test"]);
        comp.help = Some("Build and test".to_string());
        let spec = CommandSpec::Composite(comp);
        assert_eq!(command_description(&spec), "Build and test");
    }

    #[test]
    fn command_description_composite_without_help() {
        let spec = CommandSpec::Composite(CompositeCommandSpec::new(["build", "test"]));
        let desc = command_description(&spec);
        assert!(!desc.is_empty(), "description should not be empty");
    }

    #[test]
    fn gather_excludes_hook_command() {
        let empty = ops_extension::CommandRegistry::new();
        for hook_name in ["run-before-commit", "run-before-push"] {
            let config = config_with_hook_and_build(hook_name);
            let options = gather_available_commands(&config, None, &empty, hook_name);
            assert_eq!(options.len(), 1, "hook={hook_name}");
            assert_eq!(options[0].name, "build", "hook={hook_name}");
        }
    }

    #[test]
    fn gather_merges_config_and_stack() {
        let mut config = Config::default();
        config.commands.insert(
            "lint".to_string(),
            CommandSpec::Exec(ExecCommandSpec::new("eslint", Vec::<String>::new())),
        );

        let empty = ops_extension::CommandRegistry::new();
        let options =
            gather_available_commands(&config, Some(Stack::Rust), &empty, "run-before-commit");
        let names: Vec<&str> = options.iter().map(|o| o.name.as_str()).collect();

        assert!(names.contains(&"lint"));
        assert!(names.contains(&"build"));
        assert!(names.contains(&"test"));
        assert!(names.contains(&"verify"));
    }

    #[test]
    fn gather_includes_injected_registry_commands() {
        let config = Config::default();
        let mut registry = ops_extension::CommandRegistry::new();
        registry.insert(
            "deploy".into(),
            CommandSpec::Exec(ExecCommandSpec::new("deploy.sh", Vec::<String>::new())),
        );

        let options = gather_available_commands(&config, None, &registry, "run-before-commit");
        let names: Vec<&str> = options.iter().map(|o| o.name.as_str()).collect();
        assert!(
            names.contains(&"deploy"),
            "extension-provided commands should appear in the selection list: {names:?}"
        );
    }

    #[test]
    fn gather_skips_excluded_and_duplicate_names() {
        let mut config = Config::default();
        config.commands.insert(
            "run-before-commit".to_string(),
            CommandSpec::Composite(CompositeCommandSpec::new(["verify"])),
        );
        config.commands.insert(
            "build".to_string(),
            CommandSpec::Exec(ExecCommandSpec::new("cargo", ["build"])),
        );

        let empty = ops_extension::CommandRegistry::new();
        let options =
            gather_available_commands(&config, Some(Stack::Rust), &empty, "run-before-commit");
        let names: Vec<&str> = options.iter().map(|o| o.name.as_str()).collect();

        assert!(
            !names.contains(&"run-before-commit"),
            "excluded hook command leaked into options: {names:?}"
        );
        let build_count = names.iter().filter(|n| **n == "build").count();
        assert_eq!(
            build_count, 1,
            "config 'build' and stack 'build' must dedupe to a single entry: {names:?}"
        );
    }

    #[test]
    fn gather_config_takes_priority_over_stack() {
        let mut config = Config::default();
        config.commands.insert(
            "build".to_string(),
            CommandSpec::Exec({
                let mut spec = ExecCommandSpec::new("make", Vec::<String>::new());
                spec.help = Some("Custom build".to_string());
                spec
            }),
        );

        let empty = ops_extension::CommandRegistry::new();
        let options =
            gather_available_commands(&config, Some(Stack::Rust), &empty, "run-before-commit");
        let build = options.iter().find(|o| o.name == "build").unwrap();
        assert!(build.description.contains("Custom build"));
    }

    /// A picker cancel must reach `main` as the cancellation error (exit 130).
    #[test]
    fn hook_install_selection_cancel_exits_130_without_an_error_frame() {
        for err in
            [inquire::InquireError::OperationCanceled, inquire::InquireError::OperationInterrupted]
        {
            let err = crate::prompt::require_answer(
                Err::<Vec<crate::tty::SelectOption>, _>(err),
                "command selection for run-before-commit install",
            )
            .expect_err("a cancelled prompt must not yield an answer");
            assert_eq!(crate::extract_exit_code_override(&err), Some(crate::SIGINT_EXIT));
            assert_eq!(
                crate::prompt::cancellation_of(&err).map(ToString::to_string),
                Some("command selection for run-before-commit install cancelled".to_string()),
            );
        }
    }
}
