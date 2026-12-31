---
id: TASK-2963
title: 'Stop scaffolding and requiring the gates that became Rust defaults'
status: Done
assignee: []
created_date: '2026-12-31 09:14'
updated_date: '2026-12-31 11:55'
labels:
  - ops-defaults
  - foundation
dependencies: []
parent_task_id: 'TASK-2960'
modified_files: []
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: extensions-rust/foundation/src/gates.rs, templates/ops-gates.toml

**What**: ops init --rust writes only foundation-release (with --release or --service). An explicit locked = false stays drift. Overlaps with the open branch feat/init-commits, which also edits gates.rs.

After the release that carries this: raise the ops floor in templates/mise.toml, move the ops pin in ops itself, and trim its own .ops.toml.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A fresh scaffold writes none of the moved entries and its check is clean
- [x] #2 A repo scaffolded before still passes the check, old waivers included
- [x] #3 The ops floor and the .ops.toml of ops itself are updated once the release is out

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Scaffold and check done. Left for after the 0.110.0 release: the ops floor in templates/mise.toml (a test requires the floor to be released), the ops pin of this repo (0.104.1), and its own .ops.toml, whose qa names the three gates a second time beside qax.

The floor now moves by itself: ops_floor asks for 0.110.0 once the running ops is that release. Still to do after it: this repo's ops pin and its .ops.toml.

0.110.0 went out without these changes: the release they wait for is 0.111.0.

0.111.0 is out: this repo pins it and its .ops.toml no longer names the three gates. The floor in effect is 0.111.0, computed by ops_floor.

The pin went to 0.112.0 in the same pull request, and locked, the copied verify list and the repeated run-before-commit steps were dropped as well.

<!-- SECTION:NOTES:END -->
