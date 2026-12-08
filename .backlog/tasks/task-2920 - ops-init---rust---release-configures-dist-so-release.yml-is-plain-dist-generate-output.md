---
id: TASK-2920
title: 'ops init --rust --release configures dist so release.yml is plain dist generate output'
status: Done
assignee: []
created_date: '2026-12-06 09:42'
updated_date: '2026-12-08 20:21'
labels:
  - foundation
  - scaffold
  - release
dependencies: []
parent_task_id: 'TASK-2917'
modified_files: []
priority: high
ordinal: 1000
dedup_key: 'init-rust-release-yml'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/src/release/`, `docs/foundation.md`, `docs/releasing.md`

**What**: docs/foundation.md says "release.yml is not a template: generate it with dist generate, then harden it". forge now ships the hardened file (`templates/.github/workflows/release.yml` at v1, 385 lines in valycheck's copy) with each edit marked `# forge edit N` and each line a repo adapts marked `# forge per-repo`. The per-repo lines follow from files ops already reads: the dist version in the installer URL from `cargo-dist-version`, and one `custom-publish-*` job plus its `needs` and `if` clause per entry in `publish-jobs`. So ops can write the file and compare a repo's copy with it, with only the per-repo lines allowed to differ.

Decide first how ops gets the template: embedded at a forge version (and bumped with forge releases, as the wrapper templates are), or fetched. Embedding matches the rest of the foundation.

Reference: valycorp/valycheck `.github/workflows/release.yml`; forge docs/consuming.md, "release.yml for cargo-dist".

**Origin**: review of valycheck's bootstrap (2026-11-28 to 2026-12-05). `ops init --rust --release` (ops 0.98.2) on a fresh `cargo new` writes the gate configs, cog.toml, dist-workspace.toml and the bump and publish-deb-dist wrappers; everything below was still written by hand in valycorp/valycheck, which is the reference copy.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops init --rust --release writes the dist config (action pins, custom-job permissions, github-build-setup and .github/dist-build-setup.yml, no allow-dirty) and runs dist generate --mode=ci, or says to when dist is missing
- [x] #2 ops init --rust --release --check runs dist plan for release.yml and reports allow-dirty = ["ci"] and missing generated files as drift; the embedded forge release.yml template and its comparison are removed
- [x] #3 ops release-check flags build.rustc-wrapper in .cargo/config.toml when dist-workspace.toml exists
- [x] #4 ops lint-actions accepts uses: $/... and accepts secrets: inherit only on a same-repo $/ call
- [x] #5 docs/foundation.md documents the generated release.yml and the Dependabot guidance (exclude release.yml; pins move in dist-workspace.toml)
- [x] #6 Upstream: a cargo-dist PR for pipefail on the build-local Install dist step, and a #2282 comment proposing github-custom-job-secrets, both linked here

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decision (how ops gets the template): embedded. extensions-rust/foundation/templates/release.yml is a verbatim copy of forge templates/.github/workflows/release.yml at v1 (commit 9f51284, read from origin since the local forge v1 tag was stale at d1e90f7, which has no template). It ships with ops releases like the other foundation templates; a forge template refresh is a copy over that file, and the test rendering_the_templates_own_jobs_reproduces_it fails if the per-repo anchors moved. Fetching was rejected: init and --check would need the network and a ref to trust, and the check would no longer be reproducible for a given ops version.

Rendering: the dist install URL takes cargo-dist-version; one custom-<entry> job per "./<entry>" in publish-jobs (forge's block for publish-homebrew, publish-deb-dist, publish-ghcr; any other local job gets a generic block with contents: read, no secrets and a per-repo comment), in publish-jobs order, plus its announce needs line and if clause. With no jobs, the edit-5 comment is dropped too. The scaffold renders from the dist-workspace.toml it leaves behind (the repo's when kept, the template's when written or forced) and refuses a dist-workspace.toml that does not parse before writing anything.

--check: per-repo lines vs dist-workspace.toml (release.yml:jobs.plan for the version, release.yml:jobs.custom-<name> for missing/extra jobs, dist-workspace.toml:dist.publish-jobs for built-in non-"./" entries), then an LCS line diff against the template rendered with the repo's own per-repo choices, so each disagreement is reported once. Blank lines, comments and uses: refs are ignored (Dependabot moves pins; lint-actions holds them to SHAs; comments are the repo's own). A job the template lacks is the repo's own block. Drift is located at release.yml:jobs.<job> so a waiver can name one job.

