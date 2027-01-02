# sct refset

Inspect SNOMED CT simple reference sets loaded into a `sct sqlite` database.

Reference sets are themselves concepts in SNOMED CT - each refset ID resolves to a row in the `concepts` table with its own preferred term, FSN, and module. `sct refset` queries the `refset_members` table (populated by `sct ndjson --refsets simple` + `sct sqlite`) and joins back to `concepts` to show human-readable output.

---

## Usage

```
sct refset <SUBCOMMAND>
```

Subcommands:

| Subcommand | Description |
|---|---|
| `list` | List all refsets with at least one loaded member, with member counts. |
| `info <ID|->` | Show metadata and member count for one refset, or an ordered stdin batch. |
| `members <ID|->` | List the concepts belonging to one refset, or an ordered stdin batch. |
| `compare <ID_A> <ID_B>` | Compare membership of two refsets: only-in-A, only-in-B, in-both. |
| `profile <ID|->` | Breakdown of one refset's members by top-level hierarchy, or an ordered stdin batch. |

All subcommands accept `--db <PATH>` (auto-discovered when omitted - see [Path resolution](../path-resolution.md)), `-f, --format text|json|yaml` for machine-readable output (`--json` is a deprecated alias for `--format json`), and `--provenance` / `--no-provenance` to force-show or suppress the release provenance footer (default: on for an interactive terminal). `info`, `members`, and `profile` accept `-` as their ID to read one refset SCTID per line; `compare` remains pair-oriented. `list` also accepts `--template <TEMPLATE>` to override the singular-aware default per-refset line, for example `(1 member)` or `(232 members)`. `members` also accepts `--limit <N>` to cap the number of rows displayed per refset, `--ids` to emit just the member SCTIDs (newline-delimited) for piping, and `--template` / `--template-fsn-suffix` to override the per-concept line (see **Custom format** below):

```bash
# A whole refset becomes a code list in one line
sct refset members 447562003 --ids | sct codelist add list.codelist -
```

**Exit codes:** `info <ID>` and `profile <ID>` name a single refset, so an `<ID>` that isn't in the `concepts` table writes a hint to stderr and exits `1`, rather than succeeding with no useful output.

When the database has no simple refset members, `list` exits `0` and writes a rebuild hint to stderr. Text and template output are empty. JSON and YAML return `[]`, or an object with `"refsets": []` when you request `--provenance`. The source release may still contain refsets that the import skipped. If the query fails, `list` exits `1` and leaves stdout empty.

### Batch input

For `info`, `members`, and `profile`, passing `-` reads the first whitespace-delimited token from each nonblank line, with a 64 KiB line limit and up to 10,000 entries. Lines beginning with `#` are ignored. Input order and duplicates are preserved, and `info`/`profile` validate every input before writing stdout so an unknown refset cannot leave a partial pipeline result. `members` additionally caps retained output at 100,000 members across the batch; use `--limit` or fewer refsets when a larger batch would exceed that fail-closed memory budget.

Text output flattens results in refset order. `members --ids` emits a flat SCTID stream and cannot be combined with an explicit `--format`; `info` and `profile` do not have an `--ids` mode. JSON and YAML emit one document shaped as `{ "items": [{ "input": "447562003", "result": ... }] }`; use a structured format when the caller needs explicit refset/result boundaries.

```bash
printf '%s\n' 447562003 1129631000000105 \
  | sct refset profile - --format json
```

---

## Examples

### List every loaded refset

```bash
sct refset list
```

One line per refset (463 in the UK Monolith release):

```
999002431000000102 | AIDS (acquired immune deficiency syndrome) defining illness for adults simple reference set (26 members)
999002121000000109 | Accessible information - communication support simple reference set (27 members)
...
1129631000000105 | Summary Care Record exclusions simple reference set (232 members)
...
```

### Show metadata for one refset

```bash
sct refset info 1129631000000105
```

```
  [1129631000000105] Summary Care Record exclusions simple reference set
  Module:  999000021000000109
  Members: 232
```

### List the concepts in a refset

```bash
sct refset members 1129631000000105 --limit 5
```

```
88380005 | Acute milk alkali syndrome (Clinical finding)
397635003 | Address (Observable entity)
959831000000105 | Adult intensive care care plan (Record artifact)
713615000 | Advance care planning declined (Situation with explicit context)
1103771000000105 | Advance care planning review offered (Situation with explicit context)
```

One line per concept, so `| wc -l` gives the true count and `| cut -d' ' -f1` extracts SCTIDs.

When a member's FSN differs from its PT, the FSN is appended after ` - FSN: ` (see **Custom format** below).

### JSON output for scripting

```bash
sct refset members 1129631000000105 -f json | jq '.[] | .id'
```

### Compare two refsets' membership

```bash
sct refset compare 999002431000000102 1129631000000105
```

```
A: [999002431000000102] AIDS (acquired immune deficiency syndrome) defining illness for adults simple reference set
B: [1129631000000105] Summary Care Record exclusions simple reference set

Only in A: 24
Only in B: 230
In both:   2
```

