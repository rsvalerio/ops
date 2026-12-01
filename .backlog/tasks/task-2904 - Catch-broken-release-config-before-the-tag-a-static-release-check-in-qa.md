---
id: TASK-2904
title: 'Catch broken release config before the tag: a static release check in qa'
status: To Do
assignee: []
created_date: '2026-12-01T18:58:42Z'
updated_date: '2026-12-01 19:24'
labels:
  - foundation
  - release
  - qa
dependencies: []
parent_task_id: 'TASK-2906'
modified_files: []
priority: medium
ordinal: 166000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: new built-in (for example `ops release-check`) added to the Rust stack's qa

**What**: PR runs of a dist release.yml only run `dist plan`, so valycheck's release failures surfaced only after the bump had tagged. Each one is statically detectable:
- dist-workspace.toml exists but Cargo.toml has no `[profile.dist]`;
- cog's pre-bump hooks call cargo, `.cargo/config.toml` sets a rustc-wrapper, and the hook does not clear it (which matters until forge's bump does);
- `cargo-dist-version` differs from mise.toml's cargo-dist pin;
- cog.toml has push post-bump hooks, which forge rejects;
- the root package has publish = false and no `[package.metadata.dist] dist = true` (dist says "nothing to release").

An optional heavier leg could run `dist build --artifacts=local` for the host target. It takes about 3 minutes and would have caught the missing profile directly.

Related: rsvalerio/forge TASK-0058 (bump hides hook failures) and TASK-0059 (bump rustc wrapper).

**Origin**: valycheck's first release, 2026-12-01 (valycorp/valycheck #56, #57, #58).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The check fails on each case above, with a message that names the fix
- [ ] #2 It is in the Rust stack's qa when dist-workspace.toml or cog.toml is present, and skipped otherwise
- [ ] #3 Unit tests cover each rule
<!-- AC:END -->