Also: the dist-workspace template moves to cargo-dist 0.34.0, the version the forge template is generated from. ops's own release.yml gained forge edits 2 (RUSTC_WRAPPER=""), 4 (pipefail on the build-local dist install) and 5 (custom-publish-homebrew permissions contents: read instead of id-token/packages write; publish-homebrew.yml mints an App token and uses neither) so ops_own_release_config_passes holds; its own comments stay. ops itself still pins dist 0.31.0.

AC#3 verified by hand: cargo new + repository + rust-version, ops init --rust --release, then dist 0.34.0 dist plan (RUSTC_WRAPPER= for the local sccache shim) succeeds and leaves release.yml untouched; ops init --rust --release --check and ops lint-actions pass.

Gates: ops verify passed; ops qa passed (first run hit the flaky macOS pty test ops-runner raw_foreground::ctrl_c_on_the_pty_still_cancels_the_run, unrelated; the rerun passed 8/8).

HOLD (2026-12-06): PR #193 is a draft. The user wants release.yml to be plain `dist generate` output, with allow-dirty = ["ci"] dropped. Below is what dist 0.34.0 can express in config. Sources: the dist source at v0.34.0 (book/src/reference/config.md, cargo-dist/src/config/v1/ci/github.rs, templates/ci/github/release.yml.j2, src/config/mod.rs PublishStyle), and `dist generate --mode=ci` / `dist plan` (dist 0.34.0) run on a scratch `cargo new` crate with forge's fixture dist-workspace.toml.

