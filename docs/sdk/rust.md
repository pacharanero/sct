# Rust SDK

Use Rust 1.89 or later. To add the latest published `sct-rs` without the CLI's default server and TUI features:

```sh
cargo add sct-rs --no-default-features
```

Use the [installed CLI](../index.md#install) to create a database from terminology content you are entitled to use. Replace `release.zip` with the path to your RF2 ZIP:

```sh
sct ndjson --rf2 release.zip --refsets all --output snomed.ndjson
sct sqlite --ndjson snomed.ndjson --output snomed.db
```

Open and query it synchronously:

```rust
use sct_rs::sdk::{SearchOptions, Snomed, Terminology};

# fn example() -> Result<(), Box<dyn std::error::Error>> {
let snomed = Snomed::open("snomed.db")?;

if let Some(provenance) = snomed.provenance() {
    println!("{} {}", provenance.edition_label, provenance.release_date);
}

if let Some(concept) = snomed.concept("22298006")? {
    assert_eq!(concept.preferred_term, "Myocardial infarction");
}

let hits = snomed.search("heart attack", 20)?;
let clinical_hits = snomed.search_with(
    SearchOptions::new("diabetes", 20).hierarchy("Clinical finding"),
)?;

let children = snomed.children("73211009", 20)?;
let ancestors = snomed.ancestors("46635009")?;
let descendants = snomed.descendants("73211009", 100)?;
let relationship = snomed.subsumes("73211009", "46635009")?;
let expanded_ids = snomed.expand("<<73211009")?;

if !snomed.has_transitive_closure() {
    eprintln!("Build the TCT for faster transitive hierarchy queries");
}

let refsets = snomed.refsets()?;
let mappings = snomed.map(
    Terminology::Snomed,
    "22298006",
    Terminology::Icd10,
)?;
let history = snomed.history("9468002")?;
# Ok(())
# }
```

Search accepts the same optional FTS5 operators as `sct lexical`. For untrusted or natural-language input that must always be treated as one literal phrase, use `SearchOptions::new(query, limit).literal()`.

`map` and `map_forwarding_history` return one `Mapping` per distinct SNOMED-pivot/target pair, ordered lexically by pivot then target, with `target`, `snomed` and `display` fields. They are code projections, not correlation-claim records: competing correlations do not create duplicate rows, while different pivots leading to the same target remain distinct. FHIR `$translate` exposes the correlation-derived equivalence claims separately. Ordering is deterministic, not an indication of clinical preference.

Hierarchy methods use the precomputed TCT when its completion marker, schema, indexes, and source/closure invalidation triggers are valid and otherwise return the same results through recursive CTEs. The SDK never prints policy messages; applications can inspect the live `has_transitive_closure()` value and decide how to surface performance guidance. Use `transitive_closure_usable()` when a database-probe error must be distinguished from an unusable TCT.

The repository also contains a runnable example:

```sh
cargo run --example sdk-basics --no-default-features -- /path/to/snomed.db [/path/to/snomed.fst]
```

`tests/downstream-sdk/` is an isolated consumer crate used to prove that the documented lookup, search, ECL, SCG, OWL, hierarchy, subsumption and mapping API compiles without default features.

## Stated OWL axioms

For a release with an OWLExpression Snapshot, build with `--refsets all` as above. `concept_with_owl` reads the concept and its [stated axioms](../commands/lookup.md#stated-owl-axioms) in one SQLite transaction. `Ok(None)` means the concept is absent. `SctError::OwlUnavailable` means the database lacks verified OWL data. An empty `definition.axioms` means the loaded Snapshot has no active axioms for this concept.

```rust
use sct_rs::sdk::{ParsedAxiom, Snomed};

# fn example() -> Result<(), Box<dyn std::error::Error>> {
let snomed = Snomed::open("snomed.db")?;
if let Some((concept, definition)) = snomed.concept_with_owl("22298006")? {
    println!("{}", concept.preferred_term);
    for entry in definition.axioms {
        match entry.parsed {
            ParsedAxiom::Parsed { axiom } => println!("{}", axiom.pretty_with_terms(&definition.terms)),
            ParsedAxiom::Unparsed { parse_error } => eprintln!("{}: {parse_error}", entry.member.id),
        }
    }
}
# Ok(())
# }
```

`entry.member.owl_expression` holds the original text in both cases. To parse one expression offline, use `sct_rs::owl::parse("SubClassOf(:404684003 :138875005)")`. `Axiom::pretty()` outputs functional syntax. The annotated display adds labels outside OWL syntax.

## Compositional Grammar

`sct_rs::scg` parses one expression without opening a database. It checks the structure and concept identifiers. Annotations remain unverified. The [CLI](../commands/scg.md) uses the same parser and formatters.

```rust
use sct_rs::scg;

fn main() -> Result<(), scg::ParseError> {
    let code = scg::parse("404684003:363698007=74281007")?;
    assert_eq!(code.body().focus[0].id, "404684003");
    assert_eq!(code.body().ungrouped[0].name.id, "363698007");
    assert_eq!(scg::parse(&code.pretty())?, code);
    assert_eq!(code.compact(), "404684003:363698007=74281007");
    Ok(())
}
```

## FST autocomplete

Attach an FST built from the same canonical NDJSON release. New artefacts carry a deterministic concept-record fingerprint, so the SDK rejects indexes built with a different locale, inactive-content choice, refset mode, extension composition, or concept content even when the release identifier is the same. Older artefacts without fingerprints retain release-identifier validation for compatibility.

```rust
# use sct_rs::sdk::Snomed;
# fn example() -> Result<(), Box<dyn std::error::Error>> {
let snomed = Snomed::open("snomed.db")?.with_fst("snomed.fst")?;
let exact = snomed.fst_exact("heart attack")?;
let prefix = snomed.fst_prefix("myoc", 20)?;
let fuzzy = snomed.fst_fuzzy("myocardial infarcton", 1, 20)?;
let words = snomed.fst_words(&["heart", "attack"], 20)?;
let typeahead = snomed.autocomplete("myoc", 20, true)?;
# Ok(())
# }
```

## Codelists

Codelist values are independent of a database where terminology validation is not required.

```rust
# use sct_rs::sdk::{parse_codelist, render_codelist};
# fn example(text: &str) -> Result<(), Box<dyn std::error::Error>> {
let codelist = parse_codelist(text)?;
let rendered = render_codelist(&codelist)?;
# Ok(())
# }
```

### Migrating sign-offs from 0.31

The first minor release after 0.31 changes `FrontMatter.signoffs` to `Option<Vec<sct_rs::sdk::SignoffValue>>`. If you name `serde_yaml_ng::Value` in your code, import `SignoffValue` from the SDK instead. It re-exports `noyalib::Value`. You can remove the old YAML dependency if you used it only for sign-offs.

```rust
use sct_rs::sdk::{FrontMatter, SignoffValue};

fn add_signoff(metadata: &mut FrontMatter, reviewer: String) {
    metadata.signoffs.get_or_insert_with(Vec::new)
        .push(SignoffValue::String(reviewer));
}
```

Mappings now have string keys. Use `.get("reviewer")` for optional fields because indexing a missing key can panic. The SDK checks [sign-off field names and YAML tags](../commands/codelist.md#sign-offs) when reading, rendering and writing a codelist. A failed check leaves the destination untouched.

### Migrating SQLite callers from 0.31

The first minor release after 0.31 uses `rusqlite` 0.44. If your application depends on `rusqlite` 0.43, upgrade it alongside `sct-rs`. Cargo can link only one `libsqlite3-sys` version. This matters if you pass a `Connection` to `sct_rs::ecl::expand` or handle the `rusqlite::Error` in `SctError::Open`. Check the [0.44 release notes](https://github.com/rusqlite/rusqlite/releases/tag/v0.44.0) if you implement `ToSql` yourself.

If you use `Snomed` alone, you can keep using your existing database without adding a direct `rusqlite` dependency.

## Errors and missing concepts

SDK functions return `SctError`. A missing concept is `Ok(None)`; database access, unsupported terminology/schema versions, malformed stored JSON, mismatched FST provenance, and codelist failures are typed errors. SDK methods never print messages or hints, leaving presentation and logging policy to the application.

`Snomed::open` resolves the database path and checks its [SQLite journals](../commands/sqlite.md) before opening a connection. A missing database still returns `SctError::Open`. Other path inspection errors, including unsafe journals, return `SctError::DatabasePath`. Keep journal names reserved for SQLite even when your application only reads the database.

`schema_compatibility()` reports current, older, or unknown database schemas. Opening fails for a newer schema because the crate cannot safely infer forward compatibility.

## Concurrency

`Snomed` owns one synchronous SQLite connection opened with the same read-only profile as the CLI. Use one instance per worker or pool independent instances in concurrent servers; do not share one query session concurrently. The existing `sct serve` connection pool remains the model for server workloads.

## Pre-1.0 compatibility

The SDK is pre-1.0. Public breaking changes require an intentional minor-version bump and a changelog entry. Result structs and errors are non-exhaustive so fields and variants can grow without forcing downstream exhaustive matches. Deprecations will be preferred where a practical migration path exists, but the project does not promise 1.0-level stability before the facade and language bindings have been exercised by real consumers.
