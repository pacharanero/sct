# sct serve

Run a lightweight, local, read-only **SNOMED CT-focused subset of the FHIR R4 terminology service** over a SQLite database. It is designed for development, testing, and small deployments that need the documented operations without Elasticsearch, a JVM, or a remote dependency.

!!! info "FHIR R4 interoperability in v0.31.0"
    With HL7 Validator 6.10.4 and Terminology Ecosystem 1.9.3, `sct` passed **593 of 597** executed `general` cases (99.3%, three more skipped by mode) and **103 of 103** `sct-ecl` cases on the licensed test subontology. Eight sample responses had zero base R4 structural errors. The four general failures concern capability discovery and [unknown codes in fragments](#unknown-codes-in-fragments). See [evidence and limitations](../fhir-conformance-benchmarks.md) for the exact scope.

!!! note "Included by default"
    `sct serve` is compiled in by default (the `serve` Cargo feature is part of `default`), so it is present in the released binaries, `cargo install sct-rs`, and `s/install`. For a minimal build without the async HTTP stack, use `--no-default-features`.

**When to use:** a client can use the documented GET or standard POST `Parameters` forms of `$lookup` / `$validate-code` / `$subsumes` / `$expand` / `$translate` and you want sub-millisecond, offline, single-binary terminology. The entire server is backed by one inspectable `snomed.db` file. Inline SNOMED ValueSets are supported for the documented expansion and membership semantics; arbitrary transient code systems and generic terminology resources are not, so this is not a drop-in general terminology server or an approved HL7 Terminology Ecosystem server.

---

## Usage

```
sct serve [--db <FILE>] [--port <PORT>] [--host <HOST>] [--fhir-base <PATH>] [--public-url <URL>] [--codelists <DIR>] [--cors-origin <ORIGIN>]...
```

| Flag | Default | Description |
|---|---|---|
| `--db <FILE>` | discovered (see [Path resolution](../path-resolution.md)) | SQLite database produced by `sct sqlite`. |
| `--port <PORT>` | `8080` | TCP port to listen on. Use `0` to let the OS choose a free port. The startup message shows the bound URL. |
| `--host <HOST>` | `127.0.0.1` | Address to bind. Use `0.0.0.0` to accept remote connections. The server has no authentication, so binding beyond a loopback address (`127.0.0.0/8`, `::1`, `localhost`) prints a startup warning - put your own network or auth controls in front before doing so. |
| `--fhir-base <PATH>` | `/` | Base path for all routes. Set to `/fhir` for Ontoserver-compatible URLs. |
| `--public-url <URL>` | bound listener URL | Externally reachable absolute HTTP(S) FHIR base URL used in metadata, derived ValueSet canonicals, and search-result `fullUrl` values. Credentials, invalid ports, queries, fragments, and dot path segments are rejected. Set this when binding a wildcard address or running behind a reverse proxy, for example `https://fhir.example.org/fhir`. |
| `--codelists <DIR>` | `./codelists` (or `$SCT_CODELISTS` / `[codelists] dir`) | Directory of `.codelist` files to serve as named FHIR ValueSets. |
| `--fst <FILE>` | `snomed.fst` beside the database, if present | FST index (from `sct fst build`) powering the `GET /autocomplete` endpoint. |
| `--read-only` | on | The server never writes; the flag documents that intent. |
| `--include-inactive-by-default` | off | Include loaded inactive concepts in implicit and inline SNOMED expansions for historical review. An explicit `activeOnly` takes precedence. |
| `--snomed-page-size <N>` | 100 | Default page size for direct, plain SNOMED whole-system and ECL expansions (1 to 1,000). |
| `--max-snomed-page-size <N>` | 1,000 | Maximum page size for those expansions (1,000 to 5,000). |
| `--cors-origin <ORIGIN>` | none (repeatable) | Send CORS headers for this origin, so a browser page served from it can call this server directly. See [CORS for direct browser access](#cors-for-direct-browser-access). |

For non-loopback deployments, require a reverse proxy or equivalent network gateway and prevent clients from reaching the `sct` listener directly. Configure the gateway to limit concurrent connections, header-read time and idle keep-alive time; the server's 30-second request timeout starts only after headers reach the router. Configure authentication and per-client rate limits at that boundary as appropriate. `sct serve` provides neither authentication nor per-client quotas, and the bundled Caddy configuration does not configure rate limiting or these connection limits. CORS is not access control.

```bash
# Local dev server
sct serve --db snomed.db

# Ontoserver-compatible base path behind a public reverse proxy
sct serve --db snomed.db --host 0.0.0.0 --port 8080 --fhir-base /fhir \
  --public-url https://fhir.example.org/fhir
```

FHIR responses use `application/fhir+json`. Add `?_format=json` to any FHIR URL to override the `Accept` header. You can also use `application/json` or `application/fhir+json`. Each batch entry can supply its own `_format` in `request.url`. Keep `_format` out of POST `Parameters` bodies.

An XML-only `Accept` header gets HTTP 406 unless `_format` overrides it. Requesting XML, Turtle or HTML through `_format` also gets 406. An empty, unknown or repeated `_format` gets HTTP 400.

## Search-as-you-type endpoint

With an FST index available (`--fst`, or a `snomed.fst` beside the database), the server also exposes a non-FHIR **`GET /autocomplete?q=<partial>&count=<n>`** endpoint - sub-millisecond, typo-tolerant autocomplete backed by the [FST index](fst.md), for a web front-end to hit per keystroke:

```bash
sct serve --db snomed.db --fst snomed.fst
curl 'http://localhost:8080/autocomplete?q=myocard&count=5'
# {"query":"myocard","hits":[{"id":"22298006","display":"Myocardial infarction","score":0.77,"tag":"disorder"}, ...]}
```

`id` is a JSON string (SCTIDs exceed 2^53). Without an FST index the endpoint returns `501`. It shares its engine with [`sct sayt`](sayt.md), which also offers an interactive TUI and a stdio line protocol over the same index.

Queries over 200 Unicode characters return HTTP 400. Autocomplete work has its own concurrency limit; when it is full, the endpoint returns HTTP 503 with `Retry-After`. Database operations use a separate limit and can also return 503 under load.

## Docker Compose

For a full self-host walkthrough - a `caddy` reverse proxy in front of `sct`
for automatic HTTPS, optional basic auth, CORS, and the bootstrap/config
reference - see [Get your own terminology server](../deploy/index.md).

## CORS for direct browser access

`sct serve` itself sends **no CORS headers by default**, deliberately - it defaults to loopback, with no authentication, and a real deployment fronts it with the Caddy layer above (`Caddyfile`, `CORS_ORIGINS`), which already supplies CORS. That leaves a browser page unable to call `sct serve` directly without that proxy in front.

`--cors-origin <ORIGIN>` (repeatable) closes that gap for direct access: each matching request gets that exact origin echoed back in `Access-Control-Allow-Origin` plus `Vary: Origin`, and an `OPTIONS` preflight is answered with `Access-Control-Allow-Methods: GET, POST, OPTIONS` and `Access-Control-Allow-Headers: Content-Type, Accept` - the same values the Caddy snippet sends, so a client behind either layer sees the same answer. Pass the literal `*` to opt in to a bare `Access-Control-Allow-Origin: *` for every origin instead of naming one. An `Origin` that matches nothing gets no CORS headers and no error status - the request itself still succeeds; the browser is left to block it client-side, the normal CORS failure mode. `Access-Control-Allow-Credentials` is never sent, since the server has no authentication.

```bash
# Reach sct serve directly from a browser page on https://example.org
sct serve --db snomed.db --cors-origin https://example.org
```

The Caddy layer remains the right answer for a real deployment; reach for this flag only when a browser client needs to call `sct serve` directly, without that proxy in front.

---

## Operations (Phase 1)

| Endpoint | What it does |
|---|---|
| `GET /metadata` | CapabilityStatement declaring the supported operations (add `?mode=terminology` for a **TerminologyCapabilities** statement) |
| `CodeSystem/$lookup` | Concept details: display, designations (FSN + synonyms), parents, children, ancestors, inactive, moduleId, effectiveTime |
| `CodeSystem/$validate-code` | Whether a code exists (and an optional `display` matches) |
| `CodeSystem/$subsumes` | Subsumption between two codes (`subsumes` / `subsumed-by` / `equivalent` / `not-subsumed`) |
| `GET /CodeSystem` | Searchset Bundle wrapping the single SNOMED CT `CodeSystem` resource this server serves |
| `GET /CodeSystem/{id}` | The SNOMED CT `CodeSystem` resource metadata (`content: not-present` - concepts are reached via `$lookup`/`$expand`, not embedded here) |
| `ValueSet/$expand` | Expand by free-text `filter` (FTS5), **ECL**, or a stored `.codelist` (by canonical URL) |
| `ValueSet/$validate-code` | Whether a code is a member of a ValueSet (stored `.codelist` or implicit ECL) |
| `GET /ValueSet` | Searchset Bundle of the stored `.codelist` ValueSets |
| `GET /ValueSet/{id}` | The stored ValueSet resource (with `compose`) |
| `ValueSet/{id}/$expand` | Expand a stored ValueSet by id |
| `GET /ConceptMap` | Discover installed simple maps in a searchset Bundle |
| `GET /ConceptMap/{id}` | Read one complete local simple map |
| `ConceptMap/$translate` | Map a code across terminologies when the loaded database has `crossmaps` data (SNOMED CT ↔ ICD-10 / OPCS-4 / CTV3 / Read v2) |
| `POST /` (batch) | A FHIR `batch` Bundle of `$lookup`, `$validate-code`, `$subsumes`, `$expand`, or `$translate` operation calls, executed in one request |

FHIR operation endpoints shown without an explicit method accept both GET query parameters and a POST FHIR `Parameters` body. The resource routes explicitly marked `GET` are GET-only. Each operation has an exact parameter schema: unknown names, wrong `value[x]` datatypes, duplicate non-repeatable parameters, malformed primitive values, and conflicting query/body values return HTTP 400 with an `OperationOutcome.issue.expression` pointing at the offending input. A parameter supplied in both the query and body is accepted only when its complete ordered value list is identical. Inline `CodeSystem`/`ConceptMap` and `$translate.dependency` remain unsupported.

For POST, supply `coding` as `valueCoding` instead of a primitive code for `$lookup`, either `$validate-code` or `$translate`. `$subsumes` accepts `codingA` and `codingB`. Every coding needs a system and a code. Supply a version only if it matches the loaded release. Example:

```json
{"resourceType":"Parameters","parameter":[{"name":"coding","valueCoding":{"system":"http://snomed.info/sct","code":"22298006"}}]}
```

Both validation operations also accept `codeableConcept` as `valueCodeableConcept` with 1-32 codings. Any matching SNOMED CT coding with a valid optional display is sufficient. Other systems cannot establish membership. A concept without a supported coding is refused. `$translate` requires a single source coding. Use `GET /$versions` to discover the supported FHIR version.

`ValueSet/$expand` and `ValueSet/$validate-code` accept an inline SNOMED `ValueSet` in a POST `valueSet.resource` parameter. The resource must include the mandatory R4 `status`. The supported compose forms are the whole SNOMED system, one SNOMED `constraint =` ECL filter, or extensional concept include/exclude groups; unsupported resource, compose, group, filter, and concept fields are refused. Supply either `url` or inline `valueSet`, not both. `ValueSet/{id}/$expand` accepts POST primitive controls but refuses `url` and inline `valueSet`, because the route already selects the stored ValueSet.

`$expand` still refuses `valueSetVersion`, `context`, `date`, `exclude-system`, and `force-system-version` with HTTP 400 instead of ignoring them: each one narrows or redirects an expansion, so silently dropping it *widens* the result. R4 sanctions this directly for `date`, which says the server should honour it "or return an error if this is not possible". `system-version` is treated as equivalent to `check-system-version`, since an implicit SNOMED ValueSet never specifies its own version.

For the installed release, `ValueSet/$expand`, `ValueSet/$validate-code` and shared batch validation accept `system-version` as `valueCanonical` or `valueUri` in the form `http://snomed.info/sct|<version>`. Inline `compose.include` and `compose.exclude` groups can also specify `version`. The ValueSet's own `version` identifies its definition, not the SNOMED release.

Each supplied release must match the database's recorded version exactly. A full edition URI cannot match a date alone or another edition with the same date. Conflicting versions return HTTP 400, including conflicts with a coding's `systemVersion`. A shared mismatch rejects the entire batch. The `valueUri` form and inline group versions require a non-empty version. As before, an empty `$lookup` version or a trailing pipe on an expansion `valueCanonical` states no version requirement.

When an inline ValueSet pins the installed release, read `expansion.parameter` named `used-codesystem` for the system and release actually used. The top-level `ValueSet.version` still identifies the definition. Validation returns the checked `code`, `system` and release `version` alongside `result`. Read `result` to determine validity.

Pinned SNOMED expansions share an `expansion.identifier` across pages. Check it before combining pages. For whole-system and ECL expansions, `valueset-unclosed` warns that the server enumerates pre-coordinated identifiers only. Even a complete page of those identifiers cannot enumerate every possible post-coordinated expression. An explicit list of codes does not carry this warning.

### Post-coordinated expression membership

For ECL ValueSets, `$validate-code` and `$batch-validate-code` can check one SNOMED CT focus with a finding site, associated morphology, or both in one role group. A body structure can have one ungrouped laterality. The limit is 4,096 bytes. The server checks the active components, their hierarchy, the attribute domain and value range, and any supplied `|term|` annotations. It preserves the submitted code and builds the display from the installed preferred terms.

A refinement specialises its focus. It has no stored identifier, direct hierarchy edges or refset membership. The server evaluates grouped and counted constraints against the submitted attributes. An unsupported shape or a refinement requiring classification returns an `OperationOutcome`. A negative membership result can still include a verified display.

Use this result for membership within the [supported profile](https://github.com/pacharanero/sct/blob/main/spec/ecl.md#post-coordinated-codings). It cannot establish clinical appropriateness, logical equivalence or full Machine Readable Concept Model (MRCM) validity.

[`sct scg`](scg.md) can format a wider range of expressions offline. A definition status prefix, multiple focuses, nested refinements or concrete values fall outside the server's membership checks.

These refusals apply equally to type-level expansion (including a stored canonical URL), stored-ID expansion, and supported batch expansion entries. A refused parameter is rejected even when its value is empty, before pagination or value-set resolution; the response is an `OperationOutcome`, never an expansion.

```bash
# Standard POST Parameters form
curl -X POST 'http://localhost:8080/CodeSystem/$lookup' \
  -H 'Content-Type: application/fhir+json' \
  -d '{"resourceType":"Parameters","parameter":[{"name":"code","valueCode":"22298006"},{"name":"property","valueCode":"parent"}]}'

# Inline extensional SNOMED ValueSet
curl -X POST 'http://localhost:8080/ValueSet/$expand' \
  -H 'Content-Type: application/fhir+json' \
  -d '{"resourceType":"Parameters","parameter":[{"name":"valueSet","resource":{"resourceType":"ValueSet","status":"active","compose":{"include":[{"system":"http://snomed.info/sct","concept":[{"code":"22298006"}]}]}}}]}'
```

## Transitive closure fallback

Direct and batch `$subsumes` calls recheck the closure in the same SQLite snapshot as the relationship query. If another connection edits the hierarchy, the server uses recursive traversal until the closure is valid again. A rebuild takes effect without restarting the server.

At startup, `sct serve` checks whether the database has a usable transitive closure table: a transactionally completed table with the expected schema, indexes, and source/closure invalidation triggers. Ancestor lookup, subsumption, and hierarchy ECL expansion use indexed TCT queries when usable and correct recursive-CTE fallbacks otherwise. A missing, legacy, stale, or damaged TCT produces the shared build-or-repair instruction on server stderr, never inside a FHIR response; run `sct tct --db <db>` to remove the warning and accelerate those operations.

## Request-local terminology

POST `CodeSystem/$lookup` with `system` and `code`, or `CodeSystem/$validate-code` with `url` and `code`. Include the CodeSystem in `tx-resource`. Both operations also accept a single `coding`. Lookup supports immediate parents and children from the nested concept tree, designations, definitions and scalar properties. A code missing from the selected system returns HTTP 404 for lookup and a negative result for validation.

For ValueSet operations you can supply an inline `valueSet` instead of `url` alongside the request-local dependencies. A `#fragment` import selects a contained ValueSet by its unique ID within the owner. The same ID in a different resource does not match.

POST `ValueSet/$expand` or `ValueSet/$validate-code` with a `url` and repeated `tx-resource` parameters. Each `resource` supplies a CodeSystem or ValueSet. The server resolves the selected ValueSet and its dependencies from these resources alone. It never downloads a canonical or saves the supplied data. Supply up to 64 resources within the normal body limit. ValueSets and base CodeSystems may be active or draft. Review the returned status and warnings before using a result.

Base CodeSystems must declare `caseSensitive`. When false, codes must be ASCII and unique after case folding. Validation preserves the submitted spelling in `code` and returns `normalized-code` when it differs. Expansion uses the CodeSystem spelling.

Supply complete CodeSystems except for a single whole-system include, which can use `content=fragment`. Its expansion lists known members, identifies the source in `used-fragment` and carries `valueset-unclosed` and its reason. The total counts known matches only. See [Unknown codes in fragments](#unknown-codes-in-fragments) before using validation results in a clinical workflow.

**Translation.** POST `ConceptMap/$translate` with `sourceSystem`, `targetSystem` and either `sourceCode` or `targetCode`. Supply the ConceptMap, both CodeSystems and any scope ValueSets in `tx-resource`. The server requires one matching group with explicit, unconditional mappings. Reverse lookup reports the original source, target and equivalence. It does not invert a narrower or wider relationship.

**Composition.** Each `compose.include` adds members. Within a group, all filters and imported `valueSet` references must match. Use a whole system, an explicit list of codes or hierarchy filters on the nested `concept` tree. `is-a` includes the named concept, `descendent-of` omits it, `child-of` selects its immediate children and `is-not-a` selects everything outside its subtree. For example:

```json
{"system":"https://example.org/tree","filter":[{"property":"concept","op":"descendent-of","value":"root"}]}
```

Results retain the first occurrence of each system, version and code. `compose.exclude` removes matches before paging. Set `compose.inactive=false` to exclude inactive codes from membership or `activeOnly=true` to omit them from an expansion. Cyclic imports, more than 16 ValueSets on one import path, more than 256 evaluations of sets, groups and filters, and unsupported constraints fail the request.

**Versions.** Select a ValueSet with `valueSetVersion` or import a canonical such as `https://example.org/set|3`. `default-valueset-version` supplies a fallback for an unpinned URL. For each CodeSystem, `force-system-version` takes precedence over the group's `version`, which takes precedence over `system-version`. `check-system-version` verifies the selection. Supply these controls as `valueCanonical`, for example `https://example.org/tree|1.2.x`.

With a declared `semver` algorithm the server orders stable numeric triples, including matches for `1.x.x` and `1.2.x`. Unpinned ValueSets with plain numeric triples and no algorithm or extensions default to the highest version. That default also applies to active, complete CodeSystems with the same publisher and case sensitivity. Pin other ambiguous selections explicitly. When includes select several versions of one CodeSystem, expansion entries carry their versions. An exclusion must identify the version if several are in use.

For request-local imports the server includes two closed R4 4.0.1 lists: `administrative-gender` and `publication-status`. A supplied resource of the same type and URL takes precedence, including when its version conflicts with a pin. There is no remote lookup. An enumeration can only include codes present in the complete CodeSystem. Unversioned `tx-resource` definitions without a publication status can participate in these operations. An inline ValueSet still needs a status.

**Selection and display.** The standard `notSelectable` property marks abstract concepts. Set `abstract=false` to reject them in validation. Boolean filters support `=`, `in` and `not-in`. An absent property does not match `false`. A `CodeableConcept` must have a matching coding. A known alternative outside the set is allowed, but an unknown code, version error or invalid display on another coding can still make the result false. Check the indexed issue expressions for the affected coding.

**Validation controls.** With a primitive `code` and no `system`, use `inferSystem=true` to infer the system from membership. Ambiguous matches and a `coding` with no system return `result=false` with diagnostic issues. Set `activeOnly=true` to reject inactive members. `lenient-display-validation=true` reduces a display mismatch to a warning without relaxing membership, activity or version checks.

For a `codeableConcept`, `valueset-membership-only=true` asks whether any coding belongs to the set, respecting its system, code and any stated version. This does not validate display text or certify the other codings. Omit this control for full validation. It cannot be combined with `activeOnly=true`, `abstract=false` or lenient display validation.

**Expansion search.** `filter` matches a case-insensitive substring of the code, display or a designation. Supply at most 256 bytes of non-blank text. Exclusions and search apply before paging, so `count=0` returns the filtered total without entries. Without `count` or `offset`, request-local expansions return up to 1,000 matches in full. Larger sets return `too-costly` and require explicit paging.

**Composition filters.** Use `=` or `regex` on `code` or a declared code or string property. Patterns match the entire value using Rust regex syntax. The server accepts up to 16 patterns per request, each at most 512 bytes. Malformed filters fail the operation.

**Expansion shape.** `excludeNested=false` can nest children for a single whole-system or filtered include. A single `is-a` subtree defaults to nested output. Use `excludeNested=true` for flat results. Paging counts individual codes. A child whose parent falls outside the page appears at the top level. Repeated codes from the same system appear newest numeric version first, before paging.

Use `property` to return declared code, string, boolean, integer or decimal properties with a URI. In R4, read the declarations and values from the HL7 cross-version extensions `extension-ValueSet.expansion.property` and `extension-ValueSet.expansion.contains.property` under `http://hl7.org/fhir/5.0/StructureDefinition/`.

**Version matching.** An explicit coding version can select an older matching release for a single whole-system wildcard include. A `check-system-version` constraint can select an otherwise unpinned system. The `versionsMatch=true` expansion parameter extension on `compose` merges duplicate system/code pairs using the highest numeric version and applies exclusions across versions of that system. Versions stay distinct by default except for a whole-release difference: a single versioned include minus another complete release of the same system compares codes across releases. Use `versionsMatch=false` to make this subtraction version-specific.

**Supplements.** Request `useSupplement` as a `valueCanonical` or declare a `valueset-supplement` extension. Supply the supplement as a `tx-resource` CodeSystem with `content=supplement` and `supplements` naming a single selected base. One active supplement per base may add translated designations and scalar properties to existing codes. It cannot add members or replace base properties.

**Languages.** Set `displayLanguage` to a language tag or up to 16 comma-separated preferences in order, for example `de,en`. When absent, the server tries the selected ValueSet's `displayLanguage` expansion parameter, an unweighted `Accept-Language` header, then the ValueSet's `language`. A matching designation can replace the CodeSystem display. If no translation matches, expansion falls back to the primary display. To omit the display instead, end the expansion preference list with `*; q=0`, for example `de, *; q=0`.

Use `includeDesignations=true` for alternatives. Repeat `designation` to select exact language tags such as `urn:ietf:bcp:47|de` or a `system|code` use. Withdrawn terms retain their status and cannot become the preferred display. Validation reports a warning for recognised historical text.

**Version errors.** A missing ValueSet returns HTTP 404 with the requested canonical in `OperationOutcome.issue.details.text`. A failed `check-system-version` prevents expansion. During validation the affected coding returns `result=false` with a version issue. For an unavailable coding version, `x-caused-by-unknown-system` identifies the requested system and version. The returned display and version describe the selected definition, not proof that the submitted version was valid.

### Unknown codes in fragments

**A code missing from a fragment is unverified.** A fragment of a medication dictionary, for example, might cover only the medicines stocked on one ward. A medicine absent from that list could be missing from the extract or the code could be a transcription error. The fragment cannot distinguish the two.

For a ValueSet that includes the whole system, `sct serve` checks codes present in the fragment normally. For an absent code, `ValueSet/$validate-code` returns HTTP 400 with an `OperationOutcome` and no `result`. In a [batch](#batch-validation), the affected item contains the outcome. Check each item even when the batch returns HTTP 200.

**Client action:** inspect `issue.diagnostics` and `issue.expression` to identify the problem and the affected coding. Keep the original code and its system and version. Retry against the complete CodeSystem for that version or refer the code for review. Do not convert an unsuccessful validation into a boolean. Other request errors also use HTTP 400.

[FHIR R4](https://hl7.org/fhir/R4/valueset-operation-validate-code.html) defines a boolean `result` and allows warnings on success. A client that reads only `true` could accept an unverified code. Returning `false` could cause a client to reject a valid code solely because the extract was incomplete. This is why `sct` reports that it could not decide.

Implementations differ. These examples describe the linked source revisions, not every deployment:

| Implementation | Handling of an absent code in a fragment |
| --- | --- |
| [HL7 ecosystem test](https://github.com/HL7/fhir-tx-ecosystem-ig/blob/643b66c6539645977776c367aaf112b2e8399781/tests/fragment/fragment-code-bad-code-response-parameters.json) and [FHIR reference server](https://github.com/HealthIntersections/fhirserver/blob/ec46dff3fe631ddeeaa000a3ca9530e0dd8c9eac/library/ftx/fhir_valuesets.pas#L1023-L1036) | `true` with an `UNKNOWN_CODE_IN_FRAGMENT` warning. |
| [HAPI FHIR in-memory validation](https://github.com/hapifhir/hapi-fhir/blob/065152d3a40e59e597f4ee8a08e02b1819030018/hapi-fhir-validation/src/main/java/org/hl7/fhir/common/hapi/validation/support/InMemoryTerminologyServerValidationSupport.java#L526-L559) | Records a warning without setting a confirmed code in the [internal result](https://github.com/hapifhir/hapi-fhir/blob/065152d3a40e59e597f4ee8a08e02b1819030018/hapi-fhir-base/src/main/java/ca/uhn/fhir/context/support/IValidationSupport.java#L1458-L1460). |
| [Blaze local ValueSet validation](https://github.com/samply/blaze/blob/de99e281ec86806f53a6e874d17b9ee7a9afd85e/modules/terminology-service-local/src/blaze/terminology_service/local/value_set/validate_code.clj#L131-L135) | For a single coding with an explicit system, a failed lookup produces an invalid-code issue and [defaults to `false`](https://github.com/samply/blaze/blob/de99e281ec86806f53a6e874d17b9ee7a9afd85e/modules/terminology-service-local/src/blaze/terminology_service/local/validate_code.clj#L95-L103). |

The [conformance results](../fhir-conformance-benchmarks.md) count the three HL7 1.9.3 cases that expect `true` as failures. If this policy causes interoperability problems, [report the client behaviour](https://github.com/pacharanero/sct/issues) using synthetic examples only.

## Batch validation

POST `ValueSet/$batch-validate-code` (alias `ValueSet/$batch-validate`) with one shared `url` or inline `valueSet` and 1-100 `validation` resources. Each is a nested `Parameters` request using the same code, system, version and display checks as `ValueSet/$validate-code`. Results retain input order. A malformed item returns an `OperationOutcome` at that position. An invalid shared selector fails the whole request.

```json
{
  "resourceType": "Parameters",
  "parameter": [
    {"name":"url", "valueUri":"http://snomed.info/sct?fhir_vs=ecl/<<73211009"},
    {"name":"validation", "resource":{"resourceType":"Parameters", "parameter":[{"name":"code", "valueCode":"46635009"}]}},
    {"name":"validation", "resource":{"resourceType":"Parameters", "parameter":[{"name":"code", "valueCode":"22298006"}]}}
  ]
}
```

For self-contained validation, supply [request-local terminology](#request-local-terminology) and select the ValueSet by URL. Set version controls and `displayLanguage` on the batch. Use a `coding`, a `codeableConcept` or a `code` and `system` per item. `lenient-display-validation` on a transient batch turns display mismatches into warnings unless overridden on the item.

## Batch requests

`POST` a FHIR `batch` (or `transaction`) `Bundle` to the base path to run many operations in one round trip - handy for a client that would otherwise fire dozens of sequential `$lookup` / `$validate-code` / `$translate` calls. Each entry's `request.url` is a GET operation URL; the response is a `batch-response` Bundle with one entry per request (in order), each carrying an HTTP `response.status` and the result resource (or an `OperationOutcome` for that entry). Entries succeed or fail independently. The server is read-only, so entries must use `GET`. Bundles are limited to 100 entries, and every HTTP request has a 30-second response timeout.

Each batch occupies a database connection while it runs. With a pool of two or more connections, at most `pool size - 1` batches are admitted at once so batches alone cannot occupy the entire pool. Further batches receive HTTP 503 and `Retry-After`. A one-connection pool cannot reserve a separate connection for non-batch requests.

An entry containing `resource` is refused with a per-entry HTTP 400 `OperationOutcome`, rather than silently discarding its inline input. This applies to every supported operation and leaves valid sibling entries unaffected. Supply parameters in `request.url`; batch expansion uses `ValueSet/$expand?url=...`, not the unsupported instance-level batch path.

```bash
curl -X POST 'http://localhost:8080/fhir' -H 'Content-Type: application/fhir+json' -d '{
  "resourceType": "Bundle", "type": "batch",
  "entry": [
    { "request": { "method": "GET", "url": "CodeSystem/$lookup?system=http://snomed.info/sct&code=22298006" } },
    { "request": { "method": "GET", "url": "CodeSystem/$subsumes?system=http://snomed.info/sct&codeA=46635009&codeB=73211009" } }
  ]
}'
```

### `$expand` and ECL

Inline SNOMED constraints require valid concept identifiers and parentheses around mixed boolean operators. Invalid constraints return `INVALID_ECL`. A wildcard ECL focus (`*`) uses the active hierarchy under the SNOMED CT root when present. A whole-system expansion also counts detached records. To find historical association members with `^`, import with `--refsets all --include-inactive` and allow inactive results. Membership returns the source of the association.

`$expand` accepts a stored or implicit SNOMED ValueSet URL, or the inline SNOMED subset described above. The text `filter` runs over FTS5. The `ecl/` form and inline `constraint =` filter run the shared [`sct` ECL engine](ecl.md), including hierarchy, refset membership, boolean operations, attribute refinement, role groups, cardinalities and dotted projection. ECL and `filter` combine by intersection. An extensional inline list with `filter` returns an error.

```bash
# Subtypes of Diabetes mellitus (URL-encoded ECL "<<73211009")
curl 'http://localhost:8080/ValueSet/$expand?url=http://snomed.info/sct?fhir_vs=ecl/%3C%3C73211009'

# Free-text expansion
curl 'http://localhost:8080/ValueSet/$expand?url=http://snomed.info/sct?fhir_vs&filter=heart+attack&count=10'

# Attribute refinement (finding site)
curl 'http://localhost:8080/ValueSet/$expand?url=http://snomed.info/sct?fhir_vs=ecl/%3C%3C404684003%20:%20363698007%20=%20%3C%3C39057004'
```

`count` (default 100, max 1000) and `offset` paginate; malformed or negative values return HTTP 400, and the `expansion.total` reflects the full match set. `includeDesignations=true` adds direct FHIR designation objects for each entry's FSN and synonyms. `activeOnly` (default `true`) filters implicit and inline expansions to active concepts; pass `activeOnly=false` to also see retired concepts (e.g. to look up a code from an old record). A stored `.codelist` ValueSet's fixed member list always returns every member regardless of this parameter.

Databases built with the current `sct sqlite` include a covering index for active-concept counts and pages. At startup the server warns if it cannot find an index starting with `(active, id)`. Older databases remain readable but can be slower for whole-system expansion; rebuild the derived SQLite artefact from its canonical NDJSON to obtain the index. The server never modifies the database to add it.

For a historical review server, build the NDJSON with `--include-inactive` and run `sct serve --include-inactive-by-default`. The server marks known inactive entries with `inactive=true`. Selecting this default changes both counts and pages. Clients can still request `activeOnly=true`. The server cannot recover inactive concepts omitted during import.

`allowMaximumSizeExpansion=true` requests the server's maximum page size when `count` is absent. Send it as `valueBoolean` in POST `Parameters`. An explicit `count` takes precedence, including `count=0` for a total only. The server caps larger requests. Only direct whole-system and ECL requests without designations or properties can use the configured larger pages. Batch entries, stored sets, listed codes and enriched pages retain the 1,000-entry ceiling. The flag does not lift evaluation limits or guarantee a complete expansion.

For `ValueSet/$validate-code`, a simple hierarchy such as `<<404684003` can use the transitive closure to check one code without loading all clinical findings. The intermediate result limit still applies when the server needs to evaluate a compound expression or traverse a hierarchy without a usable closure.

For text-filtered implicit expansions, including ECL and reference-set intersections, a filter matching more than 5,000 concepts is refused with HTTP 403 and an `OperationOutcome` code of `too-costly`. The limit is applied before intersection, so a broad filter can be refused even if the final intersection would be small. Narrow the filter rather than treating a refusal as an empty or complete result. Batch entries report the same refusal in their individual response.

`designation` (repeatable) selects *which* designations come back, once designations are included - it doesn't change which concepts are returned. Each value is either `system|code` or a bare code (`900000000000003001` for the FSN, `900000000000013009` for a Synonym), `*` to request everything, or a BCP-47 language tag. Passing `designation` at all is honoured as `includeDesignations=true`, even without that parameter or with it set to `false` - matching the R4 operation definition. Because `sct` loads a single English locale per database, an `en`/`en-*` language tag matches every designation and any other language tag matches none, since there is no other locale to return.

`property` (repeatable, an R5 parameter) adds `expansion.property` (a legend) and per-entry `contains[].property` values. Supported codes are exactly those `CodeSystem/$lookup` offers: `parent`, `child` and `ancestor` (each a `valueCoding`, one entry per related concept), `inactive` (`valueBoolean`), `moduleId` (`valueCode`) and `effectiveTime` (`valueString`, RF2 `YYYYMMDD`); `*` selects all six. An unknown property name returns HTTP 400 naming it rather than being ignored. Without `property`, the expansion is unchanged.

The supported implicit SNOMED ValueSet URL forms are `?fhir_vs` (the whole code system), `?fhir_vs=ecl/[ecl]`, `?fhir_vs=isa/[sctid]` (equivalent to `ecl/<<[sctid]`, i.e. including the concept itself), `?fhir_vs=refset/[sctid]` (equivalent to `ecl/^[sctid]`), and `?fhir_vs=refset` - the set of all reference sets. The last is a different kind of query, not an ECL reduction: it is answered from the same query as `sct refset list`, every reference set with at least one member loaded in this edition, and honours `filter`, `count`/`offset`, and the designation controls like any other expansion (`activeOnly` does not apply, since the listed set is already restricted to reference sets with loaded membership). A `url` that is neither a stored ValueSet nor a recognised implicit form returns HTTP 404; an unrecognised `fhir_vs` form returns HTTP 400 naming the supported forms. Neither case silently falls back to expanding the whole code system.

`includeDefinition=true` returns the value set's *definition* alongside its expansion. For an inline ValueSet, its validated identifying metadata, lifecycle `status`, and `compose` are retained; for a stored `.codelist` ValueSet that is its own metadata and `compose` (the enumerated concepts); for an implicit SNOMED ValueSet it is the R4 SNOMED template - `compose.include.filter` with `property=constraint`, `op==`, and the ECL as the value, or the whole code system with no filter for the bare `?fhir_vs` form. Definition data never overwrites `resourceType` or `expansion`. Implicit definitions do not emit `version`: SNOMED's URI specification requires the full `http://snomed.info/sct/[sctid]/version/[YYYYMMDD]` form and says a bare release date is not safe to publish as one, and `sct` records the release date but not the edition's module SCTID - so it omits the field rather than emit a non-conformant one. Use `/metadata` or `$lookup` to discover the loaded release.

`check-system-version=http://snomed.info/sct|<version>` lets a client refuse terminology from any other release. `sct` serves exactly one SNOMED CT release per process, so the pin is compared against the loaded release (its recorded release date, as shown by `/metadata` and `$lookup`): a match expands normally, and a mismatch returns HTTP 400 with an `OperationOutcome` naming both versions **instead of** an expansion. A pin naming any other code system is ignored, since no other system contributes codes here, as is a bare system with no `|version`. If the database records no release version the pin cannot be verified, and the request fails rather than silently serving terminology of unknown vintage - which is the failure the parameter exists to prevent. Expansions that don't pass the parameter are unaffected.

`excludeNested=true` is accepted and has no effect: `sct` never emits `expansion.contains` entries nested inside other `contains` entries (SNOMED CT has no FHIR-style abstract grouping-only concepts - every concept is a real, selectable one), so every expansion is already flat whether or not a client asks for that.

`displayLanguage` is resolved rather than routed: a loaded database bakes in one English dialect's preferred terms at build time (`sct ndjson --locale`) and does not record which, so a request whose language is English (`en`, `en-GB`, `en-US`, ...) is honoured verbatim and anything else falls back to bare `en` - the only language `sct` ever loads. Either way the resolved value is reported back as an `expansion.parameter` entry named `displayLanguage`, so a client can tell whether its request was actually honoured; the parameter is omitted when `displayLanguage` wasn't requested at all.

### Stored ValueSets from `.codelist` files

Point `--codelists <dir>` (default `./codelists`) at a directory of [`.codelist`](codelist.md) files and the server exposes each as a named FHIR ValueSet. Composition is resolved at startup, so a list that `includes:` others is served as its full effective member set. A list whose front-matter `id` is not safe as both a FHIR logical id and resource URL segment (1-64 ASCII letters, digits, `-`, or `.`, excluding `.` and `..`) is skipped with a startup warning rather than interpolated into a resource URL. **Security model: "public by placement"** - only files in the served directory are exposed; keep private lists elsewhere. Expansion reconciles each concept's display against the live database (falling back to the stored term for concepts absent from the loaded edition).

```bash
sct serve --db snomed.db --codelists ./codelists &

# List the served ValueSets
curl 'http://localhost:8080/ValueSet'

# Read one (full resource with compose.include.concept)
curl 'http://localhost:8080/ValueSet/diabetes'

# Expand it (by id, or by its canonical URL via $expand?url=...)
curl 'http://localhost:8080/ValueSet/diabetes/$expand?count=20'

# Validate membership
curl 'http://localhost:8080/ValueSet/$validate-code?url=http://localhost:8080/ValueSet/diabetes&code=46635009'
```

The canonical URL of a served list is `{server-base}/ValueSet/{id}`, unless the `.codelist` front-matter sets an explicit `canonical_url` - then that value is used verbatim instead, so a list mirroring a value set already published elsewhere (an NHS or vendor canonical) keeps the same identity regardless of which `sct serve` instance hosts it. This is the same override [`sct codelist export --format fhir-json`](codelist.md#fhir-valueset-export-format-fhir-json) honours, so the exported and served forms never diverge. `$validate-code` also works against an implicit ECL value set (`?url=http://snomed.info/sct?fhir_vs=ecl/...`).

`GET /ValueSet` optionally filters by `?status=` (`draft` | `active` | `retired` | `unknown`, the FHIR `ValueSet.status` value set) in addition to the existing `?url=` and `?_id=` filters, so a client can list only published lists or only drafts:

```bash
# Only lists not yet promoted out of draft
curl 'http://localhost:8080/ValueSet?status=draft'
```

### Finding and reading ConceptMaps

Search for a map, then follow the returned `entry.fullUrl` to read its mappings. For example, with CTV3 associations loaded:

```bash
curl -G 'http://localhost:8080/ConceptMap' --data-urlencode 'source-system=http://read.info/ctv3'
curl 'http://localhost:8080/ConceptMap/ctv3-to-snomed'
```

Search accepts `_id`, `url`, `status`, `source-system`, `target-system` (exact matches) and `name` (case-insensitive prefix). Supply each once. Filters combine with AND. The system filters refer to `group.source` and `group.target`. The maps have no independent publication date, version or ValueSet scope. Unsupported filters return HTTP 400. Search returns summaries marked `SUBSETTED` and a total of zero when no map matches. A missing read returns HTTP 404.

`ctv3-to-snomed` and `read2-to-snomed` appear only for active simple associations recorded by `sct sqlite`. An `sct read2 import` migration map, an extended classification map with rules or advice, and request-local resources are outside these views. A read returns all distinct associations in the view as `relatedto`. A source code may have several targets. Check target activity separately. Reads over 64 MiB return `too-costly` rather than part of a map. Restrict access to users licensed to receive the complete mapping data.

Supply the returned `url` on `ConceptMap/$translate` to restrict results to that map and direction. Include `system`, `code` and `targetsystem`. Unknown URLs, conflicting systems, source `version` and `conceptMapVersion` pins fail the request. The views track the installed database, so set `--public-url` for stable canonical URLs behind a proxy. Omit `url` for the wider integrated mapping operation below.

### Cross-terminology translation (`ConceptMap/$translate`)

Map a code between SNOMED CT, ICD-10, OPCS-4, CTV3, and Read v2 using the same maps as [`sct map`](map.md). `$translate` is advertised in `/metadata` only when the loaded SQLite database has the `crossmaps` table. `sct trud download --multi-terminology` builds the full map set; manually, ICD-10 / OPCS-4 need [`sct ndjson --refsets all`](ndjson.md), and Read v2 needs [`sct read2 import`](read2.md) over TRUD item 9.

```bash
# SNOMED CT -> ICD-10
curl 'http://localhost:8080/ConceptMap/$translate?system=http://snomed.info/sct&code=22298006&targetsystem=http://hl7.org/fhir/sid/icd-10'

# Bare names also accepted; reverse works too (ICD-10 -> SNOMED CT).
# ICD-10 input is tolerant of the undotted form (I219 as well as I21.9).
curl 'http://localhost:8080/ConceptMap/$translate?system=icd10&code=I219&targetsystem=snomed'
```

Returns a `Parameters` resource with `result` (boolean) and a `match` part per mapping. This is a drop-in target for the existing **DMWB Excel add-in**, which can point at a FHIR server - giving analysts the familiar worksheet workflow on a fast, offline backend.

Each `match` also carries an `equivalence` code reflecting the ICD-10/OPCS-4 map's RF2 `correlationId`, when the source data records one: `equivalent` (exact match), `wider` (target broader than source), `narrower` (target narrower than source), or `inexact` (partial overlap). `relatedto` is the fallback for CTV3/Read v2 (which carry no correlation) and for a correlation the release records as unspecified.

Distinct correlation claims for the same SNOMED pivot and target are retained as separate matches; identical claims are deduplicated. The deterministic result order is not a ranking or a choice of the preferred assertion. Code-only mapping results (`sct map`, SDK, Python and MCP) still return one row per pivot/target pair. Correlation reporting describes the recorded outgoing SNOMED-to-classification map; it does not compose equivalence across multiple mapping steps or invert it for reverse lookups.

### Examples

```bash
sct serve --db snomed.db &

curl 'http://localhost:8080/metadata'
curl 'http://localhost:8080/CodeSystem/$lookup?code=22298006&property=parent&property=designation'
curl 'http://localhost:8080/CodeSystem/$validate-code?code=22298006'
curl 'http://localhost:8080/CodeSystem/$subsumes?codeA=46635009&codeB=73211009'
curl 'http://localhost:8080/CodeSystem/sct'
```

Errors are FHIR `OperationOutcome` resources with the appropriate status (`404` unknown code, `400` invalid parameter, `406` unsupported response format, `500` server error).

---

## Scope and limitations

This is **Phase 1**. Known boundaries (see [`spec/commands/serve.md`](https://github.com/pacharanero/sct/blob/main/spec/commands/serve.md) for the full picture):

- **Single edition / single version** per process - the server serves whatever is in `--db`. `CodeSystem/$lookup`'s `system` and `version` parameters are checked against the loaded release rather than logged and ignored: a `system` other than SNOMED CT, or a `version` that doesn't match what's loaded, is refused with a `400` rather than silently answered from whatever *is* loaded. `$expand`'s equivalent `check-system-version`/`system-version` parameters, and `$validate-code`'s `url`/`system` and `version`/`systemVersion` parameters (both the `CodeSystem` and `ValueSet` forms), all behave the same way.
- **Stored ValueSets** come from `.codelist` files (read-only, served from `--codelists`). ConceptMaps are read-only views of local simple maps. `$closure`, multi-version routing, and FHIR R5 are later phases.
- **FHIR interoperability is deliberately scoped** - operation endpoints accept GET query parameters and standard POST `Parameters`, with exact per-operation datatype and cardinality checks. Inline SNOMED ValueSets use the documented expansion and membership subset; arbitrary transient terminology resources remain unsupported. The repository regression profile is not HL7 certification; see [FHIR conformance and benchmarks](../fhir-conformance-benchmarks.md) for the independent evidence layers and current baseline.
- **`^` (refset) ECL** depends on refsets being loaded (`sct ndjson --refsets simple` + `sct sqlite`); **attribute refinement** depends on the schema-v4 `concept_relationships` table (rebuild with a current `sct`).
- **No auth / SMART on FHIR** - run it behind your own gateway if exposing it beyond localhost.
- **JSON only** - XML requests get a `406`.
