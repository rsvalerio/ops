//! `ops lint-commits`: argument mapping and exit codes; the check is in `ops-bump`.

use std::process::ExitCode;

use ops_bump::{LintOptions, LintOutcome, LintSource};

use crate::args::LintCommitsArgs;

/// A config that does not load; clap exits with the same code on bad arguments.
const BAD_CONFIG: u8 = 2;

/// A git or file failure, kept apart from 1, which means a refused message.
const FAILED: u8 = 3;

/// `ops lint-commits`: 0 when every message passes, 1 when one is refused.
pub fn run_lint_commits(args: LintCommitsArgs) -> ExitCode {
    let cwd = match crate::cwd() {
        Ok(cwd) => cwd,
        Err(err) => return fail(&err, FAILED),
    };
    // Not the early config: that one falls back to the defaults when a file is broken.
    let config = match ops_core::config::load_config_at(&cwd) {
        Ok(config) => config,
        Err(err) => return fail(&err, BAD_CONFIG),
    };
    let options = lint_options(args);
    let mut out = std::io::stdout().lock();
    match ops_bump::run_lint_commits(&cwd, &config.bump, &options, &mut out) {
        Ok(LintOutcome::Clean) => ExitCode::SUCCESS,
        Ok(LintOutcome::Refused) => ExitCode::FAILURE,
        Err(err) => fail(&err, FAILED),
    }
}

fn fail(err: &anyhow::Error, code: u8) -> ExitCode {
    ops_core::ui::error(format!("{err:#}"));
    ExitCode::from(code)
}

/// Clap keeps the sources mutually exclusive.
fn lint_options(args: LintCommitsArgs) -> LintOptions {
    let source = if args.from_latest_tag {
        LintSource::FromLatestTag
    } else if let Some(path) = args.file {
        LintSource::File(path)
    } else if let Some(message) = args.message {
        LintSource::Message(message)
    } else {
        LintSource::Range(args.range)
    };
    LintOptions { source, json: args.json }
}
