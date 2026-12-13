---
id: TASK-2939
title: 'CMT: Cut comments in runner display and terminal'
status: To Do
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:01'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2951'
modified_files:
  - crates/runner/src/display.rs
  - crates/runner/src/display/error_detail.rs
  - crates/runner/src/display/finalize.rs
  - crates/runner/src/display/github.rs
  - crates/runner/src/display/junit.rs
  - crates/runner/src/display/progress_state.rs
  - crates/runner/src/display/render_config.rs
  - crates/runner/src/display/style.rs
  - crates/runner/src/display/tap.rs
  - crates/runner/src/display/tests.rs
  - crates/runner/src/lib.rs
  - crates/runner/src/terminal.rs
  - crates/runner/src/test_support.rs
priority: low
ordinal: 1000
dedup_key: 'comments:runner-display'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 811 of 3626 (22.4%) across 13 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/runner/src/display.rs` | 164 | 715 |
| `crates/runner/src/display/error_detail.rs` | 11 | 37 |
| `crates/runner/src/display/finalize.rs` | 49 | 209 |
| `crates/runner/src/display/github.rs` | 52 | 393 |
| `crates/runner/src/display/junit.rs` | 36 | 246 |
| `crates/runner/src/display/progress_state.rs` | 143 | 379 |
| `crates/runner/src/display/render_config.rs` | 25 | 103 |
| `crates/runner/src/display/style.rs` | 24 | 173 |
| `crates/runner/src/display/tap.rs` | 133 | 332 |
| `crates/runner/src/display/tests.rs` | 65 | 731 |
| `crates/runner/src/lib.rs` | 3 | 20 |
| `crates/runner/src/terminal.rs` | 94 | 189 |
| `crates/runner/src/test_support.rs` | 12 | 99 |

**Policy**: CONTRIBUTING.md `## Comments` (added in PR #212; until it merges, the comment-cleanup skill's references/policy.md, same text).
Keep the non-obvious why; cut history, restatement, reviewer arguments, stale lists and
operator prose. Measure with `comment-cleanup`'s `scripts/comments.py measure <paths>`.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Comment lines in these files are cut by at least half
- [ ] #2 No code change: the diff touches comment and blank lines only
- [ ] #3 Every remaining comment says something the code does not
- [ ] #4 The repo's gate passes
<!-- AC:END -->
