---
id: TASK-2927
title: 'foundation-release should check the scopes the repo was scaffolded with (--service included)'
status: To Do
assignee: []
created_date: '2026-12-08 19:07'
updated_date: '2026-12-08 19:44'
labels:
  - release
dependencies: []
parent_task_id: 'TASK-2930'
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'ops-foundation-release-service-scope'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/ops-gates.toml`, `extensions-rust/foundation/src/gates.rs`

**What**: the `foundation-release` command `ops init --rust` scaffolds runs `ops init --rust --release --check`, never `--service --check`. A repo scaffolded with `--service` that loses its Dockerfile, `.dockerignore`, docker/publish-ghcr workflows or `packaging/deb` files is not reported by `ops qa`. The scaffolded command should pass the scopes the repo was scaffolded with (`--service` when it was). Reported from ai-0027.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ops init --rust --service scaffolds a foundation-release (or equivalent) gate that runs the --service check
- [ ] #2 A --service repo missing a service file fails ops qa through that gate
- [ ] #3 Repos without --service keep the --release check
<!-- AC:END -->
