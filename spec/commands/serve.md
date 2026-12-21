# `sct serve` - FHIR R4 Terminology Server

A spec for implementing `sct serve`: a FHIR R4 HTTP terminology server backed by the SQLite
artefact produced by `sct sqlite`. The long-term goal is broad interoperability with hosted FHIR
terminology services (Ontoserver, Snowstorm, NHS Terminology Server), but the shipped product is a
local, read-only, SNOMED CT-focused subset rather than a standards-complete drop-in replacement.

> **Status: Phase 1 shipped + stored ValueSets** (feature-gated `serve`). `/metadata`,
> `CodeSystem/$lookup` / `$validate-code` / `$subsumes`, and `ValueSet/$expand` are implemented in
> `src/commands/serve/` with hand-rolled FHIR JSON. **The "biggest gap" below - ECL - is closed:**
> `$expand` runs the shared [`sct` ECL engine](../ecl.md) (`crate::ecl`), so the documented hierarchy,
> refset `^`, boolean and attribute-refinement subset works. **Stored/named ValueSets are also shipped (§4 below):**
> `--codelists <dir>` serves `.codelist` files (composition resolved) as ValueSets via
> `GET /ValueSet`, `GET /ValueSet/{id}`, `/$expand`, and `ValueSet/$validate-code`. A list's
> front-matter `canonical_url` overrides the derived `{base}/ValueSet/{id}` when set, and
> `GET /ValueSet?status=` filters the registry by FHIR status. Standard POST `Parameters` is
> supported across the shipped operation surface, including inline SNOMED ValueSets for
> system-level `$expand` and `ValueSet/$validate-code`. User docs:
> [`docs/commands/serve.md`](../../docs/commands/serve.md). The sections below are the original
> design; annotations note where reality has moved on.

