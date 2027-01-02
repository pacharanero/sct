# sct codelist

Build, compose, import, validate, and export clinical code lists as plain-text `.codelist` files.

Also accessible as `sct valueset`.

A code list is a curated collection of clinical codes used to identify a patient population or clinical event in a health dataset. `.codelist` files use YAML front-matter and a simple concept list body - they're designed to live in version control and be reviewed like source code.

---

## Quick start

```bash
# 1. Scaffold a new codelist
sct codelist new codelists/asthma-diagnosis.codelist \
  --title "Asthma diagnosis" --author "Your Name"

# 2. Add concepts (database auto-discovered - see Path resolution)
sct codelist add codelists/asthma-diagnosis.codelist \
  195967001 389145006 266361008

# 3. Validate
sct codelist validate codelists/asthma-diagnosis.codelist

# 4. Export for use
sct codelist export codelists/asthma-diagnosis.codelist --format csv
```

The `--db` flag is optional on every subcommand below - when omitted, `sct codelist` follows the [path resolution chain](../path-resolution.md) to find a SNOMED CT SQLite database (cwd → config → `$SCT_DATA_HOME/data/`). Pass `--db <path>` to override.

---

## File format

A `.codelist` file is a UTF-8 text file in two parts: a YAML front-matter block between `---` delimiters, followed by the concept list.

```
---
id: asthma-diagnosis
title: Asthma diagnosis codes
description: SNOMED CT codes for a recorded diagnosis of asthma.
terminology: SNOMED CT
snomed_release: 20260301
created: 2026-03-28
updated: 2026-03-28
version: 1
status: draft
licence: CC-BY-4.0
copyright: Copyright 2026 RCPCH. SNOMED CT content © IHTSDO.
appropriate_use: UK primary care EHR diagnosis identification.
misuse: Do not use for secondary care - ICD-10 codes needed for HES.
authors:
  - name: Marcus Baw
    role: author
warnings:
  - code: not-universal-definition
    severity: info
    message: Developed for a specific study - may not suit all uses.
---

# concepts

# ── Asthma and variants ────────────────────────────────────────────────
195967001      Asthma
389145006      Allergic asthma
266361008      Non-allergic asthma

# ── Excluded ───────────────────────────────────────────────────────────
# 41553006      Occupational asthma  # separate pathway

# ── Pending review ─────────────────────────────────────────────────────
# ? 57607007    Irritant-induced asthma  - check with clinical lead
```

### Concept line types

| Line | Meaning |
|---|---|
| `195967001    Asthma` | Active - included in the codelist |
| `# 41553006   Occupational asthma` | Explicitly excluded - preserved for audit |
| `# ? 57607007 Irritant-induced asthma` | Pending review - flagged by `validate` |
| `# ── heading ──` | Section comment - ignored by parsers |

---

## Composing codelists (`includes:`)

A codelist can build on others by listing them in an `includes:` front-matter key. This lets you assemble a large list from reusable building blocks - e.g. a `diabetes` list that pulls in `type-1-diabetes` and `type-2-diabetes` - transparently and in plain text, rather than opaquely via a refset or ECL query.

```yaml
includes:
  - type-1-diabetes              # bare id  -> <registry>/type-1-diabetes.codelist
  - ../shared/renal.codelist     # path     -> relative to this file
  - https://example.org/ckd.codelist   # url -> fetched and cached
```

References are resolved like Docker image names - a default registry with escape hatches for other sources:

| Reference | Resolves to |
|---|---|
| **Bare id** (`type-1-diabetes`) | `<registry>/type-1-diabetes.codelist`. The registry defaults to `./codelists`, overridable with `--codelists <dir>`, the `SCT_CODELISTS` env var, or `[codelists] dir` in the config file. |
| **Path** (contains `/`, ends in `.codelist`, or starts with `.` `~` `/`) | A file path relative to the including file (or absolute). |
| **URL** (`http(s)://`) | Fetched and cached under `$SCT_DATA_HOME/cache/codelists/`. Re-fetch with `--refresh`. |

Semantics:

- **Live, not flattened.** `includes:` stays in the file; `stats`, `validate`, `export`, `diff`, and `sct serve` compute the *effective member set* (own concepts + included concepts, recursively) on demand, so it always reflects the current source lists. Use `sct codelist resolve` to freeze a flattened snapshot.
- **Exclusions win.** An `# <id>` excluded line in the parent removes that concept even if an included list contributes it.
- **Cycles are detected** and reported as an error; `validate` fails if any include is missing or circular.
- **Cache refreshes** wait until the included lists have resolved. If a local include also uses the file that `--refresh` would replace, the command stops and keeps the old cache entry. Relative paths in a downloaded list resolve from its cache directory.

