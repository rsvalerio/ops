---
id: TASK-2943
title: 'CMT: Cut comments in rust cargo-update, create-review-tasks, deps and foundation extensions'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:25'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2956'
modified_files:
  - extensions-rust/cargo-update/src/lib.rs
  - extensions-rust/cargo-update/src/tests.rs
  - extensions-rust/create-review-tasks/src/lib.rs
  - extensions-rust/create-review-tasks/src/provider.rs
  - extensions-rust/deps/src/format.rs
  - extensions-rust/deps/src/format/render_tests.rs
  - extensions-rust/deps/src/format/row_tests.rs
  - extensions-rust/deps/src/lib.rs
  - extensions-rust/deps/src/parse/deny.rs
  - extensions-rust/deps/src/parse/deny/tests.rs
  - extensions-rust/deps/src/parse/machete.rs
  - extensions-rust/deps/src/parse/machete/tests.rs
  - extensions-rust/deps/src/parse/mod.rs
  - extensions-rust/deps/src/parse/upgrade.rs
  - extensions-rust/deps/src/parse/upgrade/exit_code_tests.rs
  - extensions-rust/deps/src/parse/upgrade/table_tests.rs
  - extensions-rust/deps/src/test_support.rs
  - extensions-rust/deps/src/tests.rs
  - extensions-rust/deps/src/types.rs
  - extensions-rust/deps/src/types/tests.rs
  - extensions-rust/foundation/src/ci.rs
  - extensions-rust/foundation/src/compare.rs
  - extensions-rust/foundation/src/gates.rs
  - extensions-rust/foundation/src/gitignore.rs
  - extensions-rust/foundation/src/lib.rs
  - extensions-rust/foundation/src/release.rs
  - extensions-rust/foundation/src/release/dist_cli.rs
  - extensions-rust/foundation/src/release/tests.rs
  - extensions-rust/foundation/src/service.rs
  - extensions-rust/foundation/src/service/tests.rs
  - extensions-rust/foundation/src/tests.rs
priority: low
ordinal: 1000
dedup_key: 'comments:rust-tools'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2490 of 13922 (17.9%) across 31 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `extensions-rust/cargo-update/src/lib.rs` | 311 | 815 |
| `extensions-rust/cargo-update/src/tests.rs` | 202 | 1348 |
| `extensions-rust/create-review-tasks/src/lib.rs` | 25 | 81 |
| `extensions-rust/create-review-tasks/src/provider.rs` | 119 | 514 |
| `extensions-rust/deps/src/format.rs` | 93 | 447 |
| `extensions-rust/deps/src/format/render_tests.rs` | 18 | 413 |
| `extensions-rust/deps/src/format/row_tests.rs` | 15 | 191 |
| `extensions-rust/deps/src/lib.rs` | 234 | 673 |
| `extensions-rust/deps/src/parse/deny.rs` | 195 | 589 |
| `extensions-rust/deps/src/parse/deny/tests.rs` | 126 | 752 |
| `extensions-rust/deps/src/parse/machete.rs` | 75 | 274 |
| `extensions-rust/deps/src/parse/machete/tests.rs` | 21 | 235 |
| `extensions-rust/deps/src/parse/mod.rs` | 14 | 35 |
| `extensions-rust/deps/src/parse/upgrade.rs` | 127 | 469 |
| `extensions-rust/deps/src/parse/upgrade/exit_code_tests.rs` | 55 | 236 |
| `extensions-rust/deps/src/parse/upgrade/table_tests.rs` | 43 | 309 |
| `extensions-rust/deps/src/test_support.rs` | 30 | 36 |
| `extensions-rust/deps/src/tests.rs` | 149 | 992 |
| `extensions-rust/deps/src/types.rs` | 57 | 175 |
| `extensions-rust/deps/src/types/tests.rs` | 5 | 73 |
| `extensions-rust/foundation/src/ci.rs` | 21 | 104 |
| `extensions-rust/foundation/src/compare.rs` | 34 | 340 |
| `extensions-rust/foundation/src/gates.rs` | 83 | 463 |
| `extensions-rust/foundation/src/gitignore.rs` | 14 | 101 |
| `extensions-rust/foundation/src/lib.rs` | 172 | 796 |
| `extensions-rust/foundation/src/release.rs` | 119 | 812 |
| `extensions-rust/foundation/src/release/dist_cli.rs` | 19 | 127 |
| `extensions-rust/foundation/src/release/tests.rs` | 14 | 671 |
| `extensions-rust/foundation/src/service.rs` | 84 | 649 |
| `extensions-rust/foundation/src/service/tests.rs` | 5 | 397 |
| `extensions-rust/foundation/src/tests.rs` | 11 | 805 |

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
Comment lines 2490 -> 908 (-64%). check-diff ok; cargo-update, create-review-tasks, deps and foundation tests pass (399). Files cut by less than half (deps types.rs, machete.rs, foundation compare.rs, ci.rs, release/dist_cli.rs, gitignore.rs) were already lean: what remains is mostly the one-line docs missing_docs requires on pub items, # Errors sections, and the format/security rationale the parsers depend on.
<!-- SECTION:NOTES:END -->
