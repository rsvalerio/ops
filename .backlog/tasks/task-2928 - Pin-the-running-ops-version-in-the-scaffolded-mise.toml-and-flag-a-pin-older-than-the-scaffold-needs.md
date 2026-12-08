---
id: TASK-2928
title: 'Pin the running ops version in the scaffolded mise.toml and flag a pin older than the scaffold needs'
status: Done
assignee: []
created_date: '2026-12-08 19:07'
updated_date: '2026-12-08 19:51'
labels:
  - release
dependencies: []
parent_task_id: 'TASK-2930'
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'ops-mise-template-ops-pin-floor'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/mise.toml`, `extensions-rust/foundation/src/lib.rs`

**What**: the mise.toml template pins `ops = "0.77.0"`, older than the gates the same scaffold writes (`ops init --rust --release --check`, `ops msrv --install`, release-check, lint-actions accepting `$/`). forge's rust-ci installs exactly that pin, so CI runs an ops without `init --release` and the gates fail there. The scaffold should write the running ops version as the pin, and `ops init --rust --check` should flag a pin older than the version the scaffolded gates need. Reported from ai-0027.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops init --rust writes mise.toml with ops pinned to the running ops version
- [x] #2 ops init --rust --check reports an ops pin older than the scaffolded gates need, naming the minimum

<!-- AC:END -->
