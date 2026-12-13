---
id: TASK-2948
title: 'CMT: Cut comments in sqlite, text-fixers and tokei extensions'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:28'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2958'
modified_files:
  - extensions/sqlite/src/connection.rs
  - extensions/sqlite/src/error.rs
  - extensions/sqlite/src/ingestor.rs
  - extensions/sqlite/src/lib.rs
  - extensions/sqlite/src/schema.rs
  - extensions/sqlite/src/sql/ingest/dir.rs
  - extensions/sqlite/src/sql/ingest/mod.rs
  - extensions/sqlite/src/sql/ingest/orchestrator.rs
  - extensions/sqlite/src/sql/ingest/sidecar.rs
  - extensions/sqlite/src/sql/ingest/sql.rs
  - extensions/sqlite/src/sql/mod.rs
  - extensions/sqlite/src/sql/query/coverage.rs
  - extensions/sqlite/src/sql/query/deps.rs
  - extensions/sqlite/src/sql/query/helpers.rs
  - extensions/sqlite/src/sql/query/loc.rs
  - extensions/sqlite/src/sql/query/mod.rs
  - extensions/sqlite/src/sql/query/tests.rs
  - extensions/sqlite/src/sql/validation.rs
  - extensions/text-fixers/src/atomic.rs
  - extensions/text-fixers/src/binary.rs
  - extensions/text-fixers/src/discovery.rs
  - extensions/text-fixers/src/discovery/tests.rs
  - extensions/text-fixers/src/eof.rs
  - extensions/text-fixers/src/lib.rs
  - extensions/text-fixers/src/options.rs
  - extensions/text-fixers/src/report.rs
  - extensions/text-fixers/src/runner.rs
  - extensions/text-fixers/src/test_support.rs
  - extensions/text-fixers/src/tests.rs
  - extensions/text-fixers/src/trailing.rs
  - extensions/tokei/src/ingestor.rs
  - extensions/tokei/src/lib.rs
  - extensions/tokei/src/tests.rs
  - extensions/tokei/src/views.rs
priority: low
ordinal: 1000
dedup_key: 'comments:ext-data'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 3351 of 13070 (25.6%) across 34 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `extensions/sqlite/src/connection.rs` | 149 | 434 |
| `extensions/sqlite/src/error.rs` | 73 | 245 |
| `extensions/sqlite/src/ingestor.rs` | 315 | 851 |
| `extensions/sqlite/src/lib.rs` | 59 | 411 |
| `extensions/sqlite/src/schema.rs` | 61 | 303 |
| `extensions/sqlite/src/sql/ingest/dir.rs` | 306 | 1155 |
| `extensions/sqlite/src/sql/ingest/mod.rs` | 2 | 22 |
| `extensions/sqlite/src/sql/ingest/orchestrator.rs` | 132 | 861 |
| `extensions/sqlite/src/sql/ingest/sidecar.rs` | 85 | 388 |
| `extensions/sqlite/src/sql/ingest/sql.rs` | 277 | 924 |
| `extensions/sqlite/src/sql/mod.rs` | 101 | 258 |
| `extensions/sqlite/src/sql/query/coverage.rs` | 58 | 260 |
| `extensions/sqlite/src/sql/query/deps.rs` | 57 | 161 |
| `extensions/sqlite/src/sql/query/helpers.rs` | 114 | 493 |
| `extensions/sqlite/src/sql/query/loc.rs` | 118 | 311 |
| `extensions/sqlite/src/sql/query/mod.rs` | 8 | 24 |
| `extensions/sqlite/src/sql/query/tests.rs` | 44 | 705 |
| `extensions/sqlite/src/sql/validation.rs` | 107 | 336 |
| `extensions/text-fixers/src/atomic.rs` | 161 | 490 |
| `extensions/text-fixers/src/binary.rs` | 31 | 73 |
| `extensions/text-fixers/src/discovery.rs` | 175 | 383 |
| `extensions/text-fixers/src/discovery/tests.rs` | 35 | 402 |
| `extensions/text-fixers/src/eof.rs` | 72 | 219 |
| `extensions/text-fixers/src/lib.rs` | 63 | 123 |
| `extensions/text-fixers/src/options.rs` | 24 | 57 |
| `extensions/text-fixers/src/report.rs` | 50 | 195 |
| `extensions/text-fixers/src/runner.rs` | 108 | 326 |
| `extensions/text-fixers/src/test_support.rs` | 45 | 190 |
| `extensions/text-fixers/src/tests.rs` | 38 | 541 |
| `extensions/text-fixers/src/trailing.rs` | 80 | 258 |
| `extensions/tokei/src/ingestor.rs` | 5 | 60 |
| `extensions/tokei/src/lib.rs` | 224 | 592 |
| `extensions/tokei/src/tests.rs` | 146 | 938 |
| `extensions/tokei/src/views.rs` | 28 | 81 |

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
Comment lines 3351 -> 1239 (63% cut). check-diff ok; ops verify and crate tests pass. schema.rs and tokei/ingestor.rs keep more than half: what remains is required pub-item docs.
<!-- SECTION:NOTES:END -->
