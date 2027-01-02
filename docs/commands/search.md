# sct search

**One front door onto every search strategy `sct` offers.** `sct` grew keyword, typo-tolerant, and meaning-based search as separate mature commands - `sct lexical`, `sct sayt --fuzzy`, `sct semantic` - each good at a different job, but with no single place that names the choice. `sct search <mode>` is that place.

**When to use:** you want to pick a search strategy explicitly, or you're not sure which of `lexical`/`semantic`/`fuzzy` fits your query. If you already know you want keyword search, `sct lexical` works exactly the same and is one word shorter.

Fuzzy search shares the typeahead engine: a multi-word query such as `infarction myo` can match a prefix of the final word in any position. See [sct sayt](sayt.md) for the expansion limit and matching caveats.

---

## Usage

```
sct search lexical  <QUERY|-> [the same options as `sct lexical`]
sct search semantic <QUERY|-> [the same options as `sct semantic`]
sct search fuzzy    <QUERY|-> [--index <FILE>] [--limit <N>] [--format text|json|yaml] [--ids]
sct search hybrid   <QUERY|-> [--db <FILE>] [--index <FILE>] [--embeddings <FILE>] [--dense-weight <W>] [--lexical-weight <W>] [--fuzzy-weight <W>] [--rrf-k <K>] [--prefer-exact] [--limit <N>] [--format text|json|yaml] [--ids]
```

All modes default to 10 results per query. `--limit` must be at least 1. Semantic and hybrid search accept up to 1,000 results per query.

---

## The three modes

| Feature | `sct search lexical` | `sct search fuzzy` | `sct search semantic` |
|---|---|---|---|
| Basis | Keyword matching (FTS5) | Prefix + multi-word + typo-tolerant (FST) | Meaning / vector similarity |
| Input | SQLite `.db` | FST `.fst` | Arrow `.arrow` + Ollama |
| Speed | Instant | Sub-millisecond | ~1-2 s (embedding the query) |
| Finds a misspelled term | No | Yes (1-2 edit Levenshtein) | Sometimes, if the model generalises |
| Finds synonyms | Only if indexed | Only if indexed | Yes |
| Finds related concepts without shared words | No | No | Yes |
| Works offline | Yes | Yes | Requires local Ollama |

There is no default mode and no bare `sct search <query>` - naming one explicitly is the point of this command. If you don't know which to reach for: you know the word but might have mistyped it → `fuzzy`; you know the word and spelled it right → `lexical`; you're describing the concept rather than naming it → `semantic`.

---

## `lexical` and `semantic`: genuine passthroughs

`sct search lexical` and `sct search semantic` are not reimplementations - they carry the real `sct lexical`/`sct semantic` argument types and call straight into the same functions. Output, flags, batch-stdin handling, and error messages are identical to invoking the shorter command directly; there is no drift to worry about between the two spellings. See [`sct lexical`](lexical.md) and [`sct semantic`](semantic.md) for their full option references.

## `fuzzy`: the same engine as `sct sayt --fuzzy`, in a one-shot form

`sct sayt` searches as you type, live in a terminal or over a stdio/HTTP line protocol - built for a session, not a single query. `sct search fuzzy` calls the exact same `search_typeahead` engine (whole-term prefix, then multi-word intersection, then a Levenshtein-tolerant fuzzy fallback when the cheaper passes found little) but wraps it as an ordinary one-shot command: `--format text|json|yaml`, `--ids` for piping, batch stdin (`-`), and a `--provenance` footer, matching the conventions every other `sct` query command follows.

```bash
sct search fuzzy "asthm" --index snomed.fst
```

Example output:

``` { .text .no-copy }
195967001           Asthma (disorder)
```

```bash
sct search fuzzy "asthma" --index snomed.fst --format json
```

Example output:

``` { .text .no-copy }
{
  "results": [
    { "id": "195967001", "display": "Asthma", "score": 0.8, "tag": "disorder", "active": true }
  ]
}
```

The JSON shape matches `sct sayt --stdio` and `sct serve`'s `/autocomplete` exactly (`id` as a string, since SCTIDs exceed JavaScript's safe-integer range) - not `sct lexical`'s result shape, because the FST index genuinely knows different things about a concept. It has a preferred term and a semantic tag, but no FSN and no hierarchy name, so text output shows `<id>  <term> (<tag>)` rather than the fuller line `sct lexical`/`sct semantic` render from SQLite. A retired concept is flagged with the same `⚠ [INACTIVE]` marker every other search surface uses.

`sct fst search --fuzzy <N>` still exists as the lower-level primitive: a single Levenshtein pass at an explicit edit distance, with no prefix/word fallback and no `--format`/batch/provenance handling, useful for development and benchmarking (`benchmarks/fst_bench.rs`). `sct search fuzzy` sits above it the same way `sct lexical` sits above raw FTS5, or `sct sqlite` sits above hand-written SQL.

