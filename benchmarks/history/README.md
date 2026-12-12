# Release performance history

![Single-client release latency](../../docs/assets/release-latency.svg)

[The measured series](uk-42-5-2026-12-12.json) contains the warm HTTP samples behind the [chart and table](../../docs/benchmarks.md#release-latency). Run a new series with the same binaries plus the next release to extend it. Replaying all versions together avoids comparing timings from different machines.

## Reproduce a series

Use Python 3.11+ and a Linux x86-64 host. The optional downloader uses GitHub CLI, verifies each official archive against the GitHub release asset SHA-256 and extracts only `sct`. Give it a new directory. Pass trusted executable paths to `measure.py` in release order. The Linux 0.16.0 release has no `serve` command.

```bash
python3 benchmarks/history/fetch.py target/history-bins \
  v0.18.2 v0.18.4 v0.20.1 v0.22.0 v0.24.4 v0.25.0 v0.27.0 v0.28.0 v0.29.1 v0.30.0
python3 benchmarks/history/measure.py target/history-bins/v* \
  --db /path/to/frozen-copy.db --dataset 'UK Monolith 42.5.0' --out target/replay.json
python3 -B benchmarks/history/chart.py target/replay.json --svg target/replay.svg
```

Use an offline, checkpointed copy of your own licensed database with the same closure and indexes for every binary. The client checks the database hash before and after. Each release starts in a temporary working directory on a loopback port with eight pooled connections where supported. The client uses one sequential HTTP connection, times from sending the request through reading the body, then checks status, FHIR shape and results outside the timer. It checks the lookup display, subsumption outcome and a unique ordered page of active diabetes codes against the recursive hierarchy. All rounds and releases must return the same code sequence. Any failure aborts publication. Startup, warm-ups and JSON parsing are excluded.

`sct-history/1` records environment, requests, database and executable hashes, pool size, bytes and raw nanoseconds per round. The default is three rounds in alternating order with ten warm-ups and 100 samples per case. Each plotted value is the median of the per-round medians or nearest-rank p95s. `chart.py` prints the Markdown table; CI regenerates both views to check for drift. Keep the reviewed data separate from exploratory runs under `target/`.

## Future releases

The Linux x86-64 release job uses the packaged binary to build the synthetic RF2 fixture through NDJSON and SQLite, runs the same protocol and includes `sct-history.json` in the checksummed release assets. Download a snapshot with `gh release download TAG -p sct-history.json -D target/TAG`. Reproduce locally with:

```bash
s/build
python3 benchmarks/history/measure.py target/release/sct --out target/synthetic.json
python3 -B benchmarks/history/chart.py target/synthetic.json
```

The tiny fixture checks behaviour and records the cost of the basic request path. Hosted runner speeds vary. Do not merge those numbers into the UK replay or enforce latency thresholds on them.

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
