---
id: TASK-2908
title: 'ops''s own mise.toml ops pin and deny.toml licenses drift from the foundation templates'
status: To Do
assignee: []
created_date: '2026-12-01 19:38'
updated_date: '2026-12-01 19:42'
labels:
  - foundation
  - code-review-rust
  - test
dependencies: []
parent_task_id: 'TASK-2911'
modified_files:
  - mise.toml
  - deny.toml
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `mise.toml`, `deny.toml`

**What**: ops's own foundation config drifts from its templates. Commit 155ef8dc ("chore: update backlog tasks") dropped `ops = "0.94.7"` from mise.toml's [tools], so `ops init --rust --check` reports `mise.toml:tools.ops: missing` and the unit test `ops_own_mise_toml_matches_the_template` (extensions-rust/foundation/src/tests.rs) fails, failing `ops qa`. The same check also reports `deny.toml:licenses.allow: missing items "0BSD", "BSL-1.0", "CDLA-Permissive-2.0"`.

**Why it matters**: `ops qa` (nextest leg) is red on the run branch and on main, and the repo that ships the foundation does not pass its own check.

**Origin**: discovered during TASK-2906 while verifying TASK-2903 (ops must pass the release check; the release half passes, the gate half does not, for these pre-existing reasons).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ops init --rust --check passes in ops (fix or waive each drift with a reason)
- [ ] #2 ops_own_mise_toml_matches_the_template passes
<!-- AC:END -->
