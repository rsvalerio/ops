# Commands

Every `ops` subcommand, which stacks it applies to, and the default commands each
stack ships. How to define your own is in [Configuration](configuration.md).

## Stack-agnostic CLI (same on every stack)

| Command | Description |
|---------|-------------|
| `ops <name>` | Run a configured command or command group |
| `ops init` | Create `.ops.toml` (minimal by default; `--force` to overwrite; `--output`/`--themes`/`--commands` add those sections, with stack-detected commands under `--commands`; in a Rust project with nested cargo workspaces, such as `fuzz/`, it also writes `[cargo] workspaces`) |
| `ops init --rust` | Write the Rust foundation config (clippy.toml, deny.toml, rustfmt.toml, .config/nextest.toml, mise.toml, the lint policy, the .github/workflows/ci.yml wrapper around forge's rust-ci and its `[lint_actions] allow` entry, and the missing `.gitignore` entries); `--force` replaces, `--check` reports drift, including nested cargo workspaces missing from `[cargo] workspaces`, and exits 1; `--release` adds the release config, `--service` the service `.deb` on top of it and `--service --container` a container image too; `--apt-repository <owner>/<name>` picks where releases publish the `.deb`, and `--commits` adds the wrapper around forge's commit checks — see [foundation.md](foundation.md) |
| `ops explain <cmd>... [--json [--tool-versions]]` | Show the resolved plan without running anything: each composite's `parallel`/`fail_fast`, the stages a parallel group splits into at its `exclusive` steps, the `after` edges between its steps, and each step's `wrap`, program, args, env, cwd and origin (stack default, config, `clone`, `[extend]`, extension, builtin). `--json` emits a versioned (`schemaVersion`) document whose `tools` list names every external binary the plan needs on `PATH` (with `requiredBy` steps, `optional`, and an `install` hint when known) — cargo plugins such as `cargo-nextest`, and what builtins spawn (`sec` → Trivy, `deps` → cargo-edit/cargo-deny/cargo-machete); it is derived statically, never probed, so CI can build its install list from it. ops pins no minimum tool versions; `--json --tool-versions` opts in to running each listed tool's `--version` (a `cargo-<sub>` plugin as `cargo <sub> --version`) and adds its first output line as `installedVersion` (`null` when the tool is missing or fails), and so refuses `--dry-run`. Named `explain` because the terraform stack ships a `plan` command |
| `ops new-command` | Add a new command from a command line string |
| `ops import-makefile` | Import Makefile targets as `.ops.toml` commands (interactive picker) |
| `ops config check` | Name the `.ops.toml` and `.ops.d/*.toml` fields an ops version would reject, with the release each needs, and print the minimum version that accepts the config. `--as <version>` picks the target, defaulting to the `ops` pin in `mise.toml`; with neither it prints only the minimum. Non-zero when the target rejects a field. See [Checking a config against an ops version](configuration.md#checking-a-config-against-an-ops-version) |
| `ops theme list\|select` | List or select output themes |
| `ops extension list\|show` | List compiled-in extensions |
| `ops about [setup\|code\|loc\|coverage\|dependencies\|crates\|modules\|backlog]` | Project identity card and subpages (`--refresh` re-collects) |
| `ops run-before-commit [install]` | Pre-commit hook runner (`--changed-only` skips when nothing is staged). `install` writes two hooks: `pre-commit` runs `ops secrets --staged` and then the configured command, and `commit-msg` runs `ops lint-commits --file` on the message. Where `.ops.toml` already has the command it asks nothing, so run it once per clone, and again to update hooks an older ops wrote. The hooks need ops 0.112.0 or later on `PATH`. Refused when `core.hooksPath` is set, since git would ignore the installed hooks |
| `ops run-before-push [install]` | Pre-push hook runner (skips a delete-only or empty push). `install` asks nothing where `.ops.toml` already has the command, and is refused when `core.hooksPath` is set |
| `ops sec` | Security scans via Trivy — secrets always, vulnerability/misconfig auto-selected by file types (`--skip`/`--force` to override). Fails closed: non-zero on findings, on a scan timeout, and when `--skip` leaves no scan to run. Each scan is bounded by a 10-minute timeout, overridable with `OPS_SEC_TIMEOUT_SECS=<seconds>`. Build/dependency directories are skipped at any depth by default (see the [skip list](#ops-sec-default-skip-list) below); `--no-default-skips` opts out. See [scan root, ignore file, dev deps](#ops-sec-scan-root-ignore-file-and-dev-dependencies) for `--repo`, `.trivyignore.yaml` and `--no-dev-deps` |
| `ops secrets [--staged]` | Scan the history of `HEAD` with [gitleaks](https://github.com/gitleaks/gitleaks), so a secret that a later commit removed is still found, also one added while resolving a merge of two branches (git shows no such change for a merge of more). Needs git 2.36; `ops sec` scans only the files as they are now. `--staged` scans the index instead. What is found is redacted. Refuses a shallow clone. `.gitleaks.toml` and `.gitleaksignore` at the repository root hold what is not a secret. Tool: `gitleaks` |
| `ops trailing-whitespace` (`tw`) | Strip trailing whitespace in place; non-zero when files changed (pre-commit contract); `--check` reports without writing |
| `ops end-of-file-fixer` (`eof`) | Ensure files end with exactly one newline; non-zero when files changed; `--check` reports without writing |
| `ops check-json` / `check-yaml` | Verify every JSON/YAML file parses (`--tracked` limits to git files; `--allow-json5` for JSON5) |
| `ops lint-actions` | Lint `.github/workflows/*.yml` and composite action manifests (`action.yml`/`action.yaml` at the root, or one directory deep under `.github/actions/` or `actions/`): every `uses:` pinned to a full 40-hex commit SHA with a trailing `# vX.Y.Z` comment (`docker://` images to an `@sha256:` digest), and no `secrets: inherit` except on a job that calls a workflow of the same repository with `uses: $/…` (dist's generated custom publish jobs). Exempt: local `./` references and GitHub's self-repository `$/` references, prefixes listed under `[lint_actions] allow = ["owner/repo/"]` in `.ops.toml` (layers add to the list), and prefixes passed with `--allow <prefix>`; a prefix matches only at a path boundary (`owner` exempts `owner/…`, not `owner-other/…`). Symlinked files and directories are skipped. Non-zero on any violation; composites can list it (it only reads) |
| `ops lint-commits [<range>]` | Check commit messages: [Conventional Commits](https://www.conventionalcommits.org/) format and an allowed type (the default types plus `[bump.types]`, see [Configuration](configuration.md#commit-types-and-release-tags)). Checks `origin/main..HEAD` by default, or a `<from>..<to>` range, a single revision's whole history, `--from-latest-tag`, which needs a full clone, one `--message <text>` such as a pull request's title, or `--file <path>` for a `commit-msg` hook, the only mode that lets `fixup!` and `squash!` commits through and checks an `amend!` commit by its replacement message. Merge commits are skipped. `--json` prints hash, subject and reason per refused message. Exits 1 on a refused message, 2 on a bad config or bad arguments, 3 when git or a file read fails |
| `ops bump` | Rust — release what the commits since the latest stable tag call for, reported as `v0.1.0 (minor, 7 commits, 1 skipped)`, or `nothing to release`. `feat` is a minor release and `fix` a patch; a breaking change is a major one from 1.0 and a minor one on 0.x. Commits `ops lint-commits` would refuse are skipped. Writes the changelog section, sets the version in the manifests and the root `Cargo.lock`, runs the [`pre_hooks`](configuration.md#commit-types-and-release-tags), commits `chore(version): v0.1.0` and tags it, without the git hooks and signing you have configured. Never pushes. A bump that fails is undone; what an interrupt (Ctrl-C) leaves behind is not. Refuses another branch, uncommitted changes, a merge or rebase in progress, a file it would write that git does not track, and crates that do not share one version. `--dry-run` checks the same and prints the release, but writes nothing and runs no hooks. `--version <x.y.z>` releases that version, `--skip-ci` adds the `skip_ci` marker to the commit message, `--json` prints an object, and `--github-output` appends `bumped`, `tag`, `version` and `base` to `$GITHUB_OUTPUT`. Exits 1 when a hook fails, 2 on a refusal, a bad config or bad arguments, 3 when git or a file fails |
| `ops backlog init` | Optional: bootstrap the backlog tasks tree up front (every task-adding command creates it on first use); `--ops-toml` also writes a `[backlog]` section into `.ops.toml`, `--backlog-md` a `backlog.config.yml`. `ops init` runs the `--ops-toml` form |
| `ops backlog task create/edit/list/view` | Manage `.backlog/` markdown tasks — a compatible subset of [Backlog.md](https://github.com/MrLesk/Backlog.md); see [backlog.md](backlog.md) |
| `ops backlog search` | Keyword search over tasks, with `--modified-file` filtering |
| `ops backlog wave list\|members\|migrate` | Inspect code-review waves and their member tasks |
| `ops backlog cleanup` | Move terminal-status tasks older than a cutoff to `completed/` (`--older-than <days>`, `--dry-run` to preview) |
| `ops backlog create-review-tasks` | Deprecated: use `ops backlog create-skill-tasks --name=code-review-rust` — see [backlog.md](backlog.md#migrating-from-create-review-tasks) |
| `ops backlog create-skill-tasks --name <skill>` | Create a main task plus one subtask per component (crate, module, package) that runs any skill; `--kind edit\|review`, `--component <name>`, `--dry-run`; `--delete` undoes it while the tasks are untouched — see [backlog.md](backlog.md#create-skill-tasks) |
| `ops backlog create-coderabbit-tasks` | Create `coderabbit-review-request-<date>-<n>` tasks for a whole-crate CodeRabbit review per target; `--run` runs the reviews in throwaway orphan worktrees and files each finding as a Triage task (`--crate`, `--dry-run`) |

Global flags: `--dry-run` (preview the resolved plan — never executes: `run-before-commit` /
`run-before-push` print their plan, and backlog actions that cannot preview — `backlog init`,
`task create`/`edit`, `commit` and `wave create`/`claim`/`park` — refuse it with an error, as do the
builtins that write or run tools without a preview mode: `init`, `new-command`,
`import-makefile`, `trailing-whitespace`, `end-of-file-fixer`, `theme select`, `lock` /
`lock break`, `about` (except `about backlog`), `deps` and `plans`), `--verbose` (full stderr on
failure), `--tap <file>` (capture raw output), `--junit <file>` (JUnit XML report of the run's
steps), `--raw` (inherit child stdio, no ops output; the same mode can be
forced per command with `raw = true` in `[commands.<name>]` — see
[Configuration](configuration.md#raw-commands)).

JUnit: `--junit <file>` writes a JUnit XML report when the run finishes, one `<testcase>` per
plan step (`classname` is `ops.<step id>`). A failed step carries a `<failure>` whose message is
the failure message and whose body is the last 50 lines of its output; a step that never ran is
`<skipped/>`. The file is replaced on every run, and a write failure is reported on stderr
without failing the run. Not available with `--raw`, ignored with `--dry-run`.

GitHub Actions: when `GITHUB_ACTIONS=true` and stderr is not a terminal, each finished
step's captured output is printed as a collapsible `::group::` (fenced with
`::stop-commands::` so step output cannot issue workflow commands), a failed step also gets
an `::error` annotation with its command, message and output tail, and a Markdown run
summary is appended to `$GITHUB_STEP_SUMMARY`.

Hook escape hatches: set `SKIP_OPS_RUN_BEFORE_PUSH` (or `SKIP_OPS_RUN_BEFORE_COMMIT`)
to `1`, `true`, `yes` or `on` — case-insensitive; anything else means "do not skip" —
to let a push or commit through without running the configured hook commands.

## Stack-gated CLI

| Command | Available on |
|---------|--------------|
| `ops deps` (`--check`: CI-safe, cargo-deny + machete only, no cargo-edit) | Rust |
| `ops msrv` | Rust — fails unless `clippy.toml`'s `msrv` equals `Cargo.toml`'s `rust-version` (`[workspace.package]`, else `[package]`), then runs `rustup run <rust-version> cargo check --workspace --all-features --all-targets`; `--install` installs that toolchain first (minimal profile), and `--dry-run` checks the agreement and prints the commands. Passes when no `rust-version` is declared, and fails when only a workspace member declares one, which `--dry-run` does not check: it prints the `cargo metadata` call that would. `ops msrv-install` is `--install` as a composite step, in the default `qa` |
| `ops foundation` | Rust — the drift check `ops init --rust --check`, as a built-in composites can list with no `[commands.foundation]` entry; always the ops of the outer process, never whatever `ops` is on `PATH` — see [foundation.md](foundation.md). Tool: none. Needs an ops built with `stack-rust` |
| `ops release-check` | Rust — static checks of the release config that would otherwise fail only after the bump has tagged: `[profile.dist]` when `dist-workspace.toml` exists, a cargo pre-bump hook under a `.cargo/config.toml` rustc wrapper, `cargo-dist-version` against mise.toml's cargo-dist pin, push post-bump hooks, a `cargo set-version` in `[bump]`'s `pre_hooks` when there is no `cog.toml`, and `[package.metadata.dist] dist = true` on an unpublished released package. Passes with nothing to check without `cog.toml`, `dist-workspace.toml` or `[bump]`; first step of the default `qa` and `qa-next`; waivers from `[foundation.waivers]` — see [foundation.md](foundation.md#release-config). Tool: none |
| `ops semver` | Rust — `cargo semver-checks --workspace`, against each crate's latest crates.io release. Tool: `cargo-semver-checks` (`cargo install cargo-semver-checks`); when missing, fails with that hint. `--dry-run` prints the command |
| `ops feature-matrix` | Rust — `cargo hack check --workspace --each-feature`: each feature alone, no default features, and the default build. Tool: `cargo-hack` (`cargo install cargo-hack`); when missing, fails with that hint. `--dry-run` prints the command. To lint and test chosen feature sets in `qa`, use [`[cargo.feature_sets]`](configuration.md#feature-sets) |
| `ops doc-ids` | Rust — fails on `TASK-nnnn` or code-review rule ids (`SEC-13`) in `///` and `//!` lines of every non-ignored `*.rs` file under the current directory, nested workspaces included. Tool: none |
| `ops check-workspaces` | Rust — for every workspace in `[cargo] workspaces` beside the root, fails on lockfile drift from the root `Cargo.lock` (shared-crate versions, dependency edges) and on `[lints]` tables that are not the root `[workspace.lints]`, modulo `[cargo] lint_exemptions`. Tool: none |
| `ops plans` | Terraform (plan summary tables) |
| `ops about coverage` / `dependencies` | Rust |
| `ops about loc` | Rust |
| `ops about crates` / `modules` | Rust, Go, Node, Python (uv), Java-M, Java-G |
| `ops about machine` | any (build-relevant machine state; Linux and macOS) |

`ops about crates`, `loc` and `dependencies` take `--json` for a versioned
(`schemaVersion`) machine-readable document; `ops about machine --json`
likewise. `ops about dependencies --duplicates [--json]` lists crates locked
at two or more distinct versions (dev-only ones excluded unless
`--include-dev` is given), the direct
dependency pulling each older version, and whether a semver-compatible
update of it removes the duplicate (`cargo update --dry-run`; `Cargo.lock`
is never written). Like `cargo tree`, it counts only dependency edges
active on the host target; `--target <triple>` (repeatable) selects other
targets and `--target all` counts every edge. `ops deps` (cargo-deny `bans`)
flags multiple versions too, but not what pulls them in or whether an update
fixes them. `ops about machine` reports the effective `jobs`, rustc wrapper,
target dir, linker, rustflags and incremental setting, each with its source;
when no global incremental override is set it also reports the `dev` and
`release` profiles' own `incremental` (`CARGO_PROFILE_<NAME>_INCREMENTAL`,
a config file, the workspace `Cargo.toml`, or cargo's default).

## Stack command baseline

Every supported stack ships the same 7-command contract via `ops init --commands`.
A `✓` means the command is active by default; `*` means it's emitted commented-out
as a suggestion you can uncomment and adjust.

| Command | Rust | Vite | Node | Go | Python | TF | Ansible | Java-M | Java-G |
|---------|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `fmt`       | ✓ (cargo fmt) | * (bunx prettier) | * (prettier)   | ✓ (go fmt) | ✓ (ruff --fix then black) | ✓ (tf fmt) | * (ansible-lint --fix) | * (spotless) | * (spotless) |
| `lint`      | ✓ (cargo clippy, key `clippy`) | ✓ (bunx eslint) | ✓ (npm run lint) | ✓ (go vet, key `vet`) | ✓ (ruff check) | * (tflint) | ✓ (ansible-lint) | * (spotless/checkstyle) | * (spotless/checkstyle) |
| `build`     | ✓ | ✓ (bunx vite build) | ✓ | ✓ | * (uv build) | * (terraform plan) | * (galaxy build) | ✓ | ✓ |
| `test`      | ✓ | ✓ (bunx vitest run) | ✓ | ✓ | ✓ (pytest) | * (terraform test) | * (molecule test) | ✓ | ✓ |
| `clean`     | ✓ (cargo clean) | ✓ (rm node_modules dist) | ✓ (rm node_modules dist) | ✓ (go clean) | ✓ (rm caches) | ✓ (rm .terraform) | ✓ (sh -c rm .ansible *.retry) | ✓ | ✓ |
| `verify`    | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `verify-fix`| ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `qa`        | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |

The Vite stack also ships a `typecheck` command (`bunx tsc -b --noEmit`) wired into its `verify`,
and is detected before Node via `vite.config.*` so Vite/TypeScript projects get type-aware defaults.

The Rust stack default goes beyond the contract: it also ships `next` / `next-ignored`
(cargo-nextest; nextest does not run doctests), `test-doc` for those doctests, and a
`qa-next` composite (alias `qax`) that runs the test legs through nextest, and a `gate`
composite: `lint-commits`, `secrets`, `verify`, `qa`. The Rust `qa`
runs `release-check`, `deps`, `test`, `test-doc`, `sec`, `release-lint`,
`default-features` and `msrv-install` — `sec` requires the
[Trivy](https://trivy.dev) CLI on `PATH`. Its `verify` also answers to
`verify-check`, its cargo commands run with `--locked` when there is a
`Cargo.lock` (`[cargo] locked = false` turns that off), and `[cargo] workspaces = [".", "fuzz"]` runs its
workspace-wide commands and `ops deps` over every listed cargo workspace.

In every stack `verify` only checks: formatters and text fixers run in their
check form (`fmt-check` where the stack has one, `trailing-whitespace-check`,
`end-of-file-fixer-check`), so a dirty tree fails the gate instead of being
repaired, and the same command is safe in CI. `verify-fix` is the same gate with
the rewriters, for formatting and fixing files in place.

### `ops sec` default skip list

Every Trivy scan `ops sec` runs skips these directories at any depth, plus
`.git` — build output is generated artefact, not source: slow to walk, noisy
to scan, and it races the builds producing it (Trivy aborts when a file
vanishes mid-walk). `--no-default-skips` opts out; `--dry-run` previews the
exact patterns passed to Trivy.

| Stack | Skipped by default |
|-------|--------------------|
| Rust | `target` |
| Node / Vite | `node_modules` |
| Python | `.venv`, `venv`, `__pycache__` |
| Go | `vendor` |
| Terraform | `.terraform` |
| Java (Maven) | `target` |
| Java (Gradle) | `.gradle` |
| Ansible | — (collection/role caches default to `$HOME/.ansible`, not the repo) |

The generic names — `build` (Gradle, Python) and `dist` (Node, Vite,
Python) — are plausible checked-in source paths too, so they are never
skipped by name. A `build/` or `dist/` is skipped only where a manifest of
a stack that generates it sits in the parent directory (a `build/` beside
`build.gradle`, a `dist/` beside `package.json`), and Trivy receives those
as exact discovered paths rather than a blanket `**/build` — so a
checked-in `services/build` full of Dockerfiles is both detected and
scanned.

The list is shared with `ops sec`'s own detection walk, so detection and
scanning always agree on what counts as build output, and nested workspaces
are covered the same as the top level — a `fuzz/target` Cargo workspace skips
exactly like `target/`.

### `ops sec` scan root, ignore file and dev dependencies

- **Scan root.** `ops sec` scans the directory it runs in. Inside a
  subproject of a git repo (a monorepo whose `qa` runs `sec` in `backend/`
  and `frontend/`), files elsewhere in the repo are left out, so no file is
  scanned twice. The plan instead names every Dockerfile / Kubernetes /
  IaC file it leaves out — anywhere in the git toplevel outside the scan
  root and outside sibling directories with their own `.ops.toml` — and
  says how to include them: `ops sec --repo` scans the git toplevel (or run
  `ops sec` from the repo root, e.g. as a separate CI step).
- **Ignore file.** The first of `.trivyignore.yaml` and `.trivyignore`
  found at the scan root, then at the git toplevel, is passed to every scan
  via `--ignorefile`. The YAML format wins because it is the one that
  supports path-scoped rules. `--dry-run` names the file used, or says none
  was found.
- **Dev dependencies.** The vulnerability scan includes dev dependencies
  (`--include-dev-deps`) by default: build tooling and test runners run on
  developer and CI machines, which is what a security gate is for. Trivy
  supports this for npm, yarn and gradle only, so other ecosystems are
  unaffected. `--no-dev-deps` opts out.
- **Workspace members.** The vulnerability scan passes
  `--pkg-relationships root,direct,indirect,unknown`, leaving out the
  project's own workspace members. Trivy matches packages by name, so a member
  sharing a name with an unrelated published crate or package would be
  reported with that package's advisories; dependencies stay fully scanned. A
  `trivy.yaml` in the working directory, or `TRIVY_CONFIG` or
  `TRIVY_PKG_RELATIONSHIPS` in the environment, takes over, and ops passes
  nothing.

Commented suggestions show up verbatim when you run `ops init --commands`, so you can
opt in by uncommenting, or remap to the tool your project actually uses.

## Stack parity matrix

Rust is the reference implementation; the other stacks are data providers compiled
into the same binary via `ops-extension`. Parity gaps are feature scope, not
separate language rewrites.

Stack flavors currently shipped:

- **Rust** — cargo (workspaces supported)
- **Go** — go modules / `go.work`
- **Node** — package.json (pnpm/yarn/npm workspaces)
- **Java-Maven** — pom.xml with `<modules>` multi-module support
- **Java-Gradle** — Gradle with `settings.gradle(.kts)` subprojects
- **Python + uv** — `pyproject.toml` (PEP 621) with uv workspace members from `[tool.uv.workspace]` / `uv.lock`. A generic Python flavor (poetry, pip/setuptools, pdm, etc.) is **not yet implemented**.

| Area                                                | Rust | Go | Java-M | Java-G | Node | Python+uv |
|-----------------------------------------------------|:---:|:---:|:---:|:---:|:---:|:---:|
| CLI core (`init`, `theme`, `extension`, hooks)      | ✓   | ✓   | ✓   | ✓   | ✓   | ✓      |
| 7-command contract (fmt/lint/build/test/clean/verify/qa) | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `project_identity` provider                         | ✓   | ✓   | ✓   | ✓   | ✓   | ✓      |
| Module *count* on identity card                     | ✓   | ✓   | ✓ (modules) | ✓ (subprojects) | ✓ | ✓ |
| `project_units` provider (`about modules` subpage)  | ✓   | ✓   | ✓ (modules) | ✓ (subprojects) | ✓   | ✓ (uv workspace only) |
| `about code` (tokei LOC, feature-gated)             | ✓   | ✓   | ✓   | ✓   | ✓   | ✓      |
| `about loc` (production/test/example split)         | ✓   | ✗   | ✗   | ✗   | ✗   | ✗      |
| `about coverage` (cargo llvm-cov)                   | ✓   | ✗   | ✗   | ✗   | ✗   | ✗      |
| `about dependencies` / `ops deps`                   | ✓   | ✗   | ✗   | ✗   | ✗   | ✗      |

Ranked by closeness to Rust parity: **Node**, **Python+uv**, **Java-Maven** and **Java-Gradle** (identity + units + baseline CLI), **Go** (~90%, weaker units provider).

Rust-only extensions: `deps`, `cargo-toml`, `cargo-update`, `metadata`, `coverage` (crate `test-coverage`, behind the `coverage` compile feature), `rust-loc`, `about-rust`, `create-review-tasks-rust`. `about code` is stack-agnostic (tokei scans any language) and gated by the compile-time `sqlite` feature on the `ops` binary (both `tokei` and `stack-rust` enable it; the tokei collector itself only compiles under `tokei`); `about coverage` and `about dependencies` are Rust-only because their providers shell out to `cargo llvm-cov` / cargo metadata.

`about coverage` (and `about --refresh`, which re-collects coverage data) requires external tools that `ops` does not install for you:

```sh
cargo install cargo-llvm-cov
rustup component add llvm-tools-preview
```

When they are missing, the coverage warning/error includes these same install commands as a hint.

`about code` and `about loc` answer different questions and are not expected to agree: tokei reports every language but has no model for test versus production code, while `rust-loc` parses only `.rs` files and splits `#[cfg(test)]` blocks out of the file that contains them, counting doc comments separately from ordinary ones. On a non-Rust workspace `ops about loc` prints `No Rust LOC data available.`

The `ops about` card's codebase field renders the `rust-loc` split on Rust workspaces (its totals come from the split itself, so they match `ops about loc`) and bare tokei totals everywhere else; the per-language mix lives in `ops about code`.
