# Releasing

This project uses automated release management with two tools:

- **`ops bump`** - Handles version bumps, changelog generation, and git tags based on conventional commits, configured by `[bump]` in [`.ops.toml`](../.ops.toml)
- **[cargo-dist](https://opensource.axo.dev/cargo-dist/)** - Builds binaries, creates GitHub releases, and publishes to package managers

## How It Works

```
┌────────────────────────────────────────────────────────────────────────────┐
│                              Release Workflow                              │
├────────────────────────────────────────────────────────────────────────────┤
│                                                                            │
│  1. Feature Branch + PR     2. CI (parallel checks)    3. Merge to Main    │
│  ────────────────────────   ──────────────────────────  ─────────────────  │
│                                                                            │
│  git checkout -b feat/x     Format ─┐                  PR merged to main   │
│  git commit (conventional)  Check  ─┤                       │              │
│  git push + open PR         Lint   ─┼─► all must pass       ▼              │
│       │                     Build  ─┤   to merge       4. Auto Bump        │
│       ▼                     Test   ─┤   ──────────────────────────────     │
│  Ruleset enforces:          Deps   ─┘   ops bump                           │
│  • required status checks                • CHANGELOG update                │
│  • review thread resolution              • Cargo.toml bump                 │
│  • signed commits                        • Git tag (v*.*.*)                │
│                                               │                            │
│                                               ▼                            │
│                                          5. Binary Release                 │
│                                          ─────────────────                 │
│                                          cargo-dist                        │
│                                          • GitHub release                  │
│                                          • macOS/Linux binaries            │
│                                          • Shell installer                 │
│                                          • Homebrew formula                │
│                                                                            │
└────────────────────────────────────────────────────────────────────────────┘
```

## Conventional Commits

This project uses [Conventional Commits](https://www.conventionalcommits.org/) to automatically determine version bumps and generate changelogs.

### Commit Format

```
<type>[optional scope]: <description>

[optional body]

[optional footer(s)]
```

### Commit Types

| Type | Description | Version Bump |
|------|-------------|--------------|
| `feat` | New feature | Minor (0.1.0 → 0.2.0) |
| `fix` | Bug fix | Patch (0.1.0 → 0.1.1) |
| `doc` | Documentation only | No bump (included in next changelog) |
| `docs` | Documentation only | No bump (included in next changelog) |
| `style` | Code style (formatting, etc.) | No bump (included in next changelog) |
| `refactor` | Code refactoring | No bump (included in next changelog) |
| `perf` | Performance improvement | No bump (included in next changelog) |
| `test` | Adding/updating tests | No bump (included in next changelog) |
| `build` | Build system changes | No bump (included in next changelog) |
| `ci` | CI configuration changes | No bump (included in next changelog) |
| `chore` | Maintenance tasks | No bump (included in next changelog) |

### Breaking Changes

For breaking changes, add `!` after the type or include `BREAKING CHANGE:` in the footer:

```bash
# Using ! suffix
feat!: remove deprecated config option

# Using footer
feat: change config format

BREAKING CHANGE: The config format has changed from YAML to TOML.
```

Breaking changes normally trigger a **major** version bump (e.g. 1.x.x → 2.0.0).

**0.y.z caveat:** On `0.x` a breaking commit of any type is a **minor** release, because Cargo takes 0.2.3 to 0.2.4 as compatible. `ops bump` never moves a 0.y.z project to 1.0.0 by itself: when you are ready to leave **0.x**, run `ops bump --version 1.0.0`. Say what breaks, and how to fix it, in the PR description and in a note on the changelog entry. v0.36.1, from before that rule, is a worked example.

#### Squash merges drop your commit subjects

Both merge styles are enabled on this repo, and `ops bump` reads them differently:

| Merged via | What `ops bump` parses | Does `!` on your commit count? |
|---|---|---|
| **Merge commit** | your individual commits — the merge commit itself is skipped | **Yes.** `feat!:` or a trailing `BREAKING CHANGE:` footer works exactly as above. |
| **Squash** | the squash commit, whose subject is the **PR title**; your commit subjects become `*` bullets in its body | **No.** A `!` that appears only on an individual commit is not in the subject `ops bump` reads. |

So the guidance above holds for merge commits, and is not enough on its own for squash.

**Rule: put `!` in both the individual commit type and the PR title.** It costs nothing and is correct under either merge style, and you rarely control which one gets used at merge time.

```text
commit:    fix(runner)!: reject composite plans with conflicting scheduling flags
PR title:  fix!: composite scheduling correctness and CI supply-chain hardening
```

**Worked example — PR #14 ([`81e514d`](https://github.com/rsvalerio/ops/commit/81e514d2c5b0d2baac1564c92259aae5887e705f)).** The breaking commit was correctly written `fix(runner)!:` with a `BREAKING CHANGE:` footer, but the PR title was a plain `fix:`. Squash-merging made that title the commit subject and demoted the `!` into a body bullet. The changelog badge still rendered, so the break was flagged — but the `!` was not where it needed to be for the subject to carry it.

## Creating a Release

Releases are fully automated. The `main` branch is protected by a GitHub ruleset that requires all status checks to pass and review threads to be resolved before merging.

### 1. Create a Feature Branch and PR

Use conventional commit messages on a feature branch:

```bash
git checkout -b feat/my-feature
git commit -m "feat: add new theme option"
git push -u origin feat/my-feature
gh pr create
```

### 2. CI Status Checks

The [CI workflow](../.github/workflows/ci.yml) runs on every PR. Its gates come from forge's [`rust-ci`](https://github.com/rsvalerio/forge/blob/v1/docs/consuming.md) reusable workflow, the same workflow every other Rust repo runs, and it runs exactly the two gates a contributor runs locally: `ops verify` (the pre-commit gate) and `ops qa` (the pre-push gate, as `.ops.toml` defines it). Every job installs its tools from this repo's `mise.toml` with `jdx/mise-action`, so CI runs the ops release that `mise install` gives you; this checkout's own behaviour is covered by the test suite `ops qa` runs. The `main-protection` ruleset requires **rust-ci / verify** and **rust-ci / qa**. A reusable workflow's checks are named `<caller job> / <called job>`, and renaming a required job blocks every merge until the ruleset is updated.

| Check | Command | Description |
|-------|---------|-------------|
| **rust-ci / verify** | `ops verify` | The pre-commit gate, check-only: fmt-check, whitespace and EOF checks, clippy, build, JSON/YAML checks, doc |
| **rust-ci / qa** | `ops qa` | The pre-push gate: deps, nextest, doctests, sec, the skip_precondition report (TEST-26), the `#[ignore]` tests, and the default-feature clippy sweep |
| **rust-ci / msrv** | `ops msrv --install` | Build on the declared `rust-version` |
| **Windows (ops-backlog)** | `cargo check`/`cargo test -p ops-backlog` | Compile and exercise the non-Unix allocation lock |
| **Miri** | `cargo +nightly miri test` | Miri over the workspace's pure-memory `unsafe` |
| **Workflow Guard** | `ops lint-actions` | Fail if any action is not SHA-pinned, or any workflow uses `secrets: inherit` outside a same-repo `$/` call |
| **Markdown** | `ops trailing-whitespace-check end-of-file-fixer-check` | Only when a PR changes nothing but Markdown, in place of every check above |

A PR that changes only Markdown, outside the fixtures in `crates/*/tests/`, skips the other checks: the **Changes** job decides, and a skipped check satisfies the ruleset. If **Markdown** fails, the `rust-ci` gates run and block the merge. Such a push to `main` starts neither CI nor Bump.

All third-party actions are pinned to full commit SHAs with a trailing `# vX.Y.Z` comment. The **Workflow Guard** check enforces this, and rejects `secrets: inherit` except on a same-repo `$/` call.

`release.yml` is plain `dist generate --mode=ci` output, configured the way `ops init --rust --release` scaffolds it ([foundation.md](foundation.md#releaseyml-is-plain-dist-output)): its action pins come from `[dist.github-action-commits]` in `dist-workspace.toml`, the publish jobs' permissions from `[dist.github-custom-job-permissions]`, and the toolchain and pipefail steps from `.github/dist-build-setup.yml` (`github-build-setup`). dist calls the publish wrappers with `secrets: inherit`, which it cannot narrow; each wrapper forwards to its callee only the secret it declares. `dist plan` fails when the file differs from dist's output, so never edit it by hand: change the config, then run `dist generate --mode=ci`. Dependabot skips the file; move a pin in `dist-workspace.toml` and regenerate.

### 3. Merge PR to Main

Once all checks pass and review threads are resolved, merge the PR into `main`.

### 4. Automatic Version Bump

The [Bump workflow](../.github/workflows/bump.yml) runs when the **CI** workflow completes successfully on `main` (`workflow_run`). It only runs for this upstream repo (`github.repository_owner == 'rsvalerio'`); forks do not auto-bump.

The job runs `ops bump --skip-ci`, which:
1. Analyzes conventional commits since the last tag
2. Determines the appropriate version bump (major/minor/patch)
3. Sets the version in `Cargo.toml` and `Cargo.lock`, and adds the release to `CHANGELOG.md`
4. Creates a version commit and git tag (e.g., `v0.2.0`) — **locally only**: `ops bump` never pushes

The workflow then publishes that commit itself. `.github/workflows/bump.yml` is a thin wrapper around [forge's shared bump workflow](https://github.com/rsvalerio/forge/blob/v1/.github/workflows/bump.yml), which replays that local commit through the GraphQL `createCommitOnBranch` mutation and points the tag at the result. Only that mutation yields a signature — GitHub signs a commit solely when *it* builds the commit object, so `git push` and both REST endpoints all produce `verified=false`. The bump commit therefore lands **Verified**, attributed to the `my-cloud-ci[bot]` App. The tag ref itself is unsigned, which is normal and invisible in the UI; it uses the App token, which is what lets it trigger cargo-dist (`GITHUB_TOKEN` would not). See [forge's verified-bump notes](https://github.com/rsvalerio/forge/blob/v1/docs/verified-bump.md).

Bump commits carry `[skip ci]`, so they do not re-trigger the CI + Bump cycle.

If there is nothing to release (no `feat`, `fix` or breaking commit since the last tag), the job does not create a new version commit or tag.

> **Note:** The bump bot pushes directly to `main` via the bypass actor in the ruleset (RepositoryRole actor_id 1 with `bypass_mode: always`).

### Manual Release (Emergency)

First look at what a failed Bump run left behind:

| On `main` | What to do |
|-----------|------------|
| No version commit | Re-run it: `gh run rerun <run-id>`. |
| The version commit, but no tag | Do not re-run it, which would add the release to the changelog again. Tag that commit, `git tag vX.Y.Z <sha> && git push origin vX.Y.Z`, then start the release as below. |
| The version commit and its tag | A re-run finds nothing to release. Start the release: `gh workflow run release.yml --ref vX.Y.Z -f tag=vX.Y.Z`. |

To release by hand instead, start from a clean, up-to-date `main`, and see what would be released with `ops bump --dry-run`. Then run this as one block, which stops at the first step that fails or when there is nothing to release:

```bash
(
  set -e
  before="$(git rev-parse HEAD)"
  ops bump --skip-ci
  test "$(git rev-parse HEAD)" != "$before"
  tag="$(git describe --tags --exact-match)"
  git commit --amend --no-edit -S
  git tag -f "$tag"
  git push --atomic origin main "$tag"
  gh workflow run release.yml --ref "$tag" -f tag="$tag"
)
```

- `--skip-ci` keeps the push from starting the Bump workflow, which could release a second time. Add `--version X.Y.Z`, above the latest tag, to pick the version.
- `ops bump` does not sign, and `main` requires signed commits, so the amend signs with your own key and the tag moves to the signed commit.
- The push needs the ruleset's bypass, since `main` otherwise takes changes only through a PR.
- The tag alone starts no release. `--ref "$tag"` builds the tagged commit, where `--ref main` would take in whatever merged since.
- If the signing, the tag or the push fails, nothing was released. Fix the cause and finish the remaining steps, or start over: `git tag -d <tag> && git fetch origin && git reset --hard origin/main`.
- If the dispatch fails, the release commit and tag are on GitHub, so do not bump again: start the release with `gh workflow run release.yml --ref vX.Y.Z -f tag=vX.Y.Z`.

## Supported Platforms

- macOS (Apple Silicon): `aarch64-apple-darwin`
- macOS (Intel): `x86_64-apple-darwin`
- Linux (ARM64): `aarch64-unknown-linux-gnu`
- Linux (x86_64): `x86_64-unknown-linux-gnu`

## GitHub Release workflow (cargo-dist)

[`release.yml`](../.github/workflows/release.yml) is generated by `dist generate`. It is triggered by **`workflow_dispatch` with a `tag` input**, not by pushing a tag — `dispatch-releases = true` in `dist-workspace.toml`. The Bump workflow dispatches it automatically once the version tag exists; to release by hand, `gh workflow run release.yml --ref v0.36.0 -f tag=v0.36.0`. It does not run on pull requests (`pr-run-mode = "skip"`): `ops qa` runs `dist plan` there, in `foundation-release`.

The tag push cannot be the trigger, because bump commits carry `[skip ci]` and GitHub applies that marker per *push event* — a tag push included. Left tag-triggered, the version tag lands and nothing builds, which is exactly how `v0.36.0` was swallowed. Dispatching separates the two: the marker still suppresses CI, and the release is asked for explicitly.

The Homebrew formula is pushed to the tap by a **custom publish job**: `publish-jobs = ["./publish-homebrew"]` in `dist-workspace.toml` makes the generated `release.yml` call the user-owned reusable workflow [`publish-homebrew.yml`](../.github/workflows/publish-homebrew.yml) (as job `custom-publish-homebrew`, with the dist plan as input and `secrets: inherit`). That file is **not** managed by `dist generate`, so the GitHub App token-mint step it contains survives regeneration — no hand edits to `release.yml` needed.

> `dist` prints `WARN A Homebrew tap was specified but the Homebrew publish job is disabled` because it doesn't know the custom job handles the tap push. This is expected; do **not** add `"homebrew"` back to `publish-jobs` — that would reintroduce the built-in job using the retired `HOMEBREW_TAP_TOKEN` PAT.

## Installers Generated

- **Shell script** - `curl`-based installer for Unix systems
- **Homebrew formula** - `brew install rsvalerio/tap/ops` (repository: `rsvalerio/homebrew-tap`).
  - Alternative two step install:
    ```bash
       brew tap rsvalerio/tap; \
       brew install ops
    ```

## Setup Requirements

### GitHub Actions Permissions

The release workflow needs a `WORKFLOW_TOKEN` (Personal Access Token) with `contents: write` permission to push tags and version commits.

### Homebrew tap push (GitHub App token)

The custom publish job ([`publish-homebrew.yml`](../.github/workflows/publish-homebrew.yml)) mints a short-lived installation token from the **my-cloud-ci GitHub App** via `actions/create-github-app-token` — no static PAT, nothing to rotate. It requires:

- **Repository variable** `GH_APP_CLIENT_ID` — the GitHub App's **Client ID** (the `Iv23li…` string on the App's General settings page, *not* the numeric App ID). `actions/create-github-app-token` deprecated its `app-id` input in favour of `client-id`.
- **Repository secret** `GH_APP_PRIVATE_KEY` — the App's private key (PEM)
- The App installed on `rsvalerio/homebrew-tap` with **Contents: Read and write**

(The previous `HOMEBREW_TAP_TOKEN` fine-grained PAT is retired and can be deleted from repo secrets.)

## Configuration Files

These files are ops's own copy of the release config every forge-released Rust repo
carries. `ops init --rust --release` writes the shared part of it into another repo
from templates built into ops, and `ops init --rust --release --check` reports where a
repo has drifted from them; see [Release config](foundation.md#release-config). ops
passes that check itself.

`ops release-check`, the first step of `ops qa`, runs the static rules from that check
on every push: a missing `[profile.dist]`, a cargo pre-bump hook under a
`.cargo/config.toml` rustc wrapper, a `cargo-dist-version` that differs from
mise.toml's cargo-dist pin, a pushing post-bump hook, and an unpublished root package
without `[package.metadata.dist] dist = true`. `dist plan` catches none of these, so
without it each one surfaces after the bump has already tagged.

### `[bump]` in .ops.toml

Controls version bumping, changelog generation, and tagging. The defaults cover the `v` tags, the `main` branch, `CHANGELOG.md` and the `[skip ci]` marker, so ops's own table sets only the changelog's section titles (`[bump.types]`) and the GitHub login behind each author (`authors`). See [Commit types and release tags](configuration.md#commit-types-and-release-tags) for every key.

### dist-workspace.toml

Controls binary building and distribution. The workspace root file includes a `[workspace]` section and additional `[dist]` keys (`install-path`, `hosting`, `install-updater`, `formula` for the Homebrew name `ops`); see [`dist-workspace.toml`](../dist-workspace.toml) for the full file.

```toml
[dist]
cargo-dist-version = "0.31.0"
ci = "github"
installers = ["shell", "homebrew"]
targets = ["aarch64-apple-darwin", "aarch64-unknown-linux-gnu", "x86_64-apple-darwin", "x86_64-unknown-linux-gnu"]
install-path = "CARGO_HOME"
hosting = "github"
install-updater = false
tap = "rsvalerio/homebrew-tap"
publish-jobs = ["./publish-homebrew"]  # custom job: .github/workflows/publish-homebrew.yml
formula = "ops"                    # brew install ops
```

To modify cargo-dist settings, edit `dist-workspace.toml` and run:

```bash
dist generate
```
