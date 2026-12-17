# Research publication plan

Status: deferred. [R123 in the roadmap](roadmap.md#research-publications-deferred) owns the work. The intended reader is a clinical informatician deciding how to build, evaluate or use a terminology service.

## Publication format

Launch a **Research** section in the existing documentation when the first article is ready. Lead with the search comparison, or the fragment discussion if search needs another round of experiments. Link [benchmarks](../docs/benchmarks.md) and [FHIR conformance evidence](../docs/fhir-conformance-benchmarks.md) where they already live. Group articles by search, terminology engineering and clinical semantics as the collection grows.

Give each question one stable, plain-English page. Show the short answer, who it helps, an example and a results table first. Put enough detail below it for someone else to challenge the result:

- **What did we compare?** Prior work, baseline, intended decision, query source, selection rules and success criteria.
- **How can I repeat it?** Commands, code revision, executable and model digests, terminology edition, artefact fingerprints, hardware and settings. Include scripts and shareable synthetic fixtures.
- **Where did it fail?** Denominators, paired gains and losses, uncertainty, counterexamples, limitations and what would change the conclusion. Distinguish a retrieval result from a clinical outcome.
- **How should I cite it?** Authors, reviewers, interests, date, version, status (exploratory, independently reproduced or disputed), corrections and feedback links.

Consider a versioned [Zenodo deposit](https://help.zenodo.org/docs/deposit/manage-versions/) once a reader can reproduce the work and redistribution rights are clear. Develop a white paper from the same source when another team can repeat a prespecified comparison and the result informs a decision beyond `sct`. Keep engineering observations and unresolved questions as shorter notes.

## Feedback

End each article with two ways to respond:

- [Open a GitHub issue](https://github.com/pacharanero/sct/issues/new) for a reproducible discrepancy, an invented test case or a suggested improvement. Ask for the article version, edition, settings, expected outcome and what actually happened.
- [Discuss it in the Open Health Hub `sct` category](https://openhealthhub.org/c/sct/63). Ask: *How are you using this? Was it useful? What did you try differently, and where did you get stuck?* Welcome accounts from people who do not use GitHub.

When Open Health Hub moves to the [Open Health Technology Foundation](foundation-transition.md), verify the new forum hostname and category URL, update the shared link and check that earlier discussions remain reachable. Record confirmations and disagreements on the article and credit contributors with their consent.

Ask for fictional examples and reviewed aggregate results only. Keep patient information, raw logs, screenshots containing clinical data, licensed terminology, embeddings, individual rankings and private comparisons out of public submissions. Readers can rerun the work locally with their own authorised release. Follow the [publication rules](benchmark-runner.md#fairness-and-publication-rules).

## Search

**R123a: Can a better first result make a SNOMED shortlist worse?** Start with the number of results a user actually sees. In the [UK 43.0.0 experiments](commands/bench.md#four-embedding-profiles-r15), adding keyword and fuzzy rankings to EmbeddingGemma moved first-place hits on 200 synthetic labels from 71 to 76. At ten results, eight targets dropped out and none entered. On 67 guideline queries, four entered and three dropped out. Treat these as findings to reproduce. Keep the 47 exact-term controls separate because they reuse the guideline targets.

Compare each hybrid against its strongest individual component. Publish gains and losses by query class, first position, visible shortlist and depth 100. Account for repeated targets in uncertainty estimates. Separate live FST suggestions from completed-query hybrid search. Record end-to-end latency, build time, peak memory and storage alongside quality.

Freeze source rankings before comparing exact-match policies. The Qwen input rankings varied between runs, so recheck any apparent benefit of `--prefer-exact` on identical inputs. Measure model variability separately. Check ambiguity and missing qualifiers such as chronicity in `kidney-disease`. Repeat the [synonym pilot](commands/bench.md#synonym-pooling-pilot-r15) across the full release, controlling for hierarchy text and target inclusion.

Compare with [Lopez Osornio et al. on hybrid search](https://www.medrxiv.org/content/10.64898/2026.09.10.26362796v3.full) (preprint), [CSIRO's terminology retrieval study](https://pmc.ncbi.nlm.nih.gov/articles/PMC8861757/), [SapBERT](https://aclanthology.org/2021.naacl-main.334/) and [synonym scoring](https://doi.org/10.1145/3583780.3615036). Explain differences in language, hierarchy restrictions, query source and vocabulary size. Consider [COMETA](https://aclanthology.org/2020.emnlp-main.253/) for lay language, subject to access and edition checks.

For independent clinical evaluation, agree the visible shortlist length and minimum useful improvement in advance. Ask clinicians to write fictional tasks before seeing suggestions. Have two reviewers judge acceptable alternatives and no-answer cases without knowing the search method. Measure actual selections and time before claiming faster or safer coding.

## Engineering and clinical semantics

| Proposed article | Evidence and work needed before publication |
|---|---|
| `R123b` What does a correct hierarchy answer cost? | Reproduce the [stale subsumption defect](https://github.com/pacharanero/sct/commit/8b99738). Compare cached answers, snapshot checks and direct traversal against an independent graph at the same revision. Exercise direct and batch requests during edits. Count errors before timing correct approaches. Measure typical and tail latency, memory, disk and when the closure pays for itself. The [historical candidate](../benchmarks/history/README.md) predates the repair. |
| `R123c` What should a client do when the server cannot tell? | Contrast [Q18](fhir-conformance.md#fragment-validation) with [HL7 issue 114](https://github.com/HL7/fhir-tx-ecosystem-ig/issues/114), including the objection to a 4xx response. Recheck the discussion before publication. Test boolean-only and warning-aware clients, batch results, absent message IDs and retry against complete content. Report pinned suite failures and skips separately from structural validation. |
| `R123d` Can I reuse last year's codelist? | Start with [exact ECL compression](commands/ecl-compress.md). Agree intended membership before adding, moving and retiring concepts in a second synthetic edition. Compare the frozen list and unchanged expression with that intent. |
| `R123e` When does grouping change a codelist? | Use [grouped relationship tests](../tests/ecl-history-binding.rs). Move one attribute between groups and compare grouped and ungrouped membership, paged expansion and point validation against a terminologist's independently specified answers. |
| `R123f` Can a smaller machine build the database? | Repeat the [streaming RF2 comparison](../docs/benchmarks.md) under explicit memory limits. Measure peak memory, temporary disk and elapsed time. Verify the canonical records and explain which maps still occupy memory. |
| `R123g` Which Rust optimisation paid off? | Start with [ancestor checks per page](https://github.com/pacharanero/sct/commit/aafedfa). Vary one change at a time on the corrected server, alternate run order and verify full responses at each concurrency. Report [allocation limits](../tests/serve_allocations.rs) separately from measured savings. |
| `R123h` Does an empty result mean there is no replacement? | Compare [history evidence](../tests/history_evidence.rs) absent, loaded but empty, and populated. Test whether explicit availability labels change interpretation. A follow-up can show what [code-only projections](cross-terminology-mapping.md) lose when mappings disagree. |
