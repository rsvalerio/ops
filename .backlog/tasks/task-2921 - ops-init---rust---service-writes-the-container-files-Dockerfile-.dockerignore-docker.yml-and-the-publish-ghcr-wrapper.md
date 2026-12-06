---
id: TASK-2921
title: 'ops init --rust --service writes the container files: Dockerfile, .dockerignore, docker.yml and the publish-ghcr wrapper'
status: Done
assignee: []
created_date: '2026-12-06 09:42'
updated_date: '2026-12-06 10:24'
labels:
  - foundation
  - scaffold
  - service
dependencies: []
parent_task_id: 'TASK-2917'
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'init-rust-service-container'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `crates/cli/src/args.rs`, `extensions-rust/foundation/`

**What**: add a `--service` flag (with `--rust`; it implies `--release`) for repos that ship a long-running binary. This task is its container half:
- `Dockerfile`: digest-pinned `rust:<mise pin>-slim` builder with BuildKit cache mounts, `debian:trixie-slim` runtime, a non-root system user, a `/data` volume, and a HEALTHCHECK on `/healthz`;
- `.dockerignore`;
- `.github/workflows/docker.yml`: build the image on every PR, wait for the healthcheck, ask `/healthz` from outside;
- `.github/workflows/publish-ghcr.yml`: wrapper around forge's `publish-ghcr.yml@v1`, plus `"./publish-ghcr"` in dist's `publish-jobs`.

The binary name, image name, port and env-var prefix come from Cargo.toml and flags. Rules worth checking rather than comparing by value: the builder's Rust tag equals mise.toml's rust pin, and base images are pinned by digest.

Reference: valycorp/valycheck `Dockerfile`, `.dockerignore`, `.github/workflows/docker.yml`, `.github/workflows/publish-ghcr.yml`.

**Origin**: review of valycheck's bootstrap (2026-11-28 to 2026-12-05). `ops init --rust --release` (ops 0.98.2) on a fresh `cargo new` writes the gate configs, cog.toml, dist-workspace.toml and the bump and publish-deb-dist wrappers; everything below was still written by hand in valycorp/valycheck, which is the reference copy.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops init --rust --service writes the four files and the publish-jobs entry on a fresh workspace
- [x] #2 The image builds and its healthcheck passes for a binary that serves /healthz
- [x] #3 --service --check reports a Dockerfile whose Rust tag differs from the mise pin, and a publish-ghcr.yml that does not call forge
- [x] #4 docs/foundation.md has a Service section

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Added --service (requires --rust, implies --release) and --port (default 8080). New extensions-rust/foundation/src/service.rs + templates/service/: Dockerfile (rust:1.100.0-slim-trixie and debian:trixie-slim by digest, cache mounts, uid 10001, /data, HEALTHCHECK on /healthz), .dockerignore, docker.yml, publish-ghcr.yml wrapper; "./publish-ghcr" appended to dist publish-jobs. Name/env prefix/port/image/license come from Cargo.toml and --port. Check rules: Dockerfile:rust (builder tag vs mise rust pin), Dockerfile:digest, publish-ghcr.yml calls forge, publish-jobs entry, missing files. Service waivers are only reported unused by --service --check. Verified AC#2 locally: scaffolded a std-only demo crate serving /healthz, docker build, HEALTHCHECK healthy, curl /healthz ok, runs as uid 10001. Placeholders are __APP__/__ENV__/__PORT__ so templates stay valid YAML for ops check-yaml.
<!-- SECTION:NOTES:END -->
