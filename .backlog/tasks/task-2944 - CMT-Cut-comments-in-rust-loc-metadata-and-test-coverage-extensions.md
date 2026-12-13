---
id: TASK-2944
title: 'CMT: Cut comments in rust loc, metadata and test-coverage extensions'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:29'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2956'
modified_files:
  - extensions-rust/loc/src/counter.rs
  - extensions-rust/loc/src/ingestor.rs
  - extensions-rust/loc/src/lib.rs
  - extensions-rust/loc/src/tests.rs
  - extensions-rust/loc/src/views.rs
  - extensions-rust/metadata/src/ingestor.rs
  - extensions-rust/metadata/src/lib.rs
  - extensions-rust/metadata/src/test_support.rs
  - extensions-rust/metadata/src/tests.rs
  - extensions-rust/metadata/src/tests/output_cap.rs
  - extensions-rust/metadata/src/tests/payload_cap.rs
  - extensions-rust/metadata/src/tests/wiring.rs
  - extensions-rust/metadata/src/views.rs
  - extensions-rust/test-coverage/src/ingestor.rs
  - extensions-rust/test-coverage/src/lib.rs
  - extensions-rust/test-coverage/src/parse.rs
  - extensions-rust/test-coverage/src/provider.rs
  - extensions-rust/test-coverage/src/subprocess.rs
  - extensions-rust/test-coverage/src/tests/collect.rs
  - extensions-rust/test-coverage/src/tests/ingest.rs
  - extensions-rust/test-coverage/src/tests/mod.rs
  - extensions-rust/test-coverage/src/tests/parse.rs
  - extensions-rust/test-coverage/src/tests/parse_edge.rs
  - extensions-rust/test-coverage/src/tests/provider.rs
  - extensions-rust/test-coverage/src/tests/subprocess.rs
  - extensions-rust/test-coverage/src/tests/views.rs
  - extensions-rust/test-coverage/src/tests/wiring.rs
  - extensions-rust/test-coverage/src/views.rs
priority: low
ordinal: 1000
dedup_key: 'comments:rust-metrics'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 1788 of 6725 (26.6%) across 28 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `extensions-rust/loc/src/counter.rs` | 206 | 579 |
| `extensions-rust/loc/src/ingestor.rs` | 6 | 55 |
| `extensions-rust/loc/src/lib.rs` | 206 | 546 |
| `extensions-rust/loc/src/tests.rs` | 153 | 929 |
| `extensions-rust/loc/src/views.rs` | 24 | 78 |
| `extensions-rust/metadata/src/ingestor.rs` | 215 | 808 |
| `extensions-rust/metadata/src/lib.rs` | 164 | 430 |
| `extensions-rust/metadata/src/test_support.rs` | 25 | 150 |
| `extensions-rust/metadata/src/tests.rs` | 5 | 17 |
| `extensions-rust/metadata/src/tests/output_cap.rs` | 48 | 123 |
| `extensions-rust/metadata/src/tests/payload_cap.rs` | 50 | 211 |
| `extensions-rust/metadata/src/tests/wiring.rs` | 36 | 180 |
| `extensions-rust/metadata/src/views.rs` | 54 | 114 |
| `extensions-rust/test-coverage/src/ingestor.rs` | 21 | 150 |
| `extensions-rust/test-coverage/src/lib.rs` | 63 | 126 |
| `extensions-rust/test-coverage/src/parse.rs` | 129 | 473 |
| `extensions-rust/test-coverage/src/provider.rs` | 11 | 96 |
| `extensions-rust/test-coverage/src/subprocess.rs` | 72 | 140 |
| `extensions-rust/test-coverage/src/tests/collect.rs` | 46 | 210 |
| `extensions-rust/test-coverage/src/tests/ingest.rs` | 8 | 61 |
| `extensions-rust/test-coverage/src/tests/mod.rs` | 32 | 94 |
| `extensions-rust/test-coverage/src/tests/parse.rs` | 17 | 132 |
| `extensions-rust/test-coverage/src/tests/parse_edge.rs` | 19 | 177 |
| `extensions-rust/test-coverage/src/tests/provider.rs` | 32 | 167 |
| `extensions-rust/test-coverage/src/tests/subprocess.rs` | 68 | 315 |
| `extensions-rust/test-coverage/src/tests/views.rs` | 35 | 225 |
| `extensions-rust/test-coverage/src/tests/wiring.rs` | 16 | 58 |
| `extensions-rust/test-coverage/src/views.rs` | 27 | 81 |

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
Comment lines 1788 -> 574 (-68%). check-diff ok; loc, metadata and test-coverage tests pass; ops verify clean. The CONC-16 id inside an #[expect(reason = ...)] string literal in loc/src/lib.rs was left since string literals are code.
<!-- SECTION:NOTES:END -->
