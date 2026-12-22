# Getting Started

Install `sct`, download a [licensed SNOMED CT release](../sdk/data-licensing.md) and build a searchable database. If you already have an RF2 ZIP, [start with the NDJSON build](#build-the-ndjson-artefact).

---

## Installation

`sct` publishes prebuilt binaries for **Linux**, **macOS**, and **Windows**, plus Homebrew, Scoop, the AUR, `.deb`/`.rpm` packages, and Cargo. **See [Install on the home page](../index.md#install)** for every option, with per-platform instructions and checksum verification.

The quickest path if you already have a [Rust toolchain](https://rustup.rs):

```bash
cargo install sct-rs
```

Verify the install:

```bash
sct --version
```

> Optionally, generate [shell completions](../commands/completions.md) for your shell at this point.

---

## Get SNOMED RF2 Data

SNOMED CT is distributed as RF2 (Release Format 2) - a set of TSV files.

### Option A - Automated download with `sct trud` (recommended for UK users)

`sct trud` authenticates with [NHS TRUD](https://isd.digital.nhs.uk/trud), downloads the
correct release zip, verifies its SHA-256 checksum, and can optionally run the full build
pipeline in one command.

**Full details:** [`sct trud`](../commands/trud.md)

#### 1. Get your TRUD API key

1. Register or sign in at [isd.digital.nhs.uk/trud](https://isd.digital.nhs.uk/trud/users/guest/filters/0/account/form)
2. Subscribe to the **UK Monolith** (item 1799) - includes International + UK Clinical + UK Drug (dm+d) + UK Pathology, pre-merged
3. Your API key is shown on your [TRUD account page](https://isd.digital.nhs.uk/trud/users/authenticated/filters/0/account/manage)

The key is a plain string. It is tied to your account credentials: if you change your TRUD
email or password, the key is regenerated and the old one stops working immediately.

#### 2. Store the key safely

Save the key in a private file named `my-trud-key.txt` with a text editor. Pass it on stdin to keep it out of your shell history. `sct trud auth` saves the key in your configuration and warns you if it cannot reach TRUD to verify it.

```bash
sct trud auth < my-trud-key.txt
```

Keep both files out of version control. See [other ways to supply the key](../commands/trud.md#supplying-the-api-key) for automation and password managers.

#### 3. Download and build

```bash
sct trud download --edition uk_monolith --pipeline
```

The pipeline builds both NDJSON and SQLite. You can now search without repeating the manual build. Use the database path printed by the pipeline with `--db` if you have more than one release.

```bash
sct lexical "heart attack"
```

You can skip ahead to [Search as you type](#search-as-you-type). In the examples below, replace `snomed.ndjson` and `snomed.db` with the paths printed by the pipeline.

---

### Option B - Manual download

If you prefer to download the zip yourself:

- **UK edition:** [NHS TRUD](https://isd.digital.nhs.uk/trud) - subscribe to item **1799** (UK Monolith, recommended)
  - Includes: International + UK Clinical + UK Drug (dm+d) + UK Pathology, pre-merged
  - Note: item 101 is the Clinical Edition (no dm+d); item 105 is the Drug Extension on its own
- **International edition:** [SNOMED MLDS](https://mlds.ihtsdotools.org/)
- **IPS Free Set:** Available without affiliate membership from SNOMED MLDS

`sct` accepts the zip directly or an already-extracted directory.

> **Confused by the NHS TRUD download options?** See [UK Edition structure](../uk-edition-structure.md)
> for a plain-English guide to the different release types, what's in each zip, and how to decode the filenames.

---

## Build the NDJSON Artefact

The first step is always `sct ndjson`. This joins the RF2 tables and produces the
canonical intermediate artefact that everything else is built from.

Run [`sct ndjson`](../commands/ndjson.md) in a new working directory. Replace `release.zip` with the path to your downloaded file.

```bash
sct ndjson --rf2 release.zip --output snomed.ndjson
```

`sct` reads the ZIP or an extracted RF2 directory and writes one JSON object per concept. Keep the resulting files private under the terms of your SNOMED CT licence.

## Search as you type

!!! tip "⚡ Try offline autocomplete in your terminal"
    Run these commands in the directory where you [built `snomed.ndjson`](#build-the-ndjson-artefact). If you used `sct trud download --pipeline`, replace `snomed.ndjson` with the path printed after `NDJSON:`.

    ```bash
    sct fst build --ndjson snomed.ndjson --output snomed.fst
    sct sayt --index snomed.fst
    ```

    Type `myocard` to see matches as you type. Press `Esc` to quit. You only need to build the index once per release.

    To use autocomplete in an app, see [`sct sayt`](../commands/sayt.md) for the `--stdio` protocol and the HTTP `/autocomplete` endpoint.

## SQLite + Full-Text Search

Load the NDJSON file into SQLite with [`sct sqlite`](../commands/sqlite.md), then [search by keyword](../commands/lexical.md):

```bash
sct sqlite --ndjson snomed.ndjson --output snomed.db
sct lexical --db snomed.db "heart attack"
```

For example, [look up](../commands/lookup.md) the full record for myocardial infarction:

```bash
sct lookup --db snomed.db 22298006
```

On my machine, building the database takes about 32 seconds for the UK Monolith release with 837,930 active concepts. The resulting `snomed.db` file is about 1.9 GB.

## Inspect the NDJSON file

On my laptop, `sct ndjson` takes about 42 seconds for the UK Monolith release with 837,930 active concepts. The resulting NDJSON file is about 1.3 GB. You can open it in VS Code to inspect individual records.

Use `jq` to find the same record in the NDJSON file:

```bash
jq 'select(.id == "22298006")' snomed.ndjson
```

Example output (fields vary with the release and build options):

``` { .json .no-copy }
{
  "id": "22298006",
  "fsn": "Myocardial infarction (disorder)",
  "preferred_term": "Myocardial infarction",
  "synonyms": [
    "Infarction of heart",
    "Cardiac infarction",
    "Heart attack",
    "Myocardial infarct",
    "MI - myocardial infarction"
  ],
  "hierarchy": "Clinical finding",
  "hierarchy_path": [
    "SNOMED CT Concept",
    "Clinical finding",
    "Finding of trunk structure",
    "Finding of upper trunk",
    "Finding of thoracic region",
    "Disorder of thorax",
    "Disorder of mediastinum",
    "Heart disease",
    "Structural disorder of heart",
    "Myocardial lesion",
    "Myocardial necrosis",
    "Myocardial infarction"
  ],
  "parents": [
    {
      "id": "251061000",
      "fsn": "Myocardial necrosis (disorder)"
    },
    {
      "id": "414545008",
      "fsn": "Ischemic heart disease (disorder)"
    }
  ],
  "children_count": 14,
  "active": true,
  "module": "900000000000207008",
  "effective_time": "20020131",
  "attributes": {
    "associated_morphology": [
      {
        "id": "55641003",
        "fsn": "Infarct (morphologic abnormality)"
      }
    ],
    "finding_site": [
      {
        "id": "74281007",
        "fsn": "Myocardium structure (body structure)"
      }
    ]
  },
  "ctv3_codes": [
    "X200E"
  ],
  "read2_codes": [],
  "refsets": [
    "1127601000000107",
    "1382531000000102"
  ],
  "relationships": [
    {
      "type_id": "116676008",
      "destination_id": "55641003",
      "group": 1
    },
    {
      "type_id": "363698007",
      "destination_id": "74281007",
      "group": 1
    }
  ],
  "crossmaps": [],
  "schema_version": 5
}
```

Here are some examples of mini-queries you can run directly on the NDJSON file with `jq` or `grep`:

Get all Procedures:

```bash
grep '"hierarchy":"Procedure"' snomed.ndjson | wc -l
```

Get all concepts with "heart" in the preferred term:

```bash
jq 'select(.preferred_term | test("heart"; "i")) | {id, preferred_term}' snomed.ndjson
```

Get a concept via CTV3 code (UK edition only):

```bash
jq 'select(.ctv3_codes | index("X200E"))' snomed.ndjson
```

### Programmatic access

You can look inside the NDJSON file with any language that can read it eg. Python:

Prints all concepts that have CTV3 codes, with their preferred term and list of CTV3 codes:

```python
import json
with open('snomed.ndjson') as f:
    for line in f:
        rec = json.loads(line)
        if rec['ctv3_codes']:
            print(f"{rec['id']}\t{rec['preferred_term']}\t{rec['ctv3_codes']}")
```

For more complex queries, use the SQLite database you built earlier or [export to Parquet](parquet-duckdb.md).

---

## Query the database with SQL

Run these examples from the directory containing `snomed.db`.

!!! note "Installing `sqlite3`"
    These examples use the `sqlite3` command-line tool. `sct` itself embeds SQLite and never needs it, but the `sqlite3` CLI isn't preinstalled on every platform: macOS ships with it; on Debian/Ubuntu run `sudo apt install sqlite3`, on Fedora `sudo dnf install sqlite`, and on Windows download the "command-line tools" bundle from [sqlite.org/download.html](https://www.sqlite.org/download.html).

LLMs are excellent at generating SQL queries, so you can also use any LLM to generate custom SQL queries for you on demand. `sct` includes an MCP server that exposes the database as 'tools' to LLMs in a standard way for interactive querying - see [Semantic search and LLMs](semantic-llm.md).

Free-text search (FTS5)

```bash
sqlite3 snomed.db \
  "SELECT id, preferred_term FROM concepts_fts WHERE concepts_fts MATCH 'heart attack' LIMIT 5"
```

Direct concept lookup

```bash
sqlite3 snomed.db \
  "SELECT preferred_term, json(attributes) FROM concepts WHERE id = '22298006'"
```

Browse by hierarchy

```bash
sqlite3 snomed.db \
  "SELECT id, preferred_term FROM concepts WHERE hierarchy = 'Procedure' LIMIT 10"
```

Recursive subsumption via IS-A table

```bash
sqlite3 snomed.db \
  "WITH RECURSIVE descendants(id) AS (
    SELECT DISTINCT child_id FROM concept_isa WHERE parent_id = '22298006'
    UNION
    SELECT ci.child_id FROM concept_isa ci JOIN descendants d ON ci.parent_id = d.id
  )
  SELECT DISTINCT c.preferred_term FROM concepts c JOIN descendants d ON c.id = d.id LIMIT 20"
```

For simple lexical searches, I added a `sct lexical` subcommand that generates SQL queries for you, so you don't have to write the raw SQL yourself. It supports free-text search, hierarchy filtering, and prefix search:

```bash
sct lexical --db snomed.db "heart attack" --limit 10
sct lexical --db snomed.db "diabetes" --hierarchy "Clinical finding"
sct lexical --db snomed.db "amox*"      # prefix search
```

> **Docs**: [`sct lexical`](../commands/lexical.md)

> For more advanced and interesting SQL queries, see the [`sct sqlite` documentation](../commands/sqlite.md)

---

## UK Crossmaps: CTV3

**UK edition only.** The CTV3 (Clinical Terms Version 3) crossmaps are available when building from a
UK NHS SNOMED CT release (UK Monolith or UK Clinical Edition from [NHS TRUD](https://isd.digital.nhs.uk/trud)).
They are parsed automatically from the `der2_sRefset_SimpleMap` reference set (refset ID `900000000000497000`).

CTV3 is the legacy NHS terminology used in GP and secondary care systems before SNOMED CT. Having
SNOMED → CTV3 mappings is useful for:

- **Migrating data** from legacy systems that recorded CTV3 codes
- **Interoperability** with older clinical records
- **Reporting** to systems that still consume CTV3
- **Learning and exploration** - see how concepts were mapped from CTV3 to SNOMED CT

Over 380,000 concepts have CTV3 mappings in the UK Monolith release. Read v2 codes are not distributed
as a separate refset in current UK releases.

**Data structure:**

The SQLite database includes:

- `concepts.ctv3_codes` - JSON array of CTV3 codes for each concept
- `crossmaps` table - general cross-terminology rows, including CTV3 → SNOMED
  SimpleMap rows
- `concept_maps` table - legacy reverse index retained for compatibility

**Example queries:**

Forward: SNOMED → CTV3 code

```bash
sqlite3 snomed.db "SELECT id, preferred_term, ctv3_codes FROM concepts WHERE id = '22298006'"

# 22298006|Myocardial infarction|["X200E"]
```

Reverse: CTV3 code → SNOMED concept

```bash
sqlite3 snomed.db "
  SELECT c.id, c.preferred_term, c.hierarchy
  FROM concepts c
  JOIN concept_maps m ON c.id = m.concept_id
  WHERE m.code = 'X200E' AND m.terminology = 'ctv3'"

# 22298006|Myocardial infarction|Clinical finding
```

---

## Next steps

With SQLite built, you can now:

- [Browse reference sets and build code lists](refsets-codelists.md) - explore what refsets are in the release and curate clinical code lists
- [Export to Parquet](parquet-duckdb.md) - analytics with DuckDB, pandas, Polars, or Spark
- [Semantic search and LLMs](semantic-llm.md) - Markdown export, vector embeddings, MCP server
- [Everything else](everything-else.md) - transitive closure table, interactive UIs, release diff, and more
