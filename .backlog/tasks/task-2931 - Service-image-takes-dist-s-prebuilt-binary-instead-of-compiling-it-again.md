---
id: TASK-2931
title: 'Service image takes dist''s prebuilt binary instead of compiling it again'
status: Done
assignee: []
created_date: '2026-12-13 11:31'
updated_date: '2026-12-13 11:31'
labels:
  - release
dependencies: []
modified_files: []
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/service/{Dockerfile,docker.yml,publish-ghcr.yml}`, `extensions-rust/foundation/src/service.rs`

**What**: at release, forge's publish-ghcr builds the service Dockerfile, which compiles the binary in a `rust:<pin>` builder after cargo-dist already built the linux-gnu tarballs, so every release compiles twice. forge gains `binary: dist`: it extracts the tarball's executables into `<context>/dist-bin/` and passes build-arg `BINARY=dist`. The template Dockerfile selects its binary stage with `ARG BINARY=source` / `FROM binary-${BINARY}` (`binary-source` from the builder, now on the dist profile; `binary-dist` copying from `dist-bin/`), the publish-ghcr wrapper passes `binary: dist`, and docker.yml builds the binary on the runner and the image with `BINARY=dist`, the path the release takes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The template Dockerfile builds with the dist profile and takes a prebuilt binary from dist-bin/ when BINARY=dist, compiling nothing
- [x] #2 The publish-ghcr wrapper template passes binary: dist
- [x] #3 docker.yml builds the binary on the runner and the image with BINARY=dist
- [x] #4 The service check reports a Dockerfile without the BINARY switch (Dockerfile:binary) and a wrapper without binary: dist (publish-ghcr.yml:binary)
- [x] #5 docs/foundation.md describes the switch and the new checks

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Both Dockerfile paths verified locally with Docker on a scaffolded service: BINARY=source compiles in the builder; BINARY=dist with dist-bin/web-app skips the rust stage entirely, and the container goes healthy and answers /healthz. The digest check treats `FROM binary-${BINARY}` as a stage reference. The template .dockerignore does not exclude dist-bin/ (asserted in a test); a consumer .dockerignore is not checked for it. Depends on forge's publish-ghcr `binary: dist` input being released on @v1 before a consumer re-scaffolds the wrapper.
<!-- SECTION:NOTES:END -->
