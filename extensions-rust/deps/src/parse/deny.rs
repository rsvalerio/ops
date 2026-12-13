//! Parser for `cargo deny check` JSON output.

use crate::{AdvisoryEntry, BanEntry, DenyEntry, DenyResult, LicenseEntry, SourceEntry};
use ops_core::subprocess::run_cargo;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

use super::truncate_for_log;

/// Advisory DB refresh can dominate runtime; overridable via `OPS_SUBPROCESS_TIMEOUT_SECS`.
const CARGO_DENY_TIMEOUT: Duration = Duration::from_mins(4);

#[derive(Copy, Clone)]
enum DiagClass {
    Advisory,
    License,
    UnusedLicenseAllowance,
    Ban,
    Source,
}

fn classify_code(code: &str) -> Option<DiagClass> {
    match code {
        "vulnerability" | "notice" | "unmaintained" | "unsound" | "yanked" => {
            Some(DiagClass::Advisory)
        }
        "rejected" | "unlicensed" | "no-license-field" => Some(DiagClass::License),
        code if is_unused_license_config(code) => Some(DiagClass::UnusedLicenseAllowance),
        "banned" | "not-allowed" | "duplicate" | "workspace-duplicate" => Some(DiagClass::Ban),
        "source-not-allowed" | "git-source-underspecified" => Some(DiagClass::Source),
        _ => None,
    }
}

/// Codes for an unused `[licenses]` config entry rather than a crate (`graphs: []`).
/// Classified so a shared allow-list baseline does not trip the partial-decode-loss
/// guard; the gate fails on them only at `error` severity.
fn is_unused_license_config(code: &str) -> bool {
    matches!(code, "license-not-encountered" | "license-exception-not-encountered")
}

/// Run `cargo deny check` and parse the JSON output.
/// # Errors
///
/// If `cargo deny` cannot be spawned, exceeds its timeout, or exits with a
/// status that does not carry a parseable diagnostic stream.
pub fn run_cargo_deny(working_dir: &Path) -> anyhow::Result<DenyResult> {
    let output = run_cargo(
        &["deny", "--format", "json", "check"],
        working_dir,
        CARGO_DENY_TIMEOUT,
        "cargo deny check",
    )
    .map_err(|e| anyhow::anyhow!("failed to run cargo deny: {e}"))?;

    interpret_deny_output(output.status.code(), &output.stdout, &output.stderr)
}

/// Failure bits of `cargo deny check`: advisories 1, bans 2, licenses 4, sources 8.
const CHECK_FAILURE_MASK: i32 = 0b1111;

const fn is_check_failure(code: i32) -> bool {
    code > 0 && code & !CHECK_FAILURE_MASK == 0
}

/// Map cargo-deny's `(exit code, stdout, stderr)` to a parsed `DenyResult` or an error.
///
/// `--format json` writes everything to stderr; `stdout` is taken for parity with the
/// sibling interpreters. A broken `deny.toml` (exit 1) and a usage error (exit 2) share
/// values with check failures; only the stream content tells them apart.
///
/// # Errors
///
/// If cargo-deny failed without a decodable finding, was killed by a signal, or exited
/// outside the check bitset.
pub fn interpret_deny_output(
    exit_code: Option<i32>,
    _stdout: &[u8],
    stderr: &[u8],
) -> anyhow::Result<DenyResult> {
    let stderr = String::from_utf8_lossy(stderr);
    let stderr = stderr.as_ref();
    match exit_code {
        Some(0) => interpret_passing_run(stderr),
        Some(code) if is_check_failure(code) => interpret_failing_run(code, stderr),
        None => anyhow::bail!(
            "cargo deny terminated by signal (exit_code = None); \
             refusing to treat partial diagnostics as authoritative"
        ),
        Some(other) => anyhow::bail!(
            "cargo deny exited with unexpected status code {other}; \
             refusing to treat partial diagnostics as authoritative. \
             stderr (truncated): {:?}",
            truncate_for_log(stderr.trim())
        ),
    }
}

