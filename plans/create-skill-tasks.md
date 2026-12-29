# Plan: `ops backlog create-skill-tasks`, replacing `create-review-tasks`

> **Status, 2026-12-29:** sections 1–3 shipped in #234; section 4 is done except removing the old command.

Goal: file one task per component for any skill, on any stack, then retire the old command.

## 1. New command
- `ops backlog create-skill-tasks --name <skill> [--kind edit|review] [--component <name>...] [--delete] [--dry-run]`; `--crate` is an alias of `--component`.
- `--delete` removes the newest request created with the same options, only while its tasks are untouched.
- Names: strip a leading `/`, then allow only letters, digits and `-_.:`. `ops` does not check that the skill exists.
- Engine (`extensions/create-review-tasks/src/lib.rs`): add a skill override to `RequestOptions`; CodeRabbit tasks stay unchanged.
- CLI wiring: `args.rs`, `backlog_cmd.rs`, `subcommands.rs`.

## 2. Two kinds of task text
- `edit` (default): one subagent at a time, whole component as scope (not the diff), no edits outside it, note what changed, mark Done. Titled `skill-request-<date>-<n>`.
- `review`: no code changes, up to 4 subagents, one linked Triage task per finding. Titled `review-request-<date>-<n>`.
- `code-review-*` skills, with or without a plugin prefix, default to `review` and keep today's text. Other review skills get the filing steps spelled out.

## 3. Components on every stack
- Reuse `ProjectUnit`. Target order: `review_targets` (Rust), then `project_units`, then the whole project as `.` with a printed note.
- Skip units outside the repo and make duplicate names unique.
- Go uses modules, not packages. Vite uses the whole-project fallback for now.

## 4. Move off `create-review-tasks`
- Replacement: `ops backlog create-skill-tasks --name=code-review-rust`. A test proves both commands write identical task files.
- **Deprecate, same release:** the old command still works, is hidden from `--help`, and prints the replacement on stderr. Stdout stays the same.
- **Document:** add a "Migrating from create-review-tasks" section to `docs/backlog.md`; update `docs/commands.md` and the old command's mentions in help and error text.
- **Existing tasks:** nothing to convert. Old `review-request-*` tasks stay valid and numbering continues.
- **Callers:** I found none in this repo's config or CI, or in your installed skills. Check your other repos and shell aliases.
- **Remove, later release:** delete the old command in a separate `feat!` PR, once you have stopped using it. The shared engine stays.

## 5. Verify
- Tests: bad names, both kinds, `--component`, dry run, each target source, duplicate names, the deprecation notice.
- Run `ops verify`, `ops qa`, the workspace nextest run and doctests, then dry-run on this repo and a small Node project.

## Not in this plan
- Saved skill settings in `.ops.toml`, `--path`, per-package Go tasks, Vite workspace packages.
