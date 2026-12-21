# ECL - Expression Constraint Language for `sct`

**Status:** Shipped (v0.5.0 onward). The parser and evaluator power `sct ecl`, `sct codelist add --ecl` and `sct serve` ValueSet expansion and validation. See §5 for the supported subset.
**Scope:** Parse and evaluate SNOMED CT Expression Constraint Language (ECL) against a local `sct` SQLite database, returning the set of matching concept SCTIDs. First consumer: `sct codelist add --ecl "<<73211009"`.
**Audience:** A coding agent (and Marcus) implementing this in the `sct` repo.

---

## 1. Why

ECL is the only standardised query language for SNOMED CT. Every terminology server speaks it; every serious codelist specification is written in it. `<<73211009` means "Diabetes mellitus and all its subtypes" - the single most common operation in codelist construction and phenotyping.

`sct` needs ECL for three converging reasons:

1. **Codelists.** `sct codelist add --ecl "<<73211009"` expands an ECL expression into concrete concepts and appends them - far more powerful than the existing `--include-descendants` flag, and the natural way clinicians and researchers specify intent.
2. **`sct serve`.** FHIR `ValueSet/$expand` uses this evaluator for hierarchy, refset membership, boolean composition, and attribute filters.
3. **SCT-QL.** The friendly query language in `spec/sct-ql-spec.md` is designed to *compile to ECL*. So ECL is the **intermediate representation** the whole query stack converges on: SCT-QL → ECL AST → SQL. Building ECL first is the foundation, not a detour.

This document covers the ECL **engine** - parser plus evaluator. SCT-QL sugar and the FHIR HTTP routing remain separate surfaces over that engine.

---

## 2. Substrate - what the database already provides

Evaluation needs three kinds of lookup. Two exist today; one is added by this work.

| Operator family | Backing data | Status |
|---|---|---|
| Hierarchy (`<`, `<<`, `>`, `>>`, `<!`, `>!`) | `concept_ancestors` TCT when usable; `concept_isa(child_id, parent_id)` fallback | **exists** - works on any DB from `sct sqlite` |
| Refset member (`^`) | `refset_members(refset_id, referenced_component_id)` | **exists** (needs `--refsets simple` at ingest) |
| Attribute refinement (`:`) | typed relationship triples `(source, type, destination, group)` | **added here** - see §4 |

Transitive hierarchy traversal uses `concept_ancestors` as an indexed fast path only when its transactional completion marker, schema, indexes, and source/closure invalidation triggers are valid. Missing, legacy, partial, stale, or malformed TCTs fall back to recursive CTEs on `concept_isa`, so ECL remains correct on a stock database without requiring `--transitive-closure`. CLI callers receive one canonical stderr build-or-repair instruction; adapters that cannot write diagnostics to stderr can reuse the same guidance in their own metadata channel.

---

## 3. Architecture

```
ECL text
  │  tokenizer  (src/ecl/lex.rs)
  ▼
token stream
  │  recursive-descent parser  (src/ecl/parse.rs)
  ▼
AST  (src/ecl/ast.rs)
  │  evaluator  (src/ecl/eval.rs) - walks the AST, querying SQLite
  ▼
Set<SCTID>
```

A **hand-written recursive-descent parser** rather than a grammar-generator dependency: ECL has no operator-precedence puzzles or left-recursion once factored, the project carries no parser crate today, and hand-rolling gives precise error messages (`expected '=' after attribute name at position 14`). `spec/sct-ql-spec.md` recommends `pest` for SCT-QL; that remains an option there, but ECL's surface is small enough to not warrant the build-time proc-macro.

Text input is bounded before it can create a stack-unsafe AST: parenthesised expressions and attribute groups may nest up to 200 levels; flat associative boolean/refinement chains accept up to 10,000 terms and are stored as balanced binary trees; repeated left-associative `MINUS` accepts up to 200 terms. Inputs above those limits return a parse error rather than aborting the process. These limits apply to text parsed by the engine, not to callers manually constructing the public AST types.

