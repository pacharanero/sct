# Agent Instructions

`sct` is a local-first SNOMED CT toolchain: one Rust binary that takes raw RF2 releases and produces NDJSON, SQLite, Parquet, Markdown, FST indexes, embeddings, a FHIR server, an MCP server, and TUI/GUI front-ends. Native SDK, SQLite-backed, FST-backed, and non-semantic MCP query paths run on the user's machine without an external network dependency. Network access is explicit and opt-in for release acquisition, URL codelist imports, and Ollama-backed embedding or semantic search; the current experimental GUI still loads visual assets from public CDNs, with removal tracked by `R38`/`GUI-2`.

This file is the entry point for AI coding agents. Read it before changing anything.

## Read First

- [README.md](README.md) - setup, architecture diagram, feature overview.
- [GOVERNANCE.md](GOVERNANCE.md) - approved Foundation transition and unchanged maintainer authority; transfer gates are in [spec/foundation-transition.md](spec/foundation-transition.md).
- [SAFETY.md](SAFETY.md) - intended use, open hazards and limits of current assurance. Update safety evidence alongside changes to clinical behaviour; do not invent risk acceptance or regulatory approval.
- [spec/roadmap.md](spec/roadmap.md) - planned and in-progress work (the `R##` identifiers are stable references used in commits and conversation). **It holds only unfinished work**: when you ship an item, delete its entry in the same pull request rather than ticking it, and put the shipped detail in the commit message and the relevant `spec/*.md`. There is no `[x]` state.
- [spec/adding-a-command.md](spec/adding-a-command.md) - **how to add a new `sct` subcommand**. Read this before creating any new command.
- [~/code/house-style/AGENTS.md](~/code/house-style/AGENTS.md) - cross-repo standards (Rust CLI shape, commit conventions, GitHub Actions pinning, licensing, `s/` scripts).

## Core Invariants

- **The NDJSON artefact is canonical.** Everything else (SQLite, Parquet, Markdown, FST, embeddings) is derived from it and regenerable. Don't introduce a path that bypasses NDJSON for primary data.
- **Query commands open the DB read-only.** Use `crate::commands::open_db_readonly` (or `crate::commands::refset::open_db` which delegates to it). The only commands that open read-write are `sqlite` (build), `tct` (build), `size` (TCT build after a prompt or explicit `--build-tct`), and `read2 import` (explicit map import); `bench --pipeline` and `trud download --pipeline` orchestrate those approved builders for new derived artefacts. Don't add new read-write openers without a good reason.
- **SPDX headers on every source file.** `SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd` + `SPDX-License-Identifier: AGPL-3.0-or-later`. REUSE compliance is enforced in CI and in the `s/version++` gate.
- **SQL uses bound parameters.** Never interpolate user input into a SQL string via `format!`. The only `format!` SQL sites interpolate compile-time constants (enum-derived keywords like `EXISTS`/`NOT EXISTS`, or `PRAGMA` names) - never user values.
- **Data on stdout, hints on stderr.** Machine-readable output (JSON, YAML, TSV) goes to stdout. Human hints, progress bars, warnings, and "not found" messages go to stderr.
- **Data must not become syntax.** Follow [spec/output-boundaries.md](spec/output-boundaries.md): validate identifiers before syntax-bearing use, encode display values for the actual output context, and use the shared checked codelist writer. Structured values remain lossless. Add adversarial round-trip tests for new output boundaries.
- **One logo, one favicon variant.** `docs/assets/logo/sct-logo.svg` is the canonical mark. `docs/assets/logo/sct-favicon.svg` is the only sanctioned variant, for favicons; [spec/gui.md](spec/gui.md) "Brand mark" records why it exists and where it came from. Don't redraw either or add further variants.
- **Conventional commits.** `feat(area):`, `fix(area):`, `docs:`, `ci:`, `chore(release):`, `test(area):`. The `s/version++` script regenerates the changelog from committed history via git-cliff.

## Workflow

