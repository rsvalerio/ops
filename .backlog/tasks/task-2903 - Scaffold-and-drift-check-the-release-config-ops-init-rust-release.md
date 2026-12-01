---
id: TASK-2903
title: 'Scaffold and drift-check the release config: ops init --rust --release'
status: To Do
assignee: []
created_date: '2026-12-01T18:58:38Z'
updated_date: '2026-12-01 19:24'
labels:
  - foundation
  - release
dependencies: []
parent_task_id: 'TASK-2906'
modified_files: []
priority: medium
ordinal: 165000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/`, `ops init`

**What**: the Rust foundation covers the gate configs, but not the release config every forge-released repo carries. valycheck copied those files from ops and dbsec by hand:
- cog.toml: tag_prefix, branch_whitelist, ignore_merge_commits, skip_ci, the `cargo set-version` pre-bump hook, empty post_bump_hooks;
- dist-workspace.toml: dispatch-releases, allow-dirty ci, linux-gnu targets, publish-jobs;
- in Cargo.toml: `[profile.dist]`, and `[package.metadata.dist] dist = true` for a root package with publish = false;
- the forge bump.yml wrapper and the local publish wrappers.

Its first release then broke on gaps in those copies. `[profile.dist]` was missing: `dist init` adds it, a hand copy did not. A plain template would have copied the same gaps forward. The foundation's write-plus-`--check` model, with waivers, is what keeps a copy honest.

Related: rsvalerio/forge TASK-0065 (release.yml hand edits).

**Origin**: valycheck's first release, 2026-12-01 (valycorp/valycheck #56, #57, #58).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ops init --rust --release writes the missing release files from embedded templates (cog.toml, dist-workspace.toml baseline, Cargo.toml dist profile and metadata, forge wrapper workflows)
- [ ] #2 --check reports drift, with waivers under [foundation.waivers] as for the gate configs
- [ ] #3 docs/foundation.md and docs/releasing.md describe it; ops itself passes the check
<!-- AC:END -->
