---
id: TASK-2905
title: 'Foundation: set sccache through mise.toml [env], not .cargo/config.toml'
status: Done
assignee: []
created_date: '2026-12-01T18:58:45Z'
updated_date: '2026-12-01 19:26'
labels:
  - foundation
  - build
dependencies: []
parent_task_id: 'TASK-2907'
modified_files: []
priority: low
ordinal: 167000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/mise.toml`, docs/foundation.md

**What**: valycheck sets `build.rustc-wrapper = "sccache"` in `.cargo/config.toml`. That file applies on every machine that runs cargo, including runners that never install sccache: forge's bump, dist's plan and build jobs, and Docker builds. So far it has needed three separate `RUSTC_WRAPPER=""` overrides (release.yml, the cog hook, the CI deb job).

`[env] RUSTC_WRAPPER = "sccache"` in mise.toml applies only where mise is active: laptops after `mise install`, and rust-ci through mise-action, where sccache is pinned too. Everywhere else, builds run without the wrapper and cannot fail on its absence.

**Decide**: whether the foundation offers sccache at all. If it does, it goes as an optional mise.toml entry with that doc note.

Related: rsvalerio/forge TASK-0059 (bump rustc wrapper).

**Origin**: valycheck's first release, 2026-12-01 (valycorp/valycheck #56, #57, #58).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 docs/foundation.md recommends mise [env] over .cargo/config.toml for rustc-wrapper, and says why
- [x] #2 If sccache becomes a template option, --check handles it without forcing it on repos that don't use it

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decision: the foundation documents sccache but does not template it. docs/foundation.md gains "Compiler cache: sccache", recommending [tools] sccache + [env] RUSTC_WRAPPER in the repo's own mise.toml over .cargo/config.toml build.rustc-wrapper, and why (cargo config applies on every machine incl. release/packaging/Docker runners without sccache; mise [env] only where mise is active). No template entry: every key a template sets is required by --check (compare.rs reports a missing key as drift), so an [env]/sccache entry could not be optional without a new mechanism. AC2 is therefore satisfied vacuously; repo-added [tools]/[env] keys are already ignored by --check.
<!-- SECTION:NOTES:END -->
