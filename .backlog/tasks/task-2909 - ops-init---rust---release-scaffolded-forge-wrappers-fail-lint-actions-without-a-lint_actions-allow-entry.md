---
id: TASK-2909
title: 'ops init --rust --release: scaffolded forge wrappers fail lint-actions without a [lint_actions] allow entry'
status: Done
assignee: []
created_date: '2026-12-01 19:38'
updated_date: '2026-12-01 19:48'
labels:
  - foundation
  - release
  - code-review-rust
dependencies: []
parent_task_id: 'TASK-2912'
modified_files:
  - extensions-rust/foundation/src/release.rs
  - crates/cli/src/lint_actions_cmd.rs
priority: low
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/bump.yml`, `extensions-rust/foundation/templates/publish-deb.yml`

**What**: `ops init --rust --release` writes wrapper workflows that call forge's reusable workflows by tag (`@v1`), which `ops lint-actions` rejects unless the repo's .ops.toml has `[lint_actions] allow = ["rsvalerio/forge/"]`. The scaffold writes no .ops.toml entry; docs/foundation.md only tells the user to add it.

**Why it matters**: a freshly scaffolded repo fails its own run-before-commit / Workflow Guard until someone adds the allow entry by hand.

**Origin**: discovered during TASK-2906 while fixing TASK-2903.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A repo scaffolded with ops init --rust --release passes ops lint-actions without hand edits, or the scaffold reports the step it needs

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
ops init --rust --release now merges "rsvalerio/forge/" into .ops.toml [lint_actions] allow (creates .ops.toml when absent; append-only, never clobbers, skipped when an existing entry already exempts forge; planned before any write so a malformed .ops.toml fails with nothing written). Matcher shared via LintActionsSection::prefix_allows. Tests: release/tests.rs + init_rust_cmd a_release_scaffold_passes_lint_actions_with_its_own_ops_toml.
<!-- SECTION:NOTES:END -->