The evaluator computes **sets of SCTIDs** bottom-up. For v1 the set algebra runs in Rust (`BTreeSet<u64>`) with hierarchy/refset membership pulled from SQLite; transitive hierarchy terms use indexed TCT lookups when available and recursive CTEs otherwise. This is correct and fast for the fixture tests and for realistically-sized codelist queries. The eventual scale story - compiling a whole AST to a single SQL query (per `sct-ql-spec.md`) - is a later optimisation, noted but not built now.

---

## 4. Data pipeline change - typed relationship triples

Attribute refinement is the one operator family with no backing data today. The raw triples *are* parsed from RF2 (`rf2.rs` keeps `(type_id, dest_id, group)` as SCTIDs in `Rf2Dataset.attributes`) but are dropped in `builder.rs`, which converts `type_id` to a display label and discards the group. We persist them additively:

1. **NDJSON schema v4.** `ConceptRecord` gains a `relationships: Vec<Relationship>` field, where `Relationship { type_id, destination_id, group }` are all SCTIDs/ints. `#[serde(default)]` so older v3 NDJSON still parses (empty relationships). `SCHEMA_VERSION` → 4; the existing version-validation degrades gracefully on older DBs.
2. **`builder.rs`** populates `relationships` from the already-parsed triples - no re-parsing, the data is already in hand.
3. **`sct sqlite`** writes a `concept_relationships(source_id, type_id, destination_id, group_num)` table, indexed on `source_id` and on `(type_id, destination_id)`.

The existing label-keyed `attributes` JSON column stays untouched, for display. The new table is purely additive. **Consequence:** attribute-refinement ECL requires a database rebuilt with this version (`sct ndjson` + `sct sqlite`); hierarchy/refset ECL works on existing databases unchanged.

```sql
CREATE TABLE concept_relationships (
    source_id      TEXT NOT NULL,
    type_id        TEXT NOT NULL,   -- attribute type SCTID, e.g. 363698007 |Finding site|
    destination_id TEXT NOT NULL,
    group_num      INTEGER NOT NULL
);
CREATE INDEX idx_rel_source    ON concept_relationships(source_id);
CREATE INDEX idx_rel_type_dest ON concept_relationships(type_id, destination_id);
```

---

## 5. Supported grammar (slice 1)

Operators on a focus concept:

| ECL | Meaning | Evaluation |
|---|---|---|
| `123` | the concept itself, if loaded | `{123}` or `{}` |
| `*` | any concept | all active concept ids |
| `<123` | descendants | indexed TCT lookup, or recursive CTE down `concept_isa` |
| `<<123` | descendants or self | descendants ∪ `{123}` (self only if loaded) |
| `>123` | ancestors | indexed TCT lookup, or recursive CTE up `concept_isa` |
| `>>123` | ancestors or self | ancestors ∪ `{123}` (self only if loaded) |
| `<!123` | children (direct) | `concept_isa` one hop down |
| `>!123` | parents (direct) | `concept_isa` one hop up |
| `<<!123`, `>>!123` | children or self, parents or self | one hop plus the loaded focus |
| `123 . 456` | dotted projection | distinct loaded destinations of matching relationships, one hop per dot |
| `^123` | members of refset 123 | `refset_members` |

Concept references may carry an optional `\|term\|` label: `73211009 |Diabetes mellitus|`. It plays no part in set evaluation (the id alone decides membership), but `R69` (shipped) checks it against the concept's actual descriptions - the FSN with and without its semantic tag, the preferred term, and every synonym, case-insensitively - when the database is available. A mismatch prints a stderr warning naming the supplied term and the concept's actual term(s), so a human reading the expression is not reassured by a label that is silently wrong; if the supplied term happens to be another concept's actual term, that concept is named too, since a transposed identifier is the likeliest way to arrive here. This is a warning, not a validation failure - a concept's preferred term legitimately changes between releases, and a saved codelist or ECL expression must not break on upgrade - so the expression still evaluates normally either way. Implementation: the term is retained through lexing (`src/ecl/lex.rs`) into `Expr::Concept`'s second field (`src/ecl/ast.rs`) and checked in `src/ecl/terms.rs` at evaluation time (`src/ecl/eval.rs`), so every caller of `evaluate`/`evaluate_with_tct` gets it - `sct ecl expand`, `sct codelist add --ecl`, and `sct serve` `$expand`'s general path. The FHIR server's SQL fast path for a bare hierarchy/refset expression (`simple_op` in `src/commands/serve/ops.rs`) bypasses the full evaluator for performance and therefore skips this check; a mismatched annotation there simply evaluates silently, same as before `R69`.

