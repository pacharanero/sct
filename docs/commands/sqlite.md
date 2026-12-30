# sct sqlite

Load a SNOMED CT NDJSON artefact into a SQLite database with full-text search (FTS5).

**When to use:** you want keyword/phrase search, SQL queries, or to run the MCP server or UIs. For meaning-based search, see [`sct embed`](embed.md) + [`sct semantic`](semantic.md).

The resulting database is a single portable file queryable with `sqlite3` or any SQLite library - no custom binary needed at query time. It is named after the NDJSON it was built from, and the name is printed as `Output: …` when you do not pass `--output`.

---

## Usage

```
sct sqlite --ndjson <NDJSON> [--output <DB>]
```

## Options

| Flag | Default | Description |
|---|---|---|
| `--ndjson <FILE>` | *(required)* | NDJSON file produced by `sct ndjson`. Use `-` for stdin. Accepts `--input` as an alias. |
| `--output <FILE>` | *(input name + `.db`)* | Output SQLite database path. `uk-monolith-42.ndjson` → `uk-monolith-42.db`; stdin input gives `snomed.db`. |
| `--transitive-closure` | off | Build the transitive closure table (`concept_ancestors`) after loading - same as running [`sct tct`](tct.md) immediately after. Adds build time and size; needed for subsumption-heavy workloads. |
| `--include-self` | off | Include reflexive rows (`ancestor_id = descendant_id`, depth 0) in the TCT. Only meaningful with `--transitive-closure`. |

Choose a database path separate from the NDJSON file and its companions. The builder also checks the database's `-wal`, `-shm` and `-journal` paths for collisions. `--output` takes a filesystem path. On systems that allow `:` in filenames, `file:example.db` names a file with that literal prefix.

Reserve those three names beside the actual database, including when you access it through a symlink. Even a read-only query can initialise `-shm`. A new build refuses any pre-existing journal files. For an existing database, `sct` refuses linked, non-regular or undersized non-empty journals. It cannot distinguish every unrelated file from a real journal by size. If a check fails, keep the files together and investigate, or rebuild from NDJSON at a fresh path. Deleting a live WAL can lose committed changes.

The database always includes a `concept_relationships` table (typed attribute triples) used by ECL attribute refinement - see [`sct codelist add --ecl`](codelist.md).

---

## Example

```bash
sct sqlite \
  --ndjson snomedct-monolithrf2-production-20260311t120000z.ndjson \
  --output snomed.db
```

---

## Schema

### `concepts` table

```sql
CREATE TABLE concepts (
    id             TEXT PRIMARY KEY,
    fsn            TEXT NOT NULL,
    preferred_term TEXT NOT NULL,
    synonyms       TEXT,            -- JSON array of strings
    hierarchy      TEXT,
    hierarchy_path TEXT,            -- JSON array of strings
    parents        TEXT,            -- JSON array of {id, fsn}
    children_count INTEGER,
    attributes     TEXT,            -- JSON object
    active         INTEGER NOT NULL,
    module         TEXT,
    effective_time TEXT,
    ctv3_codes     TEXT,            -- JSON array of strings (UK edition only)
    read2_codes    TEXT,            -- JSON array of strings (UK edition only)
    schema_version INTEGER NOT NULL DEFAULT 3
);
```

### `concept_isa` table

Flat IS-A relationship table; indexed for fast children/ancestor queries without JSON parsing.

```sql
CREATE TABLE concept_isa (
    child_id  TEXT NOT NULL,
    parent_id TEXT NOT NULL
);
CREATE INDEX idx_concept_isa_parent ON concept_isa(parent_id);
CREATE INDEX idx_concept_isa_child  ON concept_isa(child_id);
```

### `concept_relationships` table

Typed attribute relationships (non-IS-A), preserving the attribute type SCTID and relationship group. Backs ECL attribute refinement (`<<X : type = value`) - see [`sct codelist add --ecl`](codelist.md).

```sql
CREATE TABLE concept_relationships (
    source_id      TEXT NOT NULL,
    type_id        TEXT NOT NULL,
    destination_id TEXT NOT NULL,
    group_num      INTEGER NOT NULL
);
```

### `refset_members` table

Simple refset membership. Each row asserts that a concept belongs to a refset (populated with `sct ndjson --refsets simple`, the default, or `all`). The refset itself is a concept - join to `concepts` on `refset_id` to get its preferred term, module, and other metadata.

```sql
CREATE TABLE refset_members (
    refset_id                TEXT NOT NULL,
    referenced_component_id  TEXT NOT NULL,
    PRIMARY KEY (refset_id, referenced_component_id)
);
```

Payload-bearing refsets do not enter this table, so existing `sct refset`, ECL `^`, and FHIR membership semantics remain concept-only.

### Payload-refset tables

