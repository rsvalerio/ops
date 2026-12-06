---
id: TASK-2918
title: 'Decide which of valycheck''s hand-written gates and baseline files become stack defaults or scaffolded files'
status: Done
assignee: []
created_date: '2026-12-06 09:42'
updated_date: '2026-12-06 11:03'
labels:
  - foundation
  - scaffold
dependencies: []
parent_task_id: 'TASK-2917'
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'init-rust-house-gates'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `.ops.toml` stack defaults, `extensions-rust/foundation/templates/`

**What**: valycheck's `.ops.toml` carries about 60 lines that every new Rust repo of this house would want and currently copies: `[cargo] locked = true`; the `doc` composite with public and private legs under `-D warnings`; `release-lint`; `default-features`; `msrv-install`; `foundation-release`; `[extend.qa]` naming them plus `test-ignored`; `[extend.verify] commands = ["doc-ids"]`. It also carries `trivy.yaml` (the `pkg.relationships` list that stops workspace members matching crates.io advisories), `.gitignore`, and the `[profile.dev]` and `[profile.release]` tables.

forge docs/foundation.md says a repo's `.ops.toml` holds only its exceptions. For each item above decide: a Rust stack default (nothing to copy), a scaffolded file with a check, or left to the repo. Then implement the decision.

Reference: valycorp/valycheck `.ops.toml`, `trivy.yaml`, `.gitignore`, `Cargo.toml` profiles.

**Origin**: review of valycheck's bootstrap (2026-11-28 to 2026-12-05). `ops init --rust --release` (ops 0.98.2) on a fresh `cargo new` writes the gate configs, cog.toml, dist-workspace.toml and the bump and publish-deb-dist wrappers; everything below was still written by hand in valycorp/valycheck, which is the reference copy.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each listed item has a recorded decision: stack default, scaffolded, or per-repo
- [x] #2 After the change a fresh repo gets the agreed set from ops init with no hand-written .ops.toml commands
- [x] #3 valycheck can delete the entries that became defaults and still pass ops qa

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Proposal (decision pending from t44; nothing implemented yet).

Legend: DEFAULT = Rust stack default in crates/core/src/.default.rust.ops.toml or an ops builtin (nothing in the repo); SCAFFOLD = written by `ops init --rust` and held by `ops init --rust --check` (waivable under [foundation.waivers]); REPO = left to the repo.
Opt-out note: ops has no way to drop one step from a default composite; a repo that does not want a default qa/verify step redeclares the whole composite (and stops getting new defaults). That is the cost line for every DEFAULT gate below.

