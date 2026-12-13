---
id: TASK-2941
title: 'CMT: Cut comments in go, java, node and python extensions'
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
  - extensions-go/about/src/go_mod.rs
  - extensions-go/about/src/go_syntax.rs
  - extensions-go/about/src/go_work.rs
  - extensions-go/about/src/lib.rs
  - extensions-go/about/src/modules.rs
  - extensions-java/about/src/gradle/lexer.rs
  - extensions-java/about/src/gradle/mod.rs
  - extensions-java/about/src/gradle/tests.rs
  - extensions-java/about/src/lib.rs
  - extensions-java/about/src/maven/mod.rs
  - extensions-java/about/src/maven/pom.rs
  - extensions-node/about/src/lib.rs
  - extensions-node/about/src/package_json.rs
  - extensions-node/about/src/package_manager.rs
  - extensions-node/about/src/repo_url.rs
  - extensions-node/about/src/units.rs
  - extensions-python/about/src/lib.rs
  - extensions-python/about/src/units.rs
priority: low
ordinal: 1000
dedup_key: 'comments:ext-langs'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2250 of 10241 (22.0%) across 18 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `extensions-go/about/src/go_mod.rs` | 87 | 352 |
| `extensions-go/about/src/go_syntax.rs` | 87 | 271 |
| `extensions-go/about/src/go_work.rs` | 72 | 308 |
| `extensions-go/about/src/lib.rs` | 69 | 380 |
| `extensions-go/about/src/modules.rs` | 150 | 566 |
| `extensions-java/about/src/gradle/lexer.rs` | 124 | 337 |
| `extensions-java/about/src/gradle/mod.rs` | 122 | 347 |
| `extensions-java/about/src/gradle/tests.rs` | 88 | 808 |
| `extensions-java/about/src/lib.rs` | 52 | 240 |
| `extensions-java/about/src/maven/mod.rs` | 69 | 393 |
| `extensions-java/about/src/maven/pom.rs` | 322 | 1634 |
| `extensions-node/about/src/lib.rs` | 67 | 477 |
| `extensions-node/about/src/package_json.rs` | 102 | 533 |
| `extensions-node/about/src/package_manager.rs` | 21 | 108 |
| `extensions-node/about/src/repo_url.rs` | 247 | 750 |
| `extensions-node/about/src/units.rs` | 245 | 977 |
| `extensions-python/about/src/lib.rs` | 259 | 1293 |
| `extensions-python/about/src/units.rs` | 67 | 467 |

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
Comment lines 2250 -> 466 (79% cut) across the 18 files. check-diff ok vs c3c5d448; ops verify clean; tests of ops-about-{go,java,node,python} pass.
<!-- SECTION:NOTES:END -->
