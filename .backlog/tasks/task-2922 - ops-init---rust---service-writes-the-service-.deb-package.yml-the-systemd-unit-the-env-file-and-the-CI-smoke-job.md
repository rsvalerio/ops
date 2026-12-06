---
id: TASK-2922
title: 'ops init --rust --service writes the service .deb: package.yml, the systemd unit, the env file and the CI smoke job'
status: Done
assignee: []
created_date: '2026-12-06 09:42'
updated_date: '2026-12-06 10:56'
labels:
  - foundation
  - scaffold
  - service
dependencies: []
parent_task_id: 'TASK-2917'
modified_files: []
priority: medium
ordinal: 1000
dedup_key: 'init-rust-service-deb'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/`

**What**: the .deb half of `--service`. forge's deb-from-dist builds a service package from one spec, shared by the release and by CI; a new repo still writes that spec and the unit by hand. Write:
- `packaging/deb/package.yml`: app, description, maintainer and homepage from Cargo.toml, `system-user`, `state-dir`, `systemd-units`, `conffiles`;
- `packaging/deb/<app>.service`: `Type=exec`, the static user, `EnvironmentFile=`, `StateDirectory=`, and valycheck's sandboxing block, with no capabilities by default;
- `packaging/deb/<app>.env`: the listen address and data directory;
- the `publish-deb-dist.yml` wrapper with `spec: packaging/deb/package.yml` (today's template passes the fields inline);
- a `deb` job in ci.yml: build with the dist profile, `deb-from-dist` with the spec, then forge's `deb-service-smoke` against `/healthz`.

Reference: valycorp/valycheck `packaging/deb/`, the `deb` job in its ci.yml; forge docs/consuming.md, "One spec for CI and the release" and "deb-service-smoke".

**Origin**: review of valycheck's bootstrap (2026-11-28 to 2026-12-05). `ops init --rust --release` (ops 0.98.2) on a fresh `cargo new` writes the gate configs, cog.toml, dist-workspace.toml and the bump and publish-deb-dist wrappers; everything below was still written by hand in valycorp/valycheck, which is the reference copy.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops init --rust --service writes packaging/deb and the spec-based publish-deb-dist wrapper
- [x] #2 The CI deb job installs, starts, upgrades and purges the package for a binary that serves /healthz
- [x] #3 --service --check reports a wrapper or CI job that does not use the spec
- [x] #4 A repo that needs a capability (valycheck: CAP_NET_RAW) adds it without the check calling it drift

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
packaging/deb/package.yml (spec, fields from Cargo.toml; maintainer commented out and reported when Cargo.toml has no authors), <app>.service (Type=exec, static user, EnvironmentFile, StateDirectory, sandboxing, CapabilityBoundingSet= empty), <app>.env (LISTEN on localhost, DATA_DIR). publish-deb-dist.yml is rendered with spec: packaging/deb/package.yml under --service. The CI deb job (dist profile build, deb-from-dist with the spec, deb-service-smoke against /healthz, reload: false, purge) is appended to an existing ci.yml whose last top-level key is jobs: and which has no deb job; anything else is refused before any write. Until TASK-2919 lands, ops init --rust writes no ci.yml, so the job is added only when one exists. Check rules: publish-deb-dist.yml:spec, ci.yml:jobs.deb (deb-from-dist, deb-service-smoke, spec), package.yml description/maintainer; the unit is not compared, so a capability is not drift (tested).

AC#2 verified on GitHub-hosted runners in the private throwaway repo rsvalerio/ops-service-smoke (demo crate scaffolded by this branch's ops init --rust --service --port 3001, std-only server answering /healthz). CI run https://github.com/rsvalerio/ops-service-smoke/actions/runs/47640742139 succeeded: dist-profile build, deb-from-dist with packaging/deb/package.yml, deb-service-smoke installed the package, started the unit (/healthz ok), reinstalled it over the running service (/healthz ok) and purged it ("svc-demo passed the service smoke test"). Docker run https://github.com/rsvalerio/ops-service-smoke/actions/runs/47640742107 succeeded (image built, HEALTHCHECK healthy, /healthz from outside). The Bump wrapper also ran there and failed as expected: the scratch repo has no GH_APP_CLIENT_ID. Rebased onto TASK-2919 (PR #192): ops init --rust now writes ci.yml, so a fresh repo gets the deb job appended and --service --check is clean with no seeded ci.yml.

<!-- SECTION:NOTES:END -->
