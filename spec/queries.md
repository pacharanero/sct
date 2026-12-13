# Open decisions for Marcus

Reply by question number. The suggestions below are proposals. Once settled, record the decision in the relevant spec, update the [roadmap](roadmap.md) and remove the question without renumbering the others.

## Data integrity

### Q2

**How should lookup distinguish missing evidence from a known empty result?** (`R94`) Add separate availability flags for inactivation reasons and historical associations while preserving the current fields, or make a breaking change to wrap each value and its availability? I favour additive fields, with equivalent FHIR properties.

### Q3

**Should ordinary reads of a freshly built database leave no sidecar files?** (`R106a`) If yes, I suggest testing a builder that finishes in DELETE journal mode. The alternative is an explicit immutable mode for frozen copies only. A reader must still see live WAL changes. See [read-only guarantees](named-guarantees.md#1-read-only-database-queries).

## Codelists and FHIR

### Q4

**What must codelist v2 support first?** (`R13`) Is a mixed SNOMED/LOINC list with native system, code and optional version per entry, v1 read compatibility and FHIR export sufficient? Or must cross-system mapping and deduplication be part of the first version?

### Q5

**Which R5 operation or parameter has a real consumer next?** (`R16`) If none, should we defer further R5 work until a client needs it?

### Q6

**Where can we run the private `sct-ecl` suite?** (`R17f`) Can you provide a licensed local copy of `http://snomed.info/xsct/31000003106/version/20250909` and confirm the private runner location? The UK Monolith and public synthetic fixture are different datasets. [Scope and costs](fhir-conformance.md#product-scope-decision).

### Q18

**Should missing codes in supplied fragments ever return `result=true`?** (`R17f`) The three `fragment` unknown-code cases in HL7 ecosystem 1.9.3 expect a positive result with a warning. A client that reads only `result` could treat an unverified code as confirmed. I favour retaining the indeterminate `OperationOutcome` unless the maintainer and clinical safety review agree on an explicit compatibility policy.

## Refsets and ECL

### Q7

**Where should Snapshot TextDefinitions live?** (`R84`) Embed them in versioned concept records or keep a fingerprinted companion keyed by description identity? I suggest a companion to preserve complete records independently of concept filters. [Canonical design](refset-discovery.md#r84-canonical-textdefinition).

### Q8

**What should lookup return when several definitions match?** (`R85`) I suggest storing all records in a separate SQLite table, exposing the full typed list and indicating the preferred active definition for display. Should older databases keep working with an explicit unavailable state and rebuild hint? [Retrieval contract](refset-discovery.md#r85-sqlite-and-shared-retrieval).

### Q9

**Should purpose search and member previews be opt-in?** (`R86`) I suggest searching active definitions in the requested language only when asked, with previews limited to five members. Should either be the default? [Discovery contract](refset-discovery.md#r86-purpose-aware-discovery).

### Q10

**What is the first dataset-coverage use case?** (`R87`) Would a bounded SDK call over distinct codes and field counts suffice, with callers deduplicating encounters locally, or do you need encounter-level unions in the helper? [Data boundaries](refset-discovery.md#r87-local-dataset-coverage).

### Q11

**How should users request an ECL explanation?** (`R100`) Add `sct ecl expand --explain` with text and structured output, or a separate `sct ecl explain` command to keep expansion output stable? [Proposed evidence](ods-inspired-assurance.md#r100---explain-ecl-evaluation-with-checkable-semantics).

## Licensed data and distribution

With the [decision to donate `sct` to OHTF](foundation-transition.md#scope-and-current-state) confirmed, Q12, Q15 and Q16 concern which accounts and publisher identities to use before and after the handover.

### Q12

**Who should own the LOINC account and automation?** (`R64`, `R65`) Is a maintainer account available for local verification, and should weekly CI checks wait for a Foundation-managed account? Record ownership here, never credentials. [Refresh plan](loinc.md#keeping-the-shipped-artefact-fresh-maintainer-side-automation).

### Q13

**How should we expose UK local reference codes?** (`R32`) `src/rf2.rs` deliberately excludes the Genomic Test Directory and COVID-19 communication maps from external terminologies. Should we preserve them as refset payloads first, or does a consumer need named mapping targets?

### Q14

**What should the first private Parq trial prove?** (`R104`) I suggest one deterministic table, a local registry and `oras` for the digest check. Is that enough before designing multiple tables or a Rust client? Which licensed organisation, if any, can host a subsequent private trial?

### Q15

**Should we fund an Apple Developer ID now or wait for Foundation ownership?** (`R34`) Which entity should appear as the publisher?

### Q16

**Which Windows publisher identity should we use?** (`R35`, `R37`) Baw Medical Ltd if eligible, Marcus Baw individually, or defer for the Foundation? Check [validation requirements](windows-code-signing.md#recommendation-for-sct) before applying.

### Q17

**Should RF2 codelist work start with import only?** [Issue #60](https://github.com/pacharanero/sct/issues/60) covers publication identifiers and lifecycle. If export is needed now, who supplies the module and refset IDs, and should member UUIDs persist across exports? I suggest deferring export until a publisher can specify the workflow.
