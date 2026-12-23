# Stated OWL axioms

[`sct lookup --owl`](../docs/commands/lookup.md#stated-owl-axioms) shows the active axioms that reference one concept in the [RF2 OWL expression reference set](https://docs.snomed.org/snomed-ct-specifications/snomed-ct-owl-reference-set-specification/specification/4-owl-expression-reference-set-specification). The inferred parents and attributes still come from the Relationship Snapshot. Neither lookup nor import classifies the ontology, evaluates [ECL](ecl.md) against the stated form or checks MRCM constraints.

## From RF2 to SQLite

`sct ndjson --refsets all` reads `sct2_sRefset_OWLExpression*Snapshot*.txt`, including names such as `OWLExpressionMONOSnapshot`. The last row for each member ID wins in `--rf2` argument order, with sorted paths within a source. Keep inactive winners, ontology declarations and rows whose referenced concept the build omits. Order the winners by member ID and write them before loading the concept dataset so the join does not retain the expression text.

`<stem>.owl.ndjson` has one `OwlExpressionMember` per line and no header. Schema 1 records `id`, `effective_time`, `module_id`, `refset_id`, `referenced_component_id` and `owl_expression` as strings and `active` as a boolean. The main header declares `owl_expressions` with the schema version, record count and content fingerprint. A header-only RF2 file produces a declared empty stream. No Snapshot or a different refset mode produces no declaration. The concept schema stays at version 6.

The builder stages the companion with the other outputs and publishes the main file last. Rebuilding without OWL removes the previous declared companion. An existing undeclared file at this new path stops the build. `sct sqlite` checks the descriptor against the records inside the rebuild transaction. A missing, undeclared, unsupported or mismatched companion fails the rebuild. The database stores the complete members and a separate `owl_fingerprint` marker because older builders can copy a descriptor without importing its rows.

## Reading a definition

`Snomed::concept_with_owl` reads the concept, release metadata, members and preferred terms in one read-only SQLite transaction. A change to the provenance since open requires reopening the database. An unknown concept returns `Ok(None)`. A known concept needs both a supported declaration and the matching import marker, otherwise the SDK returns `SctError::OwlUnavailable`. The marker records import-time verification. It cannot detect subsequent edits to individual database rows.

Select only active axiom members (`733073007`) whose `referencedComponentId` matches the requested SCTID. A mention somewhere in an expression does not qualify. Exclude ontology declarations (`762103008`). An empty result means that the loaded Snapshot contains no matching active member. It says nothing about the completeness of the release or the availability of inferred relationships.

## Interactive concept views

[`sct tui`](../docs/commands/tui.md#stated-owl-axioms) and [`sct gui`](../docs/commands/gui.md#stated-owl-axioms) read the concept, inferred relationships, provenance, OWL members and terms in one read-only transaction per selection. `commands::explorer` keeps the existing concept columns for older databases and shares the SDK's `OwlDefinition::read` check. The views keep the selection's definition in memory when opening or closing it. Selecting another concept or going back reads a fresh snapshot.

| `owl.status` in the GUI API | Meaning in both explorers |
|---|---|
| `available` | The import marker matches. Show the number of active axioms and any unparsed count, or state explicitly that there are no active axioms. |
| `unavailable` | No supported declaration or matching import marker. Give the rebuild instructions. |
| `read_error` | Reading provenance or OWL data failed. Keep the concept and its inferred relationships visible without claiming an empty result. |

The terminal's `o` key and the browser's **Stated OWL axioms** disclosure expand the parsed tree in operand order. Each unparsed member retains its diagnostic and source. Browser links come from named nodes with usable preferred terms. The raw expression creates no links. Ignore late replies after a new selection. The graph and ECL still use inferred relationships.

## Supported syntax

`sct_rs::owl::parse` consumes one axiom in OWL functional syntax without a database. It accepts up to 65,536 UTF-8 bytes including whitespace and 16 nested calls including the root. Concept references use `:SCTID`, with the same partition and check-digit rules as [SCG](scg.md). Operand order and nested intersections are significant for display. Keep repeated restrictions and each `:609096000` role group intact.

| Constructor | Operands |
| --- | --- |
| `SubClassOf`, `EquivalentClasses` | Two class expressions for subclass, two or more for equivalence |
| `ObjectIntersectionOf` | Two or more class expressions |
| `ObjectSomeValuesFrom` | A named property and a class expression |
| `DataHasValue` | A named property and a quoted literal, optionally typed as `xsd:integer`, `xsd:decimal`, `xsd:string` or `xsd:boolean` |
| `SubObjectPropertyOf` | A named property or `ObjectPropertyChain` of at least two named properties, followed by a named property |
| `SubDataPropertyOf`, `SubAnnotationPropertyOf` | Two named properties |
| `TransitiveObjectProperty`, `ReflexiveObjectProperty` | One named property |

Literal spelling, escapes and datatype suffixes survive formatting. The parser checks quote and backslash escapes and excludes controls and line separators. It does not validate datatype values or the modelling role of an identifier. `Axiom::pretty()` round-trips through the parser within its input limit. `pretty_with_terms()` adds display-only labels.

`OwlExpressionMember::parse_axiom` also checks the referenced component. For a general concept inclusion with a complex left side, or a property chain, require the named right side. For equivalence require a named top-level operand. Otherwise require the first operand. Preserve the raw expression and a diagnostic for each unsupported, malformed or mismatched member. Other members still render. `sct info` applies the same checks when counting unparsed active axioms.

## Evidence

`src/owl.rs` tests examples from table 4-3 of the specification, literals, property axioms, invalid operands and bounds. `tests/end_to_end.rs` covers layering, rollback, stale evidence, known concepts and an unchanged grouped ECL result after retiring the stated axiom. `tests/history_evidence.rs` distinguishes absent and empty Snapshots. `tests/cli.rs` checks read-only lookup, annotation, JSON/YAML agreement and unparsed data. The committed RF2 fixture is synthetic. Keep licensed release checks and derived files local.

The `explorer` tests compare the interactive results with the SDK, recheck the import marker after a database change and distinguish an unreadable schema from a subset with no metadata table. The `tui` tests exercise keys, history and rendered terminal cells. The `gui` tests check the API and inferred edges with `cargo test --features gui --lib`. [`tests/gui-boundaries.js`](../tests/gui-boundaries.js) exercises the browser with synthetic API replies, including a complex left operand, repeated spaces in a string literal and an out-of-order response.
