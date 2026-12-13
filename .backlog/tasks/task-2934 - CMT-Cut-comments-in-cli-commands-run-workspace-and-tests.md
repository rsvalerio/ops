---
id: TASK-2934
title: 'CMT: Cut comments in cli commands (run…workspace) and tests'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:17'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2949'
modified_files:
  - crates/cli/src/run_cmd.rs
  - crates/cli/src/run_cmd/dry_run.rs
  - crates/cli/src/run_cmd/explain.rs
  - crates/cli/src/run_cmd/plan.rs
  - crates/cli/src/run_cmd/tests.rs
  - crates/cli/src/run_cmd/tools.rs
  - crates/cli/src/sec_cmd.rs
  - crates/cli/src/subcommands.rs
  - crates/cli/src/test_utils.rs
  - crates/cli/src/theme_cmd.rs
  - crates/cli/src/tty.rs
  - crates/cli/src/workspace_check_cmd.rs
  - crates/cli/tests/integration.rs
  - crates/cli/tests/lock.rs
  - crates/cli/tests/workspace_msrv.rs
priority: low
ordinal: 1000
dedup_key: 'comments:cli-b'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2269 of 11998 (18.9%) across 15 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/cli/src/run_cmd.rs` | 304 | 830 |
| `crates/cli/src/run_cmd/dry_run.rs` | 59 | 183 |
| `crates/cli/src/run_cmd/explain.rs` | 108 | 891 |
| `crates/cli/src/run_cmd/plan.rs` | 50 | 107 |
| `crates/cli/src/run_cmd/tests.rs` | 268 | 1906 |
| `crates/cli/src/run_cmd/tools.rs` | 62 | 318 |
| `crates/cli/src/sec_cmd.rs` | 413 | 1872 |
| `crates/cli/src/subcommands.rs` | 225 | 933 |
| `crates/cli/src/test_utils.rs` | 50 | 138 |
| `crates/cli/src/theme_cmd.rs` | 132 | 679 |
| `crates/cli/src/tty.rs` | 33 | 125 |
| `crates/cli/src/workspace_check_cmd.rs` | 171 | 1003 |
| `crates/cli/tests/integration.rs` | 310 | 2400 |
| `crates/cli/tests/lock.rs` | 74 | 538 |
| `crates/cli/tests/workspace_msrv.rs` | 10 | 75 |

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
Comment lines 2269 -> 611 (73% cut). tests/lock.rs kept 35/74: SAFETY notes on FFI and pty/signal reasons. check-diff ok; ops verify and cargo nextest -p ops pass.
<!-- SECTION:NOTES:END -->
