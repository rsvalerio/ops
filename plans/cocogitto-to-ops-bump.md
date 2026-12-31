# Plan: `ops bump` and `ops lint-commits`, and no cocogitto

> **Status, 2026-12-31:** steps 1 (`ops lint-commits`, #245) and 3 (`ops bump`; its dry run in
> #246) are built. Steps 4–7 are not started.
>
> Drafted 2026-12-10 and rewritten 2026-12-30. The rewrite moves the config to `.ops.toml`,
> parses with `git-conventional`, adds commit linting and the scaffold changes, and drops
> byte-for-byte compatibility with cog as the goal. The facts about cog below were checked against 7.0.0's source and binary.

## Context

Every repo on forge's shared bump (ops, forge-testbed, valycheck, valypost, dbsec, …) versions
itself with [cocogitto](https://github.com/cocogitto/cocogitto). forge's `bump.yml` installs
`cog` and runs it through `actions/cog-bump/cog-bump.sh`, and `ops init --rust --release`
scaffolds `cog.toml`. We use a narrow slice of cog, and the glue has grown to work around it:

- cog has no structured "nothing to release" signal, so `cog-bump.sh` matches text in its dry
  run. A failing pre-bump hook used to look like a quiet day (forge TASK-0058).
- cog writes a new `CHANGELOG.md` with no final newline, so the script repairs the file, amends
  the commit and tags again (forge TASK-0060).
- The `cargo set-version` hook probes rustc through a wrapper the runner lacks, so the script
  empties `RUSTC_WRAPPER` (forge TASK-0059), and it needs cargo-edit, which mise compiles.
- It loads the workspace metadata, so it fetches every git dependency, private ones included.

oxydraw uses cog through its own workflow, which pushes from `post_bump_hooks`. It stays on cog
until it moves to forge's bump.

## Commands

### `ops lint-commits`

- `ops lint-commits`: every commit in `origin/main..HEAD`, merge commits skipped.
- `ops lint-commits <from>..<to>`: an explicit range. A single revision means its whole history.
- `ops lint-commits --from-latest-tag`: what dbsec's release gate runs `cog check` for today.
- `ops lint-commits --file <path>`: a message file, for a `commit-msg` hook. Git's comment lines
  are ignored. It passes any message while `MERGE_HEAD` exists, because the range check skips
  merge commits too. A `Merge …` subject on an ordinary commit fails in both. Amending a merge has
  no `MERGE_HEAD`, so it needs a conventional subject or `--no-verify`. `fixup!` and `squash!`
  commits pass here only, and an `amend!` commit when its replacement message does: the range check refuses any that were not squashed.
- `ops lint-commits --message "feat(cli): add login"`: one message, for a pull request's title.
  Unlike cog, it needs no git identity.
- `--json`: hash, subject and reason per bad commit.
- Exit 1 names the reason: `no type`, `unknown type "feature"`, `empty summary`. Exit 2 is a bad
  config or bad arguments, and 3 a git or file failure, such as a range that does not resolve.

### `ops bump`

- `ops bump --dry-run`: prints `v0.1.0 (minor, 7 commits, 1 skipped)` or `nothing to release`. It
  runs no hooks, and checks the config, branch and tree like a real bump, so it never passes on a
  repo the real bump would refuse.
- `ops bump`: writes the changelog section, sets the version in `Cargo.toml` and `Cargo.lock`,
  runs `pre_hooks`, commits `chore(version): v0.1.0` and tags `v0.1.0`. It never pushes.
- `ops bump --skip-ci`: adds the `skip_ci` marker to the commit message.
- `ops bump --version 1.0.0`: releases that version, to leave 0.x or for an emergency release by
  hand. It must be a plain `x.y.z` above the latest tag, with at least one commit since. The
  commits need not call for a bump.
- `--json`: `outcome` (`released` or `nothing`), `tag`, `version`, `previous`, `base`, `bump`,
  `commits`, `skipped`. `base` is HEAD before the bump, which forge replays the commit onto.
  `bump` is null with `--version`. A dry run adds `"dry_run": true`.
- `--github-output`: appends `bumped`, `tag`, `version` and `base` to `$GITHUB_OUTPUT`, the outputs
  `actions/cog-bump` sets today. With nothing to release it writes only `bumped=false`.
- Exit codes: 0 released or nothing to release, 1 a hook failed, 2 refused, 3 git or a file
  write failed. A failure never reads as a quiet day.

## Config

`[bump]` in `.ops.toml`. Every key has a default, so an empty `[bump]` works; the owner and
repository come from the `origin` remote. The shape below is a proposal, with ops's own values:

```toml
[bump]
tag_prefix = "v"            # default
branches = ["main"]         # default; globs
skip_ci = "[skip ci]"       # default
pre_hooks = []              # default; run after the version is set
changelog = "CHANGELOG.md"  # default
authors = { "Rodrigo Valeri" = "rsvalerio" }

# Adds to or retitles the default types, for `ops bump` and `ops lint-commits` alike.
# `false` keeps a type out of the changelog; it is still allowed.
[bump.types]
doc = "📚 Documentation"
docs = "📚 Documentation"
```

- The default types are cog's: `feat`, `fix`, `perf`, `revert`, `docs`, `test`, `build`, `ci`,
  `refactor`, `chore`, `style`. The allowed types are these plus the keys of `[bump.types]`: one
  list, which both commands read, so a `doc` commit in ops passes lint and reaches the changelog.
  Without a `[bump]` table, `ops lint-commits` allows the default types.
- An unknown key is an error, as everywhere in `.ops.toml`. `ops config check` learns the table
  (`crates/core/src/config/history.rs`).
- `ops bump` never reads `cog.toml`. There are no post-bump hooks, pre-releases, monorepo tags or
  changelog templates.

## Rules

### Version

- The range is `<latest tag>..HEAD`: all of it, not first-parent. A commit with more than one
  parent does not count towards the version (the changelog has its own rule, below).
- The latest tag is the highest stable `<tag_prefix><semver>` reachable from HEAD, by semver and not
  by date. With none, the range is the whole history and the base is 0.0.0.
- From 1.0: a breaking change is major, `feat` minor, `fix` patch. The highest wins.
- **On 0.x a breaking change of any type is minor**, as forge's bump does since forge #57: Cargo
  takes 0.2.3 to 0.2.4 as compatible. Without a release tag the mark is ignored. cog alone always
  ignores it on 0.x.
- No other type releases. Commits that do not parse, or whose type is not allowed, are skipped
  and counted.
- HEAD on the latest tag is nothing to release. cog releases the tagged commits again.

### Refusals

All exit 2, and all checked before the first write, in a dry run too:

- a branch that matches none of `branches`; a detached HEAD matches none;
- a merge, cherry-pick, revert or rebase in progress;
- a modified tracked file. Other untracked files are left alone and never committed;
- a file ops would write that exists but is untracked or ignored, such as a local `CHANGELOG.md`:
  writing it would lose its contents, and the release would go out without it;
- a tag that already exists anywhere in the repository, or a pre-release tag above the latest
  stable one;
- a `--version` with a prefix, a pre-release or a build part, not above the latest tag, or with
  no commit since it;
- a file ops would write that is outside the repository, or that has a symlink at any component
  below its root, wherever that points (AGENTS.md). The check creates nothing;
- a workspace whose members do not share one version, or whose requirements on each other are
  compound (`>=0.104, <0.106`), or whose crates are above the version to release;
- an `origin` that names no owner and repository.

### Order of a bump

1. Config and refusals, latest tag, commits, version. A dry run stops here.
2. The changelog section, then the version in the manifests.
3. `pre_hooks`, in order, through `sh -c`, with `{{version}}`, `{{latest}}`, `{{version_tag}}` and
   `{{latest_tag}}` substituted, and `RUSTC_WRAPPER` and `RUSTC_WORKSPACE_WRAPPER` empty. Any other
   `{{…}}` is a config error. A failing hook exits 1.
4. A commit and a lightweight tag, through the `git` CLI with an empty `core.hooksPath` and no
   signing, so a developer's git hooks and config change neither. The commit holds what ops and the
   hooks changed or created, and no file that was untracked before. A failure exits 3.

**Any failure after the first write undoes the bump**, a failed write of the second manifest
included: tracked files are restored, files the bump created are removed, and the branch and tags
go back to where they were. `atomic_write` protects one file at a time, so the undo covers the set.

### Changelog

The format stays cog's `remote` template, so existing files continue unchanged below the new
section.

- **Heading:** `## [<tag>](https://github.com/<owner>/<repository>/compare/<from>..<tag>) - <YYYY-MM-DD>`.
  `<from>` is the full hash of the oldest commit in the range, not the previous tag. The date is
  the UTC committer date of the newest commit in the range, which makes past releases replayable.
- **Sections:** grouped by title, in the order of the default types above, custom types first. A
  section two types share takes the order of the type of its newest commit, as in cog. Types set
  to `false` are left out, except their breaking commits.
- **Commits:** a message starting with `Merge` is left out, and so is one that does not parse or
  whose type is not allowed, such as `wave12: …`, breaking or not. A
  merge commit with a conventional subject, such as `chore: Merge pull request #21 …` in v0.37.0,
  is listed even though it does not count towards the version. This is cog's rule.
- **Lines:** scoped commits first, sorted by scope, then the others:
  `- (**<scope>**) <summary> - ([<short>](https://github.com/<owner>/<repository>/commit/<full>)) - <author>`.
  The author is a link when `authors` maps the name, and the bare name otherwise. Each
  `Co-authored-by` adds `, <name>`. Breaking commits start with
  `![BREAKING](https://img.shields.io/badge/BREAKING-red) `.
- **Insertion:** after the first `- - -`: a newline, the section, then `\n- - -\n`. A missing file is
  created with cog's header and footer, and ends in exactly one newline.

### Setting the version

ops edits the manifests itself: no cargo-edit and no cargo, so nothing is fetched and no rustc is
probed.

- **Members** are read from the root manifest: `[workspace] members` and `exclude`, path
  dependencies inside the workspace, and the root `[package]` when there is one. A separate
  workspace, such as dbsec's `fuzz/`, is not touched; a `pre_hooks` entry updates its lockfile.
- **Edits**, with `toml_edit` and `ops_core::config::atomic_write`, so formatting and comments
  survive:
  - `version` in `[workspace.package]`, and in each member that does not inherit it;
  - `version` on a path dependency that names a member and already has one, keeping its operator
    and precision: going to 0.105.0, `0.104` becomes `0.105`, `=0.104.1` `=0.105.0` and `0.104.*`
    `0.105.*`. `*` stays, and so does `0` until 1.0.0 makes it `1`;
  - each member's entry in the root `Cargo.lock`, when there is one.

Checked on 2026-12-27: a prototype of these edits replayed all 234 past bump commits of ops (143),
dbsec (70), valycheck (12), valypost (6) and forge-testbed (3), and every `Cargo.toml` and root
`Cargo.lock` matched byte for byte. It took the members from `cargo metadata --no-deps`; reading
them from the manifests is new, so the replay runs again.

## The crate and the parser

- One new crate, `extensions/bump` (`ops-bump`): the config, git, the version rule, the changelog,
  the manifest edits and both commands. The subcommands go in `crates/cli` and `docs/commands.md`.
- git through the CLI, sharing the runner in `crates/backlog/src/cmd/git.rs`. No gix or libgit2.
- Messages are parsed by [`git-conventional`](https://github.com/crate-ci/git-conventional) 1.1
  (MIT or Apache-2.0), which git-cliff's and release-plz's libraries also use. It adds itself and
  `unicase`; `winnow` 1.x is already in `Cargo.lock` through `toml`.
- Compared on 2026-12-30 with cog's own parser on 7,775 commits of our repos, it disagrees on two.
  ops `e50c8322` is breaking only for cog. forge `baba713` (`wave12: …`) parses only with
  `git-conventional`, and the allowed types refuse it.
- The changelog format and the default types are ported from cocogitto (MIT), so its copyright and
  licence text go in a `THIRD_PARTY` file.

## The scaffold

- `ops init --rust --release` writes `[bump]` in `.ops.toml` instead of `cog.toml`, plus what it
  writes today. It never deletes a `cog.toml`: it says that deleting it is what switches the repo.
- `ops init --rust --service --no-container`: the systemd unit, `packaging/deb/package.yml`, the env
  file and the CI deb job, with no Dockerfile, `docker.yml` or `publish-ghcr.yml`. It also leaves
  `./publish-ghcr` out of `publish-jobs` in `dist-workspace.toml`; with it there, the generated
  `release.yml` calls a workflow that does not exist. Today `--service` always writes them all.
- `--apt-repository <owner>/<name>`: the `publish-deb-dist.yml` wrapper passes `apt-repository` and
  `owner`. forge has both inputs; they default to rsvalerio's pool.
- `ops init --rust --commits`: the wrapper around forge's `commits.yml`, `.githooks/commit-msg`,
  `.githooks/pre-commit` (gitleaks), `.githooks/pre-push`, and the `hooks`, `commits` and
  `secrets` commands.
  - `hooks` points `core.hooksPath` at `.githooks`, and git then stops reading its own hooks
    directory, where `ops run-before-commit install` and `ops run-before-push install` write. So
    each of the three ends by running the hook of the same name there, when there is one; for
    `pre-push` that is all it does. `hooks` refuses when that directory has any other active hook.
  - That directory is `hooks` under `git rev-parse --git-common-dir`, for the forwarding and the
    refusal alike. In a linked worktree `.git` is a file, so `.git/hooks` finds nothing, and
    `--git-path hooks` would answer `.githooks` once `core.hooksPath` is set.
  - The wrapper triggers on `pull_request` with `types: [opened, synchronize, reopened, edited]`.
    `edited` is not a default, and without it a title changed after the check is never checked.
- A virtual workspace works: the release and service code reads only the root `[package]` today. It
  must find the binary's member and put `[package.metadata.dist] dist = true` there.
- `--check` and `ops release-check` follow the file that picks the engine (see forge, below). With
  a `cog.toml`, they keep today's checks of it until step 7, whether or not there is a `[bump]`, so
  neither a newer ops pin nor lint types fail `ops qa`. Without one, they check `[bump]` and flag a
  `cargo set-version` in `pre_hooks`. From step 7 a `cog.toml` is flagged as a leftover. Neither
  command asks for container files in a repo scaffolded without them.
- The generated files stay the repo's to edit. Two edits a service may need:
  - the unit starts the binary with no arguments, so a binary with a subcommand adds it to
    `ExecStart=`. It must answer `/healthz`, which the CI deb job polls;
  - with private git dependencies, forge's `private-git-deps` action goes in
    `.github/dist-build-setup.yml` and in the CI deb job, which both run cargo. dist's `plan` job
    does not run that setup file; check whether it needs the credentials too.
- Releases by hand while a repo is young need no new flag: `bump.yml` on `workflow_dispatch` only,
  and `dry-run` on the `publish-deb-dist.yml` wrapper to build the `.deb`s without publishing them.

## forge

- **`commits.yml`**, new and reusable: the secret scan, `ops lint-commits` on the range, and the
  pull request's title. Inputs `secrets` and `title` turn parts off. A repo opts in by calling it.
  It checks out the full history and takes the range from the event:
  - on a pull request, `<base.sha>..<head.sha>`, whatever branch it targets. The default checkout
    is a shallow merge commit, which has neither end;
  - on a push, `<before>..<after>`, because `origin/main..HEAD` is empty on main;
  - on a push that creates a branch, `before` is all zeros, so it checks the commits that are not on
    the default branch, `origin/<default>..<after>`. A branch made at the tip of main has none, and
    passes. Only the push that creates the default branch itself checks the whole history;
  - on a push that deletes a branch, `after` is all zeros and there is nothing to check, so the job
    is skipped.
- **`bump.yml`** runs cog while the repo has a `cog.toml`, and `ops bump --skip-ci --github-output`
  when it has none and `.ops.toml` has `[bump]`. With neither, it fails, as today. So a repo on cog
  can add `[bump.types]` for `ops lint-commits` without switching how it releases, and deleting
  `cog.toml` is the switch. The choice comes before the tools are installed, since the ops path needs neither
  cocogitto nor cargo-edit, and before the step that requires a `cog.toml`. Signing the commit,
  creating the tag and dispatching `release.yml` stay as they are.
- forge's ops pin (0.103.0 today) moves to a release that has `ops bump`, and so does the pin of any
  caller with `tool-pins: repo`.

## Order of work

Each ops step ends with `ops verify` and `ops qa` green, and a release.

1. `ops-bump` with `ops lint-commits`. Done in #245.
2. forge `commits.yml` and `ops init --rust --commits`. A repo that switches first raises its ops
   pin to the release from step 1.
3. `ops bump --dry-run`, then the full `ops bump`. Done.
4. forge's `bump.yml` picks the engine, and its ops pin moves. forge-testbed releases through it.
5. `ops init`: `[bump]`, `--no-container`, `--apt-repository`, virtual workspaces.
6. ops, valypost, valycheck and dbsec migrate: `[bump]` in, `cog.toml` and the cocogitto pin out.
   dbsec's changelog moves from cog's `default` template to this format, its gate from `cog check`
   to `ops lint-commits --from-latest-tag`, and its other two hooks to `pre_hooks`.
7. forge deletes `actions/cog-bump` and its cocogitto pin, and ops its `cog.toml` checks.
   `docs/releasing.md`, `docs/foundation.md` and forge's docs stop naming cog.

## Tests

- **Version, refusals and hooks:** throwaway repos through `git_fixture`
  (`crates/core/src/test_utils.rs`), one per rule above, with hand-written expectations. A refusal
  or a failure at any later step, each write included, leaves every file, HEAD and the tags as they
  were. forge's `cog-bump.test.sh` cases are ported.
- **Changelog:** sections of ops's own `CHANGELOG.md` rendered again from their commits and compared
  byte for byte. A release where the two parsers disagree is a named exception.
- **Linting:** `doc` allowed through `[bump.types]`, a merge in progress, and an ordinary commit
  titled `Merge …`. forge's test-self covers every event range above, a new branch at the
  tip of main and a deleted branch included.
- **Scaffolded hooks:** forwarding and refusal, from the main checkout and from a linked worktree.
- **Engine choice:** `cog.toml` alone, `[bump]` alone, both, and neither.
- **Setting the version:** the replay of past bump commits, plus every requirement form above.
- **A developer's machine:** the commit and tag are the same with git hooks installed and
  `commit.gpgsign` and `tag.gpgSign` set.

## Risks

- **A changelog that drifts from the existing files.** The re-rendered sections are the test, and
  forge-testbed releases first.
- **Squash merges.** The pull request's title becomes the subject, so a `!` only on a commit is
  lost, as with cog. `commits.yml` checks that the title parses, not that it carries the `!`.
- **A manifest shape no repo has yet.** Anything the rules above do not cover is refused before the
  first write.

## Decided

- 2026-12-26 and 27: no post-bump hooks; a pre-release tag above the latest stable one is refused;
  `--version` is in scope from the start; ops sets the version itself.
- 2026-12-30:
  - the config is `[bump]` in `.ops.toml`, not `cog.toml`;
  - `git-conventional` is the parser, not cog's;
  - commit linting is in scope, opt-in through forge, so dbsec can drop cog too;
  - a service can ship as a `.deb` without a container.
- 2026-12-31: a breaking change on 0.x is minor, which replaces the earlier plan's rule.
