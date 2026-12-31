---
id: TASK-2964
title: 'Add ops secrets, a gitleaks scan of the git history'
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
**What**: a builtin running gitleaks over the whole history with --redact, and --staged for hooks. ops sec scans only the working tree. gitleaks is pinned in the mise.toml template. Reconcile with the secrets command feat/init-commits scaffolds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops secrets fails on a secret a later commit removed
- [x] #2 A shallow clone is refused
- [x] #3 The --staged flag scans only what is staged

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
ops secrets added; gitleaks pinned in the mise.toml template. The two history findings in this repo are the jwt.io sample token, listed in .gitleaksignore.
<!-- SECTION:NOTES:END -->
