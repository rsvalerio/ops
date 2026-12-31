---
id: TASK-2966
title: 'Add a default gate composite: verify, qa, secrets, lint-commits'
status: Done
assignee: []
created_date: '2026-12-31 09:14'
updated_date: '2026-12-31 09:34'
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
**What**: one command for everything CI runs. Local at first: forge rust-ci runs only verify and qa on a shallow checkout, so CI needs a forge change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops gate runs the four steps and stops at the first failure
- [x] #2 The docs say what CI needs before it can run gate

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Order is lint-commits, secrets, verify, qa: cheapest first. docs/command-mappings.md says CI needs fetch-depth: 0.
<!-- SECTION:NOTES:END -->