| # | Item (valycheck) | Proposal | Why | Cost to a repo that does not want it |
|---|---|---|---|---|
| 1 | [cargo] locked = true | SCAFFOLD: `ops init --rust` writes it into .ops.toml; check reports `.ops.toml:cargo.locked` when absent | Must stay off for a bare default (--locked refuses a missing Cargo.lock), but every house repo wants it, and CI already forces it via OPS__CARGO__LOCKED | One waiver line; locally, adding a dependency needs one plain `cargo build`/`cargo update -w` before ops gates pass |
| 2 | doc composite (doc-public + doc-private, RUSTDOCFLAGS=-D warnings) | DEFAULT: replaces today's single private-items `doc` | Today's `doc` passes on rustdoc warnings (the template sets broken_intra_doc_links = warn, no -D warnings), and only a public-only build sees private_intra_doc_links | Existing rustdoc warnings fail verify after upgrading ops; one more `cargo doc` pass in verify; opt-out = redeclare [commands.doc] |
| 3 | release-lint (clippy --release, -D warnings) | DEFAULT command, appended to default qa and qa-next | Only gate that compiles #[cfg(not(debug_assertions))] arms; clippy does no codegen, so it is a check pass under a second fingerprint, not an optimized build | One extra clippy pass in qa (build scripts/proc-macros rebuilt in release); opt-out = redeclare qa |
| 4 | default-features (clippy --workspace --lib --bins, no dev targets) | DEFAULT command (named clippy-default), appended to default qa and qa-next | Every default leg is --all-features + dev targets, so cfg(not(feature)) arms and test-only helpers leaking into prod are never linted | One extra clippy pass; near-duplicate for featureless crates; ops's own --all-targets clippy-default stays an override in ops's .ops.toml |
| 5 | msrv-install (`ops msrv --install`) | DEFAULT qa step, with `ops msrv` changed to skip (pass, with a note) when Cargo.toml declares no rust-version | The builtin already reads rust-version and clippy.toml msrv; nothing per-repo left to write. Today it errors without rust-version, hence the skip | First qa run downloads a minimal toolchain (~100-200 MB) and does one cargo check on it; opt-out = drop rust-version or redeclare qa |
| 6 | foundation-release (`ops init --rust --release --check`) | DEFAULT: builtin `foundation` also runs the release comparison when cog.toml or dist-workspace.toml exists (like release-check), and `foundation` joins default qa/qa-next | Removes the hand-written command; release config only checked where it exists | A Rust repo that never ran `ops init --rust` fails qa until it does, waives, or redeclares qa. Alternative if that is too strong: SCAFFOLD an `[extend.qa] commands = ["foundation"]` line |
| 7 | [extend.qa] test-ignored | REPO | #[ignore] tests are usually ignored because they need docker/network/time; a default would break repos whose ignored tests need infra | none (valycheck keeps its one-line extend) |
| 8 | [extend.verify] doc-ids | DEFAULT: appended to default verify and verify-fix | No build, milliseconds, closed prefix list (TASK-, SEC-, ...) so UTF-8/SHA-256 do not match | A repo that cites such ids in /// docs on purpose fails verify; opt-out = redeclare verify |
| 9 | trivy.yaml pkg.relationships (root, direct, indirect, unknown) | DEFAULT in `ops sec`: pass --pkg-relationships root,direct,indirect,unknown unless a trivy config file at the scan root is present (then the repo's file wins) | Pure false-positive fix (workspace members matched by name to crates.io advisories); applies to every stack with workspaces | A repo that wants workspace members scanned writes its own trivy.yaml; no file to copy otherwise |
| 10 | .gitignore | SCAFFOLD, append-only, no drift check: `ops init --rust` appends template lines missing from the existing file (cargo new already writes /target) | Taste file; a check would be noise. Template: target/ (any depth), .env, .env.*, IDE, OS, *.profraw, /reports/. Leave out .claude/.cursor (personal tooling; .claude/settings.json is often committed) | none: lines only appended, never removed |
| 11 | [profile.dev] (opt-level 0, debug=false, incremental=false) | REPO | Tuned for sccache, which the foundation deliberately does not impose; without sccache it slows rebuilds and removes debugger info. The rust-make-build-fast skill is where this belongs | n/a |
| 12 | [profile.release] (lto thin, codegen-units 1, strip symbols) | REPO | What ships is [profile.dist], already templated (inherits release, lto thin); codegen-units/strip are size-vs-build-time taste | n/a |

Result for valycheck after implementation: .ops.toml keeps [cargo] locked (scaffolded), [extend.qa] test-ignored, [foundation.waivers], [lint_actions], [output]; it deletes doc/doc-public/doc-private, release-lint, default-features, msrv-install, foundation-release, [extend.verify], and trivy.yaml.

Implementation order once decided: (a) stack defaults 2,3,4,8 in .default.rust.ops.toml + docs/command-mappings.md; (b) msrv skip and foundation-includes-release (5,6) in ops-rust-foundation/msrv_cmd; (c) ops sec relationships (9); (d) scaffold + check for locked and .gitignore append (1,10) in init --rust; (e) CHANGELOG-visible feat commits; ops's own .ops.toml reviewed for redeclared steps.

Decision (2026-12-06, user via t44): implement the proposal with these changes.
- Items 3 (release-lint), 4 (default-features), 5 (msrv-install), 6 (foundation-release) are NOT stack defaults: ops init --rust writes them into .ops.toml (the [commands.*] definitions plus [extend.qa] entries; foundation-release only with --release), and the foundation check reports them missing as drift, waivable per location.
- Items 2 (doc composite), 8 (doc-ids in verify), 9 (ops sec pkg-relationships) become defaults as proposed.
- Items 1 ([cargo] locked) and 10 (.gitignore append-only) are scaffolded as proposed.
- Items 7 (test-ignored), 11 ([profile.dev]), 12 ([profile.release]) stay per repo.
- New item 13: the lints template carries valycheck's pedantic/nursery allow block (cast_possible_truncation, cast_possible_wrap, cast_precision_loss, cast_sign_loss, items_after_statements, missing_const_for_fn, option_if_let_else, redundant_pub_crate, similar_names), each with its reason comment.
Implemented in this branch (PR #191), rebased onto main after #192 and #193.

Implemented in PR #191:
- Stack defaults: `doc` is a parallel composite of `doc-public` and `doc-private`, both RUSTDOCFLAGS=-D warnings; `doc-ids` appended to `verify` and `verify-fix` (crates/core/src/.default.rust.ops.toml). ops's own .ops.toml keeps the old single private-items `doc` as an override, because ops still has private intra-doc links outside public-docs/missing-docs.
- `ops sec`: the vuln scan passes --pkg-relationships root,direct,indirect,unknown unless trivy.yaml is in the cwd or TRIVY_CONFIG/TRIVY_PKG_RELATIONSHIPS is set; --dry-run names it.
- Scaffold + check (extensions-rust/foundation/src/gates.rs, templates/ops-gates.toml): `ops init --rust` merges [cargo] locked = true, release-lint, default-features, msrv-install and their [extend.qa] entries into .ops.toml; --release adds foundation-release. Drift locations: .ops.toml:cargo.locked, .ops.toml:commands.<name>[.program|.args], .ops.toml:extend.qa.commands.<name> (a redeclared [commands.qa] that names the gate also counts). foundation-release is only checked under --release, and a waiver for it is not reported unused by the plain check. Prints a note when Cargo.lock is missing.
- .gitignore (gitignore.rs, templates/gitignore): append-only, no check.
- Lints template: valycheck's pedantic/nursery allow block with reasons. compare.rs treats an `allow` baseline as met when the lint is left out.
- Verified: ops verify and ops qa pass here. On a copy of valycheck with doc/doc-public/doc-private, [extend.verify] and trivy.yaml deleted, `ops init --rust --release --check` reports no drift (5 existing waivers), `ops verify` passes 10/10 (with RUSTC_WRAPPER cleared, since sccache could not build in the scratch copy), and `ops sec` passes. The rest of valycheck's qa (tests, msrv, etc.) was not run there; those legs are unchanged.

<!-- SECTION:NOTES:END -->
