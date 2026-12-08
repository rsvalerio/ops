---
id: TASK-2926
title: 'Scaffold github-custom-job-permissions for publish-homebrew in the dist-workspace.toml template'
status: Done
assignee: []
created_date: '2026-12-08 19:05'
updated_date: '2026-12-08 19:47'
labels:
  - release
dependencies: []
parent_task_id: 'TASK-2930'
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'ops-dist-template-homebrew-permissions'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/dist-workspace.toml`, `docs/foundation.md`

**What**: the template's `[dist.github-custom-job-permissions]` lists publish-deb-dist and publish-ghcr but not publish-homebrew. A repo that adds `"./publish-homebrew"` to `publish-jobs` gets dist's default (id-token and packages write, contents none) and has to add `"publish-homebrew" = { contents = "read" }` itself, as ops did in TASK-2923. Reported from forge-0068. Add the entry to the template (and the docs table) so homebrew consumers get it scaffolded.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The dist-workspace.toml template carries "publish-homebrew" = { contents = "read" } under [dist.github-custom-job-permissions]
- [x] #2 docs/foundation.md lists it with the other custom-job permissions

<!-- AC:END -->
