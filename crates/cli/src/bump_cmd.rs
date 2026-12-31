//! `ops bump`: argument mapping and exit codes; the work is in `ops-bump`.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::ExitCode;

use ops_bump::{BumpError, BumpOptions};

use crate::args::BumpArgs;

/// A `pre_hooks` command failed.
const HOOK: u8 = 1;

/// A bad config or a repository a bump refuses; clap exits with the same code on bad arguments.
const REFUSED: u8 = 2;

/// A git or file failure.
const FAILED: u8 = 3;

/// `ops bump`: 0 when it released, and when there is nothing to release.
pub fn run_bump(args: BumpArgs, dry_run: bool) -> ExitCode {
    let cwd = match crate::cwd() {
        Ok(cwd) => cwd,
        Err(err) => return fail(&format!("{err:#}"), FAILED),
    };
    // Not the early config: that one falls back to the defaults when a file is broken.
    let config = match ops_core::config::load_config_at(&cwd) {
        Ok(config) => config,
        Err(err) => return fail(&format!("{err:#}"), config_failure_code(&err)),
    };
    let github_output = std::env::var_os("GITHUB_OUTPUT").filter(|path| !path.is_empty());
    if args.github_output && github_output.is_none() {
        return fail("--github-output needs $GITHUB_OUTPUT to name a file", REFUSED);
    }
    let options = BumpOptions {
        dry_run,
        version: args.version,
        skip_ci: args.skip_ci,
        json: args.json,
        github_output: github_output.filter(|_| args.github_output).map(PathBuf::from),
    };
    let mut out = std::io::stdout().lock();
    let Err(err) = ops_bump::run_bump(&cwd, &config.bump, &options, &mut out) else {
        return ExitCode::SUCCESS;
    };
    let code = match err {
        BumpError::Hook(_) => HOOK,
        BumpError::Refused(_) => REFUSED,
        BumpError::Failed(_) => FAILED,
    };
    fail(&err.to_string(), code)
}

/// The code for a config that does not load: a file that cannot be read is no refusal.
pub fn config_failure_code(err: &anyhow::Error) -> u8 {
    let unreadable = err
        .chain()
        .filter_map(|cause| cause.downcast_ref::<std::io::Error>())
        // How the loader reports a symlink, a file that is not UTF-8 and a directory.
        .any(|io| {
            !matches!(
                io.kind(),
                ErrorKind::InvalidInput | ErrorKind::InvalidData | ErrorKind::IsADirectory
            )
        });
    if unreadable {
        FAILED
    } else {
        REFUSED
    }
}

fn fail(message: &str, code: u8) -> ExitCode {
    ops_core::ui::error(message);
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_config_that_cannot_be_read_is_a_failure() {
        for (kind, code) in [
            (ErrorKind::PermissionDenied, FAILED),
            (ErrorKind::InvalidInput, REFUSED),
            (ErrorKind::InvalidData, REFUSED),
            (ErrorKind::IsADirectory, REFUSED),
        ] {
            let err = anyhow::Error::new(std::io::Error::from(kind)).context("loading");
            assert_eq!(config_failure_code(&err), code, "{kind:?}");
        }
        assert_eq!(config_failure_code(&anyhow::anyhow!("unknown field")), REFUSED);
    }
}
