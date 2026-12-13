---
id: TASK-2959
title: 'Service docker.yml runs forge''s image-smoke instead of its own build-and-run steps'
status: Done
assignee: []
created_date: '2026-12-13 17:20'
updated_date: '2026-12-13 17:20'
labels:
  - ci
dependencies: []
modified_files:
  - extensions-rust/foundation/templates/service/docker.yml
  - docs/foundation.md
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/service/docker.yml`

The template built the image with Docker's actions and polled the container with an inline script. forge's `image-smoke` action (forge #54, TASK-0071) does the same build, run and health check as a shared step, as `deb-service-smoke` does for the .deb job, so the template now calls it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 docker.yml builds the binary into dist-bin/ and calls `rsvalerio/forge/actions/image-smoke@v1` with `BINARY=dist`, the app's port and a timeout that covers the Dockerfile's 30s HEALTHCHECK interval
- [x] #2 docs/foundation.md describes the new job
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Merge only after forge's v1 carries image-smoke; a consumer rendering the template before that fails on a missing action.
<!-- SECTION:NOTES:END -->
