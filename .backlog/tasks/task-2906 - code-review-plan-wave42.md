---
id: TASK-2906
title: 'code-review-plan-wave42'
status: Done
assignee: []
created_date: '2026-12-01 19:24'
updated_date: '2026-12-01 19:38'
labels:
  - code-review-wave
dependencies:
  - TASK-2903
  - TASK-2904
modified_files:
  - extensions-rust/foundation/src/lib.rs
  - extensions-rust/foundation/src/compare.rs
  - extensions-rust/foundation/src/tests.rs
  - extensions-rust/foundation/Cargo.toml
  - crates/cli/src/init_rust_cmd.rs
  - crates/cli/src/args.rs
  - crates/runner/src/command/builtins.rs
  - crates/core/src/.default.rust.ops.toml
  - docs/foundation.md
  - docs/releasing.md
priority: low
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
code-review-plan-wave42
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->

<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Release config: scaffold (ops init --rust --release, drift check) and a static release check in qa share one rule set (profile.dist, dist metadata, cog hooks, cargo-dist pin) — land together so the scaffold and check agree.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Overlaps: TASK-2907 (extensions-rust/foundation/src/lib.rs, extensions-rust/foundation/src/compare.rs, extensions-rust/foundation/src/tests.rs, docs/foundation.md)

Branch: code-review/TASK-2906
Worktree: /Users/rsvaleri/projects/.wave-TASK-2906

<!-- SECTION:NOTES:END -->
