---
id: TASK-2945
title: 'CMT: Cut comments in terraform extensions'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:22'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2955'
modified_files:
  - extensions-terraform/about/src/discovery.rs
  - extensions-terraform/about/src/hcl_scan.rs
  - extensions-terraform/about/src/lib.rs
  - extensions-terraform/plan/src/describe.rs
  - extensions-terraform/plan/src/lib.rs
  - extensions-terraform/plan/src/model.rs
  - extensions-terraform/plan/src/render.rs
priority: low
ordinal: 1000
dedup_key: 'comments:terraform'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 1584 of 5899 (26.9%) across 7 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `extensions-terraform/about/src/discovery.rs` | 120 | 408 |
| `extensions-terraform/about/src/hcl_scan.rs` | 605 | 1931 |
| `extensions-terraform/about/src/lib.rs` | 50 | 274 |
| `extensions-terraform/plan/src/describe.rs` | 26 | 271 |
| `extensions-terraform/plan/src/lib.rs` | 575 | 2117 |
| `extensions-terraform/plan/src/model.rs` | 86 | 289 |
| `extensions-terraform/plan/src/render.rs` | 122 | 609 |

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
Comment lines 1584 -> 412 (74% cut) across the 7 files. PlanOptions (clap::Args) doc comments left untouched: they are the CLI --help text. check-diff ok; ops verify clean; tests of ops-about-terraform and ops-tfplan pass.
<!-- SECTION:NOTES:END -->
