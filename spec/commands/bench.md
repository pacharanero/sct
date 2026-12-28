# `sct bench` - self-benchmark

**Status:** ✅ Shipped (`R52`). This document is the design record; it now describes a built feature. User docs: [`docs/commands/bench.md`](../../docs/commands/bench.md). Companion document: [`benchmark-runner.md`](../benchmark-runner.md), which specifies the separate, non-shipped comparative runner.

Implementation notes where the shipped command resolves something this document left open:

- **Scenario source (§3.2).** The declarative corpus the shipped set is meant to be drawn from arrives with `R48`; until then the cases are defined in `src/commands/bench.rs` and become that corpus's shipped subset.
- **CLI hierarchy operations (§3.1).** `children`, `ancestors`, and `subsumption` reach the `cli` profile through `sct ecl expand` (`<!`, `>`, and `<<left AND right`), which is the CLI's expression of exactly those relations; there is no separate subcommand for them.
- **`--format` (§3).** `sct bench` carries a command-local `text|markdown|json|html` enum rather than the shared `OutputFormat`, which has no Markdown or HTML member. Same precedent as `sct diagram`.
- **`--no-provenance` (§3.4).** Withholds edition, release date, and release id - the release identity §3.4 names. Concept count and schema version are retained: they identify no release, and a benchmark without a concept count is not interpretable.
- **`--pipeline` (§3.1).** Ships as `sct ndjson` → `sct sqlite` → `sct fst build`, each run once. `sct parquet` and `sct tct` are not timed: neither is on the path to a queryable database, and `sct tct` on a full Monolith would dominate the run.

### Exact preferred-term controls (R14/R15)

