---
id: TASK-2936
title: 'CMT: Cut comments in core expand, output, paths, stack and the rest'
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
  - crates/core/src/expand.rs
  - crates/core/src/lib.rs
  - crates/core/src/output.rs
  - crates/core/src/paths.rs
  - crates/core/src/project_identity.rs
  - crates/core/src/project_identity/card.rs
  - crates/core/src/project_identity/format.rs
  - crates/core/src/project_identity/tests.rs
  - crates/core/src/report.rs
  - crates/core/src/serde_defaults.rs
  - crates/core/src/stack/detect.rs
  - crates/core/src/stack/metadata.rs
  - crates/core/src/stack/mod.rs
  - crates/core/src/style.rs
  - crates/core/src/subprocess/cap.rs
  - crates/core/src/subprocess/drain.rs
  - crates/core/src/subprocess/mod.rs
  - crates/core/src/subprocess/spawn.rs
  - crates/core/src/sync.rs
  - crates/core/src/table.rs
  - crates/core/src/test_utils.rs
  - crates/core/src/text.rs
  - crates/core/src/ui.rs
priority: low
ordinal: 1000
dedup_key: 'comments:core-rest'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 3499 of 10583 (33.1%) across 23 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/core/src/expand.rs` | 486 | 1270 |
| `crates/core/src/lib.rs` | 14 | 45 |
| `crates/core/src/output.rs` | 190 | 626 |
| `crates/core/src/paths.rs` | 48 | 92 |
| `crates/core/src/project_identity.rs` | 169 | 436 |
| `crates/core/src/project_identity/card.rs` | 118 | 456 |
| `crates/core/src/project_identity/format.rs` | 87 | 332 |
| `crates/core/src/project_identity/tests.rs` | 14 | 301 |
| `crates/core/src/report.rs` | 41 | 178 |
| `crates/core/src/serde_defaults.rs` | 1 | 6 |
| `crates/core/src/stack/detect.rs` | 76 | 241 |
| `crates/core/src/stack/metadata.rs` | 18 | 71 |
| `crates/core/src/stack/mod.rs` | 287 | 1337 |
| `crates/core/src/style.rs` | 66 | 155 |
| `crates/core/src/subprocess/cap.rs` | 96 | 208 |
| `crates/core/src/subprocess/drain.rs` | 177 | 476 |
| `crates/core/src/subprocess/mod.rs` | 234 | 601 |
| `crates/core/src/subprocess/spawn.rs` | 88 | 214 |
| `crates/core/src/sync.rs` | 36 | 88 |
| `crates/core/src/table.rs` | 93 | 321 |
| `crates/core/src/test_utils.rs` | 445 | 1139 |
| `crates/core/src/text.rs` | 595 | 1715 |
| `crates/core/src/ui.rs` | 120 | 275 |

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
Comment lines 3499 -> 1093 (69% cut). check-diff ok; ops verify (pre-merge and integration) and ops-core nextest + doctests pass.
<!-- SECTION:NOTES:END -->
