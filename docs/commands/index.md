# Commands

Have a concept identifier? Use [`sct lookup`](lookup.md). Have a phrase such as “heart attack”? Use [`sct lexical`](lexical.md). Both read a local SQLite database. If you have a release ZIP, [build the database and run your first search](../index.md#run-your-first-search).

## Get and build data

- Download a UK release from NHS TRUD with [`sct trud`](trud.md).
- Convert an RF2 snapshot to one JSON record per concept with [`sct ndjson`](ndjson.md), then build the database with [`sct sqlite`](sqlite.md).
- Export the NDJSON file to [Parquet for analysis](parquet.md) or [Markdown for browsing](markdown.md).
- Build a [transitive closure table](tct.md) for hierarchy queries or [vector embeddings](embed.md) for semantic search.

## Search and explore

- [Compare search methods](search.md), [search by keyword](lexical.md) or [search by meaning](semantic.md).
- Build a [typo-tolerant index](fst.md) and try [search as you type](sayt.md).
- [Look up a code](lookup.md), check its [historical status](history.md) or [draw a concept diagram](diagram.md).
- Find [proximal primitive supertypes](proximal-primitives.md) or estimate the [size of a subtree](size.md).
- [Inspect a compositional grammar expression](scg.md) or [query a set of concepts with ECL](ecl.md).

## Code lists and mappings

- Inspect a [reference set](refset.md) or [build and validate a code list](codelist.md).
- [Map codes between terminologies](map.md), [import Read v2 maps](read2.md) or [read Data Migration Workbench files](dmwb.md).

## Connect and serve

- Browse concepts in the [terminal](tui.md) or [experimental web interface](gui.md).
- Start a [FHIR terminology server](serve.md) or connect an AI client to the [MCP server](mcp.md).

## Utilities

- [Find the active database](paths.md), [inspect a file](info.md) or [compare releases](diff.md).
- [Cite a source or artefact](cite.md), [benchmark your system](bench.md) or [set up shell completions](completions.md).