`sct ndjson --refsets all` writes a provenance-bound `<stem>.refsets.ndjson` companion stream. `sct sqlite` verifies that stream and loads complete RF2 members into family-specific tables. All three retain the common RF2 member envelope (`id`, `effective_time`, `active`, `module_id`, `refset_id`, and `referenced_component_id`) rather than collapsing rows to a concept/refset pair.

```sql
CREATE TABLE complex_map_refset_members (
    id                       TEXT PRIMARY KEY,
    effective_time           TEXT NOT NULL,
    active                   INTEGER NOT NULL,
    module_id                TEXT NOT NULL,
    refset_id                TEXT NOT NULL,
    referenced_component_id  TEXT NOT NULL,
    map_group                INTEGER NOT NULL,
    map_priority             INTEGER NOT NULL,
    map_rule                 TEXT NOT NULL,
    map_advice               TEXT NOT NULL,
    map_target               TEXT NOT NULL,
    correlation_id           TEXT NOT NULL
);

CREATE TABLE extended_map_refset_members (
    id                       TEXT PRIMARY KEY,
    effective_time           TEXT NOT NULL,
    active                   INTEGER NOT NULL,
    module_id                TEXT NOT NULL,
    refset_id                TEXT NOT NULL,
    referenced_component_id  TEXT NOT NULL,
    map_group                INTEGER NOT NULL,
    map_priority             INTEGER NOT NULL,
    map_rule                 TEXT NOT NULL,
    map_advice               TEXT NOT NULL,
    map_target               TEXT NOT NULL,
    correlation_id           TEXT NOT NULL,
    map_category_id          TEXT,
    map_block                INTEGER
);

CREATE TABLE attribute_value_refset_members (
    id                       TEXT PRIMARY KEY,
    effective_time           TEXT NOT NULL,
    active                   INTEGER NOT NULL,
    module_id                TEXT NOT NULL,
    refset_id                TEXT NOT NULL,
    referenced_component_id  TEXT NOT NULL,
    value_id                 TEXT NOT NULL
);
```

The lossless Extended Map table includes inactive rows, empty `map_target` null maps, and rows from unknown map refsets. The existing `crossmaps` table remains the query projection and receives only active, non-null rows whose target system is known from an explicit refset registry. Its surrogate `row_id` permits multiple valid map priorities, rules, or source members to share the same source, target, refset, and group without being collapsed. Complex Map rules and advice are preserved verbatim; `sct` does not execute target-specific map rules or infer a target system from filenames or code syntax.

### `metadata` table

Release provenance as a flat key/value store, written once at `sct sqlite` time (edition, release date, release id, source paths, `sct` version, build timestamp) and read by every downstream query command.

```sql
CREATE TABLE metadata (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
```

### `concepts_fts` FTS5 virtual table

Full-text search over `id`, `preferred_term`, `synonyms`, and `fsn`.

```sql
CREATE VIRTUAL TABLE concepts_fts USING fts5(
    id,
    preferred_term,
    synonyms,
    fsn,
    content='concepts',
    content_rowid='rowid'
);
```

### `concept_maps` table

Legacy reverse index for fast CTV3 / Read v2 code → SNOMED lookup. New builds
also write these rows into `crossmaps`; this table remains for compatibility
with older queries and tools.

```sql
CREATE TABLE concept_maps (
    concept_id  TEXT NOT NULL,
    code        TEXT NOT NULL,
    terminology TEXT NOT NULL   -- 'ctv3' or 'read2'
);
```

### `crossmaps` table