| forge edit | dist 0.34.0 config? | Proof / note |
|---|---|---|
| 1 SHA pins | YES: [dist.github-action-commits]. The value is inserted verbatim after @, so "SHA # v7.0.1" also gives the version comment | The generated uses: lines are byte-identical to forge's template. Caveat: Dependabot can no longer move the pins, because it would edit release.yml and dist plan would then fail as out of date. Pins move in dist-workspace.toml (dist #2297/#2323 open), and Dependabot needs exclude-paths for release.yml |
| 2 RUSTC_WRAPPER="" | NOT NEEDED when the wrapper is set in mise [env] (valycheck; ops's foundation docs) | Proven with a scratch mise.toml [env] RUSTC_WRAPPER=no-such-wrapper: dist plan run without mise, as on a runner, exits 0. Only .cargo/config.toml build.rustc-wrapper breaks it, and RUSTC_WRAPPER= then fixes it. dist has no workflow-level env config; github-build-setup could set it for build-local only. Proposal: ops release-check flags build.rustc-wrapper in .cargo/config.toml when release config exists |
| 3 workspace toolchain | YES: github-build-setup = "../dist-build-setup.yml" (relative to .github/workflows; keep the steps file out of workflows/, where GitHub would parse it as a workflow) | The generated step is identical apart from YAML quoting, and it runs before "Install dist". rust-toolchain-version is deprecated and static, and rust-toolchain.toml would pin laptops too |
| 4 pipefail on build-local "Install dist" | NOT DIRECTLY. Workaround: a build-setup step that runs echo SHELLOPTS=pipefail >> $GITHUB_ENV | bash imports SHELLOPTS from the environment (checked locally: SHELLOPTS=pipefail bash -e -c 'false | true' exits 1). Unverified on a GitHub runner; it needs one CI run, and it makes every later bash step in that job pipefail. Upstream: PR the template to give the step shell: bash + set -o pipefail on non-Windows runners, as the plan job already has (related: #593, #1941) |
| 5a uses: path | NOT NEEDED: forge's premise is wrong | dist 0.34.0 deliberately writes uses: $/.github/workflows/<name>.yml (commit 95694744, issue #2456): GitHub's self-repository syntax, changelog 2026-07-30, which is stricter than ./. actionlint (local version) and ops lint-actions ("names no ref; pin it") both still reject it: an ops lint-actions bug to fix, and forge docs/consuming.md edit 5 to correct |
| 5b secrets: inherit | NO: hard-coded in the template for every custom job | Upstream: dist #2282 (open) asks for explicit secret scoping on custom jobs. Propose github-custom-job-secrets = { "publish-deb-dist" = ["GH_APP_PRIVATE_KEY"] }. Until then, ops lint-actions needs an exemption for secrets: inherit on a $/ or ./ same-repo callee (the wrapper still forwards only what it names to forge) |
| 5c permissions | YES: [dist.github-custom-job-permissions] "publish-deb-dist" = { contents = "read" }, etc. | The generated permissions blocks match forge's (contents read; ghcr adds packages write) |
| 6 announce needs/if | NOT NEEDED | dist writes them itself; edit 6 exists only because allow-dirty stops regeneration |

Remote reusable workflows as custom jobs: NO. PublishStyle accepts only "./<name>", "homebrew" and "npm". publish-jobs = ["rsvalerio/forge/.github/workflows/publish-deb-dist.yml@v1"] fails dist generate (UnrecognizedJobStyle), and the name is pasted into uses: $/.github/workflows/<name>.yml unchecked: "./../x@v1" generates "$/.github/workflows/../x@v1.yml". So the local wrapper stays (open upstream: #2216). A remote form would cut forge's chain from three levels to two.

Dropping allow-dirty works: with the config above, dist plan passes on the regenerated file and fails ("run 'dist init' to update the file") once release.yml is hand-edited. That check would replace ops's release_yml comparison.

Blockers to plain output today: 5b secrets: inherit (upstream, or an ops lint-actions exemption) and 4 pipefail (upstream, or the SHELLOPTS workaround once a runner confirms it). Everything else is dist config that ops can scaffold: github-action-commits, github-custom-job-permissions, github-build-setup plus .github/dist-build-setup.yml.

Rebased onto origin/main after TASK-2919 (#192) merged; ops verify passed after the rebase.

Rework (2026-12-06, user-approved via t44): release.yml is now plain `dist generate --mode=ci` output, and the embedded forge template and its comparison are gone.
- **Scaffold.** dist-workspace.toml (cargo-dist 0.34.0) carries [dist.github-action-commits] ("SHA # vX" pins), [dist.github-custom-job-permissions] (publish-deb-dist contents read; publish-ghcr contents read + packages write) and github-build-setup = "../dist-build-setup.yml", and no allow-dirty. .github/dist-build-setup.yml holds the workspace toolchain step and the SHELLOPTS=pipefail step, which is marked unproven on a runner. `ops init --rust --release` then runs `dist generate --mode=ci` when release.yml is missing or --force is given. With dist missing, it prints a todo line and exits 0. A failed dist run exits 1.
- **Check.** --check runs `dist plan` (src/release/dist_cli.rs). A failure, or dist not installed, is drift at .github/workflows/release.yml. A missing release.yml or build-setup file is drift, and so is allow-dirty containing "ci". The action pins are excluded from the baseline. New static rule (release-check): .cargo/config.toml build.rustc-wrapper when dist-workspace.toml exists.
- **lint-actions.** `uses: $/...` is exempt like ./. `secrets: inherit` passes only in a job block whose job-level uses: starts with $/.
- **ops's own config.** Its release.yml and dist-workspace.toml are unchanged. .ops.toml [foundation.waivers] covers allow-dirty, github-build-setup, github-custom-job-permissions and the build-setup file until ops moves to plain dist output (separate task). ops_own_release_config_passes applies those waivers.
- **Verified end to end.** Started from cargo new, with repository and rust-version set. `ops init --rust --release` with dist 0.34.0 on PATH (clean env, no mise) generated release.yml. --check, lint-actions and release-check all passed. A hand edit to release.yml became drift through dist plan.
- **Docs.** foundation.md has a "release.yml is plain dist output" section with Dependabot guidance: exclude-paths for release.yml, and pins move in dist-workspace.toml.

Upstream (2026-12-06):
- cargo-dist PR https://github.com/axodotdev/cargo-dist/pull/2604. The build-local "Install dist" step gets shell: bash (-eo pipefail) on sh matrix entries; pwsh stays on Windows. It also updates 49 snapshots. Their integration tests pass locally with shellcheck off PATH; the remaining failure is the same one-off "dist build -aglobal" failure seen on main. Once it is released, drop the SHELLOPTS=pipefail step from dist-build-setup.yml.
- #2282 comment proposing github-custom-job-secrets: https://github.com/axodotdev/cargo-dist/issues/2282#issuecomment-7456466516

Rebased onto #194 (--service), 2026-12-06. Ran ops init --rust --service end to end with real dist 0.34.0 in a clean env. dist generate emits custom-publish-deb-dist and custom-publish-ghcr (publish-ghcr: contents read, packages write; both use $/ with secrets: inherit). dist plan exits 0, and --service --check, lint-actions and release-check all pass. The dist program is now carried by Scope::Release/Service, and check_with_service runs dist plan as well.

Closed 2026-12-08: all six ACs were checked, and PR #193 merged 2026-12-06 and shipped in v0.101.0/v0.102.0. The ops-side follow-ups are done: TASK-2923 (ops own release.yml, PR #198), and TASK-2925..2929 (wave47, PR #207).

<!-- SECTION:NOTES:END -->
