# Release performance history

![Single-client release latency](../../docs/assets/release-latency.svg)

[The 14 December replay](uk-42-5-2026-12-14.json) contains the warm HTTP samples behind the [chart and table](../../docs/benchmarks.md#release-latency). It includes ten official releases and one unreleased build. The [12 December release-only replay](uk-42-5-2026-12-12.json) is retained separately. Replay the whole series together when adding a build.

## Reproduce a series

Use Python 3.11+ and a Linux x86-64 host. The optional downloader uses GitHub CLI, verifies each official archive against the GitHub release asset SHA-256 and extracts only `sct`. Give it a new directory. Pass trusted executable paths to `measure.py` in release order. The Linux 0.16.0 release has no `serve` command.

```bash
python3 benchmarks/history/fetch.py target/history-bins \
  v0.18.2 v0.18.4 v0.20.1 v0.22.0 v0.24.4 v0.25.0 v0.27.0 v0.28.0 v0.29.1 v0.30.0
python3 benchmarks/history/measure.py target/history-bins/v* \
  --candidate target/release/sct ef6312ffcd3a3079de280dd7112402b6d76c12c7 \
  --rounds 6 --samples 250 \
  --db /path/to/frozen-copy.db --dataset 'UK Monolith 42.5.0' --out target/replay.json
python3 -B benchmarks/history/chart.py target/replay.json --svg target/replay.svg
```

For the last point, supply the binary built at the indicated commit with `cargo build --locked --release --features serve --bin sct`. The supplied commit identifies that build even though it reports `sct 0.30.0`. The runner records the binary hash and rejects a candidate identical to a release. Omit `--candidate` for a release-only series.

Use an offline, checkpointed copy of your own licensed database with the same closure and indexes for every binary. The client checks the database hash before and after. Each build starts in a temporary working directory on a loopback port with eight pooled connections where supported. The client uses one sequential HTTP connection, times from sending the request through reading the body, then checks status, FHIR shape and results outside the timer. It checks the lookup display, subsumption outcome and a unique ordered page of active diabetes codes against the recursive hierarchy. All rounds and builds must return the same code sequence. Any failure aborts publication. Startup, warm-ups and JSON parsing are excluded.

`sct-history/1` records environment, requests, database and executable hashes, pool size, bytes and raw nanoseconds per round. The default is three rounds in alternating order with ten warm-ups and 100 samples per case. Each plotted value is the median of the per-round medians or nearest-rank p95s. `chart.py` prints the Markdown table; CI regenerates both views to check for drift. Keep the reviewed data separate from exploratory runs under `target/`.

## Pull request regression checks

`cargo test --test serve_allocations` checks warm, single-threaded Rust allocation counts and requested bytes through JSON encoding on the synthetic fixture. It covers lookup, code validation, indexed subsumption and standalone ECL validation. It excludes HTTP dispatch, SQLite's native allocations and fixture setup. The standalone membership call includes a full closure check. The limits include headroom for build differences. Run with `-- --nocapture` to inspect the counts before changing a budget.

PR CI also builds the PR base and proposed merge independently with the same Rust toolchain. The following replay takes two trusted `sct` binaries, including builds with identical version strings:

```bash
python3 -B benchmarks/history/compare.py /path/to/base/sct target/release/sct --out target/paired.json
```

The client builds one synthetic SQLite database using the base binary. Both servers stay up on loopback with eight connections each. One sequential HTTP client per server measures lookup, subsumption, expansion, code validation and positive and negative ECL membership. Every response must pass the scenario checks. An HTTP, content or dataset failure fails the run.

Each case has ten blocks of four windows, alternating base/candidate/candidate/base and the reverse. A window includes ten untimed warm-ups and 150 timed requests. For each of p50 and p95 the client divides the candidate's mean window percentile in each block by the base's. `sct-serve-paired/1` retains the raw nanoseconds, geometric mean ratio and a paired 95% t interval on the ten log ratios. Ratios above one indicate higher latency. A lower bound above 1.05 flags a possible regression. These are per-metric screening signals on a small fixture, not capacity estimates. Hosted CI reports timings and retains samples for 14 days. Add `--enforce` on controlled hardware to exit non-zero on a flag.

## Future releases

The Linux x86-64 release job uses the packaged binary to build the synthetic RF2 fixture through NDJSON and SQLite, runs the same protocol and includes `sct-history.json` in the checksummed release assets. Download a snapshot with `gh release download TAG -p sct-history.json -D target/TAG`. Reproduce locally with:

```bash
s/build
python3 benchmarks/history/measure.py target/release/sct --out target/synthetic.json
python3 -B benchmarks/history/chart.py target/synthetic.json
```

The tiny fixture checks behaviour and records the cost of the basic request path. Hosted runner speeds vary. Do not merge those numbers into the UK replay or enforce latency thresholds on them.

## Why the expansion curve changes

A 13 December 2026 replay on the same UK 42.5.0 database reversed the order of 0.18.4 and 0.20.1 (0.924 and 0.851 ms). Treat their small original difference cautiously. The larger increase around 0.22-0.24 persisted. The checks below used six rounds in alternating order, 20 warm-ups and 200 timed requests per case and release. Compare within a run, not across machines or build targets.

- In 0.22.0, `d7ffcf3` replaced a table-existence probe with checks for incomplete or invalidated closures. Both expansion and subsumption slowed. `fbdb04f` moved the subsumption probe to startup in 0.28.0. Expansion needs to keep checking the current read snapshot.
- From 0.23.0, `cb4605d` filters both the total and the page by active status. On 0.30.0, the default took 1.251 ms versus 1.020 ms with `activeOnly=false`. Both returned the same ordered page and total here. Other queries can return different members, so disabling the filter is not a general optimisation.
- For an isolated comparison, build `45a5da3` and the cached-statement change with the same native release toolchain. Use the `expand` URL in the JSON above, pool size eight, four alternating rounds of `oha` with 80 warm-ups and 2,000 requests per cell. Reusing compiled SQLite validation statements while rechecking the data raised median throughput from 1,437 to 1,784 requests/s with one client and 5,347 to 10,476 with eight. All 32,000 measured requests returned HTTP 200. These development builds are separate from the published release curves.

## Earlier evidence

These are paired measurements within individual experiments. They use different datasets, operations and client counts, so the ratios cannot be multiplied or joined into a single trend.

| Date | Experiment | Before | After | Evidence |
|---|---|---:|---:|---|
| 7 Jul 2026 | ECL `<<404684003`, five-run median | 99 ms | 44 ms | `ce417d4` |
| 10 Jul | Peak HTTP lookup throughput, varying concurrency | 2,967 req/s | 28,777 req/s | `6da60cf` |
| 10 Jul | Peak HTTP expansion throughput, varying concurrency | 477 req/s | 1,036 req/s | `6da60cf` |
| 27 Jul | NDJSON conversion peak RSS, one paired run | 6.42 GiB | 3.73 GiB | [Streaming](../../docs/benchmarks.md#sct-ndjson-memory-improvement-in-v0201) |
| 13 Oct | Two-direction subsumption, 32 clients, UK 42.4.0 | 2,397 req/s | 73,507 req/s | `fbdb04f`, local three-run medians |
| 12 Dec | Ancestor properties, 100 entries, eight clients | 53.3 req/s | 1,011.2 req/s | `aafedfa` |
| 12 Dec | Final diabetes page, one client | 1,877 req/s | 2,389 req/s | `513ae91` |

See also the [October hardware and artefact manifest](../reports/2026-10-15-v0.29.0-lenovo-environment.md) and [SDK/CLI samples](../reports/2026-10-15-v0.29.0-lenovo-self-current-artefacts.json). Earlier March and April local timings include SQLite process launch. They measure a different boundary and are excluded from the replay.
