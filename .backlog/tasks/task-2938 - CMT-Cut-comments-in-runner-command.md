---
id: TASK-2938
title: 'CMT: Cut comments in runner command'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:17'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2951'
modified_files:
  - crates/runner/src/command/abort.rs
  - crates/runner/src/command/build.rs
  - crates/runner/src/command/builtins.rs
  - crates/runner/src/command/events.rs
  - crates/runner/src/command/exec.rs
  - crates/runner/src/command/matrix.rs
  - crates/runner/src/command/mod.rs
  - crates/runner/src/command/parallel.rs
  - crates/runner/src/command/process_group.rs
  - crates/runner/src/command/resolve.rs
  - crates/runner/src/command/results.rs
  - crates/runner/src/command/secret_patterns.rs
  - crates/runner/src/command/sequential.rs
  - crates/runner/src/command/tests/build_cmd.rs
  - crates/runner/src/command/tests/data.rs
  - crates/runner/src/command/tests/events.rs
  - crates/runner/src/command/tests/exec.rs
  - crates/runner/src/command/tests/expand.rs
  - crates/runner/src/command/tests/matrix.rs
  - crates/runner/src/command/tests/mod.rs
  - crates/runner/src/command/tests/parallel.rs
  - crates/runner/src/command/tests/parallel_infra.rs
  - crates/runner/src/command/tests/raw_mode.rs
  - crates/runner/src/command/tests/secrets.rs
  - crates/runner/src/command/tests/sequential.rs
priority: low
ordinal: 1000
dedup_key: 'comments:runner-command'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 3580 of 12573 (28.5%) across 25 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/runner/src/command/abort.rs` | 47 | 149 |
| `crates/runner/src/command/build.rs` | 519 | 1595 |
| `crates/runner/src/command/builtins.rs` | 57 | 212 |
| `crates/runner/src/command/events.rs` | 70 | 257 |
| `crates/runner/src/command/exec.rs` | 469 | 1316 |
| `crates/runner/src/command/matrix.rs` | 67 | 305 |
| `crates/runner/src/command/mod.rs` | 268 | 680 |
| `crates/runner/src/command/parallel.rs` | 353 | 978 |
| `crates/runner/src/command/process_group.rs` | 446 | 899 |
| `crates/runner/src/command/resolve.rs` | 236 | 736 |
| `crates/runner/src/command/results.rs` | 185 | 517 |
| `crates/runner/src/command/secret_patterns.rs` | 147 | 420 |
| `crates/runner/src/command/sequential.rs` | 37 | 127 |
| `crates/runner/src/command/tests/build_cmd.rs` | 8 | 97 |
| `crates/runner/src/command/tests/data.rs` | 22 | 211 |
| `crates/runner/src/command/tests/events.rs` | 2 | 65 |
| `crates/runner/src/command/tests/exec.rs` | 129 | 663 |
| `crates/runner/src/command/tests/expand.rs` | 137 | 857 |
| `crates/runner/src/command/tests/matrix.rs` | 29 | 266 |
| `crates/runner/src/command/tests/mod.rs` | 3 | 56 |
| `crates/runner/src/command/tests/parallel.rs` | 82 | 935 |
| `crates/runner/src/command/tests/parallel_infra.rs` | 52 | 258 |
| `crates/runner/src/command/tests/raw_mode.rs` | 175 | 756 |
| `crates/runner/src/command/tests/secrets.rs` | 1 | 84 |
| `crates/runner/src/command/tests/sequential.rs` | 39 | 134 |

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
