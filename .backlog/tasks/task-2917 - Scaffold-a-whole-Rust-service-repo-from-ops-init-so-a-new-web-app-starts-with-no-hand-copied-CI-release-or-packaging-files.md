---
id: TASK-2917
title: 'Scaffold a whole Rust service repo from ops init, so a new web app starts with no hand-copied CI, release or packaging files'
status: Done
assignee: []
created_date: '2026-12-06 09:41'
updated_date: '2026-12-08 20:21'
labels:
  - foundation
  - scaffold
dependencies: []
modified_files: []
priority: high
ordinal: 1000
dedup_key: 'init-rust-service-epic'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/`, `ops init`

**What**: umbrella for the files a new Rust service repo still copies by hand after `ops init --rust --release`: the CI wrapper, release.yml, the container files, the service .deb spec and the house gates. Each child adds one group to the scaffold and to the drift check, so the copy stays current after day one. The goal is that a new repo (valypost is the next) reaches green `ops verify`, `ops qa` and a first release with no file copied from valycheck.

Out of scope: application code and the workspace layout. Those belong to the `rust-new-webapp` skill in rsvalerio/ai.

**Origin**: review of valycheck's bootstrap (2026-11-28 to 2026-12-05). `ops init --rust --release` (ops 0.98.2) on a fresh `cargo new` writes the gate configs, cog.toml, dist-workspace.toml and the bump and publish-deb-dist wrappers; everything below was still written by hand in valycorp/valycheck, which is the reference copy.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every child task is done or explicitly dropped
- [x] #2 On a fresh cargo workspace, one documented ops init invocation followed by its --check passes, and the result matches the files valycheck carries apart from the marked per-repo values
- [x] #3 docs/foundation.md lists every file the scaffold writes

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Verified 2026-12-08 against main (ops 0.102.1, built with --all-features, dist 0.34.0). On a fresh `cargo new --vcs git demo-svc` with rust-version, repository, license and description set, `ops init --rust --service` wrote all 22 foundation, release and service files. `ops init --rust --service --check` then reported "matches the ops 0.102.1 templates (0 waived)". Inputs it needed: a trusted mise config (dist generate runs under mise), `cargo generate-lockfile` (which the scaffold's note asks for), and `maintainer` in packaging/deb/package.yml, a per-repo value the check rightly reports while it is missing.
AC#1: the children TASK-2918, 2919, 2920, 2921 and 2922 are Done, plus follow-ups TASK-2923 (ops side) and 2925..2929.
AC#2: the scaffolded file set equals valycheck's non-application files apart from what is out of scope (AGENTS.md, README, CHANGELOG, LICENSE, plans/, examples/, backlog config, and the app's own packaging/deb/valycheck.toml) and trivy.yaml. TASK-2918 replaced trivy.yaml with the `ops sec` default, so valycheck can delete it.
AC#3: docs/foundation.md lists every scaffolded path (the foundation table, Release config, and Service tables; the unit and env file appear as `<app>`).
<!-- SECTION:NOTES:END -->
