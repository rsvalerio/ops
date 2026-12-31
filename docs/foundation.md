# Rust foundation

ops is the single source for the config every Rust repo starts from:

| File | What it carries |
|------|-----------------|
| `clippy.toml` | Complexity thresholds, short-ident allow list, and the four `allow-*-in-tests` keys |
| `deny.toml` | The cargo-deny baseline: advisory DB, permissive license allow list, bans, sources |
| `rustfmt.toml` | Stable rustfmt settings (`max_width = 100`, `use_small_heuristics = "Max"`) |
| `.config/nextest.toml` | `leak-timeout = "2s"` and a `ci` profile that writes a JUnit report |
| `mise.toml` | The tool pins CI and laptops share, at forge's versions: the Rust toolchain (with `rustfmt,clippy`), ops (pinned to the ops that scaffolds the file; the check takes 0.111.0 or later, the first release with every gate as a default), cargo-deny, cargo-machete, cargo-nextest, cargo-edit, trivy, gitleaks and cargo-llvm-cov, plus the `[tool_alias]` entries mise's registry lacks |
| `Cargo.toml` | The lint policy: `[workspace.lints]` (or `[lints]` for a single package), plus `[lints] workspace = true` in every member |
| `.github/workflows/ci.yml` | A wrapper around forge's `rust-ci.yml`: push and pull_request on `main` (ignoring `.backlog/**`), read-only permissions, a concurrency group that cancels superseded PR runs, and one `rust` job that runs `ops verify` and `ops qa` |
| `.ops.toml` | `"rsvalerio/forge/"` appended to `[lint_actions] allow`, unless an entry already exempts forge, and the [release gate](#house-gates-in-opstoml) under `--release` or `--service` |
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
(see [Release config](#release-config)), `--rust --service` adds the service config on top
of that, and `--rust --service --container` its container image (see [Service](#service)).
Run `ops init` separately for `.ops.toml`.

`--commits`, with any of them, also writes `.github/workflows/commits.yml`: a wrapper around
forge's `commits.yml`, which scans for secrets and runs `ops lint-commits` on a pull request's
commits and title, with the ops and gitleaks `mise.toml` pins. It is opt-in, so no check asks
for it. For the same checks before a push, see `ops run-before-commit` and the other git hooks
in [commands.md](commands.md).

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

Most house gates are Rust stack defaults, so `.ops.toml` does not name them: `release-lint`,
`default-features` and `msrv-install` in `qa`, `lint-actions` in `verify`, and `--locked`
on every cargo command once there is a `Cargo.lock` (`cargo new` writes none: run
`cargo generate-lockfile` and commit it). A repo that cannot take one says why in
[`[skip.<name>]`](configuration.md#skipping-steps-of-a-default).

Entries an older `ops init --rust` wrote for them can be deleted once `mise.toml` pins
ops 0.111.0 or later, which has the defaults; until then CI needs them. `[extend.qa]` entries
left in place do no harm: `qa` runs each gate once. A repo that declares its own
`[commands.qa]` replaces the default and gets none of this: keep the three gates in its list,
unless it also names `qa-next`, which already runs them. A waiver for one is reported as unused.

One gate stays in `.ops.toml`, because only a repo with the release config has it to
check. `ops init --rust --release` and `--service` write it from
`extensions-rust/foundation/templates/ops-gates.toml`: `foundation-release` runs
`ops init --rust --release --check`, or `--service --check` in a repo scaffolded with
`--service` (`--service --container --check` with an image), so a lost service file fails
`ops qa` too. It is added to `[extend.qa]
commands`, which is only ever added to. An existing command is kept; `--force` rewrites
its keys.

The check reports these locations, each of which can be waived:

- `.ops.toml:cargo.locked` when `.ops.toml` or an `.ops.d` fragment sets it to anything but
  `true`; `--force` sets it back;
- `.ops.toml:commands.foundation-release` when the command is missing, and its
  `.program` or `.args` when it runs something else (its `help` and `category` are the
  repo's own);
- `.ops.toml:extend.qa.commands.foundation-release` when neither `[extend.qa] commands`
  nor a redeclared `[commands.qa] commands` names it.

`foundation-release` is checked only by `ops init --rust --release --check`, which takes
any of the three forms, and by `ops init --rust --service --check`, which requires one of the
`--service` ones, and the `--container` one when it runs with `--container`. `ops init --rust --service` rewrites a `foundation-release` that still runs the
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
| `dist-workspace.toml` | `ci = "github"`, the shell installer, both linux-gnu targets, `.tar.gz` archives, `publish-jobs = ["./publish-deb-dist"]`, `dispatch-releases = true`, and the settings that make dist's `release.yml` need no hand edits: `github-build-setup`, `[dist.github-action-commits]` and `[dist.github-custom-job-permissions]` |
| `Cargo.toml` | `[profile.dist]` (`inherits = "release"`, `lto = "thin"`), and `[package.metadata.dist] dist = true` when the [released package](#the-released-package) sets `publish = false` |
| `.github/workflows/bump.yml` | A wrapper around forge's `bump.yml` |
| `.github/workflows/publish-deb-dist.yml` | A wrapper around forge's `publish-deb-dist.yml`, with the package's description, first author and homepage (or repository) from `Cargo.toml` |
| `.github/dist-build-setup.yml` | The steps dist's `release.yml` runs before `dist build`: the workspace-pinned toolchain, and pipefail for dist's install step |
| `.github/workflows/release.yml` | Not written by ops: the scaffold runs `dist generate --mode=ci` once the files above exist |
| `mise.toml` | `"github:axodotdev/cargo-dist"` pinned at `dist-workspace.toml`'s `cargo-dist-version`, unless it already pins cargo-dist, so CI (which installs only what `mise.toml` pins) has the `dist` that `foundation-release` runs |
| `.ops.toml` | `"rsvalerio/forge/"` appended to `[lint_actions] allow`, unless an entry already exempts forge (`--rust` alone adds it for `ci.yml`), the `foundation-release` gate with its `[extend.qa]` entry (see [House gates](#house-gates-in-opstoml)), and an empty `[bump]`, which makes [`ops bump`](configuration.md) the release engine; one that exists is kept, `--force` included |

```bash
ops init --rust --release           # write whatever is missing, foundation included
ops init --rust --release --force   # replace them with the templates
ops init --rust --release --check   # the foundation check plus the release config
```

### `ops bump` or cocogitto

forge's bump runs `cog` where there is a `cog.toml`, and `ops bump` where there is none and
`.ops.toml` has `[bump]`. The check follows the same rule: a `cog.toml` is held to the hooks and
keys forge needs, whether or not there is a `[bump]`, and without one a missing `[bump]` is drift
at `.ops.toml:bump`. Deleting `cog.toml` is what switches a repo, so the scaffold never deletes
it: it adds `[bump]` beside it and says so. When switching, move `[commit_types]` to
`[bump.types]` and the changelog's `authors` to `[bump.authors]`, and leave the
`cargo set-version` hook out, since `ops bump` sets the version itself.

### The released package

The root package, or in a virtual workspace the member with a binary. With several, it is the one
dist would release: published, or with `[package.metadata.dist] dist = true`. The scaffold sets
that key in the member's own `Cargo.toml` and takes the `.deb`'s description, author and homepage
from it. When every member with a binary sets `publish = false`, the check reports
`Cargo.toml:package.metadata.dist.dist` and names them, since only you know which to ship. ops expands only `<dir>/*` member globs: with any other, it
cannot tell what dist releases, so the check skips this rule and `--service` asks you to list the
members one by one.

### Another apt repository

forge publishes the `.deb` to `rsvalerio/apt`. With `--apt-repository <owner>/<name>` the
`publish-deb-dist.yml` wrapper passes `apt-repository` and `owner`, which scopes the App token:

```bash
ops init --rust --release --apt-repository valycorp/apt
```

An existing wrapper is kept without `--force`. The check leaves both inputs to the repo.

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
| `.ops.toml:bump` | It is not a table, or forge's `bump.yml` is called with neither a `cog.toml` nor a `[bump]` to pick an engine from |
| `.ops.toml:bump.pre_hooks` | There is no `cog.toml` and a hook runs `cargo set-version`, which `ops bump` has done already and the bump runner cannot run |
| `<package>/Cargo.toml:package.metadata.dist.dist` | `dist-workspace.toml` exists, the [released package](#the-released-package) sets `publish = false` without `dist = true`, or sets `dist = false`, so dist finds nothing to release |
| `.cargo/config.toml:build.rustc-wrapper` | `dist-workspace.toml` exists and `.cargo/config.toml` sets a rustc wrapper, which dist's release runners do not install; set it in `mise.toml` `[env]` instead |

It is the first step of the Rust stack's default `qa` and `qa-next`, and passes with
nothing to check in a repo with none of `cog.toml`, `dist-workspace.toml` and `[bump]`.
`ops init --rust --release --check` runs the same rules on top of the comparison.

## Service

A repo that ships a long-running binary, such as a web app, ships it as a service `.deb`, and
with `--container` as a container image too. `ops init --rust --service` writes the first on
top of the release config, which it implies:

```bash
ops init --rust --service                # release config plus the service .deb
ops init --rust --service --container    # and the container image
ops init --rust --service --port 3001    # the port the service listens on (default 8080)
ops init --rust --service --check        # the foundation, release and service checks
```

The check covers the image's files only with `--container`, so the `foundation-release` gate of a
repo that ships one passes it too. Up to ops 0.113.0 `--service` covered both: there,
`--service --check` now fails with a drift that says to run
`ops init --rust --service --container`, which adds the flag to the gate. `--service --force` refuses such a repo, since it would stop
publishing the image. Both forms, and a release check with no `cog.toml`, need ops 0.114.0, and
the check holds the `mise.toml` pin to it.

The service is the [released package](#the-released-package)'s binary: its one `[[bin]]`, or the package name. That
name also names the `.deb`, its system user and its unit, so it must be two or more
lowercase letters, digits and hyphens. The settings' prefix is the name upper-cased with
`-` as `_` (`web-app` reads `WEB_APP_LISTEN` and `WEB_APP_DATA_DIR`), so the app reads
its listen address and data directory from those two variables and answers
`GET /healthz` with 200.

The first four files, and the `publish-jobs` entry, are the image's: only `--container` writes them.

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
| `packaging/deb/package.yml` | Missing |
| `Dockerfile`, `.dockerignore`, `.github/workflows/docker.yml` | Missing, with `--container` |
| `Dockerfile:rust` | No stage builds `FROM rust:<tag>` whose version is mise.toml's rust pin, so the image would build with another toolchain than the gates ran |
| `Dockerfile:digest` | A `FROM` image (not a build stage or `scratch`) has no `@sha256:` digest |
| `Dockerfile:binary` | The Dockerfile lacks the `BINARY` switch: `ARG BINARY` before the first `FROM`, a `binary-source` stage, a `binary-dist` stage that copies from `dist-bin/`, or a stage built `FROM binary-${BINARY}`; the release would compile the service again |
| `.github/workflows/publish-ghcr.yml` | Missing, or does not call forge's `publish-ghcr.yml` |
| `.ops.toml:commands.foundation-release.args` | Without `--container`: the repo has the `publish-ghcr.yml` wrapper or its `publish-jobs` entry, so its image's files would go unchecked |
| `.github/workflows/publish-ghcr.yml:binary` | The wrapper calls forge but does not pass `binary: dist` |
| `dist-workspace.toml:dist.publish-jobs.publish-ghcr` | `publish-jobs` lacks `"./publish-ghcr"`, so the release never publishes the image |
| `packaging/deb/package.yml:description`, `:maintainer` | The spec lacks the key; deb-from-dist fails without it. A `Cargo.toml` with no `authors` scaffolds the maintainer commented out |
| `packaging/deb/package.yml:app` | The spec names a binary the [released package](#the-released-package) does not build, as after a rename, or the package builds none |
| `.github/workflows/publish-deb-dist.yml:spec` | The wrapper does not pass `spec: packaging/deb/package.yml` |
| `.github/workflows/ci.yml:jobs.deb` | `ci.yml` does not use `deb-from-dist` and `deb-service-smoke` with `spec: packaging/deb/package.yml` |

Service locations take [waivers](#waivers) like the others. Only
`ops init --rust --service --check` reports an unused one: `ops foundation`,
`ops release-check` and `ops init --rust --release --check` leave them alone, and so does
`--service --check` without `--container` for the image's.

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
