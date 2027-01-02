---
id: TASK-2968
title: 'On GitHub Actions a step with a lot of stderr loses its stdout, so a failed cargo test does not say which test failed'
status: Triage
assignee: []
created_date: '2027-01-02 12:54'
labels:
  - bug
  - ci
dependencies: []
modified_files:
  - crates/runner/src/display/github.rs
priority: medium
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**What**: on GitHub Actions, a failed step's log group can leave out everything the step wrote to stdout. `crates/runner/src/command/exec.rs` emits all of a step's stdout lines and then all of its stderr lines, and `crates/runner/src/display/github.rs` keeps only the last 1,000 (`MAX_GROUP_LINES`). A step with 1,000 or more stderr lines therefore shows no stdout at all. The `::error` annotation takes the last 10 of the same lines, so it shows only stderr too.

**Seen**: valycorp/event0 run 53296132563, attempt 2 (2027-01-02, ops 0.114.0). `cargo test` failed in `postgres_checkpoint_store`. libtest writes test names, panics and the `failures:` list to stdout, while trybuild's compile-fail tests write a lot to stderr. The log says `[ops] 2848 earlier line(s) omitted` and then shows trybuild output, ending in cargo's `test failed, to rerun pass ...`. It names the test binary but not the test or the panic, and the run has no artifact holding the rest.

**Why it matters**: an intermittent CI failure cannot be diagnosed from its log, and a re-run may not repeat it.

**Options**: give each stream its own limit, so neither can push out the other; raise the limit for a failed step; or write a failed step's full output to a file the workflow can upload.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On GitHub Actions, a failed step with more than 1,000 stderr lines still shows the end of its stdout, and the reverse
- [ ] #2 A test covers a failed step whose stdout names the failing test and whose stderr alone exceeds the limit
- [ ] #3 The log says how many lines were left out of each stream
- [ ] #4 Output per step stays bounded
<!-- AC:END -->
