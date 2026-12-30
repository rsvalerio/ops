# Backlog task management (`ops backlog`)

`ops backlog` manages the `.backlog/` markdown task tree natively — a
compatible subset of [Backlog.md](https://github.com/MrLesk/Backlog.md)
(the npm `backlog` CLI). It reads every file that tool has ever written to
this repository and writes files that tool can read back, so the two can
operate on the same tree during a migration.

Implementation: `crates/backlog` (parsing, store, rendering, handlers) wired
into the CLI at `crates/cli/src/backlog_cmd.rs`.

---

## Commands

```
ops backlog                                     # bird's-eye overview (same page as `ops about backlog`)
ops backlog init [--ops-toml|--backlog-md]    # optional: bootstrap the tasks tree (+ a config file)
ops backlog task create "<title>" [flags]     # prints `Created TASK-NNNN`
ops backlog task edit <taskId> [flags]        # prints `Updated TASK-NNNN`
ops backlog task list [flags]
ops backlog task view <taskId> [--plain|--json]
ops backlog task <taskId> [--plain|--json]        # shorthand for `task view`
ops backlog search [query] [flags]
ops backlog wave list|members|overlap|create|claim|park|migrate [flags]
ops backlog commit <taskId>... -m <msg>        # commit exactly these tasks' files
ops backlog cleanup [flags]
ops backlog create-skill-tasks --name <skill> [--kind edit|review] [--component <name>...] [--delete] [--dry-run]
ops backlog create-coderabbit-tasks [--crate <name>...] [--run [--fresh] [--use-credits]] [--dry-run]
```

No config and no setup are required. In a workspace with no `.ops.toml`,
no `backlog.config.yml` and no `.backlog/` directory, the built-in defaults
(see [Config](#config)) apply: every command that adds tasks (`task
create`, `wave create`/`claim`/`park`/`migrate`, `create-skill-tasks`,
`create-coderabbit-tasks`) creates `<backlog_directory>/tasks/` on first
use and prints `Created .backlog/tasks/` once; a local `--dry-run` creates
nothing. Read-only commands (`task list`, `search`, `wave list`, …) on a
missing tree see an empty backlog and exit 0, printing nothing; `task view
<id>` keeps its not-found error, as do `task edit`, `commit` and `cleanup`,
which only rewrite files that must already exist.

### Bare `ops backlog` — overview

`ops backlog` with no subcommand prints the read-only bird's-eye overview —
the same page as `ops about backlog`: the task total and completion rate, a
per-status matrix (Live / Completed / Archived / Total), live work (ready /
blocked / unassigned, oldest open task), live priority counts, created/done
activity windows, and top labels. On a missing tree it prints `No backlog
tasks found.` and creates nothing.

### `init`

Optionally bootstraps a workspace up front: the `.backlog/tasks/` tree and,
on request, a config file. Non-interactive, idempotent, never destructive —
no backlog.md init-wizard parity.

| Flag | Meaning |
|------|---------|
| `--ops-toml` | Also insert a `[backlog]` section with the sane defaults into `.ops.toml` |
| `--backlog-md` | Also write `backlog.config.yml` — for workspaces where the npm `backlog` CLI also reads the config |

- Default (no flag): create `<backlog_directory>/tasks/` under the config
  that applies (section → yml → defaults); no config file is written.
- `--ops-toml`: insert a `[backlog]` section (see [Config](#config)) with
  the sane defaults into `.ops.toml` when the section is absent — existing
  section or file content is left byte-unchanged and the file's formatting
  and comments survive the edit. A missing `.ops.toml` is created carrying
  only the section. An existing `backlog.config.yml` keeps ownership: no
  section is written beside it, because the section would win at resolve
  time and its defaults would shadow the yml's values.
- `--backlog-md`: write `backlog.config.yml` — exactly the five-key subset
  above with the sane defaults — when absent; `.ops.toml` is never touched.
- The two flags are exclusive. Then the tasks tree is created under the
  config that now applies. Every skipped step says so (`already exists,
  left unchanged` / `already configures [backlog], left unchanged`); a
  rerun changes nothing.

`ops init` runs the `--ops-toml` bootstrap: the generated `.ops.toml`
always carries `[backlog]`, and over an existing `.ops.toml` the section is
inserted in place. A malformed `.ops.toml` is a hard error for
`ops backlog init` — it never edits a file it cannot parse — while
`ops init` reports the problem and still creates the tasks tree from the
yml-or-defaults config, keeping its work-over-a-broken-manifest contract.

### `task create`

| Flag | Meaning |
|------|---------|
| `-d, --description <text>` | Description body (multi-line via shell heredoc) |
| `-a, --assignee <names>` | Assignees, comma-separated or repeatable |
| `-s, --status <status>` | Status; defaults to the config's `default_status` (`Triage` here) |
| `-l, --labels <labels>` | Labels, comma-separated or repeatable |
| `--priority <p>` | `critical` \| `high` \| `medium` \| `low` (default `low`) |
| `--ac <criterion>` | Acceptance criterion, repeatable (`#N` numbering is assigned on write) |
| `--dod <item>` | Definition-of-done item, repeatable — its own section, with its own `#N` numbering |
| `--modified-file <path>` | Repo-root-relative path the task touches, repeatable — the machine-readable twin of the `**File**:` line; wave triage reads it to compute file scope and merge order |
| `--plan <text>` | Implementation plan section |
| `--notes <text>` | Implementation notes section |
| `--depends-on <ids>` (`--dep`) | Dependency task ids, comma-separated or repeatable |
| `--unless-exists <key>` | Idempotent filing keyed on a finding identity (see below) |
| `--parent <taskId>` | Set `parent_task_id` on the new task — link it to its parent in the same call. The parent must resolve (every id form `task view` accepts works); the link is stored in canonical form. With `--unless-exists`, an `Exists` hit leaves the existing task's parent untouched and the `Exists` line says so |
| `--plain` | Plain output (the only renderer) |

A fresh task gets `ordinal: 1000` (the value the backlog CLI assigns new
parent tasks) and no `updated_date`.

`--unless-exists <key>` stores the key as the task's `dedup_key`
frontmatter. When an open task in `tasks/` — any status but the terminal
one, the last configured column — already carries the exact same key,
nothing is created and the command prints `Exists TASK-NNNN` instead of
`Created …`. A key whose only task is terminal (or moved to `completed/`)
files a new task. The check and the write run under an exclusive allocation
lock (taken on the `tasks/` directory on Unix), so concurrent runs filing
the same key produce exactly one task. Use it instead of search-then-create:
search is scored and fuzzy, the key match is exact.

### `task edit`

| Flag | Meaning |
|------|---------|
| `-s, --status <status>` | New status (free-form string) |
| `-a, --assignee <names>` | **Replaces** the assignee list; `-a ""` clears it. Assignees are people again — wave membership moved to `--parent` (see [`wave`](#wave)) |
| `--set-label <labels>` | **Replaces** the label list; `--set-label ""` clears it (conflicts with `--add-label` and `--remove-label`) |
| `--add-label <labels>` | Add labels without replacing existing ones |
| `--remove-label <labels>` | Remove individual labels without restating the list — matched case-insensitively, like the wave marker; a label not carried is a no-op |
| `--append-notes <text>` | Append implementation notes, repeatable — inserted inside the existing SECTION:NOTES markers (blank-line separated) or as a new section |
| `--priority <p>` | New priority |
| `-t, --title <title>` | New title — **renames the file** to the new slug |
| `-d, --description <text>` | Replace the description |
| `--ac <criterion>` | Replace all acceptance criteria |
| `--check-ac N` / `--uncheck-ac N` | Set the 1-based criterion's checked state, repeatable |
| `--dod <item>` | **Replaces** all definition-of-done items, like `--ac` above (the npm CLI's `--dod` appends instead; ops keeps its two checkbox flags consistent with each other) |
| `--check-dod N` / `--uncheck-dod N` | Set the 1-based definition-of-done item's checked state, repeatable |
| `--parent <taskId>` | Set `parent_task_id` — the structural member→parent link the npm CLI can only set at create time. Verified against the real binary: `list -p` and the view JSON resolve a plain `TASK-N` task carrying the field (no dotted subtask rename needed) |
| `--clear-parent` | Remove `parent_task_id` entirely (conflicts with `--parent`) |
| `--add-dep <ids>` | Append dependencies without replacing the list (dedup, comma-separated or repeatable) |
| `--remove-dep <ids>` | Remove individual dependencies — the surgical unlink the npm CLI lacks (it only has set-all and `--clear-deps`) |
| `--plain` | Plain output |

Every edit bumps `updated_date`.

### `task list`

| Flag | Meaning |
|------|---------|
| `-s, --status <statuses>` | Case-insensitive status filter, comma-separated or repeatable |
| `-a, --assignee <name>` | Keep tasks with any matching assignee |
| `-l, --labels <labels>` | Keep tasks carrying **every** one of these labels (AND semantics, case-insensitive, comma-separated or repeatable) — the backlog CLI's `--labels` contract |
| `-p, --parent <taskId>` | Keep tasks whose `parent_task_id` matches — membership from the parent side (`wave members` answers the same question from either link) |
| `--dependents <taskId>` | Keep tasks whose `dependencies:` include this id — the dependents-of-X reverse query the npm CLI lacks entirely |
| `--plain` | Plain text (the only non-JSON renderer) |
| `--json` | Versioned machine-readable JSON (mutually exclusive with `--plain`) |

`list` and `search` scan `.backlog/tasks/` **only** — matching the backlog
CLI, completed and archived tasks never appear in listings.

### `task view`

Resolves one id across `tasks/` → `completed/` → `archive/tasks/`, in that
precedence order (the tree contains four id collisions between `completed/`
and `archive/tasks/`; tasks/ wins). `--plain` and `--json` are mutually
exclusive.

`ops backlog task <id> [flags]` — the backlog.md shorthand — dispatches to
`view` when the token after `task` is a task id rather than a subcommand:
`TASK-1765`, `1765` and `1764.02` (case-insensitive, any prefix, padding
normalized) all resolve, and `--plain`/`--json` are forwarded. Subcommand
names keep priority; anything else still fails with clap's
unrecognized-subcommand error. The bare `N` / `N.M` forms resolve through
`task view <id>` and `task edit <id>` too.

### `search`

| Flag | Meaning |
|------|---------|
| `--modified-file <path>` | Keep tasks where any `modified_files` entry contains this substring |
| `--exclude-status <status>` | Drop tasks with this status, repeatable |
| `--plain` | Plain output |
| `--json` | `{"schemaVersion": 1, "kind": "search", "tasks": [...]}` — each task's `id`, `title`, `status`, `priority`, `labels`, `modifiedFiles` and `score` (`null` without a query) |

Scoring is deterministic keyword containment (exact id match = 1.000;
otherwise per-token weights id 0.35 / title 0.30 / labels 0.15 /
description 0.10 / notes 0.05, averaged). Scores are intentionally **not**
compatible with the backlog CLI's fuzzy algorithm; the row shape is.

### `wave`

A wave is a parent task grouping the findings one review run fixes
together. The convention used to overload `assignee` — the wave parent
carried the literal assignee `code-review-wave`, each member's assignee was
its wave's task id — which left no room for a real assignee. It is now
structural:

| Concept | Representation |
|---|---|
| a wave | task carrying the marker label (`code-review-wave`) |
| wave → members | the wave's `dependencies:` list |
| member → wave | the member's `parent_task_id` |
| assignee | free for real people |

```
ops backlog wave list [-s <status>] [--marker <label>] [--plain|--json]
ops backlog wave members <waveId> [--plain|--json]
ops backlog wave overlap [<waveId>...] [--marker <label>] [--plain|--json]
ops backlog wave create <title> --members <ids> [-s <status>] [--member-status <status>] [flags]
ops backlog wave claim <waveId> [--branch <name>] [--worktree <path>]
ops backlog wave park <waveId> --reason <text> [-s <status>] [--branch <name>]
ops backlog wave migrate [--marker <name>] [--dry-run]
```

- `list` keeps tasks carrying the marker as a **label or an assignee**, so
  it answers the same before and after a migration. Rows are the `task list`
  shape, grouped by status. In the plain listing, waves in the terminal
  status collapse to a one-line total (`Done: 49 waves, hidden …`); pass
  `-s <terminal status>` to list them, or `--json` for every row.
- `members` lists the union of three links: the wave's `dependencies:`,
  every task whose `parent_task_id` names it, and every task still carrying
  the wave id as an assignee (the pre-migration form). They are written at
  different times, so any one alone under-reports — reading all three is
  what lets a runner work an unmigrated tree. A dependency that no longer
  resolves is reported as `Missing dependencies: <ids>` rather than dropped.
  This replaces parsing member ids out of `task view` output:
  `ops backlog task view --plain` renders no dependency block.
- `overlap` reports each wave's file scope — the union of the wave
  parent's own `modified_files` (as `wave create --modified-file` records
  it) and its members' — and, for every other **open** wave (any status but the
  terminal one), the paths the two share. With ids it reports just those
  waves, still compared against every open wave. It ends with a suggested
  merge order: fewest shared paths (summed over all other waves) first,
  ties by numeric task id, so the most entangled wave lands last.
  `--json` emits `{"schemaVersion": 1, "kind": "wave-overlap", "waves":
  [{"id", "title", "status", "files", "overlaps": [{"id", "files"}]}],
  "mergeOrder": [...]}`, waves in merge order.
- `create` writes a whole wave in one step, replacing triage's `task create`
  plus one `task edit` per member: a parent task carrying the marker label
  and `dependencies:` on every member (status `To Do` unless `-s` says
  otherwise), then each member's `parent_task_id` and status
  (`--member-status`, default `To Do`). `-d`, `--priority`, `--plan`,
  `--notes` and repeatable `--modified-file` fill the parent as in
  `task create`. Every member is checked before the first write — it must
  be in `tasks/`, not already in a wave, and not itself a wave — and one
  refusal names every offending id, with nothing written. Prints
  `Created TASK-NNNN` then one `Linked TASK-MMMM` per member.
- `claim` creates the wave's branch (`code-review/<waveId>`) and worktree
  (`../.wave-<waveId>`, a sibling of the repository) with `git worktree add
  -b`, then flips the wave to `In Progress` and appends
  `Branch: …` / `Worktree: …` to its notes. An existing branch means the
  wave is already claimed: the command refuses before creating anything
  and the task is untouched. If the status edit fails after the worktree was
  created, the worktree and branch are removed again (never forced).
- `park` records a wave whose merge did not land: it sets the status
  (default `In Progress`; `-s 'To Do'` for re-triage) and appends
  `Parked: <reason>` plus where to resume — the branch and the worktree
  that has it checked out. Nothing in git is touched: the branch and
  worktree stay for resumption.
- `migrate` is the one-shot backfill off the assignee overload: it adds the
  marker label to each wave, drops the marker from its assignees, sets each
  member's `parent_task_id`, drops the wave id from the member's assignees,
  and adds any member found only through the assignee to the wave's
  `dependencies:` so both directions agree. It preflights the whole tree
  first, aborting before anything is written (naming the tasks involved) if
  a member already carries a *different* `parent_task_id`, if an assignee
  names a task id that is not a wave here, or if two waves claim the same
  member — `parent_task_id` holds one wave, so that last case has no valid
  outcome and the assignees have to be sorted out by hand. Then it lists the
  plan, asks
  `Migrate N waves / M members? [y/N]` (default No, like `cleanup`), and
  writes. `--dry-run` prints the plan and skips the prompt. Running it twice
  is a no-op: the second run reports nothing to migrate.

### `commit`

```
ops backlog commit <taskId>... -m <message>
```

Commits exactly the listed tasks' files, and only those that changed
(tracked edits, deletions, or a new untracked task file). Built for several
concurrent writers sharing one checkout — the code-review waves all edit
task files in the main checkout at once:

- If the index already holds **any other path**, it refuses and touches
  nothing: the index is left exactly as it was.
- If none of the listed tasks' files changed, it makes no commit and exits
  non-zero saying so.
- Otherwise it stages the changed files and runs `git commit --only --
  <files>`, which commits exactly those paths even if another writer stages
  something in between — that writer's entries stay staged for its own
  commit. The output names the new commit and every committed file.

### `cleanup`

| Flag | Meaning |
|------|---------|
| `--older-than <days>` | Move terminal-status tasks older than this many days (default `30`) |
| `--dry-run` | Print the candidates without moving anything (no prompt) |

Moves terminal-status tasks (the **last** entry of the config's `statuses`,
matched case-insensitively) from `tasks/` to `completed/`, file unchanged.
A task's age reads `updated_date` with `created_date` as fallback; a task
with no parseable date is skipped, never moved on a technicality. After
listing the candidates it asks `Move N tasks to completed folder? [y/N]`
on stdin — `y`/`yes` proceeds, empty input or anything else cancels (No is
the default, like the backlog CLI's confirm). The age arrives as a flag
instead of the backlog CLI's interactive menu; `--dry-run` skips the prompt
entirely. Destinations are preflighted after the confirmation: a same-name
file already in `completed/` aborts the command naming both paths before
anything moves — all-or-nothing for collisions detected at preflight, the
tree holds real id collisions and a silent overwrite would destroy one of
them. A move is not itself atomic: the destination name is claimed
atomically with a no-replace link (`link(2)` refuses an existing name, so
a destination appearing between preflight and move is never overwritten),
then the source name is removed as a separate step — an interruption in
between leaves both names on one file, and a retry reports the leftover
destination as a collision to resolve by hand. A late collision, or any
other per-file failure, aborts the run with the earlier moves kept — there
is no rollback. Git staging stays with the caller.

### `create-skill-tasks`

| Flag | Meaning |
|------|---------|
| `--name <skill>` | The skill to run, such as `simplify`, `/simplify` or `dev:code-review-rust`; letters, digits and `-_.:` only |
| `--kind edit\|review` | What the skill does; default `review` for `code-review` and `code-review-*`, else `edit` |
| `--component <name>` | Only these components (comma-separated or repeatable; `--crate` is an alias); default every component |
| `--delete` | Delete the newest request created with the same options, instead of creating one |
| `--dry-run` | Preview without writing or deleting |

Files a main task plus one subtask per component, each telling an agent to run
the skill over the component's **whole** content, not the current diff. The
skill is not checked against the installed ones, so preview with `--dry-run`
to catch a typo.

- **`edit`** — the skill changes code. Subtasks run one at a time, stay inside
  their component and leave the edits uncommitted unless the skill commits.
  Titled `skill-request-<date>-<n>`.
- **`review`** — the skill changes no code. Up to 4 subtasks run at once and
  every finding becomes a Triage task linked to its subtask. Titled
  `review-request-<date>-<n>`. `code-review-<stack>` skills file their own
  findings; for any other skill the subtask spells the steps out. Pass
  `--kind=review` for these: without it the findings are not filed.

Components come from the detected stack:

| Stack | Component |
|-------|-----------|
| Rust | workspace crate, plus the root package |
| Go | module (`go.work` / `go.mod`), not package |
| Node | workspace package |
| Java | Maven module / Gradle subproject |
| Python | uv workspace member |
| Any other, or none found | the whole project, with a note on stderr |

Components outside the project root are skipped, and names that repeat get
their path appended. A component whose directory is missing or a symlink out of
the project is an error; run from the project root, or leave it out with
`--component`.

To undo a request, rerun the command that created it with `--delete`. It
removes the main task and its subtasks without asking, but only while they are
exactly as created: if one was edited, started or moved, or another task refers
to it, the command names it and deletes nothing. The same options must match,
`--component` included. Only the newest request for that skill and kind is
considered: when it does not match, nothing is deleted, not even an older one
that would. A request filed by another `ops` version, or before the project's
components changed, may not match.

#### Migrating from create-review-tasks

`create-review-tasks` is deprecated: it still works, but is hidden from
`--help`, prints its replacement on stderr and will be removed in a later
release. Replace it in scripts and aliases:

| Before | After |
|--------|-------|
| `ops backlog create-review-tasks` | `ops backlog create-skill-tasks --name=code-review-rust` |
| `ops backlog create-review-tasks --dry-run` | `ops backlog create-skill-tasks --name=code-review-rust --dry-run` |

On a Rust project both file the same tasks. Existing `review-request-*` tasks
need no change, and numbering continues from them. One difference: where the
old command fails because the project has no Rust review targets, the new one
uses the stack's own components or the whole project, so pick the skill that
fits the stack.

### `create-coderabbit-tasks`

| Flag | Meaning |
|------|---------|
| `--crate <name>` | Only these review targets (comma-separated or repeatable); default every target |
| `--run` | Run the reviews now and file their findings, instead of filing review-request tasks |
| `--fresh`, `--use-credits` | Passed to `coderabbit review` (need `--run`) |
| `--dry-run` | Preview without writing; with `--run`, never creates a worktree or calls coderabbit |

A CodeRabbit review of each crate's **whole** content, not a diff. The
CodeRabbit CLI only reviews changes (`--dir` narrows a review to the changes
inside a folder), so each crate is made to look new: a throwaway worktree of
`HEAD` switched to an orphan branch `cr-full-<crate>` whose only commit is
empty, leaving every file untracked. Review targets come from the same
`review_targets` provider `create-skill-tasks` tries first (Cargo workspace
members for Rust).

Without `--run` it files a `coderabbit-review-request-<date>-<n>` main task
plus one `REVIEW: Run CodeRabbit full review against <crate>` subtask per
target, each body spelling out the steps below for an agent or a person.

With `--run`, after checking that the index holds no staged changes and that
`coderabbit auth status` and `coderabbit usage` succeed — all before any
worktree exists — each crate in turn:

1. `git worktree add --detach <tmp>/ops-cr-<crate> HEAD`, then
   `checkout --orphan cr-full-<crate>`, `rm -r --cached .` and an empty
   commit;
2. `coderabbit review --agent --uncommitted --include-untracked --dir <crate>`
   (plus `-c AGENTS.md` when the workspace has one) in that worktree;
3. files one Triage task per `finding` event in the **main checkout's**
   backlog — labels `coderabbit`, `code-review`, `coderabbit-<severity>`;
   `modified_files` the finding's file; body File / What / Why it matters /
   Suggested fix — keyed with `--unless-exists`-style
   `coderabbit:<crate>:<file>:<hash>`, so a re-run files no duplicates;
4. commits the new task files as `chore(backlog): file CodeRabbit findings
   for <crate>` (via `backlog commit`);
5. removes the worktree and deletes the branch — also when a step fails or
   on Ctrl-C (the first SIGINT/SIGTERM is caught so the run unwinds; a second
   one kills it). A branch left by a killed run is refused with the commands
   that remove it.

Only committed content is reviewed: the worktree is checked out from `HEAD`.
The `--agent` stream is parsed per its documented shape (`type` plus
`severity`, `fileName`, `codegenInstructions`, `suggestions`, `comment`);
an `error` event or a stream without `complete` fails the crate.

---

## File format

One task per markdown file: `tasks/task-<NNNN> - <slug>.md`, ids zero-padded
to the configured width (4), slug from the title (runs of characters outside
`[A-Za-z0-9._-]` collapse to `-`, empty slug becomes `untitled`).

```markdown
---
id: TASK-2069
title: 'DUP-3: ...'            # single-quoted ('' escapes), folded >-, or bare
status: Done                    # free-form: Triage / To Do / In Progress / Done
assignee: []                    # ALWAYS a list (never a scalar)
created_date: '2026-08-29 18:21'  # oldest files carry :SS seconds
updated_date: '2026-08-31 17:38'  # absent in 4 pre-history files
labels:
  - code-review-rust
dependencies: []                # block list of TASK-NNNN when non-empty
modified_files:                 # only newer findings
  - crates/foo/src/lib.rs
priority: low                   # absent in 243 files
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
...
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 ...
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 ...
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
...
<!-- SECTION:NOTES:END -->
```

Rules the parser and writer honor:

- Only the **first** `---` pair bounds the frontmatter — YAML-looking text
  inside fenced code blocks in the body is inert.
- Unknown keys (`type`, `parent_task_id`, …) are preserved and re-emitted;
  `parent_task_id` renders right after `dependencies`, where the CLI puts it.
- Canonical write order: `id, title, status, assignee, created_date,
  updated_date, labels, dependencies, parent_task_id, modified_files,
  priority, ordinal`, then other extras in file order.
- Acceptance criteria are 100% `- [x] #N text` / `- [ ] #N text`; the `#N`
  prefix is regenerated from list position on every write. Definition-of-done
  items are the same line shape between `DOD` markers, numbered per section.
  At create time the CLI writes them between the criteria and the plan; a
  DoD section added later to a body that has none is appended at the end (as
  acceptance criteria already are), and both shapes parse.
- Hand-written unmarked sections (`## Closure`, `## Scope`, …) pass through
  edits byte-identical.
- 31 files in the tree are frontmatter-only — the body is optional.

## Config

Two sources, resolved at cwd with no upward walk; **a non-empty `[backlog]`
section in `.ops.toml` wins** when both are present — its unset keys fall
back to the built-in defaults, never to the yml:

1. `.ops.toml` `[backlog]` — `default_status`, `statuses`,
   `zero_padded_ids`, `task_prefix`, `backlog_directory`, each optional
   (an absent or empty section means the yml applies)
2. `backlog.config.yml` (missing file → defaults). Honored keys:
   `statuses` (list-group order), `default_status`, `backlog_directory`,
   `task_prefix`, `zero_padded_ids`. Everything else (ports, git behaviour,
   board rendering) is skipped — those features are not implemented.

The built-in defaults both sources fall back to: statuses
`Triage / To Do / In Progress / Done`, `default_status` `Triage`,
`backlog_directory` `.backlog`, `task_prefix` `TASK`, `zero_padded_ids` 4.
`ops backlog init --ops-toml` / `--backlog-md` write exactly these into the
file they bootstrap (see [`init`](#init)); with neither config file present
they apply as-is.

## Output contracts

The code-review skills parse these shapes; they are pinned by golden tests
against backlog.md v1.51.0 and byte-verified against the live tree:

- `task view --plain` **first line**: `File: <absolute path>` — the
  run-wave skill extracts it with `sed -n '1s/^File: //p'`.
- `task list --plain`: status header (`Done:`) then
  `  [HIGH] TASK-1656 - title (ac: 5/5)` — the `(ac: …)` suffix is omitted
  when the task has no criteria; a `type` (e.g. `[enhancement]`) fills the
  bracket for unprioritized typed tasks.
- `task view --json` / `task list --json`: `{"schemaVersion": 1, "kind":
  "task-view"|"task-list", …}` envelopes with the CLI's field names and
  order (hand-rendered for exactly that reason). Dates normalize to
  ISO-8601 Z (`'2026-08-29 18:21'` → `"2026-08-29T18:21:00Z"`).
- `search --plain`: `Tasks:` header, rows
  `  TASK-1766 - title (Done) [LOW] [score 0.671]`.
- `search --json`: the `kind: search` envelope above (ours, not a
  backlog.md shape), hits in the plain listing's order.
- `wave list --plain` / `wave members --plain`: the `task list` row shape
  above — the skills parse them with the same rules.
- `wave overlap --json`: the `kind: wave-overlap` envelope described under
  [`wave`](#wave).

## Scope — deliberately not implemented

Automatic git integration (commits on edit, branch checks), the terminal board, the web
browser UI, the MCP server, milestones, docs/decisions, project-level DoD
defaults from config (per-task DoD items are supported), the interactive
init wizard (the non-interactive `init` above is implemented), the backlog
CLI's many unused config keys, and interactive TUIs. Git steps happen only
when asked for explicitly — `commit`, `wave claim` — and cross-worktree
locking is `ops lock` (see `ops lock --help`), not part of the backlog.

## Compatibility testing

- `crates/backlog/tests/corpus.rs` — invariants over **copies of real task
  files** (the fenced-YAML trap, seconds dates, missing `updated_date`,
  frontmatter-only, bare titles, the `type: enhancement` file, both
  TASK-0059 duplicates): every fixture parses and render∘parse is a fixed
  point.
- Unit/integration goldens pin the output shapes above, including the
  actual `sed -n '1s/^File: //p'` extraction against a real `sed`.
