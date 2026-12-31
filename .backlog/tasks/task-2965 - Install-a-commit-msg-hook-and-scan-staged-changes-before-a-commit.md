---
id: TASK-2965
title: 'Install a commit-msg hook and scan staged changes before a commit'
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
**What**: ops run-before-commit install also installs a commit-msg hook running ops lint-commits --file, and pre-commit runs ops secrets --staged. Refuse when core.hooksPath is set, since git would ignore the hooks. feat/init-commits scaffolds .githooks with core.hooksPath for the same purpose: settle on one mechanism before starting.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A message that is not conventional is refused at commit time
- [x] #2 A staged secret is refused at commit time
- [x] #3 Installing under core.hooksPath fails with an explanation

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Settled on hooks built into ops. A linked worktree now installs into the common hooks directory, and install asks nothing where .ops.toml already has the command.
<!-- SECTION:NOTES:END -->
