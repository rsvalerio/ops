---
id: TASK-2964
title: 'Add ops secrets, a gitleaks scan of the git history'
status: To Do
assignee: []
created_date: '2026-12-31 09:14'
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
- [ ] #1 ops secrets fails on a secret a later commit removed
- [ ] #2 A shallow clone is refused
- [ ] #3 The --staged flag scans only what is staged
<!-- AC:END -->
