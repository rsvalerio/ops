---
id: TASK-2924
title: 'Fix ops''s private intra-doc links so ops can use the default doc gate instead of overriding it'
status: To Do
assignee: []
created_date: '2026-12-06 11:03'
labels:
  - docs
dependencies:
  - TASK-2918
modified_files: []
priority: low
ordinal: 1000
dedup_key: 'ops-own-doc-private-warnings'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: rustdoc comments across the workspace, `.ops.toml` ([commands.doc])

**What**: TASK-2918 (#191) made `doc` a default composite of `doc-public` and `doc-private`, both under `RUSTDOCFLAGS=-D warnings`. ops's own docs fail it on private intra-doc links, so ops's `.ops.toml` overrides `doc` with the old single private-items build. Fix the failing links and delete the override, so ops runs the same gate it ships.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ops passes the default doc composite with -D warnings
- [ ] #2 The [commands.doc] override is gone from ops's .ops.toml
<!-- AC:END -->