/// cargo-deny exits 0 when every finding is `warning`-level, so a passing run goes
/// through the same partial-decode-loss guard as a failing one.
fn interpret_passing_run(stderr: &str) -> anyhow::Result<DenyResult> {
    let (parsed, diag) = parse_deny_output_inner(stderr);
    // A non-empty stream that decoded no envelope at all is text-mode output, not a
    // clean run.
    if !stderr.trim().is_empty() && diag.envelopes_seen == 0 {
        anyhow::bail!(
            "cargo deny exited with status 0 but stderr carried no decodable JSON \
             envelopes; refusing to score as clean — likely non-JSON (text-mode) \
             output. stderr (truncated): {:?}",
            truncate_for_log(stderr.trim())
        );
    }
    check_partial_decode_loss(&diag, stderr)?;
    Ok(parsed)
}

/// A failing exit promises JSON diagnostics on stderr; anything less is a pipeline failure.
fn interpret_failing_run(code: i32, stderr: &str) -> anyhow::Result<DenyResult> {
    if stderr.trim().is_empty() {
        anyhow::bail!(
            "cargo deny exited with status {code} but produced no diagnostics on stderr; \
             treating as pipeline failure (binary may have crashed before emitting JSON)"
        );
    }
    let (parsed, diag) = parse_deny_output_inner(stderr);
    if diag.entries_emitted == 0 {
        // cargo-deny logs why it gave up (e.g. an invalid `deny.toml`) at `ERROR`.
        if let Some(reason) = &diag.error_log {
            anyhow::bail!(
                "cargo deny exited with status {code} before reporting any finding \
                 (configuration error): {:?}",
                truncate_for_log(reason)
            );
        }
        anyhow::bail!(
            "cargo deny exited with status {code} but stderr decoded zero diagnostics; \
             refusing to score as clean — likely a usage error or non-JSON (text-mode) \
             output. stderr (truncated): {:?}",
            truncate_for_log(stderr.trim())
        );
    }
    check_partial_decode_loss(&diag, stderr)?;
    Ok(parsed)
}

/// What [`parse_deny_output_inner`] saw versus kept, so format drift is detectable.
struct DenyParseDiagnostics {
    /// Envelopes of any `type`; zero from a non-empty stream means not JSON output.
    envelopes_seen: usize,
    /// `diagnostic` envelopes only; counting `log`/`summary` would inflate the denominator.
    candidate_diagnostics: usize,
    entries_emitted: usize,
    /// Message of the first `ERROR` log envelope: why cargo-deny stopped.
    error_log: Option<String>,
}

impl DenyParseDiagnostics {
    const fn dropped(&self) -> usize {
        self.candidate_diagnostics.saturating_sub(self.entries_emitted)
    }
}

/// Max share of candidate diagnostics that may be dropped, as `NUM / DEN`.
///
/// A cargo-deny schema change usually takes out one whole check class while the others
/// keep decoding; the zero-diagnostics check misses that and would render "Advisories:
/// None" over a real vulnerability. One stray unknown code is tolerated.
const MAX_DROPPED_SHARE_NUM: usize = 1;
const MAX_DROPPED_SHARE_DEN: usize = 4;

fn check_partial_decode_loss(diag: &DenyParseDiagnostics, stderr: &str) -> anyhow::Result<()> {
    let dropped = diag.dropped();
    if dropped > 0
        && dropped.saturating_mul(MAX_DROPPED_SHARE_DEN)
            > diag.candidate_diagnostics.saturating_mul(MAX_DROPPED_SHARE_NUM)
    {
        tracing::warn!(
            candidate_diagnostics = diag.candidate_diagnostics,
            entries_emitted = diag.entries_emitted,
            dropped,
            "cargo-deny reported diagnostics that could not be decoded or classified; \
             refusing to treat the surviving subset as the complete finding set"
        );
        anyhow::bail!(
            "cargo deny emitted {candidates} diagnostic line(s) but only \
             {emitted} could be decoded and classified ({dropped} dropped); refusing to score the \
             surviving subset as the complete finding set — suspect a per-code cargo-deny schema \
             change that silently removed a whole diagnostic class. \
             stderr (truncated): {tail:?}",
            candidates = diag.candidate_diagnostics,
            emitted = diag.entries_emitted,
            dropped = dropped,
            tail = truncate_for_log(stderr.trim())
        );
    }
    Ok(())
}