## `hybrid`: experimental weighted fusion

Use `sct search hybrid --prefer-exact "myocardial infarction"` when looking up a known preferred term. Before applying `--limit`, this puts an active result first only if the FST search found it, its preferred term matches and no other indexed concept shares the wording through a preferred term, synonym or fully specified name without the semantic tag. Even an inactive alternative in the index blocks promotion. Matching uses Unicode NFC, lowercase and collapsed whitespace. Punctuation and accents matter.

This option requires a positive fuzzy weight and an index built with display terms. The result carries `exact_preferred: true` in structured output. Scores and source ranks retain their original values, so use the returned order. Uniqueness only applies to this index. Review the concept before coding, especially when a query leaves out a qualifier such as chronicity.

`sct search hybrid` runs the meaning-based, keyword and typo-tolerant searches and merges them with weighted reciprocal-rank fusion (RRF). Each concept earns `weight / (k + position)` points from every search that finds it, and the points are added up. A concept several searches agree on rises; one found by a single search stays lower.

```bash
sct search hybrid "heart attack" --limit 3
```

Example output:

``` { .text .no-copy }
22298006            Myocardial infarction  [dense #1, lexical #2, fuzzy #1]
```

Each line shows which searches found the concept and at what position, so a surprising result can be traced back to the search that surfaced it. `--format json` adds the same `source_ranks` per result and a `fusion` object recording the method, `k` and weights used.

The weights are the sliders:

| Flag | Default | Effect |
|---|---|---|
| `--dense-weight` | `1.0` | How much the meaning-based (Ollama) ranking counts. `0` leaves it out. |
| `--lexical-weight` | `1.0` | How much the keyword (FTS5) ranking counts. `0` leaves it out. |
| `--fuzzy-weight` | `1.0` | How much the typo-tolerant (FST) ranking counts. `0` leaves it out. |
| `--rrf-k` | `60` | Small `k` rewards top positions heavily; large `k` flattens the differences. |
| `--depth` | `100` | How many results each search contributes before fusing. |

### Which search works best?

`sct sayt` suggests concepts while you type, using the local FST. `sct search hybrid` takes a completed query and combines fuzzy, keyword and meaning-based results. The embedding model affects only the meaning-based part.

On **67 guideline-derived queries**, hybrid search with EmbeddingGemma put the expected concept in the first ten results seven more times than Nomic v2. Both ranked it first 23 times.

| Hybrid search model | First result | First ten | MRR |
|---|---:|---:|---:|
| EmbeddingGemma | 23/67 | **39/67** | 0.415 |
| Nomic v2 MoE | 23/67 | 32/67 | 0.383 |
| Nomic v1.5 | 21/67 | 31/67 | 0.383 |
| Qwen3 Embedding 0.6B | 20/67 | 33/67 | 0.376 |

UK Monolith 43.0.0, 843,975 concepts, equal weights, `k = 60`, depth 100. Mean reciprocal rank (MRR) awards 1 for first place, ½ for second, ⅓ for third and zero for a miss at depth 100.

**Already know the term?** On 47 exact preferred terms, fuzzy search alone ranked 46 first. Hybrid search with EmbeddingGemma ranked 32 first, rising to 44 with `--prefer-exact`. Try [the benchmark](bench.md#compare-retrieval-strategies) on your own queries. Hybrid search remains experimental.

**Does the result carry over?** On a separate set of 200 synthetic workflow labels from Synthea, hybrid search with Nomic v1.5 put 131 targets in the first ten, against 125 for EmbeddingGemma. The models tied on conditions. The difference came from procedure labels. These labels are a proxy for search queries. We still need independently reviewed clinical examples before changing defaults.

**It does not quietly degrade.** The database, FST index and embeddings must come from the same release and content (checked by release identifier and fingerprint), and if Ollama is unreachable the command fails with a message saying so rather than returning keyword-only results. To run without the meaning-based part on purpose, pass `--dense-weight 0`; Ollama is then not contacted.

`--db`, `--embeddings` and `--index` use the usual discovery order; with no `--index`, the `.fst` beside the database with the same name is used first. Batch stdin (`-`) accepts up to 100 queries.

## See also

- [`sct lexical`](lexical.md) - keyword search, full option reference
- [`sct semantic`](semantic.md) - meaning-based search, full option reference
- [`sct sayt`](sayt.md) - the live search-as-you-type surfaces `fuzzy` shares its engine with
- [`sct fst`](fst.md) - build the FST index `fuzzy` queries, and the lower-level `fst search` primitive
