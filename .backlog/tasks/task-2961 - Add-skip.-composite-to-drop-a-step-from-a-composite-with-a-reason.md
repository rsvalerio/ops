---
id: TASK-2961
title: 'Add [skip.<composite>] to drop a step from a composite, with a reason'
status: Done
assignee: []
created_date: '2026-12-31 09:14'
updated_date: '2026-12-31 09:21'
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
**File**: crates/core/src/config/

**What**: [extend] only appends, so leaving out one default step means redeclaring the composite. `[skip.qa] release-lint = "reason"` drops the step after [extend] and updates the help. Appending a step a stack default already has becomes a no-op, so already scaffolded repos do not run gates twice.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A skipped step leaves the composite and its help
- [x] #2 An empty reason, an unknown composite, a non-composite, or a step it does not run fails the load
- [x] #3 Extending a stack default with a step it already runs adds nothing
- [x] #4 ops config check reports the release [skip] needs

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built in crates/core/src/config/skip.rs; dedup in extend.rs. ops verify and ops qa pass.
<!-- SECTION:NOTES:END -->
