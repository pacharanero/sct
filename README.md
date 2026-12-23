<p align="center">
  <img src="docs/assets/logo/sct-logo.svg" width="288" alt="sct logo">
</p>

A local-first SNOMED CT toolchain. Turn an RF2 release into a searchable database, build codelists and run a FHIR terminology server on your own machine.

**[Install](#installation) · [Quick start](#quick-start) · [Documentation](https://pacharanero.github.io/sct/)**

Install on macOS or Linux, then check the installed version:

```sh
curl -fsSL https://raw.githubusercontent.com/pacharanero/sct/main/install.sh | sh
sct --version
```

For [Windows](#shell-one-liners) and other installation options, see [Installation](#installation). The [quick start](#quick-start) uses your own licensed SNOMED CT release. Core builds and native queries work offline; downloads, URL imports and Ollama-backed features use the network.

**FHIR R4 interoperability:** `sct serve` v0.31.0 passed 593 of 597 executed HL7 general terminology tests (99.3%) and all 103 SNOMED CT ECL tests on the licensed test subontology. The HL7 Validator found no structural errors in eight sample responses. [Test versions, four failures and limits of the evidence](docs/fhir-conformance-benchmarks.md).

```mermaid
flowchart TD
    TRUD(["NHS TRUD API"]) -->|"sct trud download"| RF2["RF2 Snapshot release"]
    RF2 -->|"sct ndjson"| N[("canonical NDJSON artefact")]

    N -->|"sct sqlite"| DB[("snomed.db · SQL + FTS5<br/>+ transitive closure (sct tct)")]
    N -->|"sct parquet"| PQ[("snomed.parquet")]
    N -->|"sct markdown"| MD["snomed-concepts/"]
    N -->|"sct embed"| AR[("snomed-embeddings.arrow")]

    DB --> QUERY["sct lexical · lookup · ecl<br/>refset · map · diagram · codelist"]
    N -->|"sct fst"| FST[("snomed.fst · FST index")]
    FST --> SAYT["sct sayt · search-as-you-type"]
    DB --> SERVE["sct serve · FHIR R4 server"]
    DB --> MCP["sct mcp · LLM tool use"]
    AR --> SEM["sct semantic · vector search"]
    PQ --> DUCK["DuckDB / pandas / Polars"]
    MD --> RAG["RAG / LLM file reading"]
```

Plus `sct diff` (compare two NDJSON releases), `sct info` (inspect any artefact), `sct cite` (cite the terminology source, local derived artefact, and software), and `sct gui` / `sct tui` for visual, point-and-click exploration.

The canonical NDJSON artefact at the centre is stable, versionable, and greppable. The main file contains concepts. `--refsets all` adds companion streams for payload refsets, history and OWL expressions when the source files are present. The main header identifies each companion. All other outputs can be regenerated from this bundle.

---

## Why is this needed?

`sct` joins the relatively incomprehensible RF2 files into a canonical concept NDJSON stream, with companion NDJSON only when payload or history refsets are requested. For the UK Monolith Edition the concept file is over 1 GB but it was still possible to load into VSCode to get a feel for the data structure, which is something that is impossible with the original RF2 files. This also means you can use standard tools like `jq` or `ripgrep` to query the data without needing a custom server or API.

SNOMED CT is distributed as RF2 - a set of tab-separated files that require joining across multiple tables to get anything useful. The entire healthcare industry relies on remote terminology servers for this, with the overhead of network calls and REST APIs. `sct` performs the join once creating an NDJSON artefact, and produces standard files you can query locally with `sqlite3`, `duckdb`, `jq`, `ripgrep`, or an LLM. No server, no API key, no network.

## Speed comparison

| Operation | `sct` 0.29.0 | Snowstorm Lite 2.5.0 | Result |
|---|---:|---:|---:|
| Clean UK Monolith import to a queryable store | 57.75 s | 702.76 s | `sct` 12.2x faster |
| FHIR concept lookup | 5.2 ms | 9.5 ms | `sct serve` 1.8x faster |
| FHIR text search (10 results) | 5.0 ms | 11.9 ms | `sct serve` 2.4x faster |
| FHIR direct children | 4.9 ms | 8.4 ms | `sct serve` 1.7x faster |
| FHIR subsumption | 5.2 ms | 38.8 ms | `sct serve` 7.5x faster |

Measured on the same Lenovo laptop against the same 837,930-concept UK Monolith 42.3.0 release. The clean import row compares `sct ndjson` plus `sct sqlite` with Snowstorm Lite's package loader; adding `sct`'s optional 11.6-million-row transitive closure brings its build to 93.52 s, still 7.5x faster. FHIR rows compare both servers over loopback using 20 measured runs after 5 warmups. Snowstorm ran with an 8-16 GiB Java heap and completed the full import with an 8.78 GiB container memory peak; `sct` peaked at 3.88 GiB. See the [full methodology, historical results, conformance limitations, and raw evidence](docs/benchmarks.md#snowstorm-lite-comparison).

---

## Installation

Prebuilt binaries are published for Linux (x86_64, aarch64), macOS (Apple Silicon, Intel), and Windows (x86_64) on every release, with SHA-256 checksums you can verify against the `SHA256SUMS` file on the [Releases page](https://github.com/pacharanero/sct/releases).

### Shell one-liners

**macOS / Linux:**

```bash
curl -fsSL https://raw.githubusercontent.com/pacharanero/sct/main/install.sh | sh
```

**Windows (PowerShell):**

```powershell
iwr -useb https://raw.githubusercontent.com/pacharanero/sct/main/install.ps1 | iex
```

Both installers auto-detect your OS and architecture, download the matching binary, verify its SHA-256 checksum against the published `SHA256SUMS`, and install to `~/.local/bin` (macOS / Linux) or `%LOCALAPPDATA%\sct\bin` (Windows). Override the destination with `SCT_INSTALL_DIR`, or pin a specific version with `SCT_VERSION=v0.3.9`.

### Homebrew (macOS and Linux)

```bash
brew tap pacharanero/tap
brew install sct
```

### Arch Linux ([AUR](https://aur.archlinux.org/packages/sct-rs-bin))

```bash
yay -S sct-rs-bin
```

### Scoop (Windows)

```powershell
scoop bucket add pacharanero https://github.com/pacharanero/scoop
scoop install sct
```

### Cargo

If you already have a Rust toolchain (via [rustup](https://rustup.rs), stable 1.89+):

```bash
# Compile from crates.io
cargo install sct-rs
```

Or, if you have the [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall) plugin installed (it is not bundled with `cargo` itself), grab a prebuilt binary instead of compiling from source:

```bash
# One-time: install the binstall plugin (or follow the one-liner installers in its README)
cargo install cargo-binstall

# Then install sct without compilation
cargo binstall sct-rs
```

### Nix

With [Nix](https://nixos.org) and flakes enabled, run `sct` straight from the repository without installing it, add it to your profile, or drop into a dev shell:

```bash
# Run without installing anything
nix run github:pacharanero/sct -- lookup 22298006

# Install into your profile
nix profile install github:pacharanero/sct

# Dev shell with the Rust toolchain, for hacking on sct
nix develop github:pacharanero/sct
```

### Build from source

```bash
git clone https://github.com/pacharanero/sct
cd sct
cargo install --path .                   # default build: core commands + sct serve + sct tui
cargo install --path . --features gui    # add the browser UI (sct gui)
cargo install --path . --features dmwb   # add the NHS DMWB .mdb reader (sct dmwb)
cargo install --path . --features full   # everything: serve + tui + gui + dmwb + diagram SVG
```

| Feature | Default? | What it adds | Extra dependencies |
|---|---|---|---|
| `serve` | yes | FHIR R4 terminology server (`sct serve`) | `axum`, `tokio` |
| `tui` | yes | Interactive terminal UI - powers both `sct tui` and the live `sct sayt` view | `ratatui`, `crossterm` |
| `gui` | opt-in | Browser-based graph UI (`sct gui`) | `axum`, `tokio`, `open` |
| `dmwb` | opt-in | Read NHS Data Migration Workbench `.mdb` files (`sct dmwb`) | `jetdb` |
| `diagram-svg` | opt-in | Built-in SVG output for `sct diagram` | `layout-rs` |
| `full` | opt-in | Everything: `serve` + `tui` + `gui` + `dmwb` + `diagram-svg` | all of the above |

Every other subcommand (RF2 conversion, SQLite/Parquet/Markdown/Arrow, search, ECL, maps, codelists, MCP, diff, info…) is always compiled in. Only a `--no-default-features` build - such as the headless Docker server image - drops `serve` and `tui`.

### Manual download

Grab the appropriate archive from the [Releases page](https://github.com/pacharanero/sct/releases), verify its SHA-256 against `SHA256SUMS`, extract, and drop `sct` somewhere on your `PATH`.

---

## Quick start

```bash
# 1. Download a distribution of SNOMED CT
#    UK:            https://isd.digital.nhs.uk/ → Monolith Edition, RF2: Snapshot
#                   (free under NHS England national licence - access is immediate)
#                   NB: You need to Subscribe to a release before you can see the Download option 🤯
#    International: https://mlds.ihtsdotools.org/ (allow up to a week for approval)

# 2. Convert RF2 → NDJSON (~52s for 837,930 concepts)
#    Pass the .zip directly - no manual extraction needed
sct ndjson --rf2 SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z.zip
# ✓  837,930 concepts written → snomedct-monolithrf2-production-20260311t120000z.ndjson

# 3. Load into SQLite with FTS5
#    The release name carries through - every build command names its output
#    after its input, and prints the name it chose
sct sqlite --ndjson snomedct-monolithrf2-production-20260311t120000z.ndjson
# ✓  Output: snomedct-monolithrf2-production-20260311t120000z.db

# 4. Query with standard tools - no custom binary needed
sqlite3 snomedct-monolithrf2-production-20260311t120000z.db \
  "SELECT id, preferred_term FROM concepts_fts WHERE concepts_fts MATCH 'heart attack' LIMIT 5"

# 5. Start the MCP server for Claude Desktop
#    No --db needed: sct discovers the database you just built
sct mcp
```

UK users can automate steps 1–3 with a single command once the [TRUD API integration](docs/commands/trud.md) is set up. Store your TRUD API key once, then download and build in one go:

```bash
sct trud auth < my-trud-key.txt              # one-time: verifies and saves the key
sct trud download --edition uk_monolith --pipeline
```

Or, on a fresh VPS with Docker installed, run the FHIR terminology server from
this checkout - `sct` plus a [Caddy](https://caddyserver.com) reverse proxy for
automatic HTTPS:

```bash
cp .env.example .env
$EDITOR .env   # set TRUD_API_KEY, and DOMAIN for real HTTPS
docker compose up -d --build
```

The first boot downloads the configured TRUD edition, builds `snomed.db` into a
persistent Docker volume, and serves FHIR at `https://$DOMAIN/fhir` (or
`http://localhost/fhir` if `DOMAIN` is left unset). See
[Get Your Own Terminology Server](docs/deploy/index.md) for the full
walkthrough, including optional basic auth and a no-clone route using the
published Docker Hub image.

## Documentation

For all further information see the full documentation by either exploring the [docs/](docs/) directory or running the docs site locally with `s/docs`, or visit the docs on the GitHub Pages site: <https://pacharanero.github.io/sct/>

The separate [`sct-marimo`](https://github.com/pacharanero/sct-marimo) project explores a human/agent notebook workbench over the typed `sct` SDK. `sct` remains the terminology engine; the workbench owns its presentation and application adapters.

---

## Subcommands

* [sct trud](docs/commands/trud.md) - download SNOMED CT RF2 releases via the NHS TRUD API
* [sct ndjson](docs/commands/ndjson.md) - convert an RF2 Snapshot directory to a canonical NDJSON artefact
* [sct sqlite](docs/commands/sqlite.md) - load NDJSON into a SQLite database with FTS5
* [sct tct](docs/commands/tct.md) - build a transitive closure table over the IS-A hierarchy for subsumption-heavy workloads
* [sct parquet](docs/commands/parquet.md) - export NDJSON to a Parquet file for DuckDB / analytics
* [sct markdown](docs/commands/markdown.md) - export NDJSON to per-concept Markdown files (or per-hierarchy with `--mode hierarchy`)
* [sct mcp](docs/commands/mcp.md) - start a local MCP server over stdio backed by the SQLite database
* [sct serve](docs/commands/serve.md) - FHIR R4 terminology server ($lookup/$validate-code/$subsumes/$expand with ECL)
* [sct read2](docs/commands/read2.md) - import final Read v2 maps from NHS Data Migration TRUD item 9
* [sct embed](docs/commands/embed.md) - generate Ollama vector embeddings and write an Arrow IPC file
* [sct search](docs/commands/search.md) - one front door onto `lexical`, `fuzzy`, and `semantic` search, with a comparison table
* [sct lexical](docs/commands/lexical.md) - keyword (FTS5) search over the SQLite database
* [sct fst](docs/commands/fst.md) - mmap'd FST index for exact, prefix, and typo-tolerant **fuzzy** search
* [sct sayt](docs/commands/sayt.md) - **search-as-you-type**: instant offline autocomplete over 800k+ concepts, as an interactive TUI, a `--stdio` line protocol, or an HTTP `/autocomplete` endpoint on `sct serve`
* [sct semantic](docs/commands/semantic.md) - semantic similarity search over the Arrow IPC embeddings file (requires Ollama) - experimental, see the docs for known limitations
* [sct ecl](docs/commands/ecl.md) - evaluate an ECL expression and emit matching concept SCTIDs (pipe-friendly)
* [sct scg](docs/commands/scg.md) - format a SNOMED CT Compositional Grammar expression or inspect its structure without a database
* `sct lookup <code>` - look up a concept by SCTID, or reverse-resolve a CTV3 code. Add [`--owl`](docs/commands/lookup.md#stated-owl-axioms) to compare a concept's stated axioms with its inferred relationships
* [sct diagram](docs/commands/diagram.md) - draw a concept's definition, ancestors, or descendants as a tree, DOT, or Mermaid diagram
* [sct proximal-primitives](docs/commands/proximal-primitives.md) - compute a concept's most specific primitive ancestors, for classification and post-coordination QA
* [sct refset](docs/commands/refset.md) - inspect SNOMED CT simple reference sets loaded into a SQLite database
* [sct map](docs/commands/map.md) - map codes between SNOMED CT, Read v2, CTV3, ICD-10, and OPCS-4: `sct map <code>` shows all cross-terminology equivalents of a single code, `sct map --from read2 --to snomed` maps a stream (`sct trud download --multi-terminology` builds the full workspace). Aliases: `sct transcode`, `sct crosswalk`
* `sct codelist` - build, compose, import, validate, and export clinical code lists; `add --ecl "<<73211009"` populates from an ECL query
* `sct info <file>` - inspect any `.ndjson`, `.db`, or `.arrow` artefact and print a summary
* [sct cite](docs/commands/cite.md) - generate text, BibTeX, or CSL-JSON citations from the exact database used
* `sct diff --old <file> --new <file>` - compare two NDJSON releases and report what changed
* `sct paths` - show where sct looks for databases, embeddings, and config files
* [sct bench](docs/commands/bench.md) - benchmark SDK/CLI performance or semantic retrieval quality against fixed local scenarios, with reproducible machine-readable reports
* [sct completions](docs/commands/completions.md) - print shell completion scripts (bash, zsh, fish, powershell, elvish)
* [sct tui](docs/commands/tui.md) - keyboard-driven terminal UI for interactive SNOMED CT exploration *(in the default build)*
* [sct gui](docs/commands/gui.md) - browser-based UI served over localhost for point-and-click exploration *(optional feature)*

The natural single-value readers `lookup`, `lexical`, `semantic`, and `refset info|members|profile` also accept `-` for ordered stdin batches. Use `--format json` or `--format yaml` when a caller needs each input paired with its result set; `lookup`, `lexical`, `semantic`, and `refset members` additionally offer mutually exclusive `--ids` output for a flat stream into another command.

Run any subcommand with `--help` for full option reference.

The `sct cite` command was inspired by Oli Evans's [`ods`](https://github.com/olizilla/ods), particularly its separation of source, derived-data, and software citations.

---

## Which output do I want?

| Goal | Command |
|---|---|
| Query with SQL / keyword search | `sct sqlite` then `sct lexical` |
| Analytics / DuckDB | `sct parquet` |
| RAG / LLM file ingestion | `sct markdown` |
| Semantic / meaning-based search | `sct embed` then `sct semantic` |
| Claude Desktop or Claude Code | `sct sqlite` then `sct mcp` |

---

## Getting SNOMED CT

SNOMED CT is licensed. Download the RF2 Snapshot for your region:

* **UK:** [NHS Digital TRUD](https://isd.digital.nhs.uk/) → *SNOMED CT Monolith Edition, RF2: Snapshot*. Covered by the NHS England national licence.
* **International:** [MLDS](https://mlds.ihtsdotools.org/) or [NLM](https://www.nlm.nih.gov/healthit/snomedct/us_edition.html).

Download the **Monolith Snapshot** if available - it bundles the international base, clinical extension, and drug extension in one directory.

---

## Feedback

Please try it out and let me know how it performs for you, especially if you have a use case that isn't well supported by the current subcommands. Open an [Issue](https://github.com/pacharanero/sct/issues) for anything you want to report, from bugs to feature requests to general feedback.

## Development

A [devcontainer](https://containers.dev/) configuration is included in `.devcontainer/`. Open the project in VS Code and select "Reopen in Container" to get a ready-to-go environment with Rust, `sqlite3`, `duckdb`, `jq`, and `ripgrep` pre-installed. Also included is `python3` and Ollama, for working with the embeddings and semantic search features.

Store SNOMED data files (zips, NDJSON, databases) in the `data-volume/` directory inside the container - it's backed by a Docker volume for faster I/O than the default bind mount.

## Stewardship

Marcus Baw will donate `sct` to the [Open Health Technology Foundation (OHTF)](https://openhealthtechnology.org) and continue as maintainer. The Foundation has approved adoption. The [handover](spec/foundation-transition.md) is pending, and existing licences and copyright attribution remain in place. See [project governance](GOVERNANCE.md).

## Clinical safety

Read [SAFETY.md](SAFETY.md) for intended use, known hazards and evidence limits. This is terminology tooling, not an independently validated diagnostic or treatment system. Search results, mappings and generated codelists require review before they affect care. The initial safety record awaits human review and is not a clinical safety approval or regulatory compliance claim.

## Contributing

Please see [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines on how to contribute, report issues, or request features.

## Roadmap

See the [ROADMAP](spec/roadmap.md) for planned features, improvements, and long-term vision for the project.

## Trademarks and Copyright

### SNOMED CT®

SNOMED CT® is a registered trademark of SNOMED International. This project is an independent implementation and is not affiliated with SNOMED International. All SNOMED CT data is sourced from the official RF2 releases and remains copyright of SNOMED International. Please refer to the license terms for your use of SNOMED CT data. You must ensure you have an appropriate license to use SNOMED CT data in your jurisdiction.

### `sct`

`sct` is not trademarked. The source code and binaries are copyright Marcus Baw and Baw Medical Ltd, and provided to you under the terms of the AGPL-3.0 license.