/// One NDJSON envelope. `fields` stays undecoded so recognising a diagnostic does not
/// depend on agreeing with cargo-deny about its shape, the drift the counter exposes.
#[derive(Deserialize)]
struct DenyLine {
    #[serde(rename = "type")]
    line_type: String,
    fields: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct DiagnosticFields {
    severity: Option<String>,
    message: Option<String>,
    code: Option<String>,
    graphs: Option<Vec<DenyGraph>>,
    advisory: Option<DenyAdvisory>,
    /// Undecoded so a `labels` shape change cannot drop every crate diagnostic.
    labels: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct DenyGraph {
    #[serde(rename = "Krate")]
    krate: Option<DenyKrate>,
}

#[derive(Deserialize)]
struct DenyKrate {
    name: String,
}

#[derive(Deserialize)]
struct DenyAdvisory {
    id: String,
    package: Option<String>,
    title: Option<String>,
}

/// The message of a `log` envelope at `ERROR` level, if `line` is one.
fn error_log_message(line: &DenyLine) -> Option<String> {
    if line.line_type != "log" {
        return None;
    }
    let fields = line.fields.as_ref()?;
    let level = fields.get("level")?.as_str()?;
    if !level.eq_ignore_ascii_case("error") {
        return None;
    }
    Some(fields.get("message")?.as_str()?.to_owned())
}

struct DecodedDiagnostic {
    code: String,
    severity: String,
    message: String,
    advisory: Option<DenyAdvisory>,
    graphs: Option<Vec<DenyGraph>>,
    labels: Option<serde_json::Value>,
}

/// Decode one line's envelope, counting every envelope that decodes: any envelope is
/// evidence the stream is JSON, which the exit-0 guard reads.
fn decode_envelope(trimmed: &str, diag: &mut DenyParseDiagnostics) -> Option<DenyLine> {
    match serde_json::from_str(trimmed) {
        Ok(line) => {
            diag.envelopes_seen = diag.envelopes_seen.saturating_add(1);
            Some(line)
        }
        Err(e) => {
            tracing::debug!(
                error = %e,
                line = %truncate_for_log(trimmed),
                "skipping malformed cargo-deny JSON line"
            );
            None
        }
    }
}

fn resolve_severity(code: &str, severity: Option<String>, message: &str) -> String {
    if let Some(severity) = severity {
        return severity;
    }
    tracing::warn!(
        code = %code,
        message = %truncate_for_log(message),
        "cargo-deny diagnostic missing severity; substituting `<missing-severity>` sentinel \
         (treated as actionable / fail-closed by has_issues)"
    );
    MISSING_SEVERITY_SENTINEL.to_string()
}

fn decode_diagnostic(trimmed: &str, diag: &mut DenyParseDiagnostics) -> Option<DecodedDiagnostic> {
    let deny_line = decode_envelope(trimmed, diag)?;
    if deny_line.line_type != "diagnostic" {
        if diag.error_log.is_none() {
            diag.error_log = error_log_message(&deny_line);
        }
        return None;
    }
    // Counted from the envelope, before `fields` decodes, so a diagnostic whose `fields`
    // drifted still counts and trips the drop-rate guard.
    diag.candidate_diagnostics = diag.candidate_diagnostics.saturating_add(1);
    let Some(raw_fields) = deny_line.fields else {
        tracing::debug!(
            line = %truncate_for_log(trimmed),
            "skipping cargo-deny diagnostic with no `fields` object (possible schema drift)"
        );
        return None;
    };
    let fields: DiagnosticFields = match serde_json::from_value(raw_fields) {
        Ok(f) => f,
        Err(e) => {
            tracing::debug!(
                error = %e,
                line = %truncate_for_log(trimmed),
                "skipping cargo-deny diagnostic whose `fields` failed to decode (possible schema drift)"
            );
            return None;
        }
    };
    let Some(code) = fields.code else {
        tracing::debug!(
            severity = %fields.severity.as_deref().unwrap_or(MISSING_SEVERITY_SENTINEL),
            message = %truncate_for_log(fields.message.as_deref().unwrap_or("")),
            "skipping cargo-deny diagnostic with no `code` field (possible schema drift)"
        );
        return None;
    };
    let severity =
        resolve_severity(&code, fields.severity, fields.message.as_deref().unwrap_or(""));
    Some(DecodedDiagnostic {
        code,
        severity,
        message: fields.message.unwrap_or_default(),
        advisory: fields.advisory,
        graphs: fields.graphs,
        labels: fields.labels,
    })
}

/// Severity substituted when cargo-deny omits it; it classifies as unknown, so the gate fails.
pub const MISSING_SEVERITY_SENTINEL: &str = "<missing-severity>";

/// Package a diagnostic is about: advisory package, then `graphs[0]`, then (config-level
/// codes only) the label span, else `<no package>`.
fn resolve_package(diag: &DecodedDiagnostic) -> String {
    diag.advisory
        .as_ref()
        .and_then(|a| a.package.clone())
        .or_else(|| {
            diag.graphs
                .as_ref()
                .and_then(|g| g.first())
                .and_then(|g| g.krate.as_ref())
                .map(|k| k.name.clone())
        })
        .or_else(|| is_unused_license_config(&diag.code).then(|| label_subject(diag)).flatten())
        .unwrap_or_else(|| {
            tracing::debug!(
                code = %diag.code,
                severity = %diag.severity,
                message = %truncate_for_log(&diag.message),
                "cargo-deny diagnostic had no package name in advisory or graphs[0].krate; \
                 substituting <no package> sentinel"
            );
            "<no package>".to_string()
        })
}

/// The first label's `span`: for a config-level diagnostic, the `deny.toml` value.
fn label_subject(diag: &DecodedDiagnostic) -> Option<String> {
    diag.labels.as_ref()?.get(0)?.get("span")?.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

/// Parse cargo-deny stderr without the drop-rate guard; test-only, since production
/// must go through [`interpret_deny_output`].
#[cfg(test)]
pub fn parse_deny_output(stderr: &str) -> DenyResult {
    parse_deny_output_inner(stderr).0
}

fn parse_deny_output_inner(stderr: &str) -> (DenyResult, DenyParseDiagnostics) {
    let mut result = DenyResult::default();
    let mut counts = DenyParseDiagnostics {
        envelopes_seen: 0,
        candidate_diagnostics: 0,
        entries_emitted: 0,
        error_log: None,
    };
    for line in stderr.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some(diag) = decode_diagnostic(trimmed, &mut counts) else {
            continue;
        };
        let Some(class) = classify_code(&diag.code) else {
            tracing::debug!(
                code = %diag.code,
                severity = %diag.severity,
                message = %truncate_for_log(&diag.message),
                "skipping cargo-deny diagnostic with unknown code (possible schema drift)"
            );
            continue;
        };
        push_diagnostic(&mut result, class, diag);
        counts.entries_emitted = counts.entries_emitted.saturating_add(1);
    }
    (result, counts)
}

fn push_diagnostic(result: &mut DenyResult, class: DiagClass, diag: DecodedDiagnostic) {
    let package = resolve_package(&diag);
    match class {
        DiagClass::Advisory => push_advisory(&mut result.advisories, package, diag),
        DiagClass::License => push_wrapped(&mut result.licenses, LicenseEntry, package, diag),
        DiagClass::UnusedLicenseAllowance => {
            push_wrapped(&mut result.unused_license_allowances, LicenseEntry, package, diag);
        }
        DiagClass::Ban => push_wrapped(&mut result.bans, BanEntry, package, diag),
        DiagClass::Source => push_wrapped(&mut result.sources, SourceEntry, package, diag),
    }
}

/// Advisories carry id and title instead of a message, falling back to code and message.
fn push_advisory(section: &mut Vec<AdvisoryEntry>, package: String, diag: DecodedDiagnostic) {
    let (id, title) = match diag.advisory {
        Some(adv) => (adv.id, adv.title.unwrap_or(diag.message)),
        None => (diag.code, diag.message),
    };
    section.push(AdvisoryEntry { id, package, severity: diag.severity, title });
}

/// Push a [`DenyEntry`] through its newtype wrapper constructor `wrap`.
fn push_wrapped<T>(
    section: &mut Vec<T>,
    wrap: fn(DenyEntry) -> T,
    package: String,
    diag: DecodedDiagnostic,
) {
    section.push(wrap(DenyEntry { package, message: diag.message, severity: diag.severity }));
}

#[cfg(test)]
mod tests;
