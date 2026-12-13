---
id: TASK-2947
title: 'CMT: Cut comments in create-review-tasks, git, hook-common and run-before hook extensions'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:24'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2957'
modified_files:
  - extensions/create-review-tasks/src/backlog.rs
  - extensions/create-review-tasks/src/lib.rs
  - extensions/git/src/config.rs
  - extensions/git/src/lib.rs
  - extensions/git/src/provider.rs
  - extensions/git/src/remote.rs
  - extensions/hook-common/src/config.rs
  - extensions/hook-common/src/fixtures.rs
  - extensions/hook-common/src/git.rs
  - extensions/hook-common/src/git_state.rs
  - extensions/hook-common/src/install.rs
  - extensions/hook-common/src/lib.rs
  - extensions/hook-common/src/paths.rs
  - extensions/hook-common/src/test_helpers.rs
  - extensions/hook-common/tests/git_state.rs
  - extensions/run-before-commit/src/lib.rs
  - extensions/run-before-push/src/lib.rs
  - extensions/run-before-push/tests/classify_ref_updates.rs
priority: low
ordinal: 1000
dedup_key: 'comments:ext-hooks'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2874 of 10190 (28.2%) across 18 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `extensions/create-review-tasks/src/backlog.rs` | 157 | 663 |
| `extensions/create-review-tasks/src/lib.rs` | 361 | 1589 |
| `extensions/git/src/config.rs` | 421 | 1434 |
| `extensions/git/src/lib.rs` | 14 | 52 |
| `extensions/git/src/provider.rs` | 74 | 307 |
| `extensions/git/src/remote.rs` | 232 | 718 |
| `extensions/hook-common/src/config.rs` | 47 | 251 |
| `extensions/hook-common/src/fixtures.rs` | 19 | 49 |
| `extensions/hook-common/src/git.rs` | 364 | 1039 |
| `extensions/hook-common/src/git_state.rs` | 153 | 433 |
| `extensions/hook-common/src/install.rs` | 307 | 1209 |
| `extensions/hook-common/src/lib.rs` | 131 | 386 |
| `extensions/hook-common/src/paths.rs` | 21 | 74 |
| `extensions/hook-common/src/test_helpers.rs` | 41 | 56 |
| `extensions/hook-common/tests/git_state.rs` | 52 | 303 |
| `extensions/run-before-commit/src/lib.rs` | 168 | 600 |
| `extensions/run-before-push/src/lib.rs` | 287 | 849 |
| `extensions/run-before-push/tests/classify_ref_updates.rs` | 25 | 178 |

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
Comment lines 2874 -> 914 (-68%) across the 18 files; check-diff ok (comment/blank only); ops verify and crate tests pass. One doc summary split into a short first paragraph to satisfy clippy::too_long_first_doc_paragraph.
<!-- SECTION:NOTES:END -->
