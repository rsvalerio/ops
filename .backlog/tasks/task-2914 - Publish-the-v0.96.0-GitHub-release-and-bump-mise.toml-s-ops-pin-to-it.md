---
id: TASK-2914
title: 'Publish the v0.96.0 GitHub release and bump mise.toml''s ops pin to it'
status: Done
assignee: []
created_date: '2026-12-01 19:48'
updated_date: '2026-12-08 20:19'
labels:
  - code-review-rust
  - release
dependencies: []
modified_files:
  - mise.toml
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `mise.toml`

**What**: The tag v0.96.0 is on origin but has no GitHub release (gh release view v0.96.0: not found; latest release is v0.95.0, and no Release workflow run followed the tag — the last workflow_dispatch Release on main, 2026-11-25, failed). TASK-2908 therefore restored mise.toml's ops pin at 0.95.0 rather than 0.96.0, because mise's github:rsvalerio/ops backend installs from release assets.

**Why it matters**: The 0.96.0 binaries are not installable through mise, and mise.toml's ops pin, which tracks the newest published release, lags the workspace version.

**Origin**: discovered during TASK-2911 while fixing TASK-2908.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 gh release view v0.96.0 shows a published release with assets
- [ ] #2 mise.toml pins ops = "0.96.0" and ops init --rust --check still passes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closed as obsolete 2026-12-08 (user decision). The mise.toml pin half is moot: ops is pinned at 0.102.0, well past 0.96.0. Nobody needs the historic v0.96.0 release published, because mise installs from newer releases. Nothing was done.
<!-- SECTION:NOTES:END -->