On 15 December 2026, reran the [guideline corpus and exact-term controls](../../docs/commands/bench.md#exact-term-controls) on UK Monolith 43.0.0. The 67 guideline queries have 47 distinct expected SCTIDs. Each control uses one of those SCTIDs and its preferred term from the matching SQLite database. Both Nomic profiles used 768 dimensions, 843,975 vectors, verified model digests, matching content fingerprints, a cutoff of 100, equal fusion weights and `k = 60`.

| Strategy | Exact top 1 / 47 | Exact top 10 / 47 | Exact MRR | Guideline top 1 / 67 | Guideline top 10 / 67 | Guideline MRR |
|---|---:|---:|---:|---:|---:|---:|
| Lexical | 10 | 30 | 0.346 | 6 | 17 | 0.142 |
| Fuzzy | 46 | 47 | 0.989 | 18 | 23 | 0.292 |
| Dense Nomic v1.5 | 42 | 47 | 0.940 | 12 | 31 | 0.285 |
| Dense Nomic v2 MoE | 42 | 46 | 0.931 | 17 | 30 | 0.335 |
| Hybrid Nomic v1.5 | 35 | 44 | 0.818 | 21 | 31 | 0.383 |
| Hybrid Nomic v2 MoE | 34 | 42 | 0.785 | 23 | 32 | 0.383 |

In an offline replay, moving candidates with a matching normalised preferred term to the front of the retained hybrid results, preserving order within both groups, raised exact top 1 to 47/47 for both profiles. One control matched two preferred terms. On the guideline corpus no expected rank improved and `kidney-disease` fell from 2 to 3 (v1.5) and 3 to 4 (v2). Review the intended specificity of that query and test ambiguous labels before changing ranking. Keep hybrid experimental. These controls use the same concepts as the guideline corpus and do not establish generalisation.

The UK 43.0.0 database had 6,421 normalised preferred labels shared by multiple active concepts. Five of the 47 controls had multiple matches in the full description index, including synonyms and tag-stripped FSNs. Checking only the top results would hide some of these collisions. `--prefer-exact` therefore checks the entire exact posting before promoting one active preferred-term match from the fuzzy candidates. It leaves ambiguous matches in their original order and preserves source ranks and RRF scores.

With `--prefer-exact`, exact top 1 reached 44/47 on both profiles (MRR 0.954 and 0.949 respectively). No control lost rank. Guideline top 1 and top 10 stayed the same. Only `kidney-disease` lost rank, by one place on each profile (overall guideline MRR 0.380 and 0.381). The query does not specify chronicity but the expected concept does. Keep that case visible for clinical review and the preference opt-in.

### Four embedding profiles (R15)

16 December 2026. [Hybrid results and settings](../../docs/commands/search.md#which-search-works-best) on UK Monolith 43.0.0, 843,975 concepts. The two overnight builds used the local RTX 4070 Laptop GPU. The runner verified the model digest and matching SQLite, FST and Arrow content fingerprints. Counts below use default ranking unless marked `--prefer-exact`.

| Measure | EmbeddingGemma | Qwen3 Embedding 0.6B |
|---|---:|---:|
| Dimensions | 768 | 1,024 |
| Build time | 102.5 min | 253.3 min |
| Arrow size | 2.50 GiB | 3.30 GiB |
| Ollama VRAM after build, not peak | 650 MiB | 2,261 MiB |
| Query embedding / Arrow scan, 67 queries | 0.40 / 19.55 s | 0.61 / 26.29 s |
| Dense top 1 / top 10 / MRR, 67 queries | 20 / 38 / 0.387 | 14 / 29 / 0.284 |
| Hybrid top 1 / top 10 / MRR, 47 exact controls | 32 / 46 / 0.784 | 36 / 43 / 0.820 |
| Same with `--prefer-exact` | 44 / 47 / 0.957 | 44 / 47 / 0.955 |

The timings are single batch observations with uncontrolled filesystem cache state. Query classes overlap. Hybrid top-10 hits by class:

| Class | Nomic v1.5 | Nomic v2 MoE | EmbeddingGemma | Qwen3 |
|---|---:|---:|---:|---:|
| Synonym dilution (26) | 17 | 18 | 22 | 18 |
| Colloquial language (23) | 5 | 5 | 6 | 5 |
| Category drift (11) | 4 | 4 | 4 | 3 |
| Misspelling (10) | 7 | 7 | 8 | 8 |
| Idiom (5) | 0 | 0 | 1 | 0 |

Replaying both policies on the same source rankings moved `kidney-disease` down one place with each model. No other guideline target changed rank in that paired comparison. Keep the preference opt-in.

The two Qwen3 runs had different dense result orderings on 29 of 67 queries despite matching recorded settings. Ordinary fusion on the second run's inputs already raised top-ten hits from 33 to 34. The cause of that variation is unknown. Compare policies on fixed inputs and measure variation between runs separately.

### Paired hybrid comparison (R14/R15)

`sct bench semantic --db … --index … --prefer-exact` evaluates both policies in the same process. Each calls the search command's `FusionPolicy::rank` on the same three source lists, before truncating its own fused result. Both retain the requested weights and `k`. The two fusion timings exclude retrieval and metric calculation. Their fixed execution order and shared cache make them unsuitable for a performance comparison.

The [version 2 report](../../docs/commands/bench.md#exact-term-controls) keeps the selected policy in `comparison.strategies.hybrid` and adds the ordinary baseline and case changes only for the opt-in run. `check_paired_cutoff` in `tests/embed_semantic.rs` forces dense and exact retrieval to disagree at a cutoff of one. One target enters, one leaves and one changes SCTID at the same rank. The overall hit rate stays unchanged. The fixture tests measurement, not clinical relevance. Keep the preference opt-in pending independent review.

### Synonym pooling pilot (R15)

To test representation separately from candidate generation, take the union of the expected IDs and the first 20 dense EmbeddingGemma results for every guideline query. This deliberately puts all 47 targets in a 1,212-concept shortlist. Over the same 67 queries, compare one vector for the current paragraph with one per distinct non-empty preferred term, FSN or synonym. For the second strategy use the maximum cosine similarity per concept, then rank concepts, breaking ties by ID as in dense search.

| Representation | Vectors | Top 1 | Top 10 | MRR at 100 |
|---|---:|---:|---:|---:|
| Combined paragraph | 1,212 | 20 | 38 | 0.396 |
| Separate descriptions | 4,267 | 21 | 54 | 0.470 |

Sixteen targets entered the top ten and none left. The second strategy used 3.52 times as many vectors. It also omitted the hierarchy path. This is a shortlist experiment with known targets, not evidence of full-release recall or an isolated measurement of hierarchy effects. Check against every active concept before considering a storage change.

### Independent synthetic probe (R15)

Use the state names and coded transitions in [Synthea](https://github.com/synthetichealth/synthea/tree/0857400eacbbecc5a67c7d05740efa227d22db39/src/main/resources/modules) as an external source of queries and targets. These are artificial workflow labels. The author of a state could have used the coding display as inspiration. They are not independently reviewed clinical search logs. Requiring some word overlap with the coding display favours text matching. Keep this comparison separate from R62 and from any decision on a default model.

`benchmarks/semantic-synthea.py` checks the input archive digest, reads the active concepts in SQLite and excludes guideline queries, guideline targets, ambiguous state labels and exact preferred terms. It selects one example per concept by deterministic SHA-256 order. Freeze both input files before running any models. Python 3.11 or newer, with a local R62 JSON report:

```bash
curl -fL https://codeload.github.com/synthetichealth/synthea/tar.gz/0857400eacbbecc5a67c7d05740efa227d22db39 -o target/synthea.tgz
python3 benchmarks/semantic-synthea.py --archive target/synthea.tgz --db "$DB" --guideline-report "$REPORT" --output-dir .private/heldout
```

Pass each generated JSON file (a YAML subset) to `sct bench semantic --corpus` with the same database, index, model-specific embeddings and `--limit 100`. The two input SHA-256 digests on UK 43.0.0 were `d0f521df1be4c336f60f7dd987eccb842b6a9154b18b372c16bf6afcedd577a7` (conditions) and `449e3bd3f2bd22d68688efae212e78ed43845a4ef149e51b8e030ac076acb3b1` (procedures). Retain generated cases and reports locally.

| Hybrid model | Condition top 10 / 100 | Procedure top 10 / 100 | Overall top 1 / 200 | Overall top 10 / 200 | MRR |
|---|---:|---:|---:|---:|---:|
| Nomic v1.5 | 73 | 58 | 74 | 131 | 0.453 |
| Nomic v2 MoE | 64 | 59 | 75 | 123 | 0.457 |
| EmbeddingGemma | 73 | 52 | 76 | 125 | 0.469 |
| Qwen3 Embedding 0.6B | 65 | 63 | 67 | 128 | 0.438 |

Among hybrid strategies, EmbeddingGemma led on first hits and MRR, while Nomic v1.5 retrieved six more targets in the top ten. Dense Nomic v1.5 alone retrieved 137/200 in the top ten. Retain the defaults pending clinical review.

## 1. Why

`sct` makes performance claims - "almost ridiculously fast on modern hardware" in the README, a benchmarks page with figures from three machines. A user has no way to check any of that on their own hardware without cloning the repository and running a Bash suite that expects Docker, `oha`, and a comparator server.

That gap has practical consequences beyond marketing. "Is it slow for everyone or just me?" is unanswerable. Bug reports about performance arrive without numbers. The [Android/Termux timings](../../docs/benchmarks.md#android-phone-oneplus-13-termux) that produced the most interesting performance finding to date - a phone matching a laptop on one stage and a Raspberry Pi on another - were assembled by hand from `time` output pasted into a chat.

`sct bench` closes the gap: one command, no clone, no extra tooling, a result the user can read and paste.

### 1.1 Explicitly not the comparative runner

[`benchmark-runner.md`](../benchmark-runner.md) states that the benchmark runner is not a shipped subcommand. That remains true of the *comparative* runner. This command exists because the two tools answer different questions with different dependencies:

- `sct bench` measures the local artefacts through the SDK and CLI boundaries. It needs a database and nothing else.
- The comparative runner measures other people's servers, drives load, and checks conformance. It needs Docker, `oha`, and a comparator.

The dependency boundary is the shipping boundary. See [Relationship to `sct bench`](../benchmark-runner.md#relationship-to-sct-bench) for the full split and the shared result schema.

## 2. Design decisions

### 2.1 Measuring from inside the shipped binary is a feature

Timing the SDK from within the release binary measures the artefact the user actually runs, built with the flags it actually shipped with. A separately compiled dev harness measures something subtly different. For the `cli` profile this is unavoidable anyway: the thing being measured is process startup plus argument parsing plus database open, which only the real binary exhibits.

### 2.2 No Criterion in the shipped binary

Criterion is a heavy dependency and pulls in plotting and reporting machinery irrelevant here. [`benchmark-runner.md`](../benchmark-runner.md) already assigns `sdk` and `cli` profiles to a plain monotonic clock and reserves Criterion for in-process `micro` benches, which stay as `cargo bench` targets in the repository. `sct bench` therefore needs a sampling loop, percentile arithmetic, and nothing else.

Statistical honesty comes from method and disclosure, not from a framework: report the median with p95 and sample count, never a bare mean, and state that this is a single run on an uncontrolled machine.

### 2.3 Default to a run that finishes

A benchmark nobody waits for gets no data. The default run targets **under 30 seconds** on a modest machine, using the resolved database as-is. `--full` opts into the longer profile set. Anything requiring a build step (`sct ndjson`, `sct sqlite`) is **not** in the default run - a user benchmarking a pipeline they have already run once should not be made to run it again unprompted. `--pipeline` covers that case explicitly, given an RF2 input.

### 2.4 Machine-shareable by default, pretty by default

These are not in tension. Terminal output is formatted for reading; `--format markdown` produces something pasteable into an issue or a forum post; `--format json` is the canonical machine form and matches the runner's schema; `--format html` writes a standalone file for sharing outside a terminal.

## 3. Command surface

```text
sct bench [OPTIONS]

Options:
      --db <PATH>           Database to benchmark. Default: the usual resolution chain.
      --profiles <LIST>     Comma-separated: sdk, cli, artefact. Default: sdk,cli,artefact.
      --full                Longer run: more samples, deeper hierarchy and ECL cases.
      --pipeline <RF2>      Also time a full build from this RF2 zip or directory.
                            Writes to a temporary directory, removed afterwards.
      --samples <N>         Override the per-case sample count.
      --warmup <N>          Override the per-case warm-up count.
      --format <FMT>        text | markdown | json | html. Default: text.
      --output <PATH>       Write to a file instead of stdout. Required for html
                            unless stdout is redirected.
      --baseline <PATH>     Compare against a previous JSON result and show deltas.
      --no-provenance       Omit dataset identity (release id, concept count) from output.
```

`sct bench` follows the repo-wide conventions in [`adding-a-command.md`](../adding-a-command.md): `--format`/`OutputFormat`, `--db`/`tilde_pathbuf`, data on stdout and progress on stderr, and a read-only database connection through `open_db_readonly`.

### 3.1 Profiles

| Profile | Measures | Boundary |
|---|---|---|
| `sdk` | Concept lookup, lexical search, children, ancestors, subsumption, ECL expansion, FST prefix/fuzzy search where an index is present | In-process, warm cache |
| `cli` | The same operations through a subprocess, capturing startup, argument parsing, database open, query, and output | Whole binary, per-invocation |
| `artefact` | Sizes of the database, FST index, embeddings, and derived tables; presence of TCT; schema version | Static inspection, not timed |
| `pipeline` | `sct ndjson`, `sct sqlite`, `sct parquet`, `sct fst build`, `sct tct` end to end | Whole binary, opt-in via `--pipeline` |

The `sdk`/`cli` pairing is the point of the exercise: the difference between them is what a user pays for process startup, which is the single most common surprise in CLI performance and is invisible to an in-process benchmark.

### 3.2 Scenario selection

Cases are embedded in the binary, not read from `benchmarks/scenarios/` - the user has no repository. They are drawn from the same declarative corpus at build time, so the shipped set and the runner's set cannot drift silently.

Cases must degrade honestly on an arbitrary database. A case naming a concept absent from the user's edition is **skipped and reported as skipped**, never silently dropped or substituted, and never timed against a missing row. The default set should prefer concepts present in every SNOMED CT edition (for example `138875005` as the root, and International-core disorders) over UK-specific ones, and each case declares the dataset requirements it needs.

### 3.3 Output

Terminal output leads with the machine and dataset, then per-operation medians, then the SDK-versus-CLI gap:

```text
sct bench 0.21.0

  Machine     Intel Core Ultra 9 185H, 22 cores, 64 GB
  Database    uk-monolith-42.db, 837,930 concepts, UK Monolith 42.3.0 (2026-07-01)
  Artefacts   db 2.4 GB, fst 135 MB, tct present, embeddings absent

  Operation              SDK (median)      CLI (median)     startup cost
  lookup by SCTID              0.09 ms          8.4 ms           8.3 ms
  lexical search "heart"       1.20 ms          9.6 ms           8.4 ms
  children                     0.21 ms          8.6 ms           8.4 ms
  ancestors                    0.34 ms          8.7 ms           8.4 ms
  subsumption test             0.05 ms          8.3 ms           8.3 ms
  ECL << 73211009             14.80 ms         23.4 ms           8.6 ms
  FST prefix "myoca"           0.03 ms          8.3 ms           8.3 ms

  10 samples per case after 3 warm-up runs; medians shown, p95 in --format json.
  Single run on an uncontrolled machine - treat as an order of magnitude.

  Share:  sct bench --format markdown | pbcopy
```

Markdown output is the same content as tables with a fenced environment block, sized for a forum post or issue. HTML is a standalone file with inline CSS and no network assets, consistent with the project's no-CDN rule. JSON is the canonical schema from [`benchmark-runner.md`](../benchmark-runner.md#result-model), restricted to the supported profiles.

### 3.4 Provenance and privacy

Output carries the metadata a number is meaningless without: `sct` version, OS, architecture, CPU model, core count, total RAM, dataset identity from the provenance table, and sampling policy. It must never carry absolute filesystem paths, hostnames, usernames, or a TRUD API key. `--no-provenance` additionally suppresses release identity for users who consider their edition licensing sensitive.

Nothing is uploaded. There is no telemetry, no submission endpoint, and no network access in any profile - consistent with the project's local-first guarantee.

## 4. Acceptance criteria

- `sct bench` runs to completion against the committed synthetic fixture and against a full Monolith database, with no arguments beyond database resolution.
- The default run completes in under 30 seconds on a Raspberry Pi 5.
- A case whose concepts are absent from the database is reported as skipped, and skipped cases never contribute timing rows.
- `--format json` validates against the shared result schema and can be ingested by the comparative runner as a labelled target result.
- `--format markdown` output pastes into a GitHub issue and a Discourse post without manual fixing.
- `--format html` writes a self-contained file with no external requests.
- No output in any format contains a filesystem path, hostname, username, or credential.
- Terminal output states sample count, warm-up count, and the single-run caveat.
- `--baseline` reports per-case deltas and flags changes outside the noise band rather than presenting every fluctuation as a regression.
- The binary gains no heavyweight dependency; Criterion in particular is not linked into the shipped artefact.

## 5. Deferred

- **Result submission.** A "contribute your benchmark" flow would populate the benchmarks page from real hardware, but it needs a privacy review, a moderation story, and an endpoint the project does not have. Users can paste Markdown into the forum in the meantime.
- **Clipboard integration.** `--copy` would need a clipboard crate per platform, and `| pbcopy` / `| wl-copy` / `| clip` already work. Revisit only if the pipe proves a real obstacle.
- **CI regression gating.** Out of scope here for the same reason as the runner: meaningful thresholds need controlled hardware and a baseline policy.
- **Comparative modes.** Any form of "compare my `sct` against server X" belongs to the runner, not here, however tempting it is to add one flag.