### `sct codelist include <file> <ref...>`

Add (or, with `--remove`, drop) `includes:` references. Local references must exist and must point to a different file. URL references are recorded for the next resolution.

```bash
sct codelist include codelists/diabetes.codelist type-1-diabetes type-2-diabetes
sct codelist include codelists/diabetes.codelist type-2-diabetes --remove
```

### `sct codelist resolve <file>`

Flatten a composed codelist into a standalone snapshot - every effective member written inline, `includes:` dropped. Writes to stdout by default, or to `--output <file>`. The output may replace `<file>` itself, but not a codelist it includes.

```bash
sct codelist resolve codelists/diabetes.codelist -o codelists/diabetes-flat.codelist
```

---

## Subcommands

### `sct codelist new <file>`

Scaffold a new `.codelist` file with all required fields and standard warnings.

```bash
sct codelist new codelists/asthma-diagnosis.codelist \
  --title "Asthma diagnosis" \
  --description "Codes for recorded asthma diagnosis" \
  --terminology "SNOMED CT" \
  --author "Marcus Baw" \
  --no-edit          # skip opening $EDITOR
```

### `sct codelist add <file> <sctid...>`

Add one or more concepts, resolved against the SNOMED CT database.

```bash
# Add individual concepts (DB auto-discovered)
sct codelist add codelists/asthma.codelist 195967001 389145006

# Add a concept and all its active descendants
sct codelist add codelists/asthma.codelist 195967001 \
  --include-descendants

# The descendant flag applies to every supplied root
sct codelist add codelists/diabetes.codelist 46635009 44054006 \
  --include-descendants

# Add with an annotation
sct codelist add codelists/asthma.codelist 195967001 \
  --comment "confirmed by clinical lead"

# Explicitly point at a specific database
sct codelist add codelists/asthma.codelist 195967001 \
  --db /data/snomed.db

# Add every concept matched by an ECL expression
sct codelist add codelists/diabetes.codelist \
  --ecl "<<73211009"

# Read SCTIDs from stdin (the `-` form) - composes with any source
sct ecl expand "<<73211009" | sct codelist add codelists/diabetes.codelist -
```

`add` leaves existing active entries and their comments alone. If it adds any concepts, it increments `version` once and sets `updated` to today's date. Repeating the same batch leaves the file unchanged.

`--include-descendants` expands every SCTID supplied directly or through stdin. It conflicts with `--ecl`, whose expression already defines the exact result set and can encode any required hierarchy expansion or exclusions. Descendant expansion and transitive ECL operators use the indexed TCT when its completion marker, schema, indexes, and source/closure invalidation triggers are valid and otherwise remain correct through recursive CTEs; when the fallback is needed, the command writes the shared `sct tct --db <db>` guidance to stderr.

#### A different comment for each concept (`--comments-tsv`)

Use a two-column UTF-8 file with no header. Each row contains an SCTID, one tab and a non-empty comment. `sct` looks up the preferred term in the database. For example:

```bash
printf '73211009\tParent concept\n46635009\tType 1 only\n' > notes.tsv
sct codelist add codelists/diabetes.codelist --comments-tsv notes.tsv
```

To pipe the same rows, use `--comments-tsv -`:

```bash
printf '73211009\tParent concept\n46635009\tType 1 only\n' |
  sct codelist add codelists/diabetes.codelist --comments-tsv -
```

Keep each comment on one line without surrounding whitespace, tabs or control characters. Quotes and `#` are literal. Identical rows count once. If two rows give different comments for one SCTID, a row is malformed or a new SCTID cannot be resolved to an active concept, the whole batch fails and the file stays unchanged. The limits are 10,000 rows and 8 MiB.

`--comments-tsv` supplies both the IDs and their comments. Use it with the codelist path and optional `--db`. It conflicts with positional IDs (including `-`), `--comment`, `--ecl` and `--include-descendants`.

#### Reading SCTIDs from stdin (`-`)

Pass `-` in place of SCTIDs to read newline-delimited SCTIDs from stdin (the leading token of each non-comment line). This makes `add` compose with any concept source - most naturally [`sct ecl expand`](ecl.md):

```bash
sct ecl expand "<<73211009 MINUS <<46635009" | sct codelist add t2dm.codelist -
```

`--ecl` and the `-` stdin form reach the same place; `--ecl` is the one-step convenience (and the only one that knows the *expression*, so it can record intent), while the pipe is the composable building block.

#### `--ecl <expression>`

