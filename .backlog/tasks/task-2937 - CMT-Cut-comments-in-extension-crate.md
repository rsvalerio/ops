---
id: TASK-2937
title: 'CMT: Cut comments in extension crate'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:19'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2953'
modified_files:
  - crates/extension/src/context.rs
  - crates/extension/src/data.rs
  - crates/extension/src/db_handle.rs
  - crates/extension/src/deadline.rs
  - crates/extension/src/error.rs
  - crates/extension/src/extension.rs
  - crates/extension/src/lib.rs
  - crates/extension/src/macros.rs
  - crates/extension/src/provider_names.rs
  - crates/extension/tests/public_api.rs
priority: low
ordinal: 1000
dedup_key: 'comments:extension'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 1533 of 4418 (34.7%) across 10 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/extension/src/context.rs` | 235 | 463 |
| `crates/extension/src/data.rs` | 301 | 467 |
| `crates/extension/src/db_handle.rs` | 60 | 72 |
| `crates/extension/src/deadline.rs` | 107 | 267 |
| `crates/extension/src/error.rs` | 192 | 417 |
| `crates/extension/src/extension.rs` | 237 | 425 |
| `crates/extension/src/lib.rs` | 15 | 45 |
| `crates/extension/src/macros.rs` | 73 | 238 |
| `crates/extension/src/provider_names.rs` | 14 | 26 |
| `crates/extension/tests/public_api.rs` | 299 | 1998 |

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
Comment lines 1533 -> 499 (67% cut) across the 10 files (context 235->85, data 301->80, db_handle 60->25, deadline 107->46, error 192->58, extension 237->55, lib 15->6, macros 73->34, provider_names 14->7, tests/public_api 299->103). check-diff ok against 543f648b3fe5a4882a66a7ed4edf182b7d191e1f; ops verify clean; ops-extension nextest 96/96 and doctests pass. Ignored doc examples in macros.rs kept.
<!-- SECTION:NOTES:END -->
