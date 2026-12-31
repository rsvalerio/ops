---
id: TASK-2960
title: 'Move the house gates into ops so a Rust repo .ops.toml holds only its exceptions'
status: Done
assignee: []
created_date: '2026-12-31 09:14'
updated_date: '2026-12-31 12:09'
labels:
  - ops-defaults
  - foundation
dependencies: []
modified_files: []
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**What**: make the gates every house repo copies into .ops.toml part of ops itself. Three pull requests: defaults and opt-out, then secrets, commit checks and gate, then feature sets.

**Reverses TASK-2918**: on 2026-12-06 [cargo] locked, release-lint, default-features and msrv-install were scaffolded into each repo because of their cost. On 2026-12-31 the owner decided they are defaults for every Rust repo, scaffolded or not; the slower qa is accepted and [skip.<composite>] covers exceptions.

**Origin**: review of the .ops.toml of a new Rust repo.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every subtask is Done
- [x] #2 A Rust repo passes ops verify and ops qa with none of the moved entries in its .ops.toml

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
This repo passes ops gate with none of the moved entries in its .ops.toml.
<!-- SECTION:NOTES:END -->
