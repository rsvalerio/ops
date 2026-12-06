---
id: TASK-2919
title: 'ops init --rust writes the ci.yml wrapper around forge rust-ci and checks it'
status: Done
assignee: []
created_date: '2026-12-06 09:42'
updated_date: '2026-12-06 10:35'
labels:
  - foundation
  - scaffold
  - ci
dependencies: []
parent_task_id: 'TASK-2917'
modified_files: []
priority: high
ordinal: 1000
dedup_key: 'init-rust-ci-wrapper'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/templates/`, `extensions-rust/foundation/src/`

**What**: `ops init --rust` writes no CI workflow, so a new repo has gates but nothing running them. Add a `ci.yml` template: push and pull_request on main, `paths-ignore: [".backlog/**"]`, read-only permissions, the concurrency group, and one job calling `rsvalerio/forge/.github/workflows/rust-ci.yml@v1`. The check passes when the workflow calls forge's rust-ci, as the bump wrapper's check does; jobs the repo adds are its own. It also needs the `[lint_actions] allow` entry for forge, which `--release` adds today.

Reference: valycorp/valycheck `.github/workflows/ci.yml` (its `deb` job belongs to the service task, not here).

**Origin**: review of valycheck's bootstrap (2026-11-28 to 2026-12-05). `ops init --rust --release` (ops 0.98.2) on a fresh `cargo new` writes the gate configs, cog.toml, dist-workspace.toml and the bump and publish-deb-dist wrappers; everything below was still written by hand in valycorp/valycheck, which is the reference copy.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops init --rust writes .github/workflows/ci.yml when missing and keeps an existing one unless --force
- [x] #2 --check reports a ci.yml that does not call forge rust-ci as drift, waivable under [foundation.waivers]
- [x] #3 The forge allow entry for lint-actions is added with --rust alone
- [x] #4 docs/foundation.md describes the file

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Added templates/ci.yml (valycheck's wrapper minus its deb job) and src/ci.rs. `ops init --rust` writes .github/workflows/ci.yml (kept unless --force) and appends "rsvalerio/forge/" to [lint_actions] allow, planned before any write through the release scaffold's merge (now parameterised by the calls it must cover). The foundation check reports a missing ci.yml, or one with no uncommented uses: of forge rust-ci at any ref, as drift at .github/workflows/ci.yml; it is a foundation (not release) location for waivers. Smoke: fresh cargo new -> ops init --rust -> --check clean, ops lint-actions clean; --release on top still clean. ops verify and ops qa pass.

Follow-up (user decision 2026-12-06): the check requires rust-ci at forge's moving @v1 tag, not any ref, so a repo relies on forge's releases rather than a frozen copy; a SHA or fixed release pin is drift (waivable). An unparseable .ops.toml failing plain --rust is accepted.

<!-- SECTION:NOTES:END -->
