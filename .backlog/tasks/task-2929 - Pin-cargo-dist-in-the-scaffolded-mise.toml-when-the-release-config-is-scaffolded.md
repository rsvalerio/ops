---
id: TASK-2929
title: 'Pin cargo-dist in the scaffolded mise.toml when the release config is scaffolded'
status: Done
assignee: []
created_date: '2026-12-08 19:22'
updated_date: '2026-12-08 19:52'
labels:
  - release
dependencies: []
parent_task_id: 'TASK-2930'
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'ops-mise-template-cargo-dist-pin'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/mise.toml`, `extensions-rust/foundation/src/release.rs`

**What**: the mise.toml template has no cargo-dist pin, but the scaffolded `foundation-release` gate runs `dist plan`. A repo scaffolded with `ops init --rust --release` fails CI's `ops qa` with "dist is not installed" until it adds `github:axodotdev/cargo-dist` to mise.toml itself. Whenever the release config is scaffolded, the scaffold should pin cargo-dist in mise.toml at the version `dist-workspace.toml` names (`cargo-dist-version`). Found by valycheck-2923 (valycorp/valycheck#79).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops init --rust --release adds a cargo-dist pin to mise.toml matching dist-workspace.toml's cargo-dist-version
- [x] #2 The release check reports a missing cargo-dist pin in mise.toml when dist-workspace.toml exists

<!-- AC:END -->