- `s/version++ [patch|minor|major]` - the **one release action**. Gates the tree (fmt + clippy ×3 + tests ×2 + REUSE), bumps `Cargo.toml`, regenerates `CHANGELOG.md`, commits, and pushes. CI auto-tags and publishes (binaries, crates.io, Homebrew/Scoop/AUR). Never tag locally.
- After a release has published successfully, post a plain-English reply to the [`sct` CHANGELOG and release announcements](https://openhealthhub.org/t/sct-changelog-and-release-announcements/3033) topic using `dsc topic reply openhealthhub 3033 <file>` (`dsc` is the Discourse CLI; dry-run first with `--dry-run`) - not the browser. This is a manual post-release step; `s/version++` does not publish it. Format:
  - First line is an H2 with the version, e.g. `## \`sct\` v0.22.0`.
  - User-facing highlights as a short bullet list - plain English, no internal `R##` identifiers.
  - One link to the GitHub release/changelog compare.
  - One link to the docs site's Installation section rather than separate links per channel (crates.io, Homebrew, AUR, ...) - a single link is easier to keep current as channels change: `https://pacharanero.github.io/sct/#install`.

  Example:

  ```markdown
  ## `sct` v0.22.0

  Released 2026-08-07. [Release notes](https://github.com/pacharanero/sct/releases/tag/v0.22.0) · [compare v0.21.0...v0.22.0](https://github.com/pacharanero/sct/compare/v0.21.0...v0.22.0)

  **Highlights:**

  - `sct codelist export --format ecl` - export a codelist's active members as a compact, exact ECL expression, round-tripping cleanly with `sct codelist add --ecl`.
  - New SNOMED CT primer in the docs, and a new FST/search-internals diagram.
  - `sct trud` downloads are now fsync'd before being persisted.
  - `sct serve` now warns when bound to a non-loopback address.

  **Install/upgrade:** see the [Installation guide](https://pacharanero.github.io/sct/#install).
  ```
- `s/docs` - serve the Zensical docs site locally.
- `s/install` installs the CLI. `s/install-hooks` opts this clone into the tracked pre-commit hook.
- `s/build`, `s/test` and `s/lint` wrap release builds, tests and the fast formatting/Clippy checks. See [developer scripts](s/README.md) and run the full checks below before committing.

## Before Every Commit

After completing and validating a coherent parcel of work, commit it without waiting for a separate request. Do not push unless the user explicitly requests it.

Sign off new contribution commits with `git commit -s` under the [DCO policy](CONTRIBUTING.md#developer-certificate-of-origin). Preserve existing SPDX copyright holders during Foundation onboarding; no bulk attribution rewrite is authorised.

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo clippy --features serve --all-targets -- -D warnings
cargo clippy --features dmwb --all-targets -- -D warnings
cargo clippy --manifest-path python/Cargo.toml --all-targets -- -D warnings
cargo test
cargo test --features serve
reuse lint
```

CI also runs a blocking RustSec audit of all three lockfiles, Windows checks, a FHIR conformance gate and report-only coverage. `s/version++` isolates `SCT_DATA_HOME` so ambient local databases can't mask environment-dependent failures.

## Scheduled runs

Follow [the nightly runbook](spec/nightly.md) at the verified remote default-branch commit. For scheduled runs only, the maintainer authorises the PR triage described there and, under [section 4](spec/nightly.md#4-fallback-work), pushing a fresh task branch and opening one PR for human review. An empty queue allows one eligible maintenance task or small, specified feature. Never approve or merge the bot's own work.

## Adding a New Command

Read [spec/adding-a-command.md](spec/adding-a-command.md) before creating any new subcommand. It covers:

- Checking for existing similar functionality (aliases, subcommands, shared query helpers).
- The `src/commands/<name>.rs` file structure (module docs, `Args` struct, `run()` function).
- Wiring into `src/main.rs` and `src/commands/mod.rs`.
- Naming conventions, aliases (including multi-name aliases for commands known by different names), and how to fit the new name alongside existing command names.
- `--format`/`OutputFormat`, `--db`/`tilde_pathbuf`, `ProvenanceFlags`, and stdin `-` conventions.
- Shell completions (clap-generated, but you need to verify coverage).
- Help-text quality (every `#[arg]` and `#[command]` doc comment is the `--help` text).

## Assurance

- **Verify repository freshness before triage or recovery.** Run `git fetch origin`, compare local `HEAD` and `origin/main` with GitHub's current branch SHA (`gh api repos/pacharanero/sct/branches/main --jq .commit.sha`), and record any mismatch. An older local checkout or tracking ref is not evidence that remote history was deliberately rewound. Before recovering "unpushed" commits, check patch equivalence with `git cherry` and `git range-diff` against the fetched remote history; different commit IDs can contain already-published work. If the remote cannot be verified or the states disagree, report the discrepancy rather than replaying commits onto an assumed base or removing previously merged features.
- **Fix the class, not just the instance.** Follow the [house-style directive](https://github.com/pacharanero/house-style/blob/main/agents.md#fix-the-class-not-just-the-instance) (local copy: `~/code/house-style/agents.md`). For `sct`, trace sibling commands, alternative input/output formats, and CLI/SDK/MCP/GUI/FHIR callers; use [spec/output-boundaries.md](spec/output-boundaries.md) for data-to-syntax fixes.
- Review the diff and validation results after agent changes.
- For SQL query logic, validate against the committed synthetic RF2 fixture in `tests/fixtures/rf2/` (the `build()` helper in `tests/end_to_end.rs` builds a real DB from it).
- Agent-generated tests must not be the sole basis for accepting query-result correctness - cross-check against a known concept (e.g. 22298006 = Myocardial infarction, 46635009 = Type 1 diabetes mellitus).

## Approval Required

Ask before publishing releases (`s/version++`), deleting branches, force-pushing, changing secrets, or taking externally visible actions outside the scope authorised above. Do not merge your own PRs unless explicitly instructed. The nightly bot's only merge permission is for eligible Dependabot updates under [section 1](spec/nightly.md#1-dependabot).
