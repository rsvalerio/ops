---
id: TASK-2940
title: 'CMT: Cut comments in theme crate'
status: To Do
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:01'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2954'
modified_files:
  - crates/theme/examples/design_specimens.rs
  - crates/theme/src/configurable.rs
  - crates/theme/src/configurable/boxed.rs
  - crates/theme/src/configurable/config_access.rs
  - crates/theme/src/configurable/report.rs
  - crates/theme/src/lib.rs
  - crates/theme/src/render.rs
  - crates/theme/src/resolve.rs
  - crates/theme/src/step_line_theme.rs
  - crates/theme/src/style.rs
  - crates/theme/src/style/sgr.rs
  - crates/theme/src/style/strip.rs
  - crates/theme/src/tests/error_block_color.rs
  - crates/theme/src/tests/error_block_sanitise.rs
  - crates/theme/src/tests/mod.rs
  - crates/theme/tests/public_api/boxed_layout.rs
  - crates/theme/tests/public_api/deserialize.rs
  - crates/theme/tests/public_api/edge_case_width.rs
  - crates/theme/tests/public_api/format_duration.rs
  - crates/theme/tests/public_api/left_pad.rs
  - crates/theme/tests/public_api/main.rs
  - crates/theme/tests/public_api/overhead_diagnostic.rs
  - crates/theme/tests/public_api/render_basics.rs
  - crates/theme/tests/public_api/render_report.rs
  - crates/theme/tests/public_api/render_summary.rs
  - crates/theme/tests/public_api/resolve.rs
  - crates/theme/tests/public_api/unicode.rs
priority: low
ordinal: 1000
dedup_key: 'comments:theme'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 1321 of 5861 (22.5%) across 27 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/theme/examples/design_specimens.rs` | 101 | 1239 |
| `crates/theme/src/configurable.rs` | 218 | 562 |
| `crates/theme/src/configurable/boxed.rs` | 126 | 318 |
| `crates/theme/src/configurable/config_access.rs` | 22 | 109 |
| `crates/theme/src/configurable/report.rs` | 53 | 165 |
| `crates/theme/src/lib.rs` | 12 | 41 |
| `crates/theme/src/render.rs` | 20 | 82 |
| `crates/theme/src/resolve.rs` | 34 | 81 |
| `crates/theme/src/step_line_theme.rs` | 86 | 210 |
| `crates/theme/src/style.rs` | 84 | 344 |
| `crates/theme/src/style/sgr.rs` | 78 | 230 |
| `crates/theme/src/style/strip.rs` | 208 | 449 |
| `crates/theme/src/tests/error_block_color.rs` | 15 | 110 |
| `crates/theme/src/tests/error_block_sanitise.rs` | 20 | 141 |
| `crates/theme/src/tests/mod.rs` | 6 | 12 |
| `crates/theme/tests/public_api/boxed_layout.rs` | 26 | 250 |
| `crates/theme/tests/public_api/deserialize.rs` | 4 | 78 |
| `crates/theme/tests/public_api/edge_case_width.rs` | 37 | 216 |
| `crates/theme/tests/public_api/format_duration.rs` | 26 | 156 |
| `crates/theme/tests/public_api/left_pad.rs` | 7 | 77 |
| `crates/theme/tests/public_api/main.rs` | 11 | 56 |
| `crates/theme/tests/public_api/overhead_diagnostic.rs` | 12 | 44 |
| `crates/theme/tests/public_api/render_basics.rs` | 41 | 343 |
| `crates/theme/tests/public_api/render_report.rs` | 49 | 253 |
| `crates/theme/tests/public_api/render_summary.rs` | 2 | 57 |
| `crates/theme/tests/public_api/resolve.rs` | 8 | 119 |
| `crates/theme/tests/public_api/unicode.rs` | 15 | 119 |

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
