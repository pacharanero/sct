# `sct` roadmap

`[ ]` not started, `[~]` in progress. Remove completed work in the PR that ships it. Keep decisions in the relevant spec and evidence in the commit or PR. Never reuse `R` or `HS-` identifiers. [Open decisions](queries.md) belong to the maintainer.

## Current priorities

1. Search quality (`R14`, `R15`).
2. Logical definitions and modelling constraints (`R28`, then `R33`).
3. LOINC (`R61`) before dm+d and ICD.
4. Multi-terminology codelists (`R13`).
5. Reproducible benchmarks (`R20`, `R48`-`R51`) and a local browser demo (`R3`).

## Terminology capability

- [~] `R14` Get clinical review of `kidney-disease` and test the [opt-in exact preference](commands/bench.md#exact-preferred-term-controls-r14r15) on independent queries before changing defaults. Check [final-word prefix coverage](commands/fst.md#final-word-prefix-coverage-r14) on further editions. Evaluate clinical and frequency-aware ranking, hierarchy and semantic-tag filters before promoting [hybrid search](../docs/commands/search.md) from experimental.
- [~] `R15` Compare full-release synonym pooling and clinical models against the [four-profile baseline](commands/bench.md#four-embedding-profiles-r15). Validate on independently reviewed clinical queries and measure peak memory, build cost, scan time and index growth before changing defaults.
- [~] `R28` Extend [bounded post-coordinated coding support](ecl.md#post-coordinated-codings) to a reusable SCG parser and pretty-printer. Parse and pretty-print RF2 OWL axioms and show logical definitions in concept views.
- [ ] `R33` Parse and diagram MRCM domain, attribute and range constraints for authoring and post-coordination checks.
- [ ] `R13` Design codelist v2 for native codes from multiple systems. Specify migration, validation and FHIR export while preserving v1 and `--include-maps` ([Q4](queries.md#q4)). RF2 exchange is a separate decision ([Q17](queries.md#q17)).
- [~] `R16` Scope the next FHIR R5 addition against a consumer need ([Q5](queries.md#q5)). Defer national syndication.
- [~] `R117` Combine ECL filters, imports and explicit include/exclude groups in inline ValueSets against the installed SNOMED release. Match the recursion limits of [request-local composition](../docs/commands/serve.md#request-local-terminology) and verify that expansion and validation agree.
- [ ] `R118` Route FHIR operations across multiple local releases. Resolve edition/version pins consistently in metadata, lookup, expansion and validation. Refuse ambiguous or missing versions; coordinate historical dates with `R25`.
- [ ] `R119` Implement `ConceptMap/$closure` with named, versioned client state separate from read-only terminology data. Test initialisation, incremental updates, replay and edition changes.
- [ ] `R94` Distinguish unavailable inactivation reasons and associations from loaded-but-empty results across SDK, CLI, MCP and FHIR lookup. Keep lookup lenient ([Q2](queries.md#q2)).

### Refset discovery

Human-led stages. See [design gates and acceptance tests](refset-discovery.md) and [Q7-Q10](queries.md#q7).

- [ ] `R84` Preserve complete RF2 Snapshot TextDefinition records in the canonical bundle, with deterministic layering and explicit availability.
- [ ] `R85` After `R84`, derive SQLite storage and shared read-only retrieval for lookup and refset info. Verify older databases and Rust/Python parity.
- [ ] `R86` After `R85`, add purpose search and small member previews to `refset list` and `info`.
- [ ] `R87` Measure exact local dataset coverage independently of hierarchy profiling. Record release and mode, deduplicate unions and keep patient data out of terminology storage.
- [ ] `R88` Preserve member identities and lifecycle evidence for `R25`. Distinguish first observation from proven introduction.

## Browser SDK

- [ ] `R3` Explore a [local WebAssembly playground](sdk.md#r3---webassembly-and-browser-demo) when browser work resumes. Ship the engine and synthetic examples. Users supply their own licensed edition.
  - [ ] `R3a` [Prove local search](sdk.md#first-experiment-search-an-edition-on-the-users-device) with an existing `.fst` in a Web Worker. Share Rust typeahead between a reusable search component and a command prompt. Check native parity, keyboard use, offline operation, memory, startup and keystroke latency on a full edition.
  - [ ] `R3b` [Extend beyond search](sdk.md#beyond-the-search-index) after `R3a`. Compare a compact NDJSON-derived artefact with SQLite WASM/OPFS for lookup, hierarchy, subsumption and bounded ECL. Test browser-only RF2 import, interrupted upgrades, quotas and deletion.
  - [ ] `R3c` [Assess each distributor](sdk.md#access-to-licensed-releases) separately, starting with NHS TRUD. Link to official sign-in and retain file import. Enable direct downloads only after verifying permission, browser authorisation, cross-origin access and integrity.
  - [ ] `R3d` [Qualify the static demo](sdk.md#wasm-completion-criteria) for each supported browser and operation. Start with `R3a` alone if it passes. Publish measured limits, shared conformance results and evidence that queries and local content stay on the device.

## Foundation and interface consistency

- [~] `R63` After `R61`, remove [SNOMED-only assumptions](snomed-coupling-inventory.md) so other terminologies work without a SNOMED release.
- [ ] `R101` Keep semantics and typed results in the engine, presentation in adapters and build/acquisition outside read-only serving. Enforce dependency direction where a second implementation warrants it.
- [ ] `R38` Build the offline, responsive [clinical knowledge atlas](gui.md) in `GUI-1`-`GUI-8` order. Start with search to concept, reusable custom elements and a pluggable adapter. Verify accessibility and navigation with Playwright. [Library publication](https://github.com/pacharanero/sct/issues/143) needs external demand.
- [ ] `R54` Build [sct-lens](lens.md) as a sibling Tauri project using the local Rust SDK. Start with cross-platform hotkey lookup, then follow `LENS-2`-`LENS-4`.

## Assurance, documentation, and evidence

- [ ] `R122` Replace unmaintained `chrono` ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)) and `unsafe-libyaml` via `serde_yaml_ng` ([RUSTSEC-2024-0449](https://rustsec.org/advisories/RUSTSEC-2024-0449.html)). Check timestamp formats, release date parsing, codelist YAML round trips and the public sign-off value type before migrating. Audit all three lockfiles.
- [ ] `R106a` Settle [Q3](queries.md#q3) for fresh WAL databases. Test the [read-only sidecar policy](named-guarantees.md#1-read-only-database-queries) across CLI, SDK and FHIR, including concurrent writers, live WAL visibility and read-only directories.
- [ ] `R98` Define reproducible artefact identity and transformation versions separately from build events. Compare synthetic rebuilds across paths, times and platforms without assuming identical SQLite bytes.
- [~] `R99` Extend [named guarantees](named-guarantees.md#suggested-sequence-for-the-rest-of-r99) to the remaining SQLite readers and output formats. Test config and embedding discovery under hostile HOME/XDG settings, terminal behaviour, unexpected writes and unintended network access in isolated child processes.
- [ ] `R100` Explain ECL evaluation stages, predicates, bound values, artefact identity and capability requirements. Verify agreement with normal expansion ([Q11](queries.md#q11); [R98-R100 acceptance](ods-inspired-assurance.md)).
- [~] `R17` Complete independent FHIR conformance evidence through `R17f`.
  - [~] `R17f` Review [HL7's response on fragment membership](https://github.com/HL7/fhir-tx-ecosystem-ig/issues/114) against [Q18](fhir-conformance.md#fragment-validation). Keep unknown membership indeterminate and resolve the [test-version declaration](fhir-conformance.md#official-terminology-tests) only when the evidence supports it.

### Benchmarks

- [~] `R20` Broaden FHIR scenarios and comparator profiles beyond the [single-client replay](../benchmarks/history/README.md). Publish reproducible reports under the [evidence and licensing rules](benchmark-runner.md#fairness-and-publication-rules). Keep the runner in-tree until its contracts stabilise across three independently maintained FHIR servers.
- [ ] `R48` Build the [typed runner](benchmark-runner.md) for lookup and lexical search across SDK, CLI, `sct serve` and external FHIR. Retain raw samples and environment metadata; generate reports from canonical JSON and fail CI on drift.
- [~] `R49` Extend [synthetic allocation budgets](../tests/serve_allocations.rs) to other named complexity guarantees. Complete Criterion and runner coverage for FST/FTS, hierarchy, subsumption, ECL, startup and artefact size. Fix breaches or explicitly withdraw the guarantee; never reset baselines automatically.
- [ ] `R50` Migrate FHIR comparisons and synthetic conformance CI. Verify capabilities and semantics before timing identical requests; report payload size and per-byte costs where relevant. Fail on unavailable targets.
- [ ] `R51` Orchestrate `oha`, preserve raw JSON and generate scaling curves. Retire Bash paths only after fixture, failure and report parity.
- [ ] `R21` After `R51`, publish throughput and latency by concurrency and pool size from a separate client machine.

### Research publications (deferred)

Resume when the maintainer selects a first article. The [publication plan](research-publication.md) records the evidence, open questions and review needed for each piece. The order below is editorial priority, not a dependency chain.

- [ ] `R123` Launch a Research section with one readable, reproducible article, a reusable article format and [feedback routes](research-publication.md#feedback) through GitHub Issues and the Open Health Hub `sct` category. Link the existing benchmark and conformance pages.
  - [ ] `R123a` Lead with [hybrid SNOMED CT search](research-publication.md#search): when does improving the first result make the shortlist worse? Repeat the paired comparisons (`R14`, `R15`).
  - [ ] `R123b` Measure the cost of keeping SQLite hierarchy answers correct during edits. First white-paper candidate after independent replication.
  - [ ] `R123c` Explain unknown membership in FHIR CodeSystem fragments, including client behaviour and the current HL7 position (`R17f`).
  - [ ] `R123d` Test whether a codelist expressed as ECL preserves its clinical intent across releases (`R25`).
  - [ ] `R123e` Show when relationship grouping changes ECL membership (`R100`).
  - [ ] `R123f` Measure the memory and disk needed to build a national release on modest hardware.
  - [ ] `R123g` Isolate which Rust optimisations improved FHIR performance on equivalent responses (`R20`, `R49`).
  - [ ] `R123h` Show how to distinguish missing history evidence from a known absence of replacements (`R94`).

## Larger product capabilities

- [ ] `R61` Deliver [LOINC](loinc.md) independently of SNOMED, in this order:
  - [ ] `R61a` Ingest the LOINC Table into canonical `loinc.ndjson`. Preserve copyright notices, test with synthetic invalid check digits and verify release counts by status.
  - [ ] `R61b` Build SQLite side tables and FTS in a database with or without SNOMED.
  - [ ] `R61c` Add exact lookup with status and active-by-default CLI search with an all-status option.
  - [ ] `R61d` Add FHIR lookup and validation, refuse subsumption, and test MCP tool schemas and capability declarations with and without LOINC.
  - [ ] `R61e` Meet attribution and provenance requirements before shipping a licensed `LoincTableCore` starter database excluding externally copyrighted rows.
  - [ ] `R61f` Once both systems work end to end, extract shared routing, paging, composition and capability handling. Keep identifiers, filters, hierarchy and licensing system-specific.
- [ ] `R64` Add LOINC download and version checks against `LATEST_TESTED_LOINC` ([Q12](queries.md#q12)). Keep keys out of argv, poll at most daily, verify the published MD5, fsync before persistence and record provenance.
- [ ] `R65` Start with a [weekly LOINC reminder PR](loinc.md#keeping-the-shipped-artefact-fresh-maintainer-side-automation). After `R64`, automate verified builds for human review, without automatic publication.
- [ ] `R22` Import locally supplied ICD-10, then ICD-11 MMS, into their own canonical artefacts. Support lookup, search, codelist validation/export and FHIR. Preserve source, version and licence; do not redistribute content or assume an ICD-11 map.
- [ ] `R23` Ingest local weekly NHSBSA dm+d XML via TRUD. Normalise GTIN-8/12/13/14, resolve packs and traverse AMPP/AMP/VMP/VTM, then add BNF/ATC via `R22`. Credit [PR #38](https://github.com/pacharanero/sct/pull/38).
- [ ] `R24` Verify IPS Free Set redistribution terms before considering a starter artefact for lookup, MCP, SDK and WASM.
- [ ] `R25` Reconstruct editions from Full RF2 and module dependencies for `ecl expand --as-at` and longitudinal hierarchy, membership and lifecycle reports. Test the January 2025 osteoarthritis subtree change and retired `310640003` against [edition-specific evidence](https://github.com/pacharanero/sct/blob/b012087d99c2832e67c2810f58a5db79ee833fbd/spec/roadmap.md#L133).
- [ ] `R27` Name transient ECL result sets and combine them with AND/OR/NOT for further queries and codelists.

## Performance experiments

Defer further optimisation until a real workload shows a bottleneck. Keep NDJSON canonical and prefer SQLite for queries so users can inspect the database with standard tools. Measure before and after, including the cost to build and maintain any extra files.

- [ ] `R29` Test INTEGER SCTIDs throughout SQLite, including join affinity, FTS5 rowids and migration. Keep non-numeric targets as TEXT.
- [ ] `R30` Evaluate one-pass SQLite generation from the canonical NDJSON stream. Keep the default artefact and require opt-in for any alternative.
- [ ] `R31` For hierarchy workloads, profile SQLite queries and indexes first. Test a larger mmap limit only on databases that exceed the current limit. If needed, compare an optional, regenerable bitmap/CSR accelerator with warm SQLite plus TCT. Keep the SQLite fallback and verify identical results. Measure build/startup costs, RSS, disk, cold/warm latency and concurrency on laptop and Pi-class hardware. Exclude whole-database memory copies.
- [ ] `R121` If remote clients are bandwidth-limited, compare opt-in HTTP compression of large expansions with identity encoding on a representative network. Measure transferred bytes, CPU and client latency before choosing a threshold.

## Specialist and licence-gated extensions

- [ ] `R32` Address remaining UK Genomic Test Directory, COVID-19 and Association maps before external sources ([Q13](queries.md#q13)). Keep within-SNOMED pathology substitutions out of crossmaps. Evaluate HPO and NICIP next; check licences before MedDRA or HGNC. Preserve provenance.
- [ ] `R55` Build a synthetic [OMOP/Athena identity resolver](omop.md) before evaluating ATLAS exchange and lifecycle audits. Keep patient data out and licensed vocabularies local.
- [ ] `R104` Prototype [Parq](https://github.com/parq-fyi/spec) digest round trips locally, then privately ([Q14](queries.md#q14)). Pin Parquet writer/version, bind source and dataset manifests and record licence as `LicenseRef-` or `NOASSERTION`. Require explicit private-registry acknowledgement and access control within each licensed organisation. Never push to public or default-public namespaces. Document gaps and consult the [ods authors](https://github.com/olizilla/ods).

## Deferred distribution gates

- [ ] `R34` Sign and notarise macOS releases once Apple Developer ID funding is agreed ([Q15](queries.md#q15)).
- [ ] `R35` Set up [Windows Authenticode signing](windows-code-signing.md) after choosing a publisher ([Q16](queries.md#q16)).
- [ ] `R36` Submit to homebrew-core when adoption and release cadence qualify.
- [ ] `R37` Submit to winget after `R35`.

## Exploratory ideas

- [ ] `R111` Test the CLI example with an R user who has a recurring workflow before proposing a wrapper. Consider native bindings only for demonstrated limitations.

Keep [other ideas](https://github.com/pacharanero/sct/issues?q=is%3Aissue+is%3Aopen+label%3Aidea) on GitHub until they have an owner and delivery window.

## House-Style Audit

Audit date: 2026-12-12

Sampled [house style](https://github.com/pacharanero/house-style) at `f9ed14c`: repository setup, agents, scripts, security, CI, licensing, Rust CLI/SDK, MCP, testing, releases, clinical safety, specs, docs and presentation. Strengths include pinned Actions, Zizmor, REUSE, bounded MCP input and synthetic end-to-end tests. Tauri is still proposed.

Keep existing licence terms during [Foundation onboarding](foundation-transition.md#handover-checklist). GitHub private vulnerability reporting is disabled; `OHTF-2` already covers this. Use the [published email route](../SECURITY.md#report-privately).

## Autonomous (nightly) agent queue

Only the [nightly runbook](nightly.md#4-fallback-work) assigns work. Keep each entry independently verifiable in one session.
