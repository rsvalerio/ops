---
id: TASK-2910
title: 'wave overlap ignores the file scope recorded on the wave parent'
status: Done
assignee: []
created_date: '2026-12-01 19:39'
updated_date: '2026-12-01 19:47'
labels:
  - backlog
  - bug
dependencies: []
parent_task_id: 'TASK-2913'
modified_files: []
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `crates/backlog/src/` (wave overlap)

**What**: `ops backlog wave overlap --json` computes each wave's file scope only from its members' `modifiedFiles`. It ignores the `modified_files` recorded on the wave parent by `ops backlog wave create --modified-file`. For waves 42 and 43 (members with no `modifiedFiles`), it reported `files: []` and no overlaps, although both parents recorded scopes that share 4 paths.

**Why it matters**: The triage and run-waves skills record each wave's scope on its parent and rely on `wave overlap` for overlap notes and merge order. When members carry no file list, the advice silently says "no overlap" instead of using the recorded scope.

**Origin**: discovered during code-review-triage on 2026-12-01 (waves TASK-2906 and TASK-2907).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 wave overlap includes the parent modified_files in each wave scope (union with members)
- [x] #2 A test covers a wave whose scope is recorded only on the parent

<!-- AC:END -->
