# sct semantic

Semantic similarity search over a SNOMED CT Arrow IPC embeddings file.

Embeds your query text via Ollama and performs cosine similarity against all concept embeddings in the `.arrow` file produced by [`sct embed`](embed.md). Returns the concepts whose meaning is closest to your query text, including some concepts that don't share any keywords with it.

!!! warning "Experimental - read this before trusting a result"
    `sct semantic` runs a small, general-purpose text-embedding model (`nomic-embed-text` by default) - not a language model, and not one trained on medical text. It is genuinely useful as an **adjunct** to keyword search, surfacing paraphrase-level matches that [`sct lexical`](lexical.md) structurally cannot find. It is **not** reliable enough to trust unreviewed, and it has no real clinical or world knowledge: it does well when a query shares *some* vocabulary root with a concept's own text, and it can fail outright on idiomatic phrases that don't ("sugar sickness" for diabetes, "sticky blood" for hypercoagulable state - see [Known limitations](#known-limitations) below for real, verified examples).

    [`sct lexical`](lexical.md) provides deterministic keyword matching, not a guarantee of clinical correctness or complete retrieval. An LLM using [`sct mcp`](mcp.md) can help explore candidates, but real concept identifiers do not make its interpretation clinically validated. Review the selected concept's fully specified name, descriptions, hierarchy and clinical context before using any search result in a codelist or care workflow. See the [project safety record](https://github.com/pacharanero/sct/blob/main/SAFETY.md).

---

## Usage

```
sct semantic <QUERY|-> [--embeddings <FILE>] [--model <MODEL>] [--ollama-url <URL>] [--limit <N>] [--format text|json|yaml]
```

## Options

| Flag | Default | Description |
|---|---|---|
| `<QUERY>` | *(required)* | Natural-language search query. Pass `-` to read one complete query per line from stdin. |
| `--embeddings <FILE>` | discovered (see [Path resolution](../path-resolution.md)) | Arrow IPC file produced by `sct embed`. |
| `--model <MODEL>` | `nomic-embed-text` | Supported profile (`nomic-embed-text`, pinned `:v1.5`, `nomic-embed-text-v2-moe`, `qwen3-embedding:0.6b`, or `embeddinggemma`) - must match the built artefact. |
| `--ollama-url <URL>` | `http://localhost:11434` | Ollama base URL. |
| `--limit <N>` | `10` | Maximum number of results per query (up to 1000). |
| `-f, --format <FORMAT>` | `text` | Output format: `text`, `json`, or `yaml`. |
| `--ids` | off | Emit only matching SCTIDs (newline-delimited) for piping into other commands; mutually exclusive with an explicit `--format`. |
| `--template <TEMPLATE>` | `{score} \| {id} \| {pt}` | Override the per-result line template (text output only). See [`sct refset`](refset.md) for the variable list. |
| `--provenance` / `--no-provenance` | on for TTY, off otherwise | Show/hide release provenance (edition, release date) on this query's output. |

---

## Prerequisites

Ollama must be running with the same model that was used to build the embeddings:

```bash
ollama serve
ollama pull nomic-embed-text  # if not already pulled
```

The Arrow file also records the document-text scheme used by `sct embed`. A file carrying a different explicit scheme is rejected because its scores are not comparable with the current query-time convention; older files without this metadata remain readable with a warning.

---

## Examples

```bash
# Paraphrase queries that share no SNOMED vocabulary at all - sct lexical
# returns nothing for any of these; sct semantic finds real candidates
sct semantic "can't stop peeing"          # → urinary urgency/incontinence concepts
sct semantic "chest pain climbing stairs" # → chest pain disorder concepts

# Return more results
sct semantic "difficulty breathing" --limit 20

# Pipe matching SCTIDs into a code list (review the file before trusting it -
# see the warning above)
sct semantic "urinary urgency" --ids --limit 30 | sct codelist add urgency.codelist -

# Use the pinned alias of the currently supported Nomic profile
sct semantic "fracture" \
  --embeddings snomed-embeddings.arrow \
  --model nomic-embed-text:v1.5

# Use embeddings on a remote host
sct semantic "epilepsy" --ollama-url http://192.168.1.100:11434

# Search several queries in one Ollama request and one Arrow scan
printf '%s\n' 'heart attack' 'difficulty breathing' \
  | sct semantic - --format json
```

---

## Batch input

Passing `-` reads each trimmed, nonblank stdin line as a complete query, with a 64 KiB line limit. `--limit` applies to each query, input order and duplicates are preserved, and batches are capped at 100 queries. The whole batch is embedded in one Ollama `/api/embed` request before the Arrow file is scanned once for every query.

Text and `--ids` output flatten result sets in query order; `--ids` cannot be combined with an explicit `--format`. JSON and YAML emit one document shaped as `{ "items": [{ "input": "heart attack", "result": [...] }] }`; use a structured format when the caller needs query/result boundaries. The command validates the complete Ollama response and finishes every search before writing stdout. Results are ordered by descending cosine score, then SCTID for stable ties, while memory for ranked candidates is bounded to the number of queries multiplied by `--limit`.

---

## Output

```bash
sct semantic "can't stop peeing"
```

Example output:

``` { .text .no-copy }

0.6815 | 87557004 | Urge incontinence of urine
0.6762 | 249296002 | Sudden stoppage of urine flow
0.6757 | 299271000000100 | Urge to pass urine again shortly after finishing voiding
0.6710 | 249289004 | Must urinate repeatedly to empty urinary bladder
0.6562 | 5972002 | Delay when starting to pass urine
```

(Real output, UK Monolith 42.3.0, `nomic-embed-text`. The columns are `{score} | {id} | {preferred_term}`.)

The first column is the **cosine similarity** between the query vector and the concept embedding - a value between -1 and 1, where 1 means identical direction in vector space and larger values rank as more similar. Scores are model-dependent, not calibrated confidence probabilities.

**There is no reliable score threshold that separates a good match from noise.** With `nomic-embed-text`, real scores across a wide range of queries cluster in roughly 0.60-0.80 whether the top result is exactly right or completely wrong - a score of 0.66 might be a solid clinical match, or it might be latching onto an unrelated word (see [Known limitations](#known-limitations)). Judge the returned *concept*, not the number. What the number *is* reliable for is relative ranking within one query's results - rank 1 is the model's best guess, and results usually degrade in relevance as you go down the list, even if the score gap between them is small.

A retired concept can rank highly - a semantic match does not care whether SNOMED International has withdrawn the code - so it is flagged rather than silently returned: text output is prefixed with `⚠ [INACTIVE]`, and `--format json`/`yaml` carry an `active` field on every result. Only possible against embeddings built from `sct ndjson --include-inactive`.

---

## How it works

1. The query text, or an ordered stdin batch, is sent to Ollama's `/api/embed` endpoint as one input array.
2. The `.arrow` file is scanned once; cosine similarity is computed between every query vector and each concept embedding.
3. The top-N concepts for each query are printed in input order.

The model profile specifies [separate formats for queries and concepts](embed.md#embedding-text-format). The Arrow scan runs locally. If `--ollama-url` points to another machine, that machine receives the query text.

If a query or stored vector cannot be scored, the command stops before printing any results, including `--ids`. For an invalid Arrow row, check the model and rebuild the file with `sct embed`. The checks cannot detect a server returning valid vectors in the wrong order.

---

## Comparison with `sct lexical`

| Feature | `sct lexical` | `sct semantic` |
|---|---|---|
| Basis | Keyword matching (FTS5) | Meaning / vector similarity |
| Input | SQLite `.db` | Arrow `.arrow` + Ollama |
| Speed | Instant | A few seconds (Ollama round-trip + scanning the full `.arrow` file - observed 2-7 s on an 838k-concept UK Monolith) |
| Finds synonyms | Only if indexed | Yes |
| Finds related concepts without shared words | No | Yes |
| Works offline | Yes | Requires local Ollama |
| Deterministic / reliable | Yes | No - review results before trusting them |

Use `sct lexical` when you know the SNOMED term, or need a dependable, repeatable result. Use `sct semantic` for exploring plain-language descriptions, but check what it returns.

---

## Known limitations

Real, verified failures from testing against the UK Monolith with `nomic-embed-text` - kept here so expectations stay calibrated as the model or embedding scheme change.

**Idiomatic phrases the model has no medical grounding for.** A colloquial phrase that doesn't share a vocabulary root with its clinical concept can fail outright, with no signal in the score that anything went wrong:

```bash
sct semantic "sticky blood" --limit 3
```

Example output:

``` { .text .no-copy }
0.6286 | 276403006 | Neonatal cord sticky
0.6222 | 104051000119105 | Exposure to body fluid due to accidental needle stick injury
0.6195 | 77262006 | Heel stick
```

The intended target - hypercoagulable state - never appears. The model has latched onto "sticky" and "stick" as tokens, not the medical idiom.

**Synonym dilution.** A concept whose *preferred term* is technical/Latin, but whose colloquial synonym is one of several in a list, can rank behind concepts that merely repeat the query phrase. Against the 29 July 2026 UK Monolith embeddings, `sct semantic "heart attack"` puts *Myocardial infarction* (`22298006`) at rank 31 (score 0.6934), behind concepts that contain the complete phrase literally and inactive historical concepts containing "heart". This is worse than the earlier active-only July 1 artefact's rank 11 and demonstrates why release/profile provenance and active-status policy belong in the benchmark.

**Misspellings can erase the useful half of a query.** `sct semantic "heart attak"` does not return *Myocardial infarction* in the top 1,000: the misspelled token loses its "attack" signal and results drift toward concepts containing "heart". The complementary lexical index already recovers this case deterministically - `sct fst search "heart attak" --fuzzy 2` returns `22298006` first - so the improvement plan evaluates hybrid fuzzy-lexical and dense retrieval rather than expecting an embedding model to be a spell checker.

**Colloquial symptom language may be interpreted literally.** `sct semantic "burning when I wee"` ranks *Scalding pain on urination* (`58250006`, an active child of Dysuria) 407th with score 0.5824, while thermal-burn accidents involving kettles, saucepans, and steam occupy the top results. The phrase is a common, non-specialist description of a real medical need, but the model overweights the literal sense of "burning" and does not connect "wee" strongly enough to urination.

**Category drift.** A query can land in the right clinical neighbourhood but the wrong part of SNOMED's hierarchy. `sct semantic "water on the lungs"` top-scores *Measurement of extravascular lung water* (a procedure) rather than the disorder a clinician means by that phrase (pulmonary oedema).

None of this is a bug in `sct` - the scores are exactly what the embedding model produces for the given text, reproducibly. It reflects `nomic-embed-text` being a general-purpose model with no medical fine-tuning. A future improvement path (per-synonym embeddings with max-pooling, or a clinically-trained model) is tracked in [`spec/roadmap.md`](https://github.com/pacharanero/sct/blob/main/spec/roadmap.md); until then, treat every result as a candidate to review, not an answer.

---

## See also

- [`sct search`](search.md) - one front door onto lexical, fuzzy, and semantic search, with a comparison table
- [`sct lexical`](lexical.md) - keyword search (faster, no Ollama required)
- [`sct embed`](embed.md) - build the embeddings file
- [`sct mcp`](mcp.md) - the same search exposed as `snomed_semantic_search` for AI clients