Stored ValueSet definitions share the codelist export builder. Empty effective
member sets use matching system-only `compose.include` and `compose.exclude`
groups over SNOMED CT, denoting the empty set without synthetic codes. This follows
[FHIR R4's system-group semantics](https://hl7.org/fhir/R4/valueset-definitions.html#ValueSet.compose.include.system)
and the mandatory `compose.include` cardinality. A system-only include without the
matching exclusion would mean the whole system; `concept: []` is never used as an
empty-set restriction. Metadata-only search summaries still omit `compose`, and
`includeDefinition` carries the same definition as resource reads and CLI exports.
The importer recognises only the exact emitted empty form, not general intensional
compositions. Regression evidence: `tests/empty-valuesets.rs`.

Operation-specific schemas are shared by GET query parsing and POST `Parameters`
parsing. They reject unknown names, wrong `value[x]` datatypes, illegal repetitions,
malformed primitive values, conflicting query/body values, and unsupported structured
inputs before operation semantics run. System-level `$expand` and
`ValueSet/$validate-code` accept the supported inline SNOMED ValueSet subset;
stored-ID `$expand` accepts POST primitive parameters but refuses an inline selector
because the route already identifies the ValueSet. Batch entries remain GET operation
URLs and reject any supplied entry `resource` while preserving ordered per-entry
outcomes and successful siblings. The refusal matrix in
`tests/fhir_conformance.rs` exercises the specification-derived parameter dispositions
and typed boundary across these routes.

---

## Overview

```bash
sct serve --db snomed.db [--port 8080] [--host 127.0.0.1] [--public-url https://fhir.example.org/fhir]
```

Starts a long-running HTTP server that exposes a SNOMED-focused subset of the FHIR R4
`CodeSystem` and `ValueSet` operations over the SQLite database. Clients can use the documented GET
query parameters or standard POST `Parameters` forms. Inline SNOMED ValueSets are supported for the
existing expansion and membership semantics; arbitrary setup code systems and generic transient
terminology resources still need a different server. The independent evidence contract is in
[`fhir-conformance.md`](../fhir-conformance.md).

---

## Motivation

Most FHIR terminology servers are:

- **Remote** - every lookup is a network round trip (200–2000 ms)
- **Operationally heavy** - Elasticsearch, PostgreSQL, Docker, JVM heap tuning
- **Expensive** - Ontoserver licences are per-organisation; Snowstorm requires significant
  infrastructure
- **Opaque** - you cannot inspect the data with standard tools

`sct serve` is backed by a plain SQLite file. Lookups are sub-millisecond. The entire server is
a single statically-linked binary. The database is inspectable with `sqlite3`. It can run on a
developer laptop, in a CI container, on a Raspberry Pi, or in a small VM without any
infrastructure overhead.

---

## Assumptions challenged

Before treating `sct serve` as an Ontoserver drop-in replacement, the following gaps need to
be understood and consciously accepted or worked around. They are documented here rather than
buried in implementation notes because they will surface in production.

### 1. ECL coverage is partial - this is the biggest gap

Ontoserver's commercial value is largely its Expression Constraint Language (ECL) engine.
`ValueSet/$expand` with ECL is the workhorse of modern SNOMED usage in UK clinical systems.

`sct serve` can handle the common ECL subset using the `concept_isa` table:

| ECL expression | Implementation | Status |
|---|---|---|
| `<<74400008` | subtypes (recursive) via CTE on `concept_isa` | Supported |
| `<!73211009` | direct children via single JOIN on `concept_isa` | Supported |
| `>>74400008` | ancestors (recursive) via CTE on `concept_isa` | Supported |
| `>!73211009` | direct parents via single JOIN on `concept_isa` | Supported |
| `74400008` | single concept | Supported |
| `A OR B` | set union | Supported (simple cases) |
| `A AND B` | set intersection | Supported (simple cases) |
| `A MINUS B` | set difference | Supported (simple cases) |
| `^900000000000497000` | member of reference set | **Supported** (Simple refsets loaded) |
| `* : 246075003 = 372687004` | attribute filter | **Supported** (schema-v4 `concept_relationships`) |
| `< 373873005 \|Pharmaceutical\| : 411116001 = <<17234001` | complex attribute | **Supported** |

`$expand` and `$validate-code` use the shared evaluator, including direct inclusive
hierarchy operators, role groups, cardinalities and dotted projection. See
[`spec/ecl.md`](../ecl.md) §5 for the supported subset and exclusions.

### 2. Reference set membership and payload families

UK clinical systems use SNOMED reference sets heavily: drug extension, national reference sets,
map reference sets, language reference sets, simple reference sets for administrative coding.
The ECL `^` operator (member-of) requires refset membership data.

**Loaded today:**
- Concept-level Simple refsets (`der2_Refset_Simple*Snapshot*.txt`) are loaded into the
  `refset_members` table via `sct ndjson --refsets simple` (default) + `sct sqlite`. This covers
  the UK administrative refsets (SCR exclusion, care connect, accessibility, etc.) - the bulk
  of what clinical systems need `^` ECL for. The member-of operator intentionally retains these
  concept-set semantics.
- Language refsets (used for preferred term selection) - unchanged.
- CTV3 / Read v2 simple map refsets - unchanged.
- Extended Map refsets feed the shipped ICD-10/OPCS-4 `ConceptMap/$translate` projection when
  the map refset identifies a known target.
- Association refsets feed `concept_history` for inactive-concept forwarding.
- Complex Map, Extended Map, and Attribute Value members are preserved losslessly under
  `--refsets all` in dedicated tables rather than being inserted into `refset_members`. The
  Attribute Value inactivation reason is the substrate for the next coherent inactive-concept /
  history presentation.

### 3. Single edition, single version per process

`sct serve` serves whatever is in `--db`. This note originally recommended accepting and
logging a `$lookup` `version` parameter for a different release without acting on it - "pragmatic,
document clearly". `R17` (August 2026) superseded that: silently ignoring a parameter whose whole
purpose is to pin the release a client is willing to accept is exactly the failure class that
shipped three `ValueSet/$expand` defects, so `$expand`'s `check-system-version`/`system-version`
and `$lookup`'s `system`/`version` (`R17b-lookup`) all now **refuse** a value that disagrees with
what's loaded (`400`, not `404` - the concept may well exist, just not at the requested vintage),
rather than answering from the wrong release. An empty (or whitespace-only) version part - a bare
`?version=`, or a trailing-pipe canonical like `system-version=http://snomed.info/sct|` - states no
requirement at all and is treated the same as omitting the parameter, for both `$lookup`'s
`version` and `$expand`'s `check-system-version`/`system-version` (`R89`): R4 defines
`system-version` as supplying a version only "if the value set does not specify which one to use",
and `check-system-version`'s error condition as the value set specifying a *different* version, so
a canonical with nothing after the pipe asserts nothing to disagree with. See the governing
invariant under `R17` below and
[`check_lookup_system`/`check_lookup_version`/`check_system_versions`](../../src/commands/serve/ops.rs).

For installed SNOMED ValueSet operations, accept the ecosystem runner's `system-version` `valueUri` only for `http://snomed.info/sct|<non-empty version>`. Compare the complete identifier against the release metadata. Check every inline include and exclude version before calculating membership. A shared version check precedes the batch loop. The runner may attach one well-formed correlation `uuid` to an inline resource. It cannot select a release.

Ontoserver can host multiple editions and versions concurrently and route requests accordingly.
`sct serve` is explicitly single-edition. A multi-instance deployment (one process per edition)
behind a reverse proxy is the intended pattern for multi-edition use.

### 4. No stored ValueSet resources

Ontoserver maintains a registry of named `ValueSet` resources that FHIR clients can `GET` by
ID. `sct serve` has no such registry. Instead, it supports SNOMED's *implicit ValueSet* URL
pattern, where the ECL expression is embedded in the URL:

```
http://snomed.info/sct?fhir_vs=ecl/<<74400008
```

Named ValueSets (e.g. `http://hl7.org/fhir/ValueSet/condition-code`) would require a separate
ValueSet registry (YAML files or a lightweight table in the DB). This is deferred; scope it if
clients need it.

### 5. ConceptMap and $translate are out of scope for phase 1

`ConceptMap/$translate` is used for SNOMED→ICD-10, SNOMED→OPCS-4, SNOMED→Read v2 maps. The
roadmap concept-maps feature is the prerequisite. CTV3 and Read v2 reverse maps are already in
the SQLite schema (`concept_maps` table), so a basic `$translate` for those two systems is
achievable in phase 2.

### 6. SMART on FHIR / OAuth2

Ontoserver supports SMART on FHIR for enterprise SSO. `sct serve` will not implement OAuth2 in
the initial phases. For internal or development use this is acceptable. For internet-facing
deployment, operate behind a reverse proxy (nginx/Caddy) that handles TLS and auth.

### 7. $closure operation

The `ConceptMap/$closure` operation maintains an incremental transitive closure table for
FHIR clients that cache subsumption results. It is rarely used and is explicitly out of scope.

---

## FHIR R4 operations

### Must-have (phase 1)

| Endpoint | Method | Description |
|---|---|---|
| `/metadata` | GET | CapabilityStatement declaring supported operations |
| `/CodeSystem/$lookup` | GET, POST | Look up a SNOMED concept by SCTID |
| `/CodeSystem/$validate-code` | GET, POST | Check if a code is active and valid |
| `/CodeSystem/$subsumes` | GET, POST | Subsumption (is-a) check between two codes |
| `/ValueSet/$expand` | GET, POST | Expand a ValueSet - text filter + simple ECL |

### Should-have (phase 2)

| Endpoint | Method | Description |
|---|---|---|
| `/ValueSet/$validate-code` | GET, POST | Validate a code against a named or ECL ValueSet |
| `/CodeSystem` | GET | Bundle listing the loaded SNOMED CT CodeSystem resource |
| `/CodeSystem/{id}` | GET | Retrieve the SNOMED CT CodeSystem resource metadata |
| `/` (batch) | POST | FHIR batch Bundle of GET requests |

### Nice-to-have (phase 3)

| Endpoint | Method | Description |
|---|---|---|
| `/ConceptMap/$translate` | GET, POST | CTV3/Read2→SNOMED and SNOMED→CTV3/Read2 |
| `/ValueSet` | GET | List synthetic SNOMED implicit ValueSets |

---

## CodeSystem/$lookup detail

**Request:**

```
GET /CodeSystem/$lookup?system=http://snomed.info/sct&code=22298006&property=display&property=designation&property=parent&property=child
```

**Input parameter handling (`R17b-lookup`, transcribed from all 7 R4 `$lookup` parameters -
see [`tests/fhir_conformance.rs`](../../tests/fhir_conformance.rs)):**

| Parameter | Behaviour |
|---|---|
| `code` | Required unless POST supplies `coding` |
| `system` | Optional; must be SNOMED CT (`http://snomed.info/sct`, or bare `snomed`) when supplied - a mismatched `system` is refused with `400`, not silently treated as SNOMED |
| `version` | Optional; must equal the loaded release's recorded version when supplied - a mismatch is refused with `400` (see the superseded recommendation under "Single edition, single version per process" above) |
| `coding` | POST `valueCoding` with system, code and optional version; cannot be combined with `code` |
| `date` | Refused with `400`: this server holds a single release and cannot look up concept information as at a past date |
| `displayLanguage` | Accepted, no effect: like `$expand`, `sct` bakes one locale's preferred terms and designations into the database at `sct ndjson --locale` build time, so no requested language can change `$lookup`'s output |
| `property` | Optional, repeatable; selects which properties are returned (see below). Absent means the default set (`display` + `designation`) |

A POST `Parameters` resource accepts the same primitive inputs and repeatable `property` values as
GET. Wrong `value[x]` datatypes, duplicate non-repeatable values, and query/body conflicts are
refused before lookup. Structured inputs are POST-only.

**Supported `property` values:**

| Property | Source in SQLite | Notes |
|---|---|---|
| `display` | `concepts.preferred_term` | Always returned |
| `designation` | `concepts.synonyms` + `concepts.fsn` | Returns FSN + all synonyms |
| `parent` | `concept_isa.parent_id` JOIN `concepts` | Direct parents only |
| `child` | `concept_isa.child_id` JOIN `concepts` | Direct children only |
| `ancestor` | validated `concept_ancestors`, otherwise recursive CTE on `concept_isa` | All ancestors excluding self |
| `inactive` | `concepts.active` | Boolean |
| `moduleId` | `concepts.module` | SNOMED module SCTID |
| `effectiveTime` | `concepts.effective_time` | RF2 effective date |

A `property` value not in this list is currently accepted and silently produces no matching
output part, rather than an `OperationOutcome` naming it as unsupported. This is narrower than
the `R17` invariant asks of the top-level *parameters* above (it cannot broaden a result - an
unrecognised property can only mean less comes back, never more, or a different code being
answered) but is still an accepted gap; a future pass could report it explicitly.

**Response shape:** standard FHIR `Parameters` resource.

---

## ValueSet/$expand detail

**Request patterns:**

```
# Text filter (free-text search via FTS5)
GET /ValueSet/$expand?url=http://snomed.info/sct?fhir_vs&filter=heart+attack&count=10&offset=0

# Subtypes of a concept (recursive)
GET /ValueSet/$expand?url=http://snomed.info/sct?fhir_vs=ecl%2F%3C%3C73211009&count=100

# Direct children
GET /ValueSet/$expand?url=http://snomed.info/sct?fhir_vs=ecl%2F%3C!73211009&count=100

# Single concept
GET /ValueSet/$expand?url=http://snomed.info/sct?fhir_vs=ecl%2F73211009

# Standard POST with an inline extensional SNOMED ValueSet
POST /ValueSet/$expand
{"resourceType":"Parameters","parameter":[{"name":"valueSet","resource":{"resourceType":"ValueSet","status":"active","compose":{"include":[{"system":"http://snomed.info/sct","concept":[{"code":"22298006"}]}]}}},{"name":"count","valueInteger":10}]}
```

**Parameter handling:**

| Parameter | Behaviour |
|---|---|
| `url` | Parsed for a stored or implicit SNOMED ValueSet URL; optional when an inline `valueSet` is supplied |
| `valueSet` | POST only: an inline SNOMED ValueSet with mandatory R4 `status`, using a whole-system include, one `constraint =` ECL filter, or extensional concept include/exclude groups. Refused if combined with `url` or if unsupported resource or compose elements are present |
| `filter` | FTS5 search applied after ECL hierarchical filter |
| `count` | Page size; default 100, max 1000. Plain direct whole-system and ECL requests can use `--snomed-page-size` and `--max-snomed-page-size` up to an absolute 5000-entry ceiling |
| `allowMaximumSizeExpansion` | Optional boolean compatibility control for installed expansions. With no explicit count, request the maximum page size. Never overrides a count, response ceiling or evaluation budget |
| `offset` | Pagination offset; default 0 |
| `includeDesignations` | Include synonyms in each expansion entry; default false |
| `designation` | Repeatable; selects *which* designations come back once designations are included - a `system\|code` or bare description-type code (`900000000000003001` FSN, `900000000000013009` Synonym), `*` for all, or a BCP-47 language tag (`en`/`en-*` matches everything, since `sct` serves one English locale; any other language tag matches nothing). Presence implies `includeDesignations=true` even if that parameter was absent or false |
| `activeOnly` | Filter implicit and inline expansions to `concepts.active = 1`; default true unless the operator selected `--include-inactive-by-default`. Explicit values override either default. Stored `.codelist` membership remains fixed across editions |
| `property` | Repeatable (R5). `parent`/`child`/`ancestor` (`valueCoding`), `inactive`, `moduleId`, `effectiveTime`, or `*`; adds `expansion.property` legend and `contains[].property`. Unknown names are refused with 400 |
| `excludeNested` | Accepted, no effect: expansions are always flat, so `contains` never nests |
| `displayLanguage` | Resolved, not routed: `sct` loads one undifferentiated English locale per DB (`--locale` at `sct ndjson` build time selects the preferred-term dialect but is not persisted), so a request whose primary BCP-47 subtag is `en` is honoured verbatim and anything else falls back to bare `en`; the resolved value is echoed back on `expansion.parameter` (omitted entirely when the client didn't ask), never silently ignored |
| `version` | Accepted, logged, not used for routing |

**Response shape:** standard FHIR `ValueSet` resource with `expansion` element.

For `property=ancestor` or `property=*`, enrichment validates the transitive closure once per non-empty page (`R115a`). It keeps the selected query and its SQLite read snapshot together until enrichment ends. The next page checks again, even on the same pooled connection, so an invalidated closure falls back to the live hierarchy.

Property enrichment reads concept metadata in one query per page, keyed by position so that missing and repeated codes keep their places. For simple unfiltered ECL, a short SQL page establishes the exact total if it starts at zero or returns at least one row. Otherwise the server counts the matching rows in the same snapshot. The focus concept, when included, occupies its own slot. Filtered results use the complete matched set. The server recommends rebuilding older databases missing an index on `concepts(active, id)`; it does not create indexes at startup.

`ValueSet/$validate-code` tests a single concept, direct relationship or refset membership by key. Single-focus transitive operators use a pair lookup only with a validated closure. These checks do not materialise the set, so even a hierarchy larger than the intermediate result limit can return a definitive answer. Compound expressions and transitive queries without a usable closure retain bounded ECL evaluation. Both paths enforce the request deadline and the same display checks.

For active-only `<` and `<<` pages with a validated closure, read display and designation fields from the activity join. The unique ordered descendant IDs allow an exact total from the reached offset, returned body rows and active rows after the last ID in the same snapshot. Count the focus separately. Count the full body if a zero limit or out-of-range offset leaves no cursor.

---

## CodeSystem/$subsumes detail

```
GET /CodeSystem/$subsumes?system=http://snomed.info/sct&codeA=44054006&codeB=73211009
```

Returns a `Parameters` resource with outcome `subsumed-by`, `subsumes`, `equivalent`, or `not-subsumed`. Direct and batch requests verify the transitive closure in the same read snapshot as the relationship query (`R120`). Only structural evidence is reused across requests on a connection, keyed by the SQLite schema version. If the completion marker is invalid or the schema is unsuitable, traversal uses `concept_isa` instead.

---

## CodeSystem/$validate-code and ValueSet/$validate-code detail

**Request patterns:**

```
GET /CodeSystem/$validate-code?code=22298006&display=Myocardial+infarction

GET /ValueSet/$validate-code?url=http://snomed.info/sct?fhir_vs=isa/73211009&code=46635009
```

**Input parameter handling (`R17b-validate-code`, transcribed from all 10 R4
`CodeSystem/$validate-code` parameters and all 13 R4 `ValueSet/$validate-code` parameters -
see [`tests/fhir_conformance.rs`](../../tests/fhir_conformance.rs)):**

| Parameter | Form | Behaviour |
|---|---|---|
| `code` | both | Required |
| `url` | `CodeSystem` | Optional; identifies the code system the same way `$lookup`'s `system` does (reusing [`check_lookup_system`](../../src/commands/serve/ops.rs)) - must be SNOMED CT when supplied, refused `400` on a mismatch |
| `url` | `ValueSet` | Required; the stored `.codelist` or implicit SNOMED ValueSet to validate `code` against |
| `version` | `CodeSystem` | Optional; must equal the loaded release's recorded version when supplied, refused `400` on a mismatch (reusing [`check_lookup_version`](../../src/commands/serve/ops.rs)) |
| `system` | `ValueSet` | Optional; same SNOMED-only check as `CodeSystem`'s `url` |
| `systemVersion` | `ValueSet` | Optional; same loaded-release check as `CodeSystem`'s `version` |
| `display` | both | Optional; checked against the concept's preferred term, FSN, and synonyms once `code` is known to exist (or to be a ValueSet member) - a mismatch flips `result` to `false` with a message, it does not error |
| `codeSystem` | `CodeSystem` | Refused `400`: an inline code system cannot be honoured, this server validates only against its own loaded SNOMED CT release |
| `valueSet` | `ValueSet` | POST only: the same supported inline SNOMED ValueSet subset as `$expand`; refused if combined with `url` or if unsupported compose elements are present |
| `valueSetVersion` | `ValueSet` | Refused `400`: this server serves whichever version of a stored value set is on disk, matching `$expand`'s `valueSetVersion` refusal |
| `context` | `ValueSet` | Refused `400`: resolve the binding yourself and pass `url`, matching `$expand`'s `context` refusal |
| `coding` | both | POST `valueCoding`, including the optional version and display checks |
| `codeableConcept` | both | POST `valueCodeableConcept`: validate any of 1-32 codings against the selected SNOMED release. Reject conflicting pins, mixed input forms and unsupported-only sets. |
| `date` | both | Refused `400`: this server holds a single release and cannot validate a code as at a past date |
| `abstract` | both | Accepted, no effect: this server never marks a SNOMED CT concept as FHIR-abstract, so no concept can be excluded or included on the strength of this flag |
| `displayLanguage` | both | Accepted, no effect: same single-locale reasoning as `$lookup`'s `displayLanguage` |

A POST `Parameters` resource accepts the documented primitive inputs. Wrong `value[x]` datatypes,
duplicate non-repeatable values, and query/body conflicts are refused before validation;
inline `codeSystem` remains unsupported. `$subsumes` accepts `codingA`/`codingB` and `$translate` accepts `coding` or a single-coding `codeableConcept`. Never infer the source version of a non-SNOMED coding from the SNOMED release.

**Response shape:** standard FHIR `Parameters` resource with `result` (boolean), and `display`
and/or `message` parts as applicable. An unknown `code` (`CodeSystem` form) or a `code` outside
the named ValueSet (`ValueSet` form) is a valid `result=false` response, not an error.

---

## CapabilityStatement (/metadata)

The CapabilityStatement is the contract between server and client. It must be accurate; clients
use it to decide what to attempt. Key fields:

```json
{
  "resourceType": "CapabilityStatement",
  "status": "active",
  "date": "<served date>",
  "fhirVersion": "4.0.1",
  "kind": "instance",
  "software": {
    "name": "sct",
    "version": "<binary version>"
  },
  "implementation": {
    "description": "SNOMED CT FHIR R4 terminology server backed by SQLite",
    "url": "<--public-url, or bound listener URL>"
  },
  "rest": [{
    "mode": "server",
    "resource": [
      {
        "type": "CodeSystem",
        "operation": [
          { "name": "lookup",         "definition": "http://hl7.org/fhir/OperationDefinition/CodeSystem-lookup" },
          { "name": "validate-code",  "definition": "http://hl7.org/fhir/OperationDefinition/CodeSystem-validate-code" },
          { "name": "subsumes",       "definition": "http://hl7.org/fhir/OperationDefinition/CodeSystem-subsumes" }
        ]
      },
      {
        "type": "ValueSet",
        "operation": [
          { "name": "expand",         "definition": "http://hl7.org/fhir/OperationDefinition/ValueSet-expand" },
          { "name": "validate-code",  "definition": "http://hl7.org/fhir/OperationDefinition/ValueSet-validate-code" }
        ]
      }
    ]
  }]
}
```

The CapabilityStatement is generated at startup from the feature flags compiled in and the DB
version loaded.

---

## HTTP server architecture

After startup, each SQLite connection belongs to one dedicated worker thread. Handlers dispatch to the most recently idle worker or queue in arrival order. The database admission limit covers both queued and running work. A cancelled waiter cannot release a running job's slot. Workers skip abandoned jobs, check the original HTTP deadline before executing and enforce it through SQLite's progress handler. Batch entries share one connection and deadline. Autocomplete uses a separate Tokio blocking task and admission limit.

`sct serve` reuses the Axum + Tokio HTTP stack already present in `--features gui`. It should
be a separate `serve` Cargo feature that can be compiled without the GUI:

```
--features serve      # FHIR server only
--features gui        # browser UI only (current)
--features full       # gui + serve + tui
```

**Route table:**

```rust
Router::new()
    .route("/metadata",                         get(capability_statement))
    .route("/CodeSystem",                       get(list_code_systems))
    .route("/CodeSystem/:id",                   get(get_code_system))
    .route("/CodeSystem/$lookup",               get(lookup).post(lookup))
    .route("/CodeSystem/$validate-code",        get(validate_code_cs).post(validate_code_cs))
    .route("/CodeSystem/$subsumes",             get(subsumes).post(subsumes))
    .route("/ValueSet",                         get(list_value_sets))
    .route("/ValueSet/$expand",                 get(expand).post(expand))
    .route("/ValueSet/$validate-code",          get(validate_code_vs).post(validate_code_vs))
    .route("/",                                 post(batch_handler))
    .layer(/* CORS (opt-in via --cors-origin, off by default), logging, Accept header negotiation */)
```

**Content negotiation:**

- All FHIR routes and individual batch entry URLs accept one [FHIR R4 `_format` query parameter](https://hl7.org/fhir/R4/http.html#parameters). It overrides `Accept` and is removed before operation validation. It has no effect on POST body parsing. `/autocomplete` uses plain JSON and sits outside this contract.
- `json`, `application/json` and `application/fhir+json` select `application/fhir+json`. A literal `+` and `%2B` both denote the MIME suffix separator in `_format`. Other query values retain form decoding.
- The R4 XML, Turtle and HTML spellings get 406. Empty, unknown and repeated values get 400. Both errors identify `_format` in `OperationOutcome.issue.expression`.
- Without `_format`, an XML-only `Accept` gets 406. JSON remains the default.

**Error handling:**

All error responses return FHIR `OperationOutcome` resources with appropriate HTTP status codes:

| Condition | HTTP | OperationOutcome issue code |
|---|---|---|
| Unknown code | 404 | `not-found` |
| Invalid parameter | 400 | `invalid` |
| Unsupported operation | 501 | `not-supported` |
| DB error | 500 | `exception` |
| Unsupported response format | 406 | `not-supported` |

---

## CLI design

```
sct serve [OPTIONS]

Options:
  --db <PATH>           Path to snomed.db [required]
  --port <PORT>         TCP port to listen on [default: 8080]
  --host <HOST>         Host/address to bind [default: 127.0.0.1]
  --fhir-base <PATH>    FHIR base path [default: /]
                        Set to /fhir for Ontoserver-compatible URLs
  --public-url <URL>    Externally reachable absolute FHIR base URL used in
                        metadata and generated resource URLs [default: listener URL]
  --log-level <LEVEL>   Logging verbosity: error|warn|info|debug [default: info]
  --read-only           Refuse write operations (always true; flag is for explicit documentation)
  --cors-origin <ORIGIN>  Send CORS headers for this origin (repeatable); `*` opts in to a
                        wildcard. Omitted by default - no CORS headers, no OPTIONS preflight
                        handling at all. A real deployment behind the Caddy layer
                        (`Caddyfile`, `CORS_ORIGINS`) already gets CORS there; this flag exists
                        for reaching `sct serve` directly from a browser without that proxy in
                        front.
```

**Example - local dev, Ontoserver-compatible base path:**

```
sct serve --db snomed.db --port 8080 --fhir-base /fhir
# Endpoints at http://localhost:8080/fhir/CodeSystem/$lookup etc.
```

**Example - network-accessible server:**

```
sct serve --db /data/snomed.db --host 0.0.0.0 --port 8080 \
  --fhir-base /fhir --public-url https://fhir.example.org/fhir
```

---

## SQLite query mapping

### Concept lookup

```sql
SELECT id, preferred_term, fsn, synonyms, active, module, effective_time
FROM concepts
WHERE id = ?1
```

### Subtypes (`<<` / `<`) and supertypes (`>>` / `>`)

A `$expand` whose ValueSet is a single hierarchy or refset operator on one
concept (`<<`, `<`, `>>`, `>`, `<!`, `<<!`, `>!`, `>>!`, `^`, or a bare concept), with no text
filter, takes a fast path that never materialises the full id set in Rust: an
indexed `COUNT` for `expansion.total` and an index-ordered `LIMIT`/`OFFSET` for
the page. When the transitive-closure table (`concept_ancestors`, from `sct tct`
/ `sct sqlite --transitive-closure`) has a valid completion marker, schema,
indexes, and invalidation triggers, the descendant/ancestor set is served straight from the
`(ancestor_id, descendant_id)` index with no sort:

```sql
-- total (proper descendants; self added in code for `<<`)
SELECT COUNT(*) FROM concept_ancestors
WHERE ancestor_id = ?1 AND descendant_id != ?1;

-- page, served in index order (no sort)
SELECT descendant_id FROM concept_ancestors
WHERE ancestor_id = ?1 AND descendant_id != ?1
ORDER BY descendant_id LIMIT ?2 OFFSET ?3
```

For `<<` / `>>` the focus concept is prepended to the page (FHIR does not mandate
an ordering), shifting the body offset by one. Without a usable closure table the
same shape falls back to a recursive CTE over `concept_isa`, which is correct but
much slower on large hierarchies - `sct serve` warns at startup when the table is
missing or unusable. Compound ECL (booleans, attribute refinement), text filters,
and the whole-CodeSystem expansion fall through to the general path, which
evaluates the ECL engine and paginates in Rust.

```sql
-- recursive-CTE fallback (no closure table)
WITH RECURSIVE subtypes(id) AS (
    SELECT child_id FROM concept_isa WHERE parent_id = ?1
    UNION
    SELECT ci.child_id FROM concept_isa ci JOIN subtypes s ON ci.parent_id = s.id
)
SELECT id FROM subtypes ORDER BY id LIMIT ?2 OFFSET ?3
```

### Direct children (<!)

```sql
SELECT c.id, c.preferred_term, c.fsn
FROM concept_isa ci
JOIN concepts c ON c.id = ci.child_id
WHERE ci.parent_id = ?1 AND c.active = 1
ORDER BY c.preferred_term
LIMIT ?2 OFFSET ?3
```

### Ancestors (>>, recursive)

```sql
WITH RECURSIVE ancestors(id) AS (
    SELECT ?1
    UNION ALL
    SELECT ci.parent_id
    FROM concept_isa ci
    JOIN ancestors a ON ci.child_id = a.id
)
SELECT c.id, c.preferred_term, c.fsn
FROM ancestors an
JOIN concepts c ON c.id = an.id
WHERE c.id != ?1
```

### Subsumption (is codeA subsumed by codeB?)

```sql
WITH RECURSIVE ancestors(id) AS (
    SELECT ?1
    UNION ALL
    SELECT ci.parent_id
    FROM concept_isa ci
    JOIN ancestors a ON ci.child_id = a.id
)
SELECT EXISTS(SELECT 1 FROM ancestors WHERE id = ?2)
```

### Text search with optional hierarchy filter

```sql
-- Subtypes with text filter (ECL + filter combined)
WITH RECURSIVE subtypes(id) AS (
    SELECT ?1
    UNION ALL
    SELECT ci.child_id FROM concept_isa ci JOIN subtypes s ON ci.parent_id = s.id
)
SELECT c.id, c.preferred_term, c.fsn
FROM concepts_fts f
JOIN concepts c ON c.id = f.id
JOIN subtypes st ON st.id = c.id
WHERE concepts_fts MATCH ?2
AND c.active = 1
LIMIT ?3 OFFSET ?4
```

---

## Refset support (prerequisite for `^` ECL and `$translate`)

### Shipped: Simple refsets

Concept-level Simple refsets are loaded into the `refset_members` table whenever `sct ndjson`
runs with `--refsets simple` (the default). Refsets are themselves SNOMED CT concepts, so no
separate catalog table is needed - JOIN `refset_members.refset_id` to `concepts.id` to get
the refset's preferred term, module, FSN, etc.

```sql
CREATE TABLE refset_members (
    refset_id                TEXT NOT NULL,   -- SCTID of the reference set (also a concept)
    referenced_component_id  TEXT NOT NULL,   -- SCTID of the member concept
    PRIMARY KEY (refset_id, referenced_component_id)
);
CREATE INDEX idx_refset_members_by_concept
    ON refset_members(referenced_component_id);
```

This unblocks the `^` ECL member-of operator for Simple refsets.

### ConceptMap storage

`GET /ConceptMap` discovers local, read-only views of the unconditional RF2 simple-map rows in `crossmaps`. Each view has one direction (CTV3 or Read v2 to SNOMED CT), a stable local id and a canonical under the advertised base URL. Search returns `SUBSETTED` summaries. `GET /ConceptMap/{id}` returns every distinct edge in the view, grouped by source code. Treat these associations as `relatedto`, never proof of equivalence. Keep the SNOMED release separate from a map version. Do not publish extended maps with rule, priority or advice semantics, separately imported migration maps, or request-local resources through this projection.

Resolve `url` on installed `$translate` against these exact views. A missing map, a system mismatch or an unsupported version pin must not fall through to integrated translation. Use the same selection in batch entries. A search with no matching maps succeeds with an empty Bundle; an unavailable read returns 404. Apply the SQLite worker, snapshot and deadline limits to these interactions. Build a complete read before sending a success status and refuse oversized maps rather than truncating one.

`ConceptMap/$translate` reads the same general `crossmaps` table as
`sct transcode`. CTV3 / Read v2 rows are represented as external source code ->
SNOMED CT target rows. ICD-10 / OPCS-4 rows are represented as SNOMED CT source
-> external target rows and require `sct ndjson --refsets all`.

---

## Benchmarking integration

`benchmarks/bench.sh --server http://localhost:8080` already works against any FHIR R4 server.
Once `sct serve` is running, the same benchmark suite measures it head-to-head against
Ontoserver or any other target. No changes to the benchmark scripts are needed.

The expected outcome is that `sct serve` significantly closes the gap between local SQLite
and remote FHIR (since the network hop is removed when run locally), while still being
substantially faster than Ontoserver on the same hardware.

---

## Implementation phases

### Phase 1 - Core operations (foundation)

Deliverables:

- `sct serve` binary with `--features serve`
- `/metadata` CapabilityStatement
- `CodeSystem/$lookup` (GET + POST) - properties: display, designation, parent, child, inactive, moduleId, effectiveTime
- `CodeSystem/$validate-code` (GET + POST)
- `CodeSystem/$subsumes` (GET + POST)
- `ValueSet/$expand` (GET + POST) - text filter only (no ECL)
- FHIR `OperationOutcome` error responses throughout
- Content negotiation (JSON only; 406 for XML)
- Basic request/response logging (INFO: method, path, status, latency)

Acceptance criteria:

- `benchmarks/bench.sh --server http://localhost:8080` completes all operations
- HL7 FHIR validator reports no structural errors on sample responses
- `sct serve` passes all existing bench fixture queries against `sct`'s own SQLite DB

### Phase 2 - ECL hierarchy + pagination

Deliverables:

- `ValueSet/$expand` ECL support: `<<`, `<!`, `>>`, `>!`, single concept, boolean `OR`/`AND`/`MINUS`
- Pagination (`count` + `offset`) on all collection endpoints
- `ValueSet/$validate-code`
- `CodeSystem` resource read (`GET /CodeSystem` and `GET /CodeSystem/{id}`)
- FHIR batch Bundle handler (`POST /`)
- `--fhir-base` path prefix flag

Acceptance criteria:

- `benchmarks/bench.sh` children and ancestors operations work via FHIR ECL
- A FHIR client (e.g. HAPI FHIR test suite) can perform a full terminology operation cycle

### Phase 3 - Refsets + ConceptMap

Prerequisites: `refset_members` table (done - shipped in `sct ndjson --refsets simple`)

Deliverables:

- `^` ECL operator (member-of reference set) via `refset_members` table
- `ConceptMap/$translate` for CTV3 and Read v2 via `crossmaps`
- `ConceptMap/$translate` for ICD-10 and OPCS-4 via `crossmaps` (requires `--refsets all`)
- `ValueSet/$expand` with `^` ECL

### Phase 4 - R5 + hardening

Deliverables:

- FHIR R5 CapabilityStatement (additive; R4 responses remain valid for R4 clients)
- Full ECL attribute filter support (if feasible; evaluate ECL parser crates)
- Named ValueSet registry (YAML files loaded at startup)
- Performance profiling and query optimisation under concurrent load
- Docker image / systemd unit file for server deployment

---

## Non-goals

- XML serialisation (`application/fhir+xml`)
- General SNOMED CT expression classification, normal forms and full MRCM validation. ECL ValueSets support [bounded structural membership](../ecl.md#post-coordinated-codings).
- Write operations (create/update/delete resources)
- SMART on FHIR / OAuth2 (defer to reverse proxy)
- `ConceptMap/$closure`
- Full ECL v2.1 (dossier, language scoping) - phase 4 stretch goal only. History supplements *are* implemented (`spec/ecl.md` §5); note they return inactive concepts, so `$expand` needs `activeOnly=false` to show them.
- Multi-edition / multi-version routing within a single process
- Concept authoring or editorial workflows
- FHIR R2 / DSTU3 compatibility