By default only the counts are shown - cheap even for large refsets, since the counts come from a separate `COUNT(*)` query, not from materialising every member. Pass `--show only-a|only-b|both|all` to also list the concepts in a given set (`--limit <N>` caps how many are listed; the reported counts are always exact regardless of `--limit`, so `--limit 0` gives counts alone). `-f json` always includes all three member lists (each subject to `--limit`):

```bash
sct refset compare 999002431000000102 1129631000000105 --show only-b --limit 5
```

Useful for spotting drift between two related refsets, or confirming a replacement refset's membership is a superset of the one it's succeeding.

### Profile a refset by hierarchy

```bash
sct refset profile 1129631000000105
```

```
[1129631000000105] Summary Care Record exclusions simple reference set
Members: 232

  Clinical finding                                198  (85.3%)
  Procedure                                        20  (8.6%)
  Situation with explicit context                  14  (6.0%)
```

Quick QA for a hand-curated or vendor-supplied refset: spot the one cardiology concept in an otherwise-respiratory set, or confirm a refset is scoped to the hierarchy chapter it's supposed to be.

### Custom format

The per-concept line format is configurable. Override it per-invocation with `--template` (and optionally `--template-fsn-suffix`), or set it globally in `~/.config/sct/config.toml`:

```toml
[format]
concept = "{id} | {pt} ({hierarchy})"
concept_fsn_suffix = " - FSN: {fsn}"
```

Template variables available in both fields:

| Token | Value |
|---|---|
| `{id}` | SCTID |
| `{pt}` | Preferred term |
| `{fsn}` | FSN with the semantic tag stripped |
| `{fsn_raw}` | FSN including the semantic tag, e.g. `Fever (finding)` |
| `{tag}` | Semantic tag alone, e.g. `finding` |
| `{hierarchy}` | Top-level hierarchy name |
| `{module}` | Module SCTID (empty for list-style commands) |
| `{effective_time}` | Effective time in `YYYYMMDD` |
| `{count}` | Cardinality, e.g. refset member count (empty if not set) |
| `{score}` | Similarity score from `sct semantic`, formatted to 4 decimal places (empty if not set) |

`{count}` and `{score}` are only set by commands with a natural cardinality or ranking - `sct refset list` (member count) and `sct semantic` (similarity score) respectively - and render as an empty string elsewhere, so the same template can be shared globally without breaking commands that lack the field.

The `concept_fsn_suffix` template is appended only when the concept's stripped FSN differs from its PT - that's why the default output suppresses it for concepts whose PT and FSN match. Pass an empty string (`--template-fsn-suffix ''`) to suppress it unconditionally. Unknown `{tokens}` are preserved as literal text so typos are visible.

Examples:

```bash
# Tab-separated SCTID and PT, no FSN suffix, ready for cut/awk
sct refset members 1129631000000105 \
  --template '{id}	{pt}' \
  --template-fsn-suffix ''

# SNOMED compositional-style with pipes round the FSN
sct refset members 1129631000000105 \
  --template '{id} |{fsn_raw}|' \
  --template-fsn-suffix ''
```

The same `--template` and `--template-fsn-suffix` flags are accepted by `sct lexical`, and the config file applies to both commands.

---

## When members are missing

`sct refset` only sees what `sct sqlite` loaded. If a refset has no members:

- Check that `sct ndjson` was run with `--refsets simple` (the default) - if the pipeline used `--refsets none`, no memberships were written.
- Check that the RF2 release actually contains a `der2_Refset_Simple*Snapshot*.txt` file. The International release does not include UK national refsets; you need the UK Monolith or UK Clinical release for those.
- A refset whose members are all inactive concepts will have zero rows in `refset_members` - by default inactive concepts are filtered at RF2 load time. Pass `--include-inactive` to `sct ndjson` to retain inactive concepts (and their active refset memberships).

## Direct SQL queries

The `refset_members` table is a standard SQLite table, so you can query it directly for
analytics that go beyond what the CLI exposes.

Which concept appears in the most refsets?

```bash
sqlite3 snomed.db "
  SELECT rm.referenced_component_id AS concept_id,
         c.preferred_term,
         COUNT(DISTINCT rm.refset_id) AS refset_count
  FROM refset_members rm
  JOIN concepts c ON c.id = rm.referenced_component_id
  GROUP BY rm.referenced_component_id
  ORDER BY refset_count DESC
  LIMIT 10"
```

In the UK Monolith release, the winner is Generic Trimbow (a triple-therapy inhaler) with
15 refset memberships - spanning COVID extraction, QOF, prescribing safety, ePrescribing
rules, and formulary classification.

Which refsets does a specific concept belong to?

```bash
sqlite3 snomed.db "
  SELECT c.preferred_term AS refset_name
  FROM refset_members rm
  JOIN concepts c ON c.id = rm.refset_id
  WHERE rm.referenced_component_id = '34683311000001106'
  ORDER BY c.preferred_term"
```

---

## Looking up which refsets a concept belongs to

Use `sct lookup` - its output now includes a **Member of refsets** section listing every refset the concept appears in. Equivalently, the `snomed_concept` MCP tool returns a `member_of` array.

## Related MCP tools

When `sct mcp` is running, two tools query refsets:

- `snomed_refsets` - equivalent to `sct refset list`
- `snomed_refset_members` - equivalent to `sct refset members <id>`
