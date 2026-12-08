---
id: TASK-2930
title: 'code-review-plan-wave47'
status: Done
assignee: []
created_date: '2026-12-08 19:44'
updated_date: '2026-12-08 19:58'
labels:
  - code-review-wave
dependencies:
  - TASK-2925
  - TASK-2926
  - TASK-2927
  - TASK-2928
  - TASK-2929
modified_files:
  - .ops.toml
  - mise.toml
  - .github/workflows/ci.yml
  - extensions-rust/foundation/templates/dist-workspace.toml
  - docs/foundation.md
  - extensions-rust/foundation/templates/ops-gates.toml
  - extensions-rust/foundation/src/gates.rs
  - extensions-rust/foundation/templates/mise.toml
  - extensions-rust/foundation/src/lib.rs
  - extensions-rust/foundation/src/release.rs
priority: low
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
code-review-plan-wave47
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->

<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Release scaffolding: the foundation templates (dist-workspace.toml homebrew permissions, foundation-release scopes, mise.toml ops and cargo-dist pins) plus ops adopting those same gates in its own .ops.toml. TASK-2925 should land after 2927/2929 within the wave so ops adopts the fixed gate commands and installs dist through mise.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Overlaps: none

Branch: code-review/TASK-2930
Worktree: /Users/rsvaleri/projects/.wave-TASK-2930

<!-- SECTION:NOTES:END -->
