# Rust foundation

ops is the single source for the config every Rust repo starts from:

| File | What it carries |
|------|-----------------|
| `clippy.toml` | Complexity thresholds, short-ident allow list, and the four `allow-*-in-tests` keys |
| `deny.toml` | The cargo-deny baseline: advisory DB, permissive license allow list, bans, sources |
| `rustfmt.toml` | Stable rustfmt settings (`max_width = 100`, `use_small_heuristics = "Max"`) |
| `.config/nextest.toml` | `leak-timeout = "2s"` and a `ci` profile that writes a JUnit report |
| `mise.toml` | The tool pins CI and laptops share, at forge's versions: the Rust toolchain (with `rustfmt,clippy`), ops (pinned to the ops that scaffolds the file; the check takes 0.102.0 or later, the oldest release that runs every gate the scaffold writes), cargo-deny, cargo-machete, cargo-nextest, cargo-edit, trivy and cargo-llvm-cov, plus the `[tool_alias]` entries mise's registry lacks |
| `Cargo.toml` | The lint policy: `[workspace.lints]` (or `[lints]` for a single package), plus `[lints] workspace = true` in every member |
| `.github/workflows/ci.yml` | A wrapper around forge's `rust-ci.yml`: push and pull_request on `main` (ignoring `.backlog/**`), read-only permissions, a concurrency group that cancels superseded PR runs, and one `rust` job that runs `ops verify` and `ops qa` |
| `.ops.toml` | `"rsvalerio/forge/"` appended to `[lint_actions] allow`, unless an entry already exempts forge, and the [house gates](#house-gates-in-opstoml): `[cargo] locked = true`, the `release-lint`, `default-features` and `msrv-install` commands, and `[extend.qa]` entries running them |
| `.gitignore` | Build output at any depth (`target/`), `.env` files, editor and OS debris, `*.profraw` and `/reports/`; only missing entries are appended, and nothing checks it |

The templates are embedded in the ops binary (`extensions-rust/foundation/templates/`), so
they update with ops releases. There is nothing to vendor or sync.

## Scaffold: `ops init --rust`

Run from the root of a Rust project:

```bash
ops init --rust           # write whatever is missing
ops init --rust --force   # replace the files and the lint table with the templates
```

Without `--force`, an existing file or lint table is kept and reported as `kept`.
`.gitignore` is the exception either way: the scaffold appends the template's entries it
lacks under one comment and never removes a line (`cargo new` writes `/target`, which
stays beside `target/`). With it,
the six files and the root lint table are replaced. Member `[lints]` tables are only
ever added: a member that already has one is left for the check to report.

`ci.yml` is how the gates run at all: forge's rust-ci runs the repo's own `ops verify`
and `ops qa` with the tools `mise.toml` pins, so a check is added to `.ops.toml`, not
to the workflow. Jobs the repo needs beyond the gates, such as a package build, go in
the same file next to the `rust` job. The call to forge is pinned by its `@v1` tag,
not a SHA, so `ops lint-actions` needs the forge entry in `[lint_actions] allow`; the
scaffold adds it, creating `.ops.toml` when there is none and otherwise only appending
to the list. Run `ops init` first if you want its starter `.ops.toml`, since it will
not overwrite one that exists. An `.ops.toml` that does not parse, or whose
`allow` is not an array, fails the scaffold before anything is written.

`clippy.toml` gets `msrv` set to the root's `rust-version` when one is declared. `msrv`
is the repo's own value and not part of the baseline.

`--rust` writes only the foundation, `--rust --release` adds the release config
(see [Release config](#release-config)), and `--rust --service` adds the service config
on top of that (see [Service](#service)). `--commits` goes with any of them (see
[Commit checks](#commit-checks)). Run `ops init` separately for `.ops.toml`.

## Check: `ops init --rust --check`

Compares the project with the templates in the running ops and exits 1 on drift. It
writes nothing, so it is safe in CI and under `--dry-run`.

`ops foundation` is the same check as a built-in command, so a composite can name it
with no definition of its own, through `[extend.qa] commands = ["foundation"]` for
instance. It re-invokes the running ops, so the version a repo pins decides the
templates, not whatever `ops` is on `PATH`. A `[commands.foundation]` entry left over from
before the built-in is reported as shadowed; delete it.

The comparison is semantic, not textual. Each template is a baseline:

- Every key the template sets must be present with the same value. Comments and
  formatting never count.
- Keys the repo adds are its own, such as `advisories.ignore` entries, a
  `[[licenses.clarify]]` table, or an extra lint.
- Arrays compare as sets. Reordering is fine, but adding or removing an item is drift,
  so a widened license allow list is reported. Admit one crate's license with a
  `[[licenses.exceptions]]` entry instead.
- In `mise.toml`, every tool the template pins must keep its exact version (drift is
  reported at `mise.toml:tools.<tool>`), and tools the repo adds, such as `cocogitto`,
  are its own. Hold a pin back with a waiver on that location. The ops pin is the one
  exception: the scaffold writes the running ops, and the check holds the pin only to
  the template's version, the oldest ops that runs every gate the scaffold writes
  (`ops init --rust --release --check` and `--service --check`, `ops msrv --install`,
  `ops release-check`, and `ops lint-actions` accepting dist's `$/` calls). It is a
  floor, so any `x.y.z` release from it on
  passes, including the ops running the check, and a leading `v` (`v0.90.1`) is read
  the same way `ops config check` reads it. A pin below the floor, or one that is
  not a plain version such as `latest`, is drift at `mise.toml:tools.ops`, naming the
  floor: CI installs the pin, and an older ops fails the gates there.
- A config field newer than the ops pin is drift at `<file>:<field>`, such as
  `.ops.toml:commands.build.raw`, because CI runs the pin and fails on it. This is the
  same check as [`ops config check`](configuration.md#checking-a-config-against-an-ops-version).
- Lint levels only need to be at least as strict: `deny` or `forbid` satisfies the
  template's `warn`. The template also allows a few pedantic and nursery lints
  (the four pedantic cast lints, `items_after_statements`, `missing_const_for_fn`,
  `option_if_let_else`, `redundant_pub_crate`, `similar_names`), each with its
  reason. `allow` is the floor, so leaving one out, or setting it to `warn`, is
  never drift.
- `unsafe_code` is policed. The template sets it to `warn`, so a repo with no
  mechanical unsafe policy is drift, while `deny` and `forbid` pass as stricter.
  Scope FFI exceptions with a local `#[allow(unsafe_code, reason = "..")]`, or
  put `#![forbid(unsafe_code)]` at the root of a crate with no unsafe at all.
- In a workspace, every member must have `[lints] workspace = true`, or the policy
  silently does not apply to it.
- `.github/workflows/ci.yml` passes when a `uses:` line that is not commented out calls
  `rsvalerio/forge/.github/workflows/rust-ci.yml@v1`. The ref is part of the baseline:
  the repo relies on forge's moving `v1` tag, which forge repoints at every release, so
  its gates change with forge's. A SHA or a fixed release such as `@v1.4.0` freezes
  them, and is drift. Triggers, inputs and jobs the repo adds are its own. A repo
  that runs its gates some other way, or holds forge back, waives
  `.github/workflows/ci.yml` with its reason.

## House gates in `.ops.toml`

Three gates and one setting every repo of the house runs, but which are not Rust stack
defaults: each costs something a Rust repo outside the foundation may not want.
`ops init --rust` writes them into `.ops.toml`, from
`extensions-rust/foundation/templates/ops-gates.toml`, with the reason for each as a
comment:

| Entry | What it does | Why it is not a stack default |
|-------|--------------|-------------------------------|
| `[cargo] locked = true` | Every cargo command runs with `--locked`, so a gate never re-resolves `Cargo.lock` | `--locked` fails without a `Cargo.lock`, which `cargo new` does not write: run `cargo generate-lockfile` and commit it |
| `release-lint` | `cargo clippy --release`: the one gate that compiles `#[cfg(not(debug_assertions))]` arms | One more clippy pass |
| `default-features` | Clippy of every member's lib and bins with default features and no dev targets, where every other leg uses `--all-features` and dev targets | One more clippy pass |
| `msrv-install` | `ops msrv --install`: build on the `rust-version` toolchain, installing it first | Needs a `rust-version` in `Cargo.toml`, and downloads a toolchain |
| `foundation-release` (`--release` and `--service` only) | `ops init --rust --release --check`, or `ops init --rust --service --check` in a repo scaffolded with `--service`, so a lost service file fails `ops qa` too | Only a repo with the release config has it to check |

Each command is added to `[extend.qa] commands`, so `ops qa` runs it. Existing
entries are kept (`--force` rewrites a gate command's keys, replaces a composite or a clone of that name but for
its aliases, and rewrites a `locked = false`),
and `[extend.qa] commands` is only ever added to: `test-ignored` and anything else
the repo lists stay.

The check reports each gate at its own location, so a repo that does not want one
waives just that one:

- `.ops.toml:cargo.locked` when it is missing or not `true`;
- `.ops.toml:commands.<name>` when the command is missing, and
  `.ops.toml:commands.<name>.program` or `.args` when it runs something else (its
  `help` and `category` are the repo's own);
- `.ops.toml:extend.qa.commands.<name>` when neither `[extend.qa] commands` nor a
  redeclared `[commands.qa] commands` names it.

`foundation-release` is checked only by `ops init --rust --release --check`, which takes
either form, and by `ops init --rust --service --check`, which requires the `--service`
one. `ops init --rust --service` rewrites a `foundation-release` that still runs the
`--release` check, `--force` or not; one the repo changed otherwise is kept and
reported.

## Compiler cache: sccache

The templates do not pin sccache, and `ops init --rust` does not set a rustc wrapper. A
repo that wants one adds it to its own `mise.toml`:

```toml
[tools]
sccache = "0.20.1"

[env]
RUSTC_WRAPPER = "sccache"
```

Set the wrapper there, not as `build.rustc-wrapper` in `.cargo/config.toml`. Cargo reads
`.cargo/config.toml` on every machine that builds the repo, including the ones that never
install sccache: release jobs, packaging runners and Docker builds. Each of them then
fails with the wrapper missing and needs its own `RUSTC_WRAPPER=""` override. mise's
`[env]` applies only where mise is active: a laptop after `mise install`, and CI that
installs the same file through mise-action, where the `[tools]` pin puts sccache on PATH
too. Everywhere else, cargo builds without the wrapper and cannot fail on its absence.

Both entries are keys the repo adds, so `ops init --rust --check` ignores them, and a
repo without sccache is not drift. They are not in the template for the same reason:
every key the template sets is required, so a template entry would force sccache on
every repo.

## Cargo workspaces

The check also compares `[cargo] workspaces` in `.ops.toml` (see
[Several cargo workspaces](configuration.md#several-cargo-workspaces)) with the
cargo workspaces nested in the tree, such as cargo-fuzz's `fuzz/`:

- A nested workspace missing from the list is drift at
  `.ops.toml:cargo.workspaces.<dir>`, because the Rust built-ins skip it (a `<dir>`
  holding a `.` is double-quoted, as in `cargo.workspaces."tools.x"`). This
  includes a repo that never set the list. Leaving one out on purpose is a
  waiver on that location.
- A listed directory with no `Cargo.toml`, or one that is only a member of the
  root workspace, is drift at the same kind of location.

`ops init` writes the list it finds, so a fresh `.ops.toml` starts with no drift
here.

## Release config

A repo released through forge's bump and cargo-dist also carries release config. Copied
by hand, it breaks only after the bump has tagged: a missing `[profile.dist]`, which
only `dist init` writes, surfaces in the release build, not in any PR check.
`ops init --rust --release` writes it from templates, and the check holds it to them:

| File | What it carries |
|------|-----------------|
| `cog.toml` | `from_latest_tag`, `ignore_merge_commits`, `tag_prefix = "v"`, `branch_whitelist = ["main"]`, `skip_ci`, the `cargo set-version {{version}}` pre-bump hook and empty `post_bump_hooks` |
| `dist-workspace.toml` | `ci = "github"`, the shell installer, both linux-gnu targets, `.tar.gz` archives, `publish-jobs = ["./publish-deb-dist"]`, `dispatch-releases = true`, and the settings that make dist's `release.yml` need no hand edits: `github-build-setup`, `[dist.github-action-commits]` and `[dist.github-custom-job-permissions]` |
| `Cargo.toml` | `[profile.dist]` (`inherits = "release"`, `lto = "thin"`), and `[package.metadata.dist] dist = true` when the root package sets `publish = false` |
| `.github/workflows/bump.yml` | A wrapper around forge's `bump.yml` |
| `.github/workflows/publish-deb-dist.yml` | A wrapper around forge's `publish-deb-dist.yml`, with the package's description, first author and homepage (or repository) from `Cargo.toml` |
| `.github/dist-build-setup.yml` | The steps dist's `release.yml` runs before `dist build`: the workspace-pinned toolchain, and pipefail for dist's install step |
| `.github/workflows/release.yml` | Not written by ops: the scaffold runs `dist generate --mode=ci` once the files above exist |
| `mise.toml` | `"github:axodotdev/cargo-dist"` pinned at `dist-workspace.toml`'s `cargo-dist-version`, unless it already pins cargo-dist, so CI (which installs only what `mise.toml` pins) has the `dist` that `foundation-release` runs |
| `.ops.toml` | `"rsvalerio/forge/"` appended to `[lint_actions] allow`, unless an entry already exempts forge (`--rust` alone adds it for `ci.yml`), and the `foundation-release` gate with its `[extend.qa]` entry (see [House gates](#house-gates-in-opstoml)) |

```bash
ops init --rust --release           # write whatever is missing, foundation included
ops init --rust --release --force   # replace them with the templates
ops init --rust --release --check   # the foundation check plus the release config
```

The `.deb` wrapper has the name dist's `release.yml` calls it by: its
`custom-publish-deb-dist` job runs `$/.github/workflows/publish-deb-dist.yml`, which is
what dist generates for `publish-jobs = ["./publish-deb-dist"]`. `publish-deb.yml` is
left for a repo's own package build. ops up to 0.98.1 wrote the wrapper as
`publish-deb.yml` with `"./publish-deb"`, and the check does not accept that name: a
repo that still has it gets two drifts, one of which says to rename. Rename the file,
the `publish-jobs` entry, and the `custom-publish-deb` job in `release.yml` (its name,
its `uses:` path, and its two mentions in `announce`).

### release.yml is plain dist output

`release.yml` is exactly what `dist generate --mode=ci` writes, with no
`allow-dirty = ["ci"]`, so `dist plan` fails whenever the file is not dist's output:
a hand edit, or a `dist-workspace.toml` change without a regeneration. Everything a
forge release needs from it is dist configuration (dist 0.34.0):

| Need | Where it is configured |
|------|------------------------|
| Every action pinned to a commit SHA with a `# vX.Y.Z` comment | `[dist.github-action-commits]`: dist writes the value after `@`, comment included |
| Each custom publish job grants its wrapper exactly what forge's workflow declares | `[dist.github-custom-job-permissions]` (`publish-deb-dist`: `contents: read`; `publish-homebrew`: `contents: read`, for a repo that adds `"./publish-homebrew"` to `publish-jobs`; `publish-ghcr`: `contents: read`, `packages: write`). dist's default, `id-token` and `packages` write, leaves `contents` at none and the call fails |
| Builds use the workspace's `rust-version`, not the runner image's Rust | A step in `.github/dist-build-setup.yml` (`github-build-setup`) |
| A failed dist download fails the build's "Install dist" step | A step in `.github/dist-build-setup.yml` that sets `SHELLOPTS=pipefail` for the job's later bash steps. Not yet proven on a GitHub runner; it goes once dist's step sets pipefail itself |

Two things dist writes are accepted rather than configured. Its custom jobs call the
wrapper as `uses: $/.github/workflows/<name>.yml`, GitHub's self-repository syntax,
which `ops lint-actions` accepts like `./`. They also pass `secrets: inherit`, which
dist offers no way to narrow; `ops lint-actions` accepts it only on such a `$/` call,
where the secrets reach this repository's own wrapper, which forwards to forge only the
secrets it names. No RUSTC_WRAPPER override is needed either: dist's runners do not load
mise, so a wrapper set in `mise.toml` `[env]` never reaches them, and `ops
release-check` fails on one set in `.cargo/config.toml`, which would.

The scaffold runs `dist generate --mode=ci` when `release.yml` is missing, and under
`--force`; when `dist` is not installed it says so and leaves the step to you. Change
the workflow through `dist-workspace.toml` or `.github/dist-build-setup.yml`, then run
`dist generate --mode=ci`. `ops init --rust --release --check` runs `dist plan`, and
reports `release.yml` as drift when it fails or when `dist` is not installed.

**Dependabot.** It cannot move the action pins, since they live in
`dist-workspace.toml`, and a pull request that edits `release.yml` fails `dist
plan`. Exclude the file from its `github-actions` updates:

```yaml
# .github/dependabot.yml
  - package-ecosystem: github-actions
    directory: /
    exclude-paths:
      - .github/workflows/release.yml
```

To move a pin, change its SHA and version comment in `[dist.github-action-commits]` and
regenerate.

The forge workflows are version-pinned, not
SHA-pinned, so `ops lint-actions` needs `allow = ["rsvalerio/forge/"]` under
`[lint_actions]` in `.ops.toml`. The scaffold adds that entry, creating `.ops.toml`
when there is none, and otherwise only appends to the list: the rest of the file is kept,
`--force` included. Run `ops init` first if you want its starter `.ops.toml`, since it
will not overwrite one that exists.

The comparison differs from the foundation's in two ways. Arrays need only hold the
template's items, so more targets, installers or publish jobs are the repo's own. And
some keys are checked by the rules below rather than by value: the cog hooks by what
they run, `cargo-dist-version` against mise's pin, and only `inherits` of
`[profile.dist]`. The action pins in `[dist.github-action-commits]` are the repo's own too.
A wrapper workflow passes when it calls the forge workflow its template calls, and
`.github/dist-build-setup.yml` when it exists, since its steps are the repo's to extend.
`allow-dirty` holding `"ci"` is drift, because it stops `dist plan` checking
`release.yml`.

### Static rules: `ops release-check`

`ops release-check` runs the rules alone, without the template comparison. Each catches
a release that would fail only after the tag, and each message names the fix:

| Location | Fails when |
|----------|------------|
| `Cargo.toml:profile.dist` | `dist-workspace.toml` exists and `[profile.dist]` is missing or does not inherit `release` |
| `cog.toml:pre_bump_hooks` | A hook runs cargo while `.cargo/config.toml` sets `build.rustc-wrapper`, and the hook does not clear it with `env RUSTC_WRAPPER=` |
| `dist-workspace.toml:dist.cargo-dist-version` | It differs from mise.toml's cargo-dist pin (a tool whose name or `[tool_alias]` target ends in `cargo-dist`), or `mise.toml` exists and pins no cargo-dist, so CI has no `dist` |
| `cog.toml:post_bump_hooks` | A hook pushes; forge's bump publishes the commit and tag itself, and rejects such a `cog.toml` |
| `Cargo.toml:package.metadata.dist.dist` | `dist-workspace.toml` exists, the root package sets `publish = false`, and `dist = true` is missing, so dist finds nothing to release |
| `.cargo/config.toml:build.rustc-wrapper` | `dist-workspace.toml` exists and `.cargo/config.toml` sets a rustc wrapper, which dist's release runners do not install; set it in `mise.toml` `[env]` instead |

It is the first step of the Rust stack's default `qa` and `qa-next`, and passes with
nothing to check in a repo with neither `cog.toml` nor `dist-workspace.toml`.
`ops init --rust --release --check` runs the same rules on top of the comparison.

## Service

A repo that ships a long-running binary, such as a web app, also ships it as a container
image and as a service `.deb`. `ops init --rust --service` writes both on top of the
release config, which it implies:

```bash
ops init --rust --service                # release config plus the files below
ops init --rust --service --port 3001    # the port the service listens on (default 8080)
ops init --rust --service --check        # the foundation, release and service checks
```

The service is the root package's binary: its one `[[bin]]`, or the package name. That
name also names the `.deb`, its system user and its unit, so it must be two or more
lowercase letters, digits and hyphens. The settings' prefix is the name upper-cased with
`-` as `_` (`web-app` reads `WEB_APP_LISTEN` and `WEB_APP_DATA_DIR`), so the app reads
its listen address and data directory from those two variables and answers
`GET /healthz` with 200.

| File | What it carries |
|------|-----------------|
| `Dockerfile` | A `rust:<mise pin>-slim-trixie` builder with BuildKit cache mounts, building with the dist profile, a `debian:trixie-slim` runtime, both pinned by digest, a non-root system user (uid 10001), a `/data` volume and a HEALTHCHECK on `/healthz`. `ARG BINARY` picks where the binary comes from: `source` (the default) compiles it in the builder, `dist` copies a prebuilt one from `dist-bin/<app>` in the build context, and BuildKit skips the builder |
| `.dockerignore` | The build context is the workspace sources |
| `.github/workflows/docker.yml` | On every PR, builds the binary on the runner with the dist profile (as the `deb` job does), copies it to `dist-bin/<app>` and runs forge's `image-smoke` on it with `BINARY=dist`, the path the release takes: it builds the image, waits for the HEALTHCHECK and `/healthz` from outside the container; pushes nothing |
| `.github/workflows/publish-ghcr.yml` | A wrapper around forge's `publish-ghcr.yml`, passing `binary: dist` so forge puts the release's own linux binary in `dist-bin/` and builds with `BINARY=dist` instead of compiling again, with `image` from a GitHub `repository` URL and a license label from `license`; `"./publish-ghcr"` is added to dist's `publish-jobs` |
| `packaging/deb/package.yml` | The package spec forge's deb-from-dist reads, shared by the release and CI: `app`, `description`, `maintainer` and `homepage` from `Cargo.toml`, `system-user`, `state-dir`, `systemd-units` and `conffiles` |
| `packaging/deb/<app>.service` | `Type=exec`, the static user, `EnvironmentFile=`, `StateDirectory=`, a sandboxing block and no capabilities |
| `packaging/deb/<app>.env` | The listen address (localhost) and the data directory, a dpkg conffile in `/etc/<app>/` |
| `.github/workflows/publish-deb-dist.yml` | The release wrapper, passing `spec: packaging/deb/package.yml` in place of the package's fields |
| `.github/workflows/ci.yml` | A `deb` job, appended to the jobs `ops init --rust` writes: builds with the dist profile, packages the binary with `deb-from-dist` and the spec, and runs forge's `deb-service-smoke` against `/healthz` (install, start, upgrade, purge) |

The `deb` job is only appended: to a `ci.yml` whose last top-level key is `jobs:` and
that has no job building the package yet. The scaffold refuses anything else before it
writes a file, and the job is then added by hand. `--force` rewrites the files, not the
job or the `publish-jobs` entry.

After the first release, make the ghcr.io package public once: GHCR creates it private
(forge [docs/consuming.md, "publish-ghcr"](https://github.com/rsvalerio/forge/blob/v1/docs/consuming.md#publish-ghcr)).
dist generates the release.yml job that calls the wrapper, `custom-publish-ghcr`, from
the `"./publish-ghcr"` entry the scaffold adds to `publish-jobs`; its permissions
(`contents: read`, `packages: write`) come from `[dist.github-custom-job-permissions]`.

### Check: rules, not values

Once written, the service files are the repo's own: a unit that needs a capability
(`AmbientCapabilities=CAP_NET_RAW` plus its `CapabilityBoundingSet=`), more settings in
the env file, more conffiles in the spec or another healthcheck are not drift. The check
holds them to what would otherwise fail a PR or a release, or let CI test a package the
release does not ship:

| Location | Fails when |
|----------|------------|
| `Dockerfile`, `.dockerignore`, `.github/workflows/docker.yml`, `packaging/deb/package.yml` | Missing |
| `Dockerfile:rust` | No stage builds `FROM rust:<tag>` whose version is mise.toml's rust pin, so the image would build with another toolchain than the gates ran |
| `Dockerfile:digest` | A `FROM` image (not a build stage or `scratch`) has no `@sha256:` digest |
| `Dockerfile:binary` | The Dockerfile lacks the `BINARY` switch: `ARG BINARY` before the first `FROM`, a `binary-source` stage, a `binary-dist` stage that copies from `dist-bin/`, or a stage built `FROM binary-${BINARY}`; the release would compile the service again |
| `.github/workflows/publish-ghcr.yml` | Missing, or does not call forge's `publish-ghcr.yml` |
| `.github/workflows/publish-ghcr.yml:binary` | The wrapper calls forge but does not pass `binary: dist` |
| `dist-workspace.toml:dist.publish-jobs.publish-ghcr` | `publish-jobs` lacks `"./publish-ghcr"`, so the release never publishes the image |
| `packaging/deb/package.yml:description`, `:maintainer` | The spec lacks the key; deb-from-dist fails without it. A `Cargo.toml` with no `authors` scaffolds the maintainer commented out |
| `.github/workflows/publish-deb-dist.yml:spec` | The wrapper does not pass `spec: packaging/deb/package.yml` |
| `.github/workflows/ci.yml:jobs.deb` | `ci.yml` does not use `deb-from-dist` and `deb-service-smoke` with `spec: packaging/deb/package.yml` |

Service locations take [waivers](#waivers) like the others. Only
`ops init --rust --service --check` reports an unused one: `ops foundation`,
`ops release-check` and `ops init --rust --release --check` leave them alone.

## Commit checks

`ops init --rust --commits` keeps secrets and messages that are not conventional commits out
of the history, once in each clone and again in CI. It combines with `--release` and
`--service`.

```bash
ops init --rust --commits           # the foundation plus the files below
ops init --rust --commits --check   # the foundation check plus the rules below
ops hooks                           # once per clone: turn the git hooks on
```

| File | What it carries |
|------|-----------------|
| `.githooks/pre-commit` | Runs `gitleaks` on what is staged |
| `.githooks/commit-msg` | Runs `ops lint-commits --file` on the message |
| `.githooks/pre-push` | Checks nothing itself, see below |
| `.githooks/enable` | The script behind `ops hooks` |
| `.github/workflows/commits.yml` | A wrapper around forge's `commits.yml`, which checks the history for secrets, the new commits, and the pull request's title. It also runs on `edited`, or a title changed after the check would never be checked |
| `.ops.toml` | The commands `hooks`, `commits` (`ops lint-commits`) and `secrets` (`gitleaks`, through `mise exec`, over the history of `HEAD`), and forge's `[lint_actions] allow` entry |
| `mise.toml` | A `gitleaks` pin, when there is none. `--force` replaces the rest of the file and keeps yours |

The hooks run `gitleaks` and `ops` through `mise exec`, so mise must be on `PATH` and the
repo must pin ops 0.108.0 or later. The scaffold does not move an older pin; it lists it as
`todo`. The wrapper uses the same pins. It needs a forge `v1` that has `commits.yml`.

`ops hooks` sets `core.hooksPath` to `.githooks`, and git then stops reading its own hooks
directory, where `ops run-before-commit install` and `ops run-before-push install` write. So
each of the three hooks ends by running the one of the same name there, if there is one.
`ops hooks` refuses when that directory has any other active hook, when `core.hooksPath`
already names another directory, when one of the three hooks is missing or not executable, and
in a project below the top of its git repository, where git would not find `.githooks`. The setting covers the clone's linked worktrees too; one
whose branch has no `.githooks` runs no hook at all.

Neither `commits` nor `secrets` joins `ops qa`: they need the full history, which forge's
rust-ci does not check out. `ops secrets` also scans what a merge of two branches changed
itself, such as a conflict's resolution, which needs git 2.36 or later; of a merge of three or
more only the workflow does. If `ops secrets` reports something that is not a secret, put its
fingerprint in `.gitleaksignore`. A real one must be revoked: it stays in the history.

The files are the repo's own to edit. The check asks only that:

- the four scripts exist, and git can run the three hooks (`.githooks/<name>`);
- `commit-msg` runs `lint-commits`, `pre-commit` runs `gitleaks`, and each hook runs git's own
  (`.githooks/<name>:lint-commits`, `:gitleaks`, `:forward`);
- the workflow calls forge's `commits.yml` (`.github/workflows/commits.yml`) on `edited` too
  (`:edited`);
- the three commands run what the scaffold wrote (`.ops.toml:commands.<name>`, `.program`,
  `.args`);
- `mise.toml` pins `gitleaks` (`mise.toml:tools.gitleaks`) and an ops with `lint-commits`
  (`.githooks/commit-msg:ops`).

Each location can be [waived](#waivers). Only `--commits --check` reports an unused waiver for
one of them, and there a waiver that either check uses is not unused. `foundation-release` does not run this check; a repo that wants it in `ops qa`
adds a command for it.

## Waivers

A deliberate divergence is recorded in `.ops.toml` with its reason:

```toml
[foundation.waivers]
"rustfmt.toml" = "formats with rustfmt defaults until the reformat lands"
"clippy.toml:cognitive-complexity-threshold" = "tightened to 10 to match our guideline"
"Cargo.toml:workspace.lints.clippy.cargo" = "..."
```

A key names a drift location exactly as the check prints it, or a file or table that
contains it. The file part must match in full, so `Cargo` or `deny` covers nothing,
and a table covers only whole keys beneath it: `clippy.toml:allow` does not cover
`clippy.toml:allow-unwrap-in-tests`. Waived drift is still listed, with its reason. A waiver that matches no
drift is reported as `unused` so it can be removed before it hides something.

Release locations take waivers the same way. `ops foundation` reports only the
foundation's unused waivers and `ops release-check` only the release config's, so
neither calls the other's waivers stale; `ops init --rust --release --check` reports
both, and `ops init --rust --service --check` all three. A release waiver that only the template comparison uses, such as one for a
workflow that does not call forge's, is not unused to `ops release-check` either.