Boolean composition, left-associative, parentheses for grouping:

```
<<73211009 OR <<840539006
<<73211009 MINUS <<46635009
(<<73211009 OR <<840539006) MINUS <<199223000
```

Refinement (attribute constraints) on a focus, comma = conjunction:

```
<<404684003 : 363698007 = <<39057004
<<373873005 : 363698007 = <<57809008 , 411116001 = <<385268001
```

The attribute *name* and *value* are themselves expressions (`363698007`, `<<39057004`, `*`). Use `{ ... }` for a single role group. Prefix an attribute or group with `[min..max]` or `[min..*]` to override its default `[1..*]`. Dotted paths accept up to 200 steps. Parenthesise a refined source before projecting it.

History supplements (ECL 2.0), which add the inactive concepts historically associated with the result set:

```
<<195967001 {{ + HISTORY-MIN }}
<<195967001 {{ + HISTORY-MOD }}
(<<73211009 OR <<840539006) {{ + HISTORY-MAX }}
<<195967001 {{ + HISTORY (900000000000527005) }}
```

Why they matter: inactivating a concept strips its parents and attributes, so it belongs to no `<<X` set. Six-year-old coded data therefore goes *silently* unmatched - no error, just fewer rows. A supplement follows the historical association reference sets back from the active result set to the retired concepts that point at it.

The three profiles are the ECL specification's (§6.11), and differ only in which reference sets they follow:

| Profile | Reference sets | Use |
|---|---|---|
| `HISTORY-MIN` | `SAME AS` | Highest precision - one-to-one equivalence only (e.g. decision support) |
| `HISTORY-MOD` | `SAME AS`, `REPLACED BY`, `WAS A`, `PARTIALLY EQUIVALENT TO` | Balanced (e.g. research, audit) |
| `HISTORY-MAX`, `HISTORY (*)`, bare `HISTORY` | All of `<900000000000522004` | Highest recall (e.g. case-finding for manual review) |

Notes on the implementation:

- A supplement belongs to its **immediately preceding subexpression**, including that subexpression's unary operator, as defined by the normative [ECL syntax and order of operation](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-expression-constraint-language/design/5-syntax-specification). Attribute names and values are subexpressions too: `A : attribute = B {{ + HISTORY }}` supplements **B**, not the refined result. Parenthesise the whole expression to supplement its result: `(A : attribute = B) {{ + HISTORY }}` or `(A OR B) {{ + HISTORY }}`.
- Unary scope is preserved: `<<(A OR B) {{ + HISTORY }}` supplements the descendants-or-self result, whereas `<<(A {{ + HISTORY }})` takes descendants-or-self of the supplemented operand. Supplements before `:` refine the supplemented focus; those inside an attribute group affect only the preceding attribute name/value. A suffix directly after a closing attribute-group brace is invalid unless the whole refined expression is parenthesised.
- Each subexpression accepts one optional history supplement. Adjacent duplicate suffixes are rejected; explicitly nested `(A {{ + HISTORY }}) {{ + HISTORY }}` remains valid and subject to the normal parenthesis-depth limit. This also prevents flat suffix chains from constructing unbounded recursive ASTs.
- `HISTORY-MAX` reads the live `<900000000000522004 |Historical association reference set|` hierarchy as well as the built-in list, so a reference set added by a future release is followed rather than silently skipped.
- Inside `HISTORY (...)`, a bare concept id names its reference set whether or not the concept is in the loaded `concepts` table (matching the named profiles, which read `concept_history` regardless). The rule holds at every depth of `AND`/`OR`/`MINUS`, so `HISTORY (A)`, `(A AND A)`, `(A OR A)` and `(A MINUS B)` agree. Hierarchy operators and other forms are evaluated against the loaded build.
- Reference sets are matched by SCTID *and* by the humanised name `concept_history.association` stores, so a database built by an older `sct` still matches.
- The specification's prose mentions `MOVED FROM` under `HISTORY-MIN` while its normative table does not; we follow the table. `MOVED FROM` reverses the usual direction (the *target* is the inactive concept), which the specification's own expansion template cannot express either.
- The supplement deliberately returns **inactive** concepts, so its results are outside the active substrate the rest of ECL works over. `sct serve`'s `$expand` filters to active concepts by default; pass `activeOnly=false` to see supplemented results.
- Requires the `history` companion marker, which `sct ndjson --refsets all` writes whenever it discovers an Association reference set file (the default `simple` mode excludes them). The check reads the provenance-bound marker, never table existence or row count: `sct sqlite` always creates `concept_history`. A declared companion with zero records is loaded-but-empty and valid; a database without the marker (including one built before the marker existed) fails the request with rebuild guidance. The same check guards every surface that *explicitly* requests history: `sct map --forward-history` and the SDK/MCP equivalents, `Snomed::history`, and the dedicated `sct history` command. Ordinary concept lookup's optional history enrichment stays lenient and simply shows nothing, so `sct lookup`, FHIR `$lookup`, and the MCP concept tool keep working against a default build.

