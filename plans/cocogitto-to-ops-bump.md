# Plan: `ops bump`, the parts of cocogitto forge uses

> **Status: draft, 2026-12-10, revised 2026-12-27** against cocogitto 7.0.0's source and
> binary. Not approved. Nothing here is built.

## Context

Every repo on forge's shared bump (ops, forge-testbed, valycheck, valypost, dbsec, …)
versions itself with [cocogitto](https://github.com/cocogitto/cocogitto) (MIT). oxydraw uses
cog too, but through its own workflow, which pushes from `post_bump_hooks`. forge's
`bump.yml` installs `cog` (forge `mise.toml`: `cocogitto = "7.0.0"`) and runs it through
`actions/cog-bump/cog-bump.sh`. `ops init --rust --release` scaffolds `cog.toml`, and
`ops release-check` / `ops init --rust --release --check` hold it to the template.

We use a narrow slice of cog, and the glue around it has grown to work around it:

| Workaround | Where | Why it exists |
|---|---|---|
| Text-matching `No conventional commits .* required a bump` in the dry run's output | `cog-bump.sh` | cog gives no structured "nothing to release" signal; its exit status changed between releases. A failing pre-bump hook used to look like a quiet day (forge TASK-0058) |
| Rewriting every `*.md` the bump touched to end in one newline, then amending the commit and re-tagging | `cog-bump.sh` | cog writes a new `CHANGELOG.md` with no final newline, which fails `end-of-file-fixer` on every later PR (forge TASK-0060) |
| `RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER=""` around the whole run | `cog-bump.sh` | The pre-bump hook's `cargo set-version` probes rustc through a wrapper the runner lacks (forge TASK-0059) |
| Rejecting `git push` post-bump hooks | `bump.yml` step, ops `check_push_hooks` | Forge replays cog's local commit through GraphQL `createCommitOnBranch` so it lands Verified, and a push hook races it |
| `cocogitto` in `install-tools`, the forge `mise.toml` pin and test-self's tool list | forge | One more binary on every bump runner and every test-self run |

ops already parses `cog.toml`, knows its hooks, and forge can already install it. A
native `ops bump` removes the binary, the output scraping and the newline repair, and gives
forge one structured result to branch on.

## What we use from cocogitto (the whole scope)

From forge's workflows and actions, ops's scaffold and check, and the docs (`ops
docs/releasing.md`, forge `docs/consuming.md`):

| Piece | Used as |
|---|---|
| `cog bump --auto` | The one command: next version from conventional commits since the latest tag |
| `cog bump --auto --dry-run` | Print the next version, or nothing to release, with no side effects |
| `cog bump --version <x.y.z>` | Only by hand, in `docs/releasing.md`: leaving 0.x, and the emergency release |
| `--skip-ci` | Append `skip_ci` to the bump commit message |
| `-vvv` | Log detail on CI |
| `cog get-version` | Only in docs, for a manual tag push (`ops docs/releasing.md`) |
| `cog.toml` keys | `tag_prefix`, `from_latest_tag`, `ignore_merge_commits`, `skip_untracked`, `branch_whitelist`, `skip_ci`, `pre_bump_hooks` (`{{version}}`), `post_bump_hooks` (must be empty) |
| `[changelog]` | `path`, `template = "remote"`, `remote`, `owner`, `repository`, `authors` (`signature` → `username`) |
| `[commit_types]` | `changelog_title`, `omit_from_changelog` (ops renames every title with an emoji) |

**Not used, and out of scope:** `cog commit`, `cog verify`, `cog edit`, `cog log`,
`cog init`, git hooks, monorepo packages and tags, bump profiles (`-H`), pre-releases
(`--pre`, `pre`), `--major`/`--minor`/`--patch`, custom changelog templates, the
`default` and `full_hash` templates, `bump_minor`/`bump_patch`/`order` on commit types,
`disable_changelog`, `disable_bump_commit`, `ignore_fixup_commits`, `scopes`. A `cog.toml`
that sets one of these keys, or whose `[changelog]` does not set `template = "remote"`, is a
config error (exit 2), never silently ignored. So is a key in neither list: the config
types deny unknown fields. `from_latest_tag` is accepted with either value, or absent
(dbsec omits it), and changes nothing: the range always starts at the latest tag.

**The exception is dbsec.** It has no `[changelog]` section, so its changelog comes from
cog's `default` template; it gets a `remote` section before it switches (phase 4). Its
release gate also runs `cog check --from-latest-tag` (`scripts/cog-check.sh`), which stays
on cog.

## What "compatible" means

The test of this plan: on the same repository, `ops bump` produces **byte for byte** what
`cog` 7.0.0 produces today, apart from the deliberate differences below, so a repo on
forge's bump switches with no history rewrite, no changelog churn and, dbsec aside, no
cog.toml edit:

1. **The version.** Same next version, or the same "nothing to release".
2. **The changelog.** The same new section, inserted in the same place, with the
   existing file untouched below it.
3. **The commit.** Message `chore(version): <tag>`, plus ` <skip_ci>` with `--skip-ci`
   (observed: `chore(version): v0.3.0 [skip ci]` in valycheck).
4. **The tag.** A **lightweight** tag `<tag_prefix><version>` on that commit, which is what
   cog creates without `--annotated` and what every consumer has.

### Deliberate differences

| cog 7.0.0 | `ops bump` | Why |
|---|---|---|
| A new changelog has no final newline | It ends in exactly one | `end-of-file-fixer` (forge TASK-0060) |
| Exits 1 when no commit since the tag parses | Nothing to release, exit 0 | Not a failure, and forge goes red on it today |
| With `skip_untracked`, commits everything dirty, tracked edits included | Refuses modified tracked files; commits only what the changelog and hooks changed, never files that were already untracked | A bump must not sweep in unrelated work |
| Stashes a failed bump as `cog_bump_v0.0.0` | Restores the tree | Safe only because tracked files were clean at the start |
| An unprefixed tag counts as a version, then fails the bump (`revspec 'v0.9.0' not found`, exit 1) | Ignored | A stray tag must not block releases |
| With HEAD on the latest tag, re-reads the history before it and releases again (`v0.3.0` → `v0.3.1` from the tagged `fix` itself) | Nothing to release | Re-running Bump on a bump commit must not cut an empty release |
| A pre-release tag above the latest stable one becomes the base, and the changelog gains a section for the pre-release too | Refused, exit 2 | Pre-releases are out of scope, and half-supporting them writes a changelog nobody asked for |
| Exits 1 on every refusal: a branch not whitelisted, a dirty tree, a bad config, a `--version` below the latest tag or with a `v` prefix | Exit 2 for all of them | Exit 1 is kept for a failing hook |
| `--version` accepts a pre-release version | Refused, exit 2 | Pre-releases are out of scope |
| `--version` with the current version exits 0 and does nothing | Refused, exit 2 | Asking for a release and getting none is an error |
| `--version` with HEAD on the latest tag lists the already released commits again | Refused, exit 2 | There is nothing to put in the release |
| Writes a changelog, and cargo-edit a manifest, through a symlink or outside the repository | Refused, exit 2 | AGENTS.md: ops must not follow symlinks out of the workspace. Refusing every symlink keeps the rule simple |
| Runs post-bump hooks, and supports the keys and templates listed above as out of scope | Refused, exit 2 | Out of scope, and never silently ignored |
| Finds a compound requirement or a missing cargo-edit only when the hook runs, after writing the changelog | Refused before the first write, exit 2 | Nothing to undo |
| Commits and tags through libgit2: no git hooks, no signing | `git` with hooks and signing turned off | Same result on a developer machine with git hooks, `commit.gpgsign` or `tag.gpgSign` set |

The rules in this plan were read from cog's source, and the ones that matter were run
against the real binary. **Phase 0 confirms them** as fixtures, and the fixtures are the spec.

## Design

### Command

```
ops bump [--version <x.y.z>] [--dry-run] [--skip-ci] [--json] [--github-output] [--dir <path>]
```

- Reads `cog.toml` from `--dir` (default: the current directory). The file keeps its
  name and keys, so no consumer but dbsec changes anything to switch. Moving the config into
  `.ops.toml` is open question 1, not part of this plan.
- `--version <x.y.z>` releases that version instead of computing one: how a repo leaves 0.x,
  and the emergency release. It must be a plain `x.y.z` (no prefix, pre-release or build
  part) above the latest tag, with at least one commit since; anything else is exit 2. As in
  cog, the commits need not call for a bump: a range of only `chore` is released, and one
  where nothing parses gets a heading with no entries.
- `--dry-run` computes and prints, and runs no hooks. It checks the config and the
  preconditions like a real bump (cog's dry run also fails on a branch that is not
  whitelisted), so a dry run never passes on a repo the real bump would refuse.
- `--json` prints one object:
  `{"outcome": "released" | "nothing", "tag", "version", "previous", "base", "commit", "bump": "major" | "minor" | "patch", "commits": n, "skipped": n, "changelog": path}`.
  - `tag` is `<tag_prefix><version>`, and `version` has no prefix.
  - `previous` is the latest tag, or null with none.
  - `base` is the HEAD hash before the bump, which is what `cog-bump.sh` outputs as
    `base` and what forge replays the commit onto.
  - `commit` is the bump commit's hash, and null in a dry run.
  - `bump` is null with `--version`.
  - `commits` counts the commits that parsed, `skipped` the ones that did not or whose
    type is not configured.
  - With `"outcome": "nothing"` the object has only `outcome`, `previous`, `base`,
    `commits` and `skipped`.
- `--github-output` appends `bumped`, `tag`, `version` and `base` to `$GITHUB_OUTPUT`:
  the four outputs `actions/cog-bump` sets today, so forge's `bump.yml` steps after it
  do not change. With nothing to release it writes only `bumped=false`.
- Exit codes: `0` for both released and nothing to release (`outcome` says which), `1`
  when a hook fails, `2` for bad config or a failed precondition (branch not
  whitelisted, dirty tree, a pre-release tag above the latest stable one, a tag that
  already exists, a refused `--version`, a write outside the repository, a missing
  cargo-edit), `3` for git failures. A failure never reads as a quiet day.

### Algorithm

1. **Config and preconditions**, all exit 2, and all checked before the first write, in a
   dry run too.
   - An unsupported or unknown key, or any post-bump hook, is a config error.
   - The current branch must match a `branch_whitelist` glob, when any is set. A detached
     HEAD is the branch `HEAD`, as in cog, so it fails any whitelist.
   - Modified tracked files are always refused; untracked files are refused unless
     `skip_untracked` is set.
   - Every file ops itself writes (the changelog, and the manifests and `Cargo.lock` of the
     native set-version) must be inside the repository. An absolute path, a `..`, or a
     symlink at any component below the repository root, wherever it points, is refused, as
     AGENTS.md requires. The check only reads: it walks the components that exist and creates
     nothing. `ensure_inside` and `ensure_real_dir` in
     `extensions-rust/foundation` are the model but cannot be used as they are: the first
     accepts any missing path, and the second creates missing directories. Hooks are the
     repo's own commands and are not checked.
   - With any set-version hook, the members' requirements on each other are read here, and
     a compound one is refused, whether ops makes the edit or cargo-edit does.
   - A set-version hook that ops cannot do natively needs `cargo-set-version` on PATH.
2. **Latest tag.** Take `<tag_prefix><semver>` tags reachable from HEAD and pick the highest
   stable one by semver, not by date. With none, start from 0.0.0, so a first `feat` gives
   0.1.0 and a first `fix` 0.0.1. A pre-release tag above it is refused (exit 2). cog takes
   it as the base instead: `v0.3.0`, `v0.5.0-rc.1` and a `fix` give `v0.5.0`, with the
   compare link `v0.5.0-rc.1..v0.5.0` and a second changelog section for `v0.5.0-rc.1`.
3. **Commits.** Walk all of `<latest>..HEAD`, not first-parent, newest first. With no tag
   the range includes the root commit. An empty range (HEAD is the tagged commit) is
   nothing to release, or a refusal (exit 2) with `--version`.
   `ignore_merge_commits` means two different filters:
   - the version skips commits with more than one parent;
   - the changelog skips messages starting with `Merge`, so a merge commit titled
     `feat: …` is listed but does not count towards the version.
4. **Parse.** Conventional Commits with cog's own grammar: `type(scope)!: summary`, body, and
   footers including `BREAKING CHANGE:`. Commits that do not parse, or whose type is
   not configured, are skipped and counted.
5. **Bump.** A breaking change bumps major, `feat` minor and `fix` patch, and the
   highest wins. **On 0.x the breaking mark is ignored** and the type decides: `feat!` is
   minor, `fix!` patch, and `chore!` releases nothing. `--version` replaces this step.
   If the new tag already exists anywhere in the repository, reachable from HEAD or not, the
   bump is refused here (exit 2).
6. **Dry run** stops here.
7. **Changelog.** Render the section and insert it after the first `- - -`. Create the file
   with cog's header and footer when missing. This comes **before** the hooks, as in
   cog: forge-testbed has a hook that edits `CHANGELOG.md`.
8. **Pre-bump hooks**, in order, through `sh -c` in `--dir`, with `{{version}}`,
   `{{latest}}`, `{{version_tag}}` and `{{latest_tag}}` substituted. That covers every
   hook any consumer has; any other `{{…}}` syntax is a config error. `RUSTC_WRAPPER` and
   `RUSTC_WORKSPACE_WRAPPER` are set empty for the hooks, the env `cog-bump.sh` sets
   today. A failing hook restores the tree, changelog included, and exits 1. The restore
   covers tracked files and files the bump created. A file that was already untracked
   (allowed by `skip_untracked`) and that a hook edits is not restored, and is never
   committed either.

   The hook `cargo set-version {{version}}` is not run: ops makes the same edit itself, in
   the hook's place in the order (see "Native set-version").
9. **Commit and tag** with `git`, as libgit2 does it in cog: no git hooks and no signing.
   - Both commands run with `-c core.hooksPath=<an empty directory>`. `--no-verify` is not
     enough: `prepare-commit-msg` and `post-commit` still run with it, and the first can
     rewrite the message and lose `[skip ci]`.
   - `git commit --no-gpg-sign`, and `git tag --no-sign`, so `tag.gpgSign` cannot turn the
     lightweight tag into a signed annotated one.
   - When the commit fails, the tree is restored as in step 8. When the tag fails, the
     branch also moves back to `base`. Both exit 3 and leave the repository as it was, so a
     retry does not bump twice.

Post-bump hooks never run: step 1 refuses a config that has any. No repo on forge's bump
has one; oxydraw does, and stays on cog.

### Changelog renderer

This is the part with the most risk of drift, so it is ported from cog's templates and
checked against fixtures.

- **Heading:** `## [<tag>](https://<remote>/<owner>/<repository>/compare/<from>..<tag>) - <YYYY-MM-DD>`.
  `<from>` is the full hash of the oldest commit in the range, not the previous tag.
- **Date:** the UTC committer date of the **newest commit in the range**, not the day the
  bump runs. This is what makes past releases replayable.
- **Sections:** grouped by title (`changelog_title`, or cog's default for the type), so
  `doc` and `docs` share one in ops. Sorted by cog's built-in order: feat, fix, perf,
  revert, docs, test, build, ci, refactor, chore, style. A custom type has order 0 and
  comes first. Two custom types tie, and cog 7.0.0 prints them in the order `cog.toml`
  declares them under `[commit_types]`, so ops does the same; the config loader must keep
  the table's order. Types with `omit_from_changelog` are left out, except breaking commits.
- **A section two types share** takes the order of the type of its **newest** commit. In
  ops, `doc` is a custom type (order 0) and `docs` a built-in one, so the same
  `📚 Documentation` section comes before Features when its newest commit is a `doc`, and
  after Revert when it is a `docs`. Declaration order does not change this.
- **Lines:** scoped commits first, sorted by scope, then unscoped ones:
  `- (**<scope>**) <summary> - ([<short>](https://<remote>/<owner>/<repository>/commit/<full>)) - <author>`.
  The author is `[@username](https://github.com/<username>)` when the commit author's name
  matches an `authors` entry, and the bare name otherwise. Each `Co-authored-by`
  footer adds `, <name>`, mapped the same way. Breaking commits start with
  `![BREAKING](https://img.shields.io/badge/BREAKING-red) `.
- **Insertion:** after the first `- - -`: a newline, the section, then `\n- - -\n`.

### Native set-version

Every repo on forge's bump has the hook `cargo set-version {{version}}`, and it is the only
thing the bump needs cargo-edit for. ops recognises the hook, so no `cog.toml` changes and
`engine: cog` still works with the same file. It recognises `cargo set-version {{version}}`,
with or without `--workspace`, and behind the prefixes `ops release-check` accepts for a rustc
wrapper: an optional `env`, then `RUSTC_WRAPPER` or `RUSTC_WORKSPACE_WRAPPER` set empty (`=`,
`=""` or `=''`).

- **Members** come from `cargo metadata --no-deps`, which gives names and manifest paths
  and does not probe rustc. Not from the `metadata` data provider: it runs the full
  `cargo metadata --locked`, which fails on a missing rustc wrapper (forge TASK-0059), and
  it can answer from the SQLite cache. Its `workspace_root` must be `--dir`; a checkout
  nested in an outer workspace is refused, as is a member outside the repository (step 1).
- **Edits**, with `toml_edit` and `ops_core::config::atomic_write`, so formatting and
  comments survive:
  - `version` in the root `[workspace.package]`, and in each member's `[package]` that
    does not inherit it;
  - `version` on every path dependency that names a member **and already has a
    `version`**, in the root `[workspace.dependencies]` and in the members' dependency
    tables. A path-only entry, like all of ops's own, stays path-only;
  - the requirement keeps its operator and precision, as cargo-edit does. Going to 0.105.0,
    `0.104` becomes `0.105`, `^0.104` `^0.105`, `=0.104.1` `=0.105.0` and `0.104.*`
    `0.105.*`; `0` and `*` stay. A compound range (`>=0.104, <0.106`) is refused (exit 2):
    cargo-edit fails on it too;
  - the `version` of each member's entry (the ones with no `source`) in the root
    `Cargo.lock`, when there is one.
- **Other shapes:** any other form of the hook, or members that do not all share one
  version, runs the real command. Step 1 checks that cargo-edit is installed first, so this
  never fails after the changelog is written, and the error says to add `cargo-edit` to
  `install-tools`. No repo on forge's bump is like that.
- Separate workspaces, such as dbsec's `fuzz/`, are not touched, as with cargo-edit.

Checked on 2026-12-27: a prototype of these edits replayed all 234 past bump commits of ops
(143), dbsec (70), valycheck (12), valypost (6) and forge-testbed (3), and every
`Cargo.toml` and root `Cargo.lock` matched byte for byte. No repo in that history has a
partial or operator requirement, so those rules come from running cargo-edit on a throwaway
workspace, and are fixtures.

### Where it lives

- A new crate `extensions/bump` (`ops-bump`): config (`cog.toml` via the `toml` crate
  ops already depends on), conventional parsing, version math, the renderer, and the git
  plumbing.
- git through the CLI, with the runner in `crates/backlog/src/cmd/git.rs` (`run`) moved
  somewhere both can use. No gix or libgit2: ops does not link either today.
- The CLI subcommand in `crates/cli` (`bump_cmd.rs`), plus a row in `docs/commands.md`.
- The version math and the renderer are pure functions; their unit tests need no git.
  Tests that do use `git_fixture` from `crates/core/src/test_utils.rs`.

### Reused code

| Source | Licence | Use |
|---|---|---|
| cocogitto `conventional/changelog/` (`mod.rs`, `filters.rs`, `template/remote.tera`, `template/macro/macros.tera`) | MIT | Port: header, footer, insertion, grouping, line format |
| cocogitto `settings/mod.rs` (`default_commit_config`), `conventional/bump.rs` | MIT | Port: default titles, section order, bump rule |
| cocogitto `tests/cog_tests/bump.rs` | MIT | Adapt as phase 0 cases |
| `conventional_commit_parser` 0.9.4 | MIT | Depend on it, or vendor it (about 750 lines, last released in 2022): it is cog's own parser |
| `semver`, `globset` | MIT/Apache-2.0, MIT/Unlicense | Depend; both are already in `Cargo.lock` |

ops is Apache-2.0, so ported or vendored MIT code keeps its copyright and licence text in a
`THIRD_PARTY` file. Not used: the `cocogitto` crate (libgit2, global settings, `exit(1)`)
and `git-cliff-core` (a different changelog engine).

## Phases

Each phase ends with `ops verify` and `ops qa` green, and the `code-review-rust` skill
read before editing, as AGENTS.md requires.

### Phase 0: characterize cog 7.0.0 (fixtures before code)

- A fixture builder (`extensions/bump/tests/fixtures/`) of throwaway repos covering:
  - no tag;
  - only non-conventional commits;
  - `feat`, `fix`, and `fix!`, `feat!` and a `BREAKING CHANGE` footer, on 0.x and on
    1.x;
  - merge commits with `ignore_merge_commits` on and off, one of them titled `feat: …`;
  - HEAD on the latest tag, with no commit since;
  - a detached HEAD with a `branch_whitelist`;
  - a squash-merge subject;
  - tags out of date order, a higher pre-release tag (version, compare link and the
    extra section), an unprefixed tag, a tag on an unmerged branch;
  - an unmapped author, a `Co-authored-by` footer, a commit dated before today;
  - a type with no `changelog_title`, and `omit_from_changelog` with a breaking commit;
  - two custom types, declared in both orders;
  - `doc` and `docs` sharing a title, with the newest commit of each type in turn;
  - a dirty tree (a tracked edit, and an untracked file with and without
    `skip_untracked`), a non-whitelisted branch, a failing hook;
  - a missing and an existing `CHANGELOG.md`;
  - `--version`: above, equal to and below the latest tag, with a `v` prefix, a
    pre-release, over a range of only `chore`, over one where nothing parses, and with HEAD on the tag;
  - `cargo set-version` over every requirement form listed in "Native set-version".
- For each, run `cog bump --auto`, or `cog bump --version <its version>` for the `--version`
  fixtures (and `--dry-run`, `--skip-ci`), and record the version, stdout, exit status,
  every file the commit changed (manifests and `Cargo.lock` included) or, on a refusal, that
  none did, commit message, tag type and message, and the changelog bytes.
- Commit the recordings as golden files. A script regenerates them from a pinned
  `cog`, so upgrading cog before the switch is one diff to review.
- A fixture that hits a row of "Deliberate differences" also gets a hand-written `ops`
  expectation naming that row. The later phases compare with it where it exists, and with
  cog's recording everywhere else.
- **Done when:** every rule in this plan has a fixture, and the plan is corrected wherever
  one disagrees.

### Phase 1: version computation and `--dry-run`

- Config loading, tag discovery, the commit walk, parsing and the bump rule; `--json`.
- **Done when:** the dry-run outcome and version match every phase 0 fixture's expectation:
  the `ops` one where there is one, cog's otherwise.

### Phase 2: changelog renderer

- Replay recent releases of ops, valycheck and valypost: in a clone, `git checkout -B main
  <tag>^` (a detached HEAD fails the `main` whitelist), delete the tag and later ones,
  bump, and compare `CHANGELOG.md` with the tagged one. cog 7.0.0 already reproduces ops
  v0.102.1 this way.
- **Done when:** the fixtures' expectations (as in phase 1) and the replays match byte for
  byte.

### Phase 3: the real bump

- Preconditions, hooks with restore-on-failure, the native set-version, changelog write,
  commit, lightweight tag, `--skip-ci`, `--github-output`, the exit codes.
- **Done when:**
  - every fixture's commit tree, message and tag match cog's, apart from the deliberate
    differences, which have their own tests;
  - forge's `cog-bump.test.sh` cases are ported to `ops bump` and pass. The script cannot
    be pointed at it as is: it hardwires `cog-bump.sh`, needs `cog` on PATH and asserts
    cog-bump's own `::error::` text;
  - a commit and tag made with `pre-commit`, `commit-msg`, `prepare-commit-msg` and
    `post-commit` hooks installed, and `commit.gpgsign` and `tag.gpgSign` set, are the same
    as without;
  - a failed commit and a failed tag each leave HEAD, the tree and the tags as they were;
  - a changelog path that is absolute, has `..`, or has a symlink at any component (dangling,
    or pointing inside the repository, included; the file itself existing or not), a
    symlinked member and an outer workspace are each refused with no file or directory
    created, in a dry run too;
  - every wrapper-prefixed hook that `ops release-check` accepts works without cargo-edit,
    and an unrecognised one is refused before any write;
  - the native set-version reproduces the `Cargo.toml` and root `Cargo.lock` changes of
    past bumps in ops, dbsec, valycheck, valypost and forge-testbed byte for byte, and
    works with cargo-edit absent and `RUSTC_WRAPPER` naming a missing program;
  - `ops bump` on a clone of ops itself reproduces the v0.102.1 bump commit's diff.

### Phase 4: forge switches

Done in forge, not ops; listed here so the ops side lands what forge needs.

- `actions/cog-bump` keeps its outputs and gains the engine: with `ops` it runs
  `ops bump --skip-ci --github-output`; with `cog` it runs `cog-bump.sh` unchanged, so the
  fallback keeps the scrape, the newline repair and the env export (forge TASK-0058 to
  0060) until phase 6.
- `bump.yml`: the `install-tools` default becomes `ops` (it is `cargo-edit,cocogitto`
  today). An `engine: cog | ops` input defaults to `ops` so a consumer can fall back, until
  phase 6; with `cog`, the default tools stay `cargo-edit,cocogitto`. The Rust toolchain
  is still installed: the native set-version and dbsec's hooks call cargo. A repo whose
  set-version hook ops does not recognise passes `install-tools: cargo-edit,ops`.
- cargo-edit stays in the repos' and forge's `mise.toml`: `ops deps` uses its
  `cargo upgrade`.
- The ops pin in forge's `mise.toml` (0.90.1) moves to a release with `ops bump`. So does
  the pin of any caller with `tool-pins: repo`, forge-testbed (0.77.0) first.
- dbsec adds a `[changelog]` section with `template = "remote"`, `remote`, `owner`,
  `repository` and `authors` to its `cog.toml` before it takes the forge release that
  defaults to ops. cog reads the same section, so this can land any time. Until then it
  passes `engine: cog`.
- oxydraw does not call forge's bump, so nothing changes for it.
- forge `mise.toml` keeps the cocogitto pin while `engine: cog` exists.
- **Done when:** forge-testbed bumps through ops on `main`, then one real consumer
  (valypost, the smallest) releases through it end to end.

### Phase 5: the foundation follows

- The `ops init --rust --release` template comments stop saying cocogitto; the
  `cog.toml` keys and the check stay as they are.
- `ops release-check` keeps its rules, and the push-hook rule becomes "no post-bump
  hooks". It shares the hook recogniser with `ops bump`, so the two cannot disagree on
  which forms are native.
- `docs/releasing.md`, `docs/foundation.md`, `docs/verified-bump/README.md` and forge's
  `docs/consuming.md` and `versioning.md` say `ops bump`. `cog get-version` in the docs
  becomes a `git describe` line; `ops bump --dry-run` prints the next version, not the
  current one.
- `docs/releasing.md` says a breaking change on 0.x lands as a patch. Correct it: `feat!`
  is a minor.
- In `docs/releasing.md`, leaving 0.x becomes `ops bump --version 1.0.0`, and the manual
  release uses `ops bump` or `ops bump --version <x.y.z>`, with no `cargo install`. `ops bump`
  never signs, so the steps say how to sign by hand before pushing: amend the commit with
  `-S`, then move the tag to it.
- CONTRIBUTING and the release docs say a developer no longer needs cog installed.

### Phase 6: retire cog

- Once every caller of forge's bump has run through ops at least once, remove the `engine` input,
  `cog-bump.sh` and its test, and the cocogitto pin in forge's `mise.toml` and test-self's
  tool list. test-self's `setup-tools` fixture compares cocogitto pins, so it moves to
  another tool first.
- The fixtures stay as regression tests, and the regeneration script is deleted.
- dbsec keeps its own cocogitto pin for as long as its gate runs `cog check`.

## Risks

| Risk | Mitigation |
|---|---|
| A changelog that differs from cog's by a byte, producing churn or a broken compare link in every repo's next release | Phase 0 goldens, plus phase 2's replays of real releases; forge-testbed first |
| An unstated cog rule (commit walk, 0.x breaking, separator) guessed wrong | Every such rule is a phase 0 fixture before any code relies on it |
| Section order depends on declaration order and on which type's commit is newest, which no cog doc states | Both are phase 0 fixtures; observed on 7.0.0 on 2026-12-27 |
| The developer's git config (hooks, signing) changes the commit or the tag | An empty `core.hooksPath`, `--no-gpg-sign` and `--no-sign`, with a test |
| A changelog path, symlink or outer workspace steers a write out of the repository | Every target is checked before the first write, with tests |
| Squash merges: a `!` only in the PR body never reaches the subject | Same as with cog today: the rule in `docs/releasing.md` stays; no new behaviour |
| The native set-version differs from cargo-edit on a manifest shape no repo has yet | It handles only the recognised hook forms on members that share one version; anything else runs the real command. Replays of past bumps and the requirement fixtures are the test |
| A failed hook leaves a half-written tree on the runner | Restore and exit 1, with a fixture; the runner is disposable either way |
| Owning a SemVer and Conventional Commits parser | The scope is the table above and nothing more; the parser is small and fully fixture-tested |

## Decided (2026-12-26, the last two 2026-12-27)

- **Post-bump hooks** are refused. oxydraw, the only repo with any (`git push`), stays on
  cog until it moves to forge's bump and drops them.
- **dbsec's changelog** moves to the `remote` template before dbsec switches. Its new
  entries will look different from the old ones. ops never supports `default`.
- **dbsec's `cog check` gate** stays on cog for now and does not hold up this plan.
- **A pre-release tag above the latest stable one** is refused (exit 2). ops does not copy
  cog, which bases the release on it and adds a changelog section for the pre-release. No
  consumer has such a tag today.
- **`ops bump --version <x.y.z>`** is in scope from the start, so that leaving 0.x and the
  emergency release do not need cog.

## Open questions

1. **Config home.** Keep `cog.toml` for good (no consumer change, but the name says
   cocogitto), or add `[bump]` to `.ops.toml` later, read `cog.toml` as a fallback for
   one release and migrate with `ops init --rust --release`? This plan assumes
   `cog.toml` until it is decided.
2. **Commit-message linting.** Is an ops check wanted as a follow-up? It would let dbsec
   drop cog. A PR-title check may be worth more, since squash merges make the title the
   subject that counts.
