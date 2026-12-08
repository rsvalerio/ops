---
id: TASK-2923
title: 'Move ops''s own release.yml to plain dist generate output once the dist-config scaffold lands'
status: To Do
assignee: []
created_date: '2026-12-06 10:56'
labels:
  - release
dependencies:
  - TASK-2920
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'own-release-yml-plain-dist'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `.github/workflows/release.yml`, `dist-workspace.toml`

**What**: after TASK-2920's rework (#193), `ops init --rust --release` scaffolds dist config and runs `dist generate` instead of a hand-maintained release.yml. ops's own release.yml is still the hand-edited copy. Apply the same config to ops (keeping its homebrew publish job and its permissions), drop `allow-dirty = ["ci"]`, regenerate, and check that `dist plan` passes. Do the same for valycorp/valycheck in a separate PR there (it also carries publish-deb-dist and publish-ghcr).

Depends on #193 merging and an ops release that ships it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ops's release.yml equals dist generate output and allow-dirty is gone
- [ ] #2 ops foundation-release passes on ops itself
- [ ] #3 The next ops release runs green on the regenerated file
- [ ] #4 A matching change is filed or done for valycheck
<!-- AC:END -->