General cross-terminology query projection. RF2 **SimpleMap** rows are stored as
CTV3/Read v2 → SNOMED CT rows. Recognised active, non-null RF2 **ExtendedMap** rows are stored as
SNOMED CT → ICD-10 / OPCS-4 rows and require `sct ndjson --refsets all`.
Known source-specific semantics such as assurance and target description IDs
have nullable relational columns; `metadata_json` is reserved for low-use
provenance details.
See [cross-terminology mapping](https://github.com/pacharanero/sct/blob/main/spec/cross-terminology-mapping.md).

```sql
CREATE TABLE crossmaps (
    row_id        INTEGER PRIMARY KEY,
    source_system  TEXT NOT NULL,
    source_code    TEXT NOT NULL,
    source_term_code TEXT,
    target_system  TEXT NOT NULL,
    target_code    TEXT NOT NULL,
    target_description_id TEXT,
    map_refset     TEXT NOT NULL,
    map_source     TEXT NOT NULL DEFAULT 'rf2',
    map_id         TEXT,
    effective_date TEXT,
    active         INTEGER NOT NULL DEFAULT 1,
    map_status     TEXT,
    map_group      INTEGER,
    map_priority   INTEGER,
    map_rule       TEXT,
    map_advice     TEXT,
    correlation    TEXT,
    is_assured     INTEGER,
    metadata_json  TEXT NOT NULL DEFAULT '{}'
);
```

```bash
# CTV3 -> SNOMED CT (RF2 SimpleMap)
sqlite3 snomed.db \
  "SELECT target_code FROM crossmaps WHERE source_system='ctv3' AND source_code='X200E'"

# Forward: SNOMED -> ICD-10 (Myocardial infarction)
sqlite3 snomed.db \
  "SELECT target_code FROM crossmaps WHERE source_code='22298006' AND target_system='icd10'"

# Reverse: which SNOMED concepts map to OPCS-4 H01.1?
sqlite3 snomed.db \
  "SELECT source_code FROM crossmaps WHERE target_system='opcs4' AND target_code='H011'"
```

### `owl_expression_members` table

When the main header declares an OWL companion, `sct sqlite` verifies its schema version, row count and fingerprint in the build transaction. `owl_expression_members` stores `id`, `effective_time`, `active`, `module_id`, `refset_id`, `referenced_component_id` and `owl_expression`, including inactive rows and ontology declarations. A partial index covers active members by component, refset and member ID.

[`sct lookup --owl`](lookup.md#stated-owl-axioms) selects active members of the OWL axiom reference set (`733073007`). The inferred relationships used by ECL and diagrams remain separate.

### `concept_history` table

Inactive-concept forwarding, parsed from the RF2 **Association** reference sets
(loaded with `--refsets all`, via a `<stem>.history.ndjson` sidecar written next
to the NDJSON). Maps a retired concept to its replacement(s).

```sql
CREATE TABLE concept_history (
    source_id   TEXT NOT NULL,   -- the inactivated concept
    association TEXT NOT NULL,   -- 'replaced_by' | 'same_as' | 'possibly_equivalent_to' | ...
    target_id   TEXT NOT NULL    -- the replacement / related concept
);
```

```bash
# Forward a retired SCTID to its replacement(s)
sqlite3 snomed.db \
  "SELECT association, target_id FROM concept_history WHERE source_id='199228006'"
```

---

## Example queries

### Free-text search

```bash
sqlite3 snomed.db \
  "SELECT id, preferred_term FROM concepts_fts WHERE concepts_fts MATCH 'heart attack' LIMIT 10"
```

### Exact concept lookup

```bash
sqlite3 snomed.db \
  "SELECT id, preferred_term, hierarchy FROM concepts WHERE id = '22298006'"
```

### All concepts in a hierarchy

```bash
sqlite3 snomed.db \
  "SELECT id, preferred_term FROM concepts WHERE hierarchy = 'Procedure' LIMIT 20"
```

### Children of a concept

```bash
sqlite3 snomed.db \
  "SELECT c.id, c.preferred_term
   FROM concepts c
   JOIN concept_isa ci ON ci.child_id = c.id
   WHERE ci.parent_id = '22298006'
   ORDER BY c.preferred_term"
```

### Ancestors of a concept (recursive, root → concept)

```bash
sqlite3 snomed.db "
  WITH RECURSIVE anc(id, depth) AS (
    SELECT parent_id, 1 FROM concept_isa WHERE child_id = '22298006'
    UNION ALL
    SELECT ci.parent_id, a.depth + 1
    FROM concept_isa ci JOIN anc a ON a.id = ci.child_id
    WHERE a.depth < 25
  )
  SELECT DISTINCT c.id, c.preferred_term, MAX(a.depth) depth
  FROM anc a JOIN concepts c ON c.id = a.id
  GROUP BY c.id ORDER BY depth DESC"
```

### Top-level hierarchy counts

```bash
sqlite3 snomed.db \
  "SELECT hierarchy, COUNT(*) n FROM concepts GROUP BY hierarchy ORDER BY n DESC LIMIT 10"
```

### Concepts with a specific attribute

```bash
sqlite3 snomed.db \
  "SELECT id, preferred_term FROM concepts
   WHERE json_extract(attributes, '$.finding_site') IS NOT NULL
   LIMIT 10"
```

### SNOMED → CTV3 crossmap (UK edition)

```bash
sqlite3 snomed.db \
  "SELECT id, preferred_term, ctv3_codes FROM concepts WHERE id = '22298006'"
```

### CTV3 → SNOMED reverse lookup (UK edition)

```bash
sqlite3 snomed.db "
  SELECT c.id, c.preferred_term, c.hierarchy
  FROM concepts c
  JOIN concept_maps m ON c.id = m.concept_id
  WHERE m.code = 'X200E' AND m.terminology = 'ctv3'"
```

---

## Tips

- Use `sqlite3 -readonly snomed.db` to prevent accidental writes.
- JSON columns can be queried with `json_extract(col, '$.key')` and iterated with `json_each(col)`.
- The FTS5 `rank` column gives BM25 relevance ordering: `ORDER BY rank`.
- For Python: `import sqlite3; con = sqlite3.connect("snomed.db")`.
- The database is read-only safe - `sct mcp`, `sct tui`, and `sct gui` all open it read-only.

---

*Next: search with [`sct lexical`](lexical.md) or connect an AI assistant with [`sct mcp`](mcp.md).*

## Gnarly SQL query examples

These queries run directly against the SQLite database produced by `sct sqlite`.
They demonstrate the kind of terminology reasoning that ECL (Expression Constraint Language) servers are typically benchmarked on, in an effort to show that you can do the same things with standard SQL queries against the `snomed.db` artefact, and to test the capabilities of this toolset.

> **Note on `UNION` vs `UNION ALL` in recursive CTEs**
>
> SNOMED CT is a *polyhierarchy* - a concept can have more than one parent.
> Recursive CTEs with `UNION ALL` will visit the same ancestor or descendant
> multiple times (once per path), causing exponential row explosion on large
> hierarchies. Always use `UNION` in recursive CTEs so that visited nodes are
> deduplicated and the query terminates promptly.

---

## 1. Descendant count (subsumption benchmark)

**In plain English:** "How many concepts in SNOMED CT are a type of *Diabetes mellitus*?"

This is the most fundamental ECL operation - `<<73211009|Diabetes mellitus|` - the
double-chevron meaning *self plus all descendants*. The recursive CTE walks the
`concept_isa` table downward from the seed concept, following every IS-A
relationship until no new children are found.

```bash
sqlite3 snomed.db "
WITH RECURSIVE descendants AS (
  SELECT '73211009' AS id
  UNION
  SELECT ci.child_id FROM concept_isa ci
  JOIN descendants d ON ci.parent_id = d.id
)
SELECT COUNT(*) AS total_descendants FROM descendants;
"
```

---

## 2. Lowest common ancestor

**In plain English:** "What is the most specific concept that both *Myocardial infarction*
and *Heart failure* are a type of?"

Finding the Lowest Common Ancestor (LCA) of two concepts is a classic terminology
server operation. It answers questions like "how closely related are these two
diagnoses?" and underpins similarity scoring, query optimisation, and subsumption
testing. Two separate ancestor chains are walked upward to the root, then
intersected; the result is ordered by depth (using the pre-computed
`hierarchy_path` length stored on each concept) so the most specific shared
ancestor appears first.

```bash
sqlite3 snomed.db "
WITH RECURSIVE
  ancestors_mi AS (
    SELECT parent_id FROM concept_isa WHERE child_id = '22298006'
    UNION
    SELECT ci.parent_id FROM concept_isa ci
    JOIN ancestors_mi a ON ci.child_id = a.parent_id
  ),
  ancestors_hf AS (
    SELECT parent_id FROM concept_isa WHERE child_id = '84114007'
    UNION
    SELECT ci.parent_id FROM concept_isa ci
    JOIN ancestors_hf a ON ci.child_id = a.parent_id
  )
SELECT c.id, c.preferred_term,
       json_array_length(c.hierarchy_path) AS depth
FROM ancestors_mi a
JOIN ancestors_hf b ON a.parent_id = b.parent_id
JOIN concepts c ON c.id = a.parent_id
ORDER BY depth DESC
LIMIT 5;
"
```

---

## 3. Attribute refinement with subsumption

**In plain English:** "Find clinical findings whose finding site is somewhere in the
cardiovascular system (but not necessarily the heart specifically)."

This is ECL with an attribute refinement:

```
<<404684003|Clinical finding| :
  363698007|Finding site| = <<113257007|Structure of cardiovascular system|
```

The recursive CTE expands the value side of the attribute constraint (`<<113257007`)
into the full set of cardiovascular structures. The `hierarchy` column filter
replaces what would otherwise be an equally expensive recursive expansion of the
entire Clinical finding hierarchy. The `EXISTS` clause walks the JSON array stored
in `attributes` and checks each value's SCTID against that set.

```bash
sqlite3 snomed.db "
WITH RECURSIVE cardio_structure AS (
  SELECT '113257007' AS id
  UNION
  SELECT ci.child_id FROM concept_isa ci
  JOIN cardio_structure cs ON ci.parent_id = cs.id
)
SELECT c.id, c.preferred_term
FROM concepts c
WHERE c.active = 1
  AND c.hierarchy = 'Clinical finding'
  AND EXISTS (
    SELECT 1
    FROM json_each(json_extract(c.attributes, '$.finding_site')) fs
    WHERE json_extract(fs.value, '$.id') IN (SELECT id FROM cardio_structure)
  )
LIMIT 50;
"
```
