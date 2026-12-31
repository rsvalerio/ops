---
id: TASK-2967
title: 'Add [cargo.feature_sets] to lint and test each feature set alone'
status: Done
assignee: []
created_date: '2026-12-31 09:14'
updated_date: '2026-12-31 12:07'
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
**What**: my-app = ["server", "cli", "worker"] generates features-lint and features-test as matrix commands with --no-default-features, and adds them to qa. ops feature-matrix (cargo hack check --each-feature) already checks each feature alone; decide whether to extend it instead.

<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each listed feature is linted and tested alone
- [x] #2 A repo without the table runs nothing new

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Kept ops feature-matrix as it is: it only type-checks, through cargo-hack. The two commands are generated before [extend] and [skip], in crates/core/src/config/feature_sets.rs.
<!-- SECTION:NOTES:END -->
