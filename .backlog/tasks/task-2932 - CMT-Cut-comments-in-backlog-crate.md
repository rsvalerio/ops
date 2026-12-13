---
id: TASK-2932
title: 'CMT: Cut comments in backlog crate'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:15'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2952'
modified_files:
  - crates/backlog/src/clock.rs
  - crates/backlog/src/cmd/about.rs
  - crates/backlog/src/cmd/cleanup.rs
  - crates/backlog/src/cmd/commit.rs
  - crates/backlog/src/cmd/create.rs
  - crates/backlog/src/cmd/edit.rs
  - crates/backlog/src/cmd/git.rs
  - crates/backlog/src/cmd/list.rs
  - crates/backlog/src/cmd/mod.rs
  - crates/backlog/src/cmd/search.rs
  - crates/backlog/src/cmd/view.rs
  - crates/backlog/src/cmd/wave.rs
  - crates/backlog/src/cmd/wave_claim.rs
  - crates/backlog/src/cmd/wave_create.rs
  - crates/backlog/src/config.rs
  - crates/backlog/src/lib.rs
  - crates/backlog/src/model.rs
  - crates/backlog/src/render.rs
  - crates/backlog/src/store.rs
  - crates/backlog/tests/corpus.rs
priority: low
ordinal: 1000
dedup_key: 'comments:backlog'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2127 of 11008 (19.3%) across 20 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/backlog/src/clock.rs` | 46 | 151 |
| `crates/backlog/src/cmd/about.rs` | 115 | 777 |
| `crates/backlog/src/cmd/cleanup.rs` | 134 | 730 |
| `crates/backlog/src/cmd/commit.rs` | 110 | 472 |
| `crates/backlog/src/cmd/create.rs` | 95 | 590 |
| `crates/backlog/src/cmd/edit.rs` | 123 | 866 |
| `crates/backlog/src/cmd/git.rs` | 40 | 132 |
| `crates/backlog/src/cmd/list.rs` | 34 | 317 |
| `crates/backlog/src/cmd/mod.rs` | 124 | 332 |
| `crates/backlog/src/cmd/search.rs` | 18 | 228 |
| `crates/backlog/src/cmd/view.rs` | 16 | 201 |
| `crates/backlog/src/cmd/wave.rs` | 254 | 1354 |
| `crates/backlog/src/cmd/wave_claim.rs` | 77 | 417 |
| `crates/backlog/src/cmd/wave_create.rs` | 75 | 479 |
| `crates/backlog/src/config.rs` | 59 | 288 |
| `crates/backlog/src/lib.rs` | 13 | 22 |
| `crates/backlog/src/model.rs` | 286 | 1345 |
| `crates/backlog/src/render.rs` | 175 | 1123 |
| `crates/backlog/src/store.rs` | 301 | 1005 |
| `crates/backlog/tests/corpus.rs` | 32 | 179 |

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
Comment lines 2127 -> 865 (59% cut) across the 20 files; check-diff ok; ops verify and cargo test -p ops-backlog pass.
<!-- SECTION:NOTES:END -->
