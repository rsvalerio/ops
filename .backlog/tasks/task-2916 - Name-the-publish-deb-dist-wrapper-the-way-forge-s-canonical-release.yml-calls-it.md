---
id: TASK-2916
title: 'Name the publish-deb-dist wrapper the way forge''s canonical release.yml calls it'
status: To Do
assignee: []
created_date: '2026-12-02 23:18'
labels:
  - foundation
  - release
dependencies: []
modified_files: []
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/publish-deb.yml`, `extensions-rust/foundation/templates/dist-workspace.toml` (`publish-jobs`), `extensions-rust/foundation/src/release.rs` (`WORKFLOWS`)

**What**: the release template names the .deb wrapper `.github/workflows/publish-deb.yml` and lists `./publish-deb` in `publish-jobs`. forge's canonical release.yml (forge `templates/.github/workflows/release.yml`, forge TASK-0065), which consumers now copy, has a `custom-publish-deb-dist` job that calls `./.github/workflows/publish-deb-dist.yml`. forge's docs/consuming.md ("publish-deb-dist") asks for that name, because oxydraw already has a `publish-deb.yml` that builds its own package. A repo that follows forge fails `ops init --rust --release --check` with two drifts: `dist-workspace.toml:dist.publish-jobs: missing items "./publish-deb"` and `.github/workflows/publish-deb.yml: missing`. A repo that follows ops has to edit lines of forge's template that are not marked per-repo, which the release.yml check planned in TASK-2904 would then report.

**Fix**: make ops's template use forge's name: write `publish-deb-dist.yml` and `./publish-deb-dist`, and check that path in `WORKFLOWS`. A transition that accepts either name is also fine.

**Why it matters**: the two release templates from the same owner contradict each other, so every consumer of both has to carry waivers.

**Origin**: valycheck's migration to forge v0.8.0 (valycorp/valycheck#66, 2026-12-02), which waives both drifts in `.ops.toml` until this is fixed.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ops init --rust --release writes .github/workflows/publish-deb-dist.yml and publish-jobs = ["./publish-deb-dist"], matching the custom-publish-deb-dist job in forge's canonical release.yml
- [ ] #2 ops init --rust --release --check passes, with no waiver, on a repo that uses forge's name (valycheck can drop its two publish-deb waivers)
- [ ] #3 A test covers the wrapper name and the publish-jobs entry
<!-- AC:END -->
