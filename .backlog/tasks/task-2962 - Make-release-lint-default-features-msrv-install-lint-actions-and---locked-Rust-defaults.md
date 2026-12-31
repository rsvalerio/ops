---
id: TASK-2962
title: 'Make release-lint, default-features, msrv-install, lint-actions and --locked Rust defaults'
status: Done
assignee: []
created_date: '2026-12-31 09:14'
updated_date: '2026-12-31 09:21'
labels:
  - ops-defaults
  - foundation
dependencies: []
parent_task_id: 'TASK-2960'
modified_files: []
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: crates/core/src/.default.rust.ops.toml, crates/core/src/config/locked.rs, crates/cli/src/msrv_cmd.rs

**What**: qa and qa-next gain release-lint, default-features and msrv-install; verify and verify-fix gain lint-actions. [cargo] locked is on when Cargo.lock exists, unless set to false.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 qa and qa-next run the three gates and verify and verify-fix run lint-actions
- [x] #2 ops msrv passes with a note when no rust-version is declared
- [x] #3 Cargo commands get --locked when every listed workspace has a Cargo.lock; locked = false turns it off

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
msrv-install is a runner builtin, so it runs the current ops and not the one on PATH. ops verify and ops qa pass.
<!-- SECTION:NOTES:END -->
