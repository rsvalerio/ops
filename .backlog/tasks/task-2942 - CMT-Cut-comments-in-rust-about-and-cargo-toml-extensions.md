---
id: TASK-2942
title: 'CMT: Cut comments in rust about and cargo-toml extensions'
status: Done
assignee: []
created_date: '2026-12-13 14:01'
updated_date: '2026-12-13 14:29'
labels:
  - comments
  - cleanup
dependencies: []
parent_task_id: 'TASK-2956'
modified_files:
  - extensions-rust/about/src/coverage_provider.rs
  - extensions-rust/about/src/deps_provider.rs
  - extensions-rust/about/src/identity/metrics.rs
  - extensions-rust/about/src/identity/mod.rs
  - extensions-rust/about/src/identity/resolver.rs
  - extensions-rust/about/src/lib.rs
  - extensions-rust/about/src/manifest.rs
  - extensions-rust/about/src/manifest_cache.rs
  - extensions-rust/about/src/members.rs
  - extensions-rust/about/src/units.rs
  - extensions-rust/about/src/workspace_root_cache.rs
  - extensions-rust/cargo-toml/src/inheritance.rs
  - extensions-rust/cargo-toml/src/lib.rs
  - extensions-rust/cargo-toml/src/nested.rs
  - extensions-rust/cargo-toml/src/tests.rs
  - extensions-rust/cargo-toml/src/tests/extension.rs
  - extensions-rust/cargo-toml/src/tests/find_root.rs
  - extensions-rust/cargo-toml/src/tests/inheritance.rs
  - extensions-rust/cargo-toml/src/tests/parse_edge.rs
  - extensions-rust/cargo-toml/src/tests/provider.rs
  - extensions-rust/cargo-toml/src/types.rs
  - extensions-rust/cargo-toml/src/workspace_root.rs
priority: low
ordinal: 1000
dedup_key: 'comments:rust-about'
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Comment lines**: 2676 of 10951 (24.4%) across 22 files, at 7fb79596

| File | Comment lines | Total |
|------|---------------|-------|
| `extensions-rust/about/src/coverage_provider.rs` | 264 | 925 |
| `extensions-rust/about/src/deps_provider.rs` | 152 | 1080 |
| `extensions-rust/about/src/identity/metrics.rs` | 21 | 158 |
| `extensions-rust/about/src/identity/mod.rs` | 25 | 529 |
| `extensions-rust/about/src/identity/resolver.rs` | 11 | 215 |
| `extensions-rust/about/src/lib.rs` | 50 | 119 |
| `extensions-rust/about/src/manifest.rs` | 190 | 597 |
| `extensions-rust/about/src/manifest_cache.rs` | 201 | 558 |
| `extensions-rust/about/src/members.rs` | 372 | 1190 |
| `extensions-rust/about/src/units.rs` | 183 | 797 |
| `extensions-rust/about/src/workspace_root_cache.rs` | 75 | 235 |
| `extensions-rust/cargo-toml/src/inheritance.rs` | 137 | 380 |
| `extensions-rust/cargo-toml/src/lib.rs` | 146 | 358 |
| `extensions-rust/cargo-toml/src/nested.rs` | 47 | 309 |
| `extensions-rust/cargo-toml/src/tests.rs` | 29 | 84 |
| `extensions-rust/cargo-toml/src/tests/extension.rs` | 19 | 92 |
| `extensions-rust/cargo-toml/src/tests/find_root.rs` | 162 | 708 |
| `extensions-rust/cargo-toml/src/tests/inheritance.rs` | 46 | 638 |
| `extensions-rust/cargo-toml/src/tests/parse_edge.rs` | 13 | 379 |
| `extensions-rust/cargo-toml/src/tests/provider.rs` | 46 | 401 |
| `extensions-rust/cargo-toml/src/types.rs` | 185 | 515 |
| `extensions-rust/cargo-toml/src/workspace_root.rs` | 302 | 684 |

**Policy**: CONTRIBUTING.md `## Comments` (added in PR #212; until it merges, the comment-cleanup skill's references/policy.md, same text).
Keep the non-obvious why; cut history, restatement, reviewer arguments, stale lists and
operator prose. Measure with `comment-cleanup`'s `scripts/comments.py measure <paths>`.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Comment lines in these files are cut by at least half
- [x] #2 No code change: the diff touches comment and blank lines only
- [x] #3 Every remaining comment says something the code does not
- [x] #4 The repo's gate passes

<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Comment lines 2676 -> 843 (-68%). check-diff ok; ops-about-rust and ops-cargo-toml tests pass (245). types.rs (185->124) and deps_provider.rs (152->85) cut less than half: what remains is the one-line docs required by missing_docs on pub fields/variants and short platform-filter rationale.

Final count after fmt fixes: 2676 -> 845 (two variant docs on MemberShape restored so rustfmt keeps the enum layout unchanged).

<!-- SECTION:NOTES:END -->