**Unsupported:** reverse attributes `R`, nested role groups, concrete values, nested member-of in values beyond one level and the other `{{ … }}` filters (description, member and concept filters).

---

## 6. Evaluation semantics

- **Concept** `123` → `{123}` if the concept is loaded, otherwise `{}`.
- **Wildcard** `*` selects all active concept ids locally. For FHIR ECL on a database containing the SNOMED CT root, expansion and validation select the active root and active concepts reachable below it. Detached records still count in whole-system expansions. The `^*` and attribute wildcard operators have their own domains.
- **Hierarchy** - indexed `concept_ancestors` lookup when the TCT is usable, otherwise a recursive CTE over `concept_isa`; `<<`/`>>` add the focus itself only when it exists in the loaded `concepts` table; an unknown identifier, or one excluded by an active-only build, evaluates to the empty set (not an error), so typos never become set members. Inactive concepts present in an include-inactive build remain valid.
- **MemberOf** `^X` → `SELECT referenced_component_id FROM refset_members WHERE refset_id = X`. Per [ECL §6.1, Member of](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-expression-constraint-language/behaviour-specification-with-examples/6.1-simple-expression-constraints#member-of), active membership records determine the result; the referenced concepts can be active or inactive. A directly named reference set does not require a row in `concepts`: an active-only build may omit an inactive refset concept while retaining its active membership records. Boolean reference set operands use this same rule at every `AND`/`OR`/`MINUS` depth; `^*` selects all reference sets represented in loaded membership records, including absent metadata concepts. Hierarchy operands still use the loaded concept hierarchy. This does not change bare-concept or self-inclusion existence checks. SQLite membership projections contain only active RF2 memberships for concepts present in the build; FHIR's `activeOnly` additionally filters the returned concepts. `tests/ecl-refset-operands.rs` checks real RF2 builds across refset presence/status, active-only/include-inactive and TCT modes, including SDK/CLI and simple/compound FHIR agreement.
- **AND/OR/MINUS** → set intersection / union / difference.
- **Refinement** `focus : attr = value`:
  1. evaluate `focus`, `attr` (a set of type SCTIDs - usually one), `value` (a set of destination SCTIDs).
  2. `SELECT DISTINCT source_id FROM concept_relationships WHERE type_id IN (attr)` then keep rows whose `destination_id ∈ value`; the surviving `source_id`s, intersected with `focus`, are the result.
  3. multiple comma-separated constraints intersect.
  4. `!=` negates the value test on each relationship of a matching type. `[0..0]` tests absence, including on concepts with no relationships.
  5. When a refinement uses groups or cardinalities, resolve the operands once and read the indexed rows for one source at a time. Outside braces count matching rows across all groups. Within braces evaluate each positive `group_num` independently, then count the matching groups. Group zero contains ungrouped rows. A site in group 1 and morphology in group 2 cannot satisfy a conjunction inside one pair of braces (`R92`). Nested groups return a typed error.
  6. Dotted paths follow concept-valued attributes, deduplicate destinations and apply the evaluation budget at each step. Neither dotted projection nor counted refinement changes the database.

`attr` sets are small (typically one type), keeping the `IN` list bounded; value membership is tested in Rust. This is the pragmatic v1; the scale path is whole-AST SQL compilation.

### Post-coordinated codings

The installed FHIR ECL validation path limits the submitted code to 4,096 bytes before calling the [SCG parser](scg.md). It accepts one focus with one concept-valued attribute or one group of up to two distinct concept-valued attributes. Explicit definition status, nested expressions and concrete values are outside this profile, even for a wildcard constraint. Every referenced concept must be active, rooted in the installed hierarchy and carry a usable preferred term. Any submitted term must match a designation. Domain and range checks use the same read snapshot as membership.

| Attribute | Focus (self or descendant) | Value (proper descendant) |
| --- | --- | --- |
| Finding site `363698007` | Clinical finding `404684003` | Anatomical or acquired body structure `442083009` |
| Associated morphology `116676008` | Clinical finding `404684003` | Morphologically abnormal structure `49755003` |
| Laterality `272741003` (ungrouped only) | Body structure `123037004` | Side `182353008` |

The coding specialises its focus for `<` and `<<`. It matches `*` but has no identity as a stored concept, direct neighbour, ancestor or refset member. Boolean operations evaluate both operands. Refinements use the shared relationship counter on the explicit attributes, with group zero for an ungrouped attribute. A focus with existing modelled attributes requires classification for a refined constraint and is refused. A narrower side may specialise an existing side for hierarchy membership. Other overlaps, repeated attributes and unsupported operations are refused. No database node is created.

This structural profile does not normalise expressions, infer equivalents, check the full MRCM or establish whether a structure is lateralizable. The result cannot certify a new expression for clinical authoring.

---

## 7. Integration: `sct codelist add --ecl`

```
sct codelist add my.codelist --ecl "<<73211009" [--db <db>] [--comment "..."]
```

`--ecl <expr>` is mutually exclusive with positional SCTIDs. It parses and evaluates the expression against the database, then adds each resulting active concept exactly as the SCTID path does (dedup against existing, preferred-term lookup, version bump). A summary reports how many the expression matched and how many were newly added.

The same engine backs `sct serve`'s `ValueSet/$expand` and is the planned compile target for SCT-QL.

---

## 8. Testing

- **Parser unit tests** - every operator, optional `|term|`, booleans, parens, refinement; and that deferred constructs produce a clear error.
- **Evaluator integration tests** - build a small synthetic SQLite DB (a hand-made hierarchy + a refset + a few typed relationships) and assert exact result sets for `<<`, `<`, `>>`, `^`, `AND`/`OR`/`MINUS`, and an attribute refinement.
- **Pipeline test** - an NDJSON fixture with `relationships` round-trips through `sct sqlite` into `concept_relationships`.
- CI gates unchanged: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, full test suite.

---

## 9. Sequencing

Slice 1 (this work): the data-pipeline change (schema v4 + `concept_relationships`), the `src/ecl/` engine (lex + parse + eval) for the §5 grammar, and the `codelist add --ecl` wiring, with tests.

Later: reverse attributes; whole-AST SQL compilation for scale; SCT-QL → ECL lowering.

---

## 10. References

- SNOMED International, [Expression Constraint Language - Specification and Guide](https://confluence.ihtsdotools.org/display/DOCECL).
- `spec/sct-ql-spec.md` - the friendly language that compiles to this ECL engine.
- `spec/commands/serve.md` - the FHIR surface that consumes this engine.
