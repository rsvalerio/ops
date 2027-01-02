# Contributing to ops

Thanks for taking the time to contribute. Bug reports, ideas, docs fixes and code
are all welcome. This guide covers how to ask, how to report, and how to get a
change merged.

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md). By taking
part you agree to uphold it.

## Table of Contents

- [I have a question](#i-have-a-question)
- [Reporting bugs](#reporting-bugs)
- [Suggesting enhancements](#suggesting-enhancements)
- [Your first code contribution](#your-first-code-contribution)
  - [Development setup](#development-setup)
  - [Making a change](#making-a-change)
  - [Quality gates](#quality-gates)
- [Comments](#comments)
- [Commit messages](#commit-messages)
- [Pull requests](#pull-requests)
- [Releases](#releases)
- [AI coding agents](#ai-coding-agents)

## I have a question

Read the [README](README.md) and the [docs](docs/) first. If they do not answer
it, search the [issues](https://github.com/rsvalerio/ops/issues), then open a
new one with as much context as you can: what you ran, what you expected, and
your `ops --version`, OS and stack.

## Reporting bugs

Please do not report security vulnerabilities in public issues. Follow
[SECURITY.md](SECURITY.md) instead.

For any other bug, open an [issue](https://github.com/rsvalerio/ops/issues/new) with:

- `ops --version`, your OS and architecture, and how you installed `ops`
- the detected stack, and the relevant `.ops.toml` snippet if you have one
- the exact command, what happened, and what you expected
- output from a re-run with `-v` / `--verbose` if a step failed

A minimal reproduction, such as a small repository or a config and one command,
makes the fix much faster.

## Suggesting enhancements

Open an [issue](https://github.com/rsvalerio/ops/issues/new) that describes the
problem before the solution: what you are trying to do, how you do it today, and
why that falls short. `ops` is deliberately opinionated, so explain how the
change fits a stack's defaults, or why it belongs in `.ops.toml` instead.

## Your first code contribution

### Development setup

The repository gates itself with `ops`. [mise](https://mise.jdx.dev) installs the Rust
toolchain, the released `ops` and the gate tools that `mise.toml` pins:

```bash
git clone https://github.com/rsvalerio/ops.git
cd ops
mise trust
mise install
```

The gates and the git hooks look for these tools on `PATH`, where `mise install` does not put
them: [activate mise](https://mise.jdx.dev/getting-started.html#activate-mise) in your shell, or
add its [shims](https://mise.jdx.dev/dev-tools/shims.html) directory to `PATH`.

Run your checkout with `cargo ops <subcommand>`, an alias for `cargo run` with all features,
rather than installing it. Plain `ops` is the pinned release, the one CI runs.

- It builds with `--locked`, as the gates do. After a manifest change, run `cargo check` first to
  update `Cargo.lock`, and commit it.
- To clean, run `cargo clean`. `cargo ops clean` deletes the binary it runs from, so any step
  after it fails.

Without mise, install every tool under `[tools]` in `mise.toml`, at the version it names, and
have them on `PATH`.

Optionally, install the git hooks so the commit and push gates run
automatically:

```bash
ops run-before-commit install
ops run-before-push install
```

### Making a change

- Branch from `main` with a conventional prefix, such as `feat/…`, `fix/…` or `docs/…`.
- Keep the change focused: touch only what the change needs, and prefer
  the existing patterns in the code over new abstractions.
- Put tests next to the code they cover (`#[cfg(test)] mod tests`), and add or
  update tests for new behavior.
- Update the docs when behavior changes. The README stays short;
  [docs/configuration.md](docs/configuration.md) and
  [docs/commands.md](docs/commands.md) hold the reference.
- Lint levels live in `[workspace.lints]` in the root `Cargo.toml`. To silence
  a lint, follow [docs/clippy.md](docs/clippy.md).

### Quality gates

Run both gates before you push; CI runs the same checks:

```bash
cargo ops verify   # check-only: fmt, whitespace, clippy, build, doc (cargo ops verify-fix repairs)
cargo ops qa       # release-check, deps, test, test-doc, sec, release-lint, default-features, msrv-install
```

Without `ops`, these cargo commands cover the format, lint and test legs only:

```bash
cargo fmt
cargo clippy --all-targets --workspace -- -D warnings
cargo nextest run --workspace --all-features
cargo test --workspace --doc
```

The dependency and security checks have no single cargo equivalent, so run
`ops deps` and `ops sec` for those.

## Comments` down, into a repository's
contributor docs. Everything else points here rather than restating it.

## Comments

A comment earns its place by saying something the code cannot. Every comment is read, and
paid for in tokens, each time a person or an agent opens the file, so a comment that
restates the code costs more than it returns.

### Keep

- **The non-obvious why**: an invariant the types do not enforce, a security property,
  an ordering or concurrency constraint, why a value is what it is and what breaks if it
  changes.
- **A version floor together with the API that needs it**: `// needs tokio 1.38: JoinSet::spawn_blocking`.
- **A one-line summary on public items**, plus `# Errors`, `# Panics` and `# Safety` sections
  where they apply. `// SAFETY:` on every `unsafe` block.
- **Tooling headers and markers**: generated-file headers, `@generated`, template headers a
  tool writes, lint suppressions with their reason.
- **Instructions in example configs**: the comments that tell a user what to change.
- **A `TODO` that names a tracking task.** A bare `TODO` is either done now or filed.

### Cut

- **History**: "used to", "was considered and rejected", "moved from", "renamed", dated
  "reviewed state" notes. Git log and the PR hold history.
- **Arguments with a reviewer**: "checked rather than assumed", "this is intentional",
  "not a bug". Answer the reviewer in the review thread; if a reader needs the reason, state
  the reason, not the defence.
- **Restatement** of a clear name, signature or the next line: `/// Returns the user id.`
  on `fn user_id()`.
- **Duplicated cross-references**: the same rationale repeated at every call site. Say it
  once, where the constraint lives.
- **Lists that go stale**: callers, tests that cover this, cases handled elsewhere, files
  that also change. Tools find callers; lists rot.
- **User and operator prose**: how to deploy, configure or operate the system. It goes to
  the docs or the book, and a module doc links to it.

### Length

A rationale that is still needed fits in 1–3 lines. If it does not, it becomes a design
note or a decision record under the docs, and the comment is one line that links to it.

### Before writing one

Ask three questions. Would a competent reader of this code miss it? Does it say *why*
rather than *what*? Will it still be true after the next refactor of the code around it?
Write it only if all three are yes.

## Commit messages

Commits follow [Conventional Commits](https://www.conventionalcommits.org/),
because the release version and the changelog are generated from them:

```text
<type>(<scope>): <description>
```

| Type | Use it for | Release |
|------|-----------|---------|
| `feat` | a new feature | minor |
| `fix` | a bug fix | patch |
| `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`, `style` | everything else | none |

The scope is the affected area, such as `cli`, `runner`, `about` or `backlog`.
Mark a breaking change with `!` (`feat(config)!: …`) and a `BREAKING CHANGE:`
footer. Put the `!` in the PR title too; see
[docs/releasing.md](docs/releasing.md) for why.

## Pull requests

- Open the PR against `main` and describe what changed and why.
- `main` is protected: the CI checks must pass, review threads must be
  resolved, and commits must be signed.
- An automated review (CodeRabbit) comments on every PR. Address its findings,
  or reply with the reason you are not taking one.

## Releases

You do not cut releases by hand. When a `feat` or `fix` lands on `main`, the
Bump workflow updates the version and `CHANGELOG.md`, tags the release, and
triggers the release build. That build publishes binaries, the shell installer,
the Homebrew formula and the apt packages. See
[docs/releasing.md](docs/releasing.md).

## AI coding agents

Agents follow [AGENTS.md](AGENTS.md), which extends this guide with the
repository's working rules and code map.
