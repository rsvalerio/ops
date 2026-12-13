---
id: TASK-2933
title: 'CMT: Cut comments in cli commands (about…row)'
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
  - crates/cli/src/about_cmd.rs
  - crates/cli/src/args.rs
  - crates/cli/src/backlog_cmd.rs
  - crates/cli/src/cargo_check_cmd.rs
  - crates/cli/src/clippy_findings_cmd.rs
  - crates/cli/src/config_cmd.rs
  - crates/cli/src/doc_ids_cmd.rs
  - crates/cli/src/dry_run.rs
  - crates/cli/src/extension_cmd.rs
  - crates/cli/src/help.rs
  - crates/cli/src/hook_shared.rs
  - crates/cli/src/import_makefile_cmd.rs
  - crates/cli/src/init_cmd.rs
  - crates/cli/src/init_rust_cmd.rs
  - crates/cli/src/lint_actions_cmd.rs
  - crates/cli/src/lock_cmd.rs
  - crates/cli/src/main.rs
  - crates/cli/src/msrv_cmd.rs
  - crates/cli/src/new_command_cmd.rs
  - crates/cli/src/pre_hook_cmd.rs
  - crates/cli/src/prompt.rs
  - crates/cli/src/registry/discovery.rs
  - crates/cli/src/registry/mod.rs
  - crates/cli/src/registry/registration.rs
  - crates/cli/src/registry/tests.rs
  - crates/cli/src/row.rs
priority: low
ordinal: 1000
dedup_key: 'comments:cli-a'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2814 of 13777 (20.4%) across 26 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `crates/cli/src/about_cmd.rs` | 37 | 287 |
| `crates/cli/src/args.rs` | 692 | 2254 |
| `crates/cli/src/backlog_cmd.rs` | 239 | 1121 |
| `crates/cli/src/cargo_check_cmd.rs` | 27 | 133 |
| `crates/cli/src/clippy_findings_cmd.rs` | 129 | 990 |
| `crates/cli/src/config_cmd.rs` | 20 | 138 |
| `crates/cli/src/doc_ids_cmd.rs` | 17 | 161 |
| `crates/cli/src/dry_run.rs` | 32 | 180 |
| `crates/cli/src/extension_cmd.rs` | 159 | 812 |
| `crates/cli/src/help.rs` | 169 | 959 |
| `crates/cli/src/hook_shared.rs` | 99 | 404 |
| `crates/cli/src/import_makefile_cmd.rs` | 94 | 712 |
| `crates/cli/src/init_cmd.rs` | 136 | 583 |
| `crates/cli/src/init_rust_cmd.rs` | 35 | 535 |
| `crates/cli/src/lint_actions_cmd.rs` | 66 | 498 |
| `crates/cli/src/lock_cmd.rs` | 250 | 1029 |
| `crates/cli/src/main.rs` | 118 | 653 |
| `crates/cli/src/msrv_cmd.rs` | 27 | 236 |
| `crates/cli/src/new_command_cmd.rs` | 52 | 438 |
| `crates/cli/src/pre_hook_cmd.rs` | 10 | 162 |
| `crates/cli/src/prompt.rs` | 34 | 135 |
| `crates/cli/src/registry/discovery.rs` | 108 | 257 |
| `crates/cli/src/registry/mod.rs` | 13 | 27 |
| `crates/cli/src/registry/registration.rs` | 106 | 298 |
| `crates/cli/src/registry/tests.rs` | 121 | 723 |
| `crates/cli/src/row.rs` | 24 | 52 |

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
Comment lines 2814 -> 1256 (55% cut), measured with comment-cleanup comments.py. args.rs cut only 692 -> 541: most of it is clap /// help text, which is user-facing --help output and was left untouched; clippy_findings_cmd.rs, init_rust_cmd.rs, cargo_check_cmd.rs, msrv_cmd.rs, config_cmd.rs and doc_ids_cmd.rs were already lean (pub one-liners, # Errors sections, short whys). check-diff ok; ops verify and cargo nextest -p ops pass.
<!-- SECTION:NOTES:END -->