Add every concept matched by a SNOMED CT [Expression Constraint Language](https://confluence.ihtsdotools.org/display/DOCECL) expression, evaluated against the database. Mutually exclusive with positional SCTIDs. This is the most powerful way to populate a codelist - `<<73211009` is "Diabetes mellitus and all its subtypes".

```bash
sct codelist add dm.codelist --ecl "<<73211009"                       # descendants-or-self
sct codelist add dm.codelist --ecl "<<73211009 MINUS <<46635009"      # exclude type 1
sct codelist add cv.codelist --ecl "<<404684003 : 363698007 = <<39057004"  # attribute refinement
sct codelist add x.codelist  --ecl "^447562003"                       # members of a refset
```

Supported operators include `<` `<<` `>` `>>` (descendants/ancestors), `<!` `<<!` `>!` `>>!` (children/parents), `^` (refset membership), `AND` `OR` `MINUS`, parentheses, `*` (wildcard), attribute refinement, groups, cardinalities and dotted projection. Optional `|term|` annotations do not change membership.

Hierarchy and refset expressions work on any database built by `sct sqlite`. **Attribute refinement** (the `:` operator) requires a database built with a current `sct` (schema v4+), which adds the `concept_relationships` table - rebuild with `sct ndjson` then `sct sqlite` if you see a message to that effect.

Use braces to require attributes in the same role group. A comma alone allows matches across different groups. See [ECL examples and limits](ecl.md).

### `sct codelist search <file> <query>`

Interactively search active concepts with FTS5 and record reviewed include/exclude decisions directly in a codelist. This command requires a terminal, preventing an accidental stdin pipe from modifying a clinical codelist.

`--limit <N>` sets the maximum number of matches to review (default 20, minimum 1).

```bash
sct codelist search codelists/asthma-diagnosis.codelist asthma --db snomed.db
```

The numbered results show SCTID, preferred term, and hierarchy. Enter `1,3` to include results 1 and 3, or prefix a number with `-` to record an explicit exclusion such as `1,3,-4`. Press Enter to leave the file unchanged. The command preserves an existing inline comment when switching an existing concept between included and excluded, sets the SNOMED release when absent, and increments the codelist version only when a decision changes.

No matches leave the codelist unchanged, exit `0`, and write the "No results" hint to stderr.

### `sct codelist remove <file> <sctid>`

Move a concept from active to explicitly excluded, preserving the audit trail.

```bash
sct codelist remove codelists/asthma.codelist 41553006 \
  --comment "occupational asthma - separate pathway"
```

### `sct codelist validate <file>`

CI-ready validation. Checks:

- All active SCTIDs exist and are active in the database
- Preferred terms match the database (warns on drift)
- Pending review items (`# ?` lines) reported
- Required fields present and non-empty
- Duplicate SCTIDs
- Signoffs present if `status: published`

```bash
sct codelist validate codelists/asthma.codelist
```

Exit code 0 = warnings only. Exit code 1 = errors. Suitable for CI.

### `sct codelist stats <file>`

```bash
sct codelist stats codelists/asthma.codelist
```

Prints: concept count, hierarchy breakdown, leaf/intermediate ratio, excluded count, pending review count, and SNOMED release age.

### `sct codelist diff <file-a> <file-b>`

Compare two versions of a codelist:

```bash
sct codelist diff codelists/asthma-v1.codelist codelists/asthma-v2.codelist
```

Reports added, removed, moved-to-excluded, and preferred-term-changed concepts.

> Note: this compares two `.codelist` files. [`sct diff`](diff.md) compares two SNOMED releases.

### `sct codelist import <file> --from <format> <source>`

Create a new draft codelist from an exported CSV or an extensional FHIR R4 ValueSet. The source can be a local file, an `http(s)` URL, or `-` for stdin. Import never overwrites an existing target file.

`--from` ignores case and surrounding whitespace. An unknown format exits with code 2 before `sct` reads the source or contacts its URL.

```bash
# sct's own CSV schema
sct codelist import codelists/asthma.codelist --from csv asthma.csv

# OpenCodelists-compatible code,term CSV (local file or direct CSV URL)
sct codelist import codelists/asthma.codelist --from opencodelists-csv asthma-ocl.csv

# Explicit-concept FHIR R4 ValueSet
sct codelist import codelists/asthma.codelist --from fhir-json asthma.valueset.json

# Pipe an exported ValueSet over stdin
curl -fsSL https://example.org/ValueSet/asthma.json \
  | sct codelist import codelists/asthma.codelist --from fhir-json -
```

| Format | Required source shape |
|---|---|
| `csv` | Header columns `sctid,preferred_term`; additional columns are ignored |
| `opencodelists-csv` / `opencodelists` | Header columns `code,term`; use a downloaded file or direct CSV URL, not an OpenCodelists HTML page |
| `fhir-json` / `fhir` | FHIR R4 `ValueSet` with explicit SNOMED CT concepts in `compose.include[].concept[]`; explicit `compose.exclude[].concept[]` entries become codelist exclusions |

FHIR filters, nested/imported ValueSets, expansion-only resources, and non-SNOMED code systems are rejected rather than silently flattened or assigned different semantics. The exact empty-set composition emitted by `sct` (include all SNOMED, then exclude all SNOMED) is also accepted and imports as an empty list. A group with `concept: []` is rejected: without codes or filters it selects the whole system, not an empty set. Expand and review other intensional ValueSets before importing them.

Every imported codelist starts at local version 1 with `status: draft`, `licence: NOASSERTION`, source details in `methodology`, and an `imported-needs-review` warning. Source publication status does not count as local clinical sign-off. Review the metadata, set the correct licence and intended-use fields, then run `sct codelist validate` against the SNOMED CT release you intend to use.

RF2 reference-set import is deliberately unavailable because valid RF2 identity and namespace handling remains undecided. See [issue #60](https://github.com/pacharanero/sct/issues/60) for the design questions, to add requirements, or to request that the feature be expedited.

### `sct codelist export <file> --format <fmt>`

`--format` defaults to `csv` and is case-sensitive. An unknown format exits with code 2. Both unknown formats and the deferred `rf2` format fail before `sct` opens the list or fetches any includes.

`--output` cannot replace the source codelist, an included list or a database supplied with `--db` or discovered for the export. Both `export` and `resolve` protect nested includes, including locally cached URL references.

```bash
sct codelist export codelists/asthma.codelist --format csv
sct codelist export codelists/asthma.codelist --format opencodelists-csv
sct codelist export codelists/asthma.codelist --format markdown --output asthma.md

# Append cross-terminology columns (build all maps with sct trud download --multi-terminology)
sct codelist export codelists/asthma.codelist --format csv --include-maps read2,ctv3,icd10 --db snomed.db

# FHIR R4 ValueSet resource
sct codelist export codelists/asthma.codelist --format fhir-json --output asthma.valueset.json

# Compact ECL expression that exactly reproduces the active members
sct codelist export codelists/asthma.codelist --format ecl --db snomed.db
```

| Format | Description |
|---|---|
| `csv` | `sctid,preferred_term` - plain CSV |
| `opencodelists-csv` | `code,term` - OpenCodelists-compatible upload format |
| `markdown` | Markdown table with front-matter metadata header |
| `fhir-json` | A FHIR R4 `ValueSet` resource (extensional `compose.include.concept`) |
| `ecl` | An intensional ECL expression, via [`sct ecl compress`](ecl.md)'s exact heuristic - needs `--db` |

`--include-maps <terminologies>` (csv/markdown only) appends a column per terminology - `ctv3`, `read2`, `icd10`, `opcs4`, and `icdo` (ICD-O, from the UK Monolith SimpleMap) - so a SNOMED codelist can be cross-walked to legacy and classification codes in one export. Maps are read from the general `crossmaps` table, with a fallback to the legacy `concept_maps` table for older CTV3/Read v2 databases. `sct trud download --multi-terminology` builds the full map set; manually, ICD-10 / OPCS-4 require [`sct ndjson --refsets all`](ndjson.md), and Read v2 requires [`sct read2 import`](read2.md) over TRUD item 9.

#### FHIR ValueSet export (`--format fhir-json`)

Emits the codelist as a FHIR R4 `ValueSet` resource whose `compose.include[0]` lists every effective member (composition flattened) over the SNOMED CT code system. The resource metadata is taken from the front-matter: `id`, `title`, `version`, `description`, `copyright`, and `status` (mapped onto the FHIR `draft` / `active` / `retired` / `unknown` value set). This is the **same ValueSet that [`sct serve`](serve.md) publishes** for a stored `.codelist` - the export and the served form go through one shared builder, so they never diverge.

The front-matter `id` must also be safe as both a FHIR logical id and a resource URL segment: 1-64 ASCII letters, digits, `-`, or `.`, excluding the dot-only relative path segments `.` and `..`. FHIR export rejects any other value rather than emitting an invalid resource or treating data as URL path syntax.

If the effective member set is empty, the definition includes the whole SNOMED system and then excludes that same system. This explicitly denotes the empty set and remains empty on another FHIR implementation. It never emits `concept: []`, which is not an empty-set restriction in FHIR. This covers empty, exclusions-only, pending-only, and fully excluded composed lists; the exported form can be re-imported without adding members.

The canonical `url` is resolved in priority order: the front-matter's explicit `canonical_url` (an authoritative override for a list that mirrors a value set already published elsewhere, e.g. an NHS-hosted canonical) if set; otherwise `--url <base>` forms `<base>/ValueSet/<id>`, matching how `sct serve` addresses it; otherwise the front-matter's `opencodelists_url` if present; otherwise `url` is left off (it is optional in FHIR). Set `canonical_url` on `sct codelist new --canonical-url <url>` or by editing the front-matter directly - it also overrides the URL `sct serve --codelists` would otherwise derive for the same list, so the exported and served forms stay identical (see [`serve.md`](serve.md#stored-valuesets-from-codelist-files)).

```bash
# Canonical URL -> https://tx.example.nhs.uk/fhir/ValueSet/asthma
sct codelist export codelists/asthma.codelist --format fhir-json \
  --url https://tx.example.nhs.uk/fhir --output asthma.valueset.json
```

RF2 export (SNOMED CT Simple Reference Set) is deferred: producing a valid refset needs a real SNOMED CT namespace plus `refsetId`, `moduleId`, and stable member identities that a codelist does not carry. See [issue #60](https://github.com/pacharanero/sct/issues/60) for the open design questions or to request that the feature be expedited. Use `fhir-json` for a portable, standards-based export today.

---

## Front-matter fields

### Required

| Field | Description |
|---|---|
| `id` | Machine-readable slug matching the filename |
| `title` | Human-readable name |
| `description` | What this codelist is for |
| `terminology` | `SNOMED CT`, `ICD-10`, `dm+d`, `CTV3`, or `BNF` |
| `created` | ISO date |
| `updated` | ISO date (updated automatically by `sct codelist` commands) |
| `version` | Integer, starts at 1 |
| `status` | `draft`, `review`, or `published` |
| `licence` | SPDX identifier (e.g. `CC-BY-4.0`) |
| `copyright` | Copyright statement including SNOMED IP notice |
| `appropriate_use` | What this codelist is valid for |
| `misuse` | What this codelist must NOT be used for |

### Recommended

| Field | Description |
|---|---|
| `authors` | `name`, `orcid`, `affiliation`, `role` per contributor |
| `snomed_release` | Which SNOMED release was used (`YYYYMMDD`) - critical for reproducibility |
| `organisation` | Owning organisation |
| `signoffs` | Review records for a published list (see below) |
| `warnings` | Structured warnings (see below) |
| `tags` | For discovery and grouping |

### Sign-offs

Use descriptive field names at every level. For example:

```yaml
signoffs:
  - reviewer: Alex Smith
    date: 2026-02-03
    approved: true
    evidence:
      review_number: 42
      concepts: ["22298006", "46635009"]
```

Numbers, booleans and nulls are valid **values**. As field names, `1`, `true` and `null` are ambiguous even when quoted. Move the number or flag into a named field such as `review_number` or `approved`. Empty keys, duplicate keys and keys made from lists or mappings are also invalid.

The YAML front-matter accepts core tags such as `!!str`. Replace custom tags such as `!review 42` with ordinary fields such as `review_number: 42`. If `sct` refuses a file, the original stays unchanged. Check the intended meaning with the reviewer before editing a sign-off.

---

## Warnings

Structured warnings are surfaced consistently by tools. Each has `code`, `severity` (`info`, `caution`, `warning`), and `message`.

Standard codes auto-added by `sct codelist new`:

| Code | Added for |
|---|---|
| `not-universal-definition` | All codelists |
| `draft-not-reviewed` | `status: draft` |
| `snomed-release-age` | SNOMED CT codelists |
| `dmd-currency` | dm+d codelists |

---

## Version control workflow

```bash
sct codelist new codelists/asthma-diagnosis.codelist
git add codelists/asthma-diagnosis.codelist
git commit -m "codelist: scaffold asthma-diagnosis"

sct codelist add codelists/asthma-diagnosis.codelist \
  195967001 266361008 389145006
git commit -m "codelist: add core asthma concepts"

sct codelist validate codelists/asthma-diagnosis.codelist
git tag codelist/asthma-diagnosis/v1
```

Git commits are the authoritative history. The `version` integer is a human label.

---

## Federation and sharing

`.codelist` files are plain text - they distribute trivially:

- **Git repo** - clone and `sct codelist validate` locally
- **GitHub search** - `filename:*.codelist terminology:"SNOMED CT" asthma` finds public codelists via GitHub's index (no central registry required)
