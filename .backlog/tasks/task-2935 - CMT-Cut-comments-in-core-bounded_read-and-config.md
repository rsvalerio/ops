---
id: TASK-2935
title: 'CMT: Cut comments in core bounded_read and config'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:18'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2950'
modified_files:
  - crates/core/src/bounded_read.rs
  - crates/core/src/config/clone.rs
  - crates/core/src/config/command_id.rs
  - crates/core/src/config/commands.rs
  - crates/core/src/config/doctests.rs
  - crates/core/src/config/edit.rs
  - crates/core/src/config/extend.rs
  - crates/core/src/config/history.rs
  - crates/core/src/config/init.rs
  - crates/core/src/config/loader/conf_d.rs
  - crates/core/src/config/loader/env.rs
  - crates/core/src/config/loader/global.rs
  - crates/core/src/config/loader/mod.rs
  - crates/core/src/config/locked.rs
  - crates/core/src/config/merge.rs
  - crates/core/src/config/mod.rs
  - crates/core/src/config/overlay.rs
  - crates/core/src/config/root.rs
  - crates/core/src/config/sections.rs
  - crates/core/src/config/strategy.rs
  - crates/core/src/config/tests/matrix_tests.rs
  - crates/core/src/config/tests/merge_tests.rs
  - crates/core/src/config/tests/mod.rs
  - crates/core/src/config/tests/serde_tests.rs
  - crates/core/src/config/tests/template_tests.rs
  - crates/core/src/config/tests/validate_tests.rs
  - crates/core/src/config/theme_types.rs
  - crates/core/src/config/workspaces.rs
priority: low
ordinal: 1000
dedup_key: 'comments:core-config'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2911 of 11820 (24.6%) across 28 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/core/src/bounded_read.rs` | 187 | 471 |
| `crates/core/src/config/clone.rs` | 152 | 735 |
| `crates/core/src/config/command_id.rs` | 8 | 87 |
| `crates/core/src/config/commands.rs` | 345 | 922 |
| `crates/core/src/config/doctests.rs` | 45 | 313 |
| `crates/core/src/config/edit.rs` | 284 | 939 |
| `crates/core/src/config/extend.rs` | 171 | 726 |
| `crates/core/src/config/history.rs` | 114 | 760 |
| `crates/core/src/config/init.rs` | 17 | 72 |
| `crates/core/src/config/loader/conf_d.rs` | 76 | 278 |
| `crates/core/src/config/loader/env.rs` | 51 | 138 |
| `crates/core/src/config/loader/global.rs` | 136 | 393 |
| `crates/core/src/config/loader/mod.rs` | 257 | 920 |
| `crates/core/src/config/locked.rs` | 37 | 225 |
| `crates/core/src/config/merge.rs` | 88 | 554 |
| `crates/core/src/config/mod.rs` | 52 | 116 |
| `crates/core/src/config/overlay.rs` | 27 | 98 |
| `crates/core/src/config/root.rs` | 206 | 484 |
| `crates/core/src/config/sections.rs` | 118 | 340 |
| `crates/core/src/config/strategy.rs` | 141 | 638 |
| `crates/core/src/config/tests/matrix_tests.rs` | 11 | 251 |
| `crates/core/src/config/tests/merge_tests.rs` | 5 | 280 |
| `crates/core/src/config/tests/mod.rs` | 12 | 37 |
| `crates/core/src/config/tests/serde_tests.rs` | 14 | 236 |
| `crates/core/src/config/tests/template_tests.rs` | 14 | 112 |
| `crates/core/src/config/tests/validate_tests.rs` | 168 | 981 |
| `crates/core/src/config/theme_types.rs` | 114 | 361 |
| `crates/core/src/config/workspaces.rs` | 61 | 353 |

**Policy**: CONTRIBUTING.md `## Comments` (added in PR #212; until it merges, the comment-cleanup skill's references/policy.md, same text).
Keep the non-obvious why; cut history, restatement, reviewer arguments, stale lists and
operator prose. Measure with `comment-cleanup`'s `scripts/comments.py measure <paths>`.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Comment lines in these files are cut by at least half
- [x] #2 No code change: the diff touches comment and blank lines only
- [x] #3 Every remaining comment says something the code does not
- [x] #4 The repo's gate passes

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Comment lines 2911 -> 1123 (61% cut). check-diff ok; ops verify (pre-merge and integration) and ops-core nextest + doctests pass.
<!-- SECTION:NOTES:END -->
