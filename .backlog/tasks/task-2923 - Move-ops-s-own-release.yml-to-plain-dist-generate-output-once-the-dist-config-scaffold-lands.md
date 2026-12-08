---
id: TASK-2923
title: 'Move ops''s own release.yml to plain dist generate output once the dist-config scaffold lands'
status: Done
assignee: []
created_date: '2026-12-06 10:56'
updated_date: '2026-12-08 20:59'
labels:
  - release
dependencies:
  - TASK-2920
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'own-release-yml-plain-dist'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `.github/workflows/release.yml`, `dist-workspace.toml`

**What**: after TASK-2920's rework (#193), `ops init --rust --release` scaffolds dist config and runs `dist generate` instead of a hand-maintained release.yml. ops's own release.yml is still the hand-edited copy. Apply the same config to ops (keeping its homebrew publish job and its permissions), drop `allow-dirty = ["ci"]`, regenerate, and check that `dist plan` passes. Do the same for valycorp/valycheck in a separate PR there (it also carries publish-deb-dist and publish-ghcr).

Depends on #193 merging and an ops release that ships it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops's release.yml equals dist generate output and allow-dirty is gone
- [x] #2 ops foundation-release passes on ops itself
- [x] #3 The next ops release runs green on the regenerated file
- [x] #4 A matching change is filed or done for valycheck

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-08 (ops PR): release.yml is now plain `dist generate --mode=ci` output (dist 0.34.0). dist-workspace.toml: cargo-dist-version 0.31.0 -> 0.34.0, allow-dirty = ["ci"] dropped, github-build-setup = "../dist-build-setup.yml", [dist.github-action-commits] (checkout, upload-artifact, download-artifact pins unchanged), [dist.github-custom-job-permissions] (publish-deb-dist: contents read; publish-ghcr as the template has it). publish-homebrew keeps dist's default permissions (id-token, packages write), which is what it had. New .github/dist-build-setup.yml from the template. Regenerated diff: the publish jobs now call `$/` with `secrets: inherit` (the wrappers still forward only GH_APP_PRIVATE_KEY), dist installer v0.34.0, the build-setup steps (toolchain + SHELLOPTS=pipefail). `dist plan` passes; the four release.yml waivers are gone from .ops.toml. mise.toml ops pin 0.95.0 -> 0.102.0 so CI's Workflow Guard lint-actions accepts `$/` + inherit. dependabot excludes release.yml; ci.yml, wrapper comments and docs/releasing.md updated.
AC #2: `ops init --rust --release --check` passes with no release drift. It still reported 9 house-gate drifts in .ops.toml ([cargo] locked, release-lint, default-features, msrv-install, foundation-release and their [extend.qa] entries), not release config; per t44 they are waived with reasons and TASK-2925 adopts them.
AC #3 open: checkable only on the first release after merge. AC #4: handled by the valycheck PR (separate worker), recorded once it reports.

Per forge-0068 via t44: publish-homebrew now gets { contents = "read" } in [dist.github-custom-job-permissions] instead of dist's default; the wrapper mints its own App token for the tap push. The template still lacks that entry: TASK-2926.

AC #4: done for valycheck in valycorp/valycheck#79 (valycheck TASK-0326), by the valycheck-2923 worker. It found one more ops gap, filed as TASK-2929: the mise.toml template has no cargo-dist pin, so foundation-release's dist plan fails in CI.

AC#3 verified 2026-12-08. The v0.103.0 release (Release run 48153504116, workflow_dispatch on main) ran green on the plain dist-generated release.yml. All ten jobs passed: plan, the four build-local-artifacts targets, build-global-artifacts, host, custom-publish-homebrew, custom-publish-deb-dist and announce. The release carries every expected asset (4 target tarballs, installer, ops.rb, source).

<!-- SECTION:NOTES:END -->
