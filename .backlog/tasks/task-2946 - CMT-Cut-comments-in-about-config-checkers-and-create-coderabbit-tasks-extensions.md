---
id: TASK-2946
title: 'CMT: Cut comments in about, config-checkers and create-coderabbit-tasks extensions'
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
  - extensions/about/src/cards.rs
  - extensions/about/src/code.rs
  - extensions/about/src/coverage.rs
  - extensions/about/src/deps.rs
  - extensions/about/src/identity.rs
  - extensions/about/src/lib.rs
  - extensions/about/src/loc.rs
  - extensions/about/src/lru.rs
  - extensions/about/src/machine/cfg_expr.rs
  - extensions/about/src/machine/layers.rs
  - extensions/about/src/machine/mod.rs
  - extensions/about/src/machine/probe.rs
  - extensions/about/src/machine/render.rs
  - extensions/about/src/machine/settings.rs
  - extensions/about/src/manifest_cache.rs
  - extensions/about/src/manifest_io.rs
  - extensions/about/src/providers.rs
  - extensions/about/src/test_support.rs
  - extensions/about/src/text_util.rs
  - extensions/about/src/units.rs
  - extensions/about/src/workspace.rs
  - extensions/config-checkers/src/error.rs
  - extensions/config-checkers/src/json.rs
  - extensions/config-checkers/src/lib.rs
  - extensions/config-checkers/src/options.rs
  - extensions/config-checkers/src/report.rs
  - extensions/config-checkers/src/runner.rs
  - extensions/config-checkers/src/tests.rs
  - extensions/config-checkers/src/yaml.rs
  - extensions/create-coderabbit-tasks/src/finding.rs
  - extensions/create-coderabbit-tasks/src/lib.rs
  - extensions/create-coderabbit-tasks/src/worktree.rs
priority: low
ordinal: 1000
dedup_key: 'comments:ext-a'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2964 of 11882 (24.9%) across 32 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `extensions/about/src/cards.rs` | 82 | 438 |
| `extensions/about/src/code.rs` | 46 | 210 |
| `extensions/about/src/coverage.rs` | 41 | 257 |
| `extensions/about/src/deps.rs` | 123 | 547 |
| `extensions/about/src/identity.rs` | 97 | 229 |
| `extensions/about/src/lib.rs` | 118 | 656 |
| `extensions/about/src/loc.rs` | 130 | 644 |
| `extensions/about/src/lru.rs` | 173 | 572 |
| `extensions/about/src/machine/cfg_expr.rs` | 23 | 169 |
| `extensions/about/src/machine/layers.rs` | 96 | 439 |
| `extensions/about/src/machine/mod.rs` | 64 | 190 |
| `extensions/about/src/machine/probe.rs` | 38 | 303 |
| `extensions/about/src/machine/render.rs` | 20 | 256 |
| `extensions/about/src/machine/settings.rs` | 106 | 702 |
| `extensions/about/src/manifest_cache.rs` | 258 | 625 |
| `extensions/about/src/manifest_io.rs` | 85 | 259 |
| `extensions/about/src/providers.rs` | 97 | 285 |
| `extensions/about/src/test_support.rs` | 54 | 74 |
| `extensions/about/src/text_util.rs` | 273 | 772 |
| `extensions/about/src/units.rs` | 150 | 502 |
| `extensions/about/src/workspace.rs` | 288 | 1009 |
| `extensions/config-checkers/src/error.rs` | 27 | 77 |
| `extensions/config-checkers/src/json.rs` | 69 | 267 |
| `extensions/config-checkers/src/lib.rs` | 58 | 110 |
| `extensions/config-checkers/src/options.rs` | 18 | 51 |
| `extensions/config-checkers/src/report.rs` | 38 | 87 |
| `extensions/config-checkers/src/runner.rs` | 43 | 168 |
| `extensions/config-checkers/src/tests.rs` | 63 | 452 |
| `extensions/config-checkers/src/yaml.rs` | 68 | 210 |
| `extensions/create-coderabbit-tasks/src/finding.rs` | 61 | 416 |
| `extensions/create-coderabbit-tasks/src/lib.rs` | 120 | 673 |
| `extensions/create-coderabbit-tasks/src/worktree.rs` | 37 | 233 |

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
Comment lines 2964 -> 1093 (63% cut). check-diff ok; ops verify and crate tests pass. machine/mod.rs and deps.rs keep more than half: what remains is required one-line docs on pub fields and # Errors sections.
<!-- SECTION:NOTES:END -->
