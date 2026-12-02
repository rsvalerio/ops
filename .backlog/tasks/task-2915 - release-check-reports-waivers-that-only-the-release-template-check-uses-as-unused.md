---
id: TASK-2915
title: 'release-check reports waivers that only the release template check uses as unused'
status: Done
assignee: []
created_date: '2026-12-02 21:13'
updated_date: '2026-12-02 21:18'
labels:
  - foundation
  - release
  - bug
dependencies: []
modified_files:
  - extensions-rust/foundation/src/lib.rs
  - extensions-rust/foundation/src/release.rs
  - extensions-rust/foundation/src/release/tests.rs
priority: low
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**File**: `extensions-rust/foundation/src/lib.rs:438` (`check_release`), `extensions-rust/foundation/src/release.rs:91` (`is_release_location`), `release.rs:161` (`collect`)

**What**: `ops release-check` reports a waiver as "unused  waiver …: matches no drift, remove it from [foundation.waivers]" even when `ops init --rust --release --check` needs that same waiver. `check_release` collects drift with `release::collect(root, false)`, which skips the template comparisons (`compare_baseline`, `check_set_version_hook`, `check_workflow`). But it marks a waiver unused whenever no drift used it and the waiver's key `is_release_location`. A waiver for drift that only the template pass produces, such as a release workflow that doesn't call forge's shared workflow, always looks unused there.

**Repro** (valycheck, ops 0.97.0; the code is unchanged at v0.98.0):
- `.ops.toml` waives `".github/workflows/publish-deb.yml"`. valycheck ships a service .deb that forge's publish-deb-dist can't build yet.
- `ops init --rust --release --check` reports `waived  .github/workflows/publish-deb.yml: does not call forge's …publish-deb-dist.yml` and passes.
- `ops release-check`, the first step of the Rust qa, prints `unused  waiver .github/workflows/publish-deb.yml: matches no drift, remove it from [foundation.waivers]` and exits 0.
- Following that hint makes the `ops init --rust --release --check` step of qa fail. Before valycheck set `from_latest_tag`, its `cog.toml:from_latest_tag` waiver hit the same false report through `compare_baseline`.

The existing test `the_release_check_applies_waivers_and_reports_only_its_own_unused_ones` (`release/tests.rs`) covers only a waiver whose drift the static rules produce, so it misses this case.

**Why it matters**: every qa run in such a repo prints a hint that, if followed, breaks qa. That teaches people to ignore the unused-waiver report, which is the only thing that catches waivers that really are stale.

**Origin**: reported from valycheck TASK-0183, found while adopting ops 0.97 there (valycheck TASK-0179).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ops release-check does not report as unused a waiver that matches drift from the template comparison (collect with templates = true), e.g. a release workflow or cog.toml baseline waiver
- [x] #2 A test covers a waiver used only by ops init --rust --release --check, asserting release-check does not list it as unused while a genuinely stale release waiver still is

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
check_release now re-applies the waivers to collect(root, true) when the static pass leaves release waivers unused, and keeps only those the template pass leaves unused too. New test the_release_check_keeps_waivers_only_the_template_check_uses (fails without the fix). The older test's stale key moved from dist-workspace.toml:dist.targets to cog.toml:changelog, because the fixture really does drift from the template at dist.targets. docs/foundation.md notes the behaviour. ops verify and ops qa pass.
<!-- SECTION:NOTES:END -->
