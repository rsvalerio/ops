---
id: TASK-2925
title: 'Adopt the house gates in ops''s own .ops.toml'
status: Done
assignee: []
created_date: '2026-12-08 19:03'
updated_date: '2026-12-08 19:56'
labels:
  - release
  - ci
dependencies: []
parent_task_id: 'TASK-2930'
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'ops-adopt-house-gates'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `.ops.toml`, `mise.toml`

**What**: `ops init --rust --release --check` on ops itself reports 9 drifts from the gate template (#191, TASK-2918) that ops never adopted: `[cargo] locked = true`; `[commands.release-lint]`, `[commands.default-features]`, `[commands.msrv-install]`, `[commands.foundation-release]` and each one's `[extend.qa]` entry. TASK-2923 waived them under `[foundation.waivers]` to keep that PR to the release config. Adopt them: add the commands, fold them into ops's qa (ops redeclares `[commands.qa]` rather than extending it, so decide how the two meet), install dist on CI through mise so `foundation-release` can run `dist plan` there, and drop the waivers.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 [cargo] locked, release-lint, default-features, msrv-install and foundation-release are in ops's .ops.toml and run in ops qa
- [x] #2 dist is installed through mise on the CI runners that run foundation-release
- [x] #3 The TASK-2923 house-gate waivers are gone and ops init --rust --release --check passes with no waivers for them

<!-- AC:END -->
