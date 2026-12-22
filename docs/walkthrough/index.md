# `sct` Walkthrough

[Start here](getting-started.md) to install `sct`, download a SNOMED CT release and build your local files. Already have an NDJSON file? [Try the search-as-you-type demo](getting-started.md#search-as-you-type).

| Guide | What's inside |
|---|---|
| [Getting started](getting-started.md) | Install, download RF2, build NDJSON + SQLite, full-text search, CTV3 crossmaps |
| [Search-as-you-type](../commands/sayt.md) | Instant offline autocomplete: interactive TUI, stdio protocol, and an HTTP endpoint |
| [Refsets and code lists](refsets-codelists.md) | Browse reference sets; build, compose, import, validate, and export clinical code lists |
| [Parquet and DuckDB](parquet-duckdb.md) | Export to Parquet for analytics with DuckDB, pandas, Polars, or Spark |
| [Semantic search and LLMs](semantic-llm.md) | Markdown export for RAG, vector embeddings, semantic search, MCP server |
| [Transitive Closure Table](transitive-closure.md) | O(1) subsumption queries with precomputed ancestor-descendant pairs |
| [Interactive UIs](interactive-uis.md) | Terminal UI and browser-based GUI for browsing concepts |
| [Everything else](everything-else.md) | Release diff, artefact inspection, performance, layered builds, command reference |

---

## Data map

`sct ndjson` joins the RF2 files once per release. The SQLite database built from that NDJSON file supports local queries, the FHIR server and the MCP server. The same NDJSON file can also produce Parquet for analytics, Markdown for reading or Arrow embeddings for semantic search.

<div class="data-map" role="region" aria-label="Files and commands in the SNOMED CT pipeline" markdown>

```mermaid
flowchart TD
    RF2["SNOMED RF2 release"] -->|"sct ndjson · build once per release (~42 s / 838k concepts)"| N[("canonical NDJSON artefact")]

    N -->|"sct sqlite"| DB[("snomed.db · SQL + full-text search<br/>+ transitive closure (sct tct)")]
    N -->|"sct parquet"| PQ[("snomed.parquet · analytics with DuckDB / pandas")]
    N -->|"sct markdown"| MD["snomed-concepts/ · one file per concept (RAG)"]
    N -->|"sct embed"| AR[("snomed-embeddings.arrow")]

    DB --> QUERY["sct lexical · lookup · ecl<br/>refset · map · diagram · codelist"]
    DB --> SERVE["sct serve · FHIR R4 server"]
    DB --> MCP["sct mcp · AI tool use via Claude"]
    AR --> SEM["sct semantic · vector search"]
```

</div>

### Key `sct` design principles

- **Local search** - SQLite and FST queries run offline. Downloads and Ollama-backed searches use a network connection.
- **Deterministic** - same RF2 + locale always produces identical output files, which can be version-controlled, diffed, and audited.
- **File based** - each artefact is a single portable file (or directory of files) that can be copied, versioned, and used with standard tools. No custom server or API needed at query time.
- **No special tools required** - query the SQLite database with `sqlite3`, do analytics with DuckDB or pandas, search with `jq` or `ripgrep`, read concept details in VSCode or a Markdown viewer, or use the MCP server to integrate with LLMs like Claude.
