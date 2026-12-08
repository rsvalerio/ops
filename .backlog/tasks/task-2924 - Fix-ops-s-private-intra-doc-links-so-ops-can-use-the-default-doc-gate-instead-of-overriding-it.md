---
id: TASK-2924
title: 'Fix ops''s private intra-doc links so ops can use the default doc gate instead of overriding it'
status: In Progress
assignee: []
created_date: '2026-12-06 11:03'
updated_date: '2026-12-08 19:03'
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
- [x] #1 ops passes the default doc composite with -D warnings
- [x] #2 The [commands.doc] override is gone from ops's .ops.toml
- [x] #3 The public-docs command, now a subset of doc-public, is removed from .ops.toml and verify

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Converted 91 private intra-doc links (public docs linking private items) to plain code formatting: the targets are private, so no path can resolve in doc-public. Also fixed an unclosed <ErrorKind> HTML tag (runner build.rs) and a redundant explicit link target (sqlite orchestrator.rs) that only doc-private reported. Removed the [commands.doc] override, and the public-docs command, whose crates doc-public now covers along with the rest of the workspace; docs/clippy.md updated to match. Verified with the workspace build (cargo run -- doc), since the installed ops predates the doc composite.
<!-- SECTION:NOTES:END -->
