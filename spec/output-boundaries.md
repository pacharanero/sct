# Data and Syntax Boundaries

Display text, identifiers and metadata are data, even when read from a locally built database. JSON and YAML can carry embedded newlines and delimiter characters. Successfully parsing a source artifact does not make its fields safe to interpolate into another language.

## Contract

- Preserve original values in canonical NDJSON, JSON/YAML responses, SQLite, Arrow and Parquet. Use their serializers or bound parameters, not handwritten quoting.
- Before emitting a string SCTID into an identifier stream, filename, graph identifier or implicit ECL operand, call `sctid::validate_syntax`. This requires nonempty ASCII digits, independently of optional checksum policy. Do not strip a numeric prefix from malformed input. Do not apply this SNOMED-only rule to external terminology codes.
- For human single-line fields and unquoted TSV values, use `format::single_line`. It replaces controls and non-space whitespace with spaces. Apply it to substituted values, not a user-supplied template: template separators remain intentional syntax.
- For Markdown data in headings, prose and table cells, use `text::markdown_text`. This is not an encoder for code spans, HTML attributes, JavaScript or shell strings.
- CSV quoting must cover every field, including codes and headers, and both CR and LF. A quoted CSV cell still needs a separate contract for a delimiter-separated list inside it. Reject unrepresentable internal delimiters instead of turning one code into several.
- Dynamic GUI IDs must be carried as escaped attribute data and read by event listeners. Never embed data in JavaScript source, including inline event handlers. HTML escaping alone does not protect a JavaScript string inside an attribute.
- Shell instructions containing user paths require shell-specific literal quoting. Rust subprocess invocation uses explicit argv, not an interpolated shell command.

## Text input

Excel and other tools can prefix UTF-8 files with a byte order mark (U+FEFF). `str::trim` keeps it, so the first code can silently lose its mapping. Use `text::strip_bom` before trimming or tokenising user-supplied files and stdin:

- For lists of codes or queries, including `ecl compress` and `--comments-tsv`, check the start of each line. Joining files can put a mark on a later line. Preserve line breaks when parsing multiline annotations.
- For a single expression, codelist, CSV import, FHIR ValueSet or benchmark document, check the start of the document. Keep marks within codes, terms and comments for the normal parser to handle. CSV header matching retains its existing tolerance for marked column names.
- Count original bytes for size limits, SCG error offsets and the semantic corpus hash. `text::split_bom` retains the prefix when needed, for example when `trud auth` edits a configuration file.

Keep canonical NDJSON strict. A leading mark is invalid JSON. [CLI tests](../tests/cli/byte-order-marks.rs) compare marked and plain inputs and check that `sct info` rejects a marked NDJSON artefact.

## Codelist Persistence

All writers, including CLI mutations, imports, composition, MCP tools and SDK callers, go through `render_codelist` before atomic persistence. Each body line must contain no control characters, carry a structurally numeric SCTID where applicable, and parse back into the same `ConceptLine` value. Unrepresentable terms, comments or identifiers are rejected; they are never silently rewritten into a different member set.

This also rejects a term containing the body language's inline-comment separator when it would be parsed as a comment, and rejects a `Comment` value that would actually be read as an active or excluded member. Errors occur before creating or replacing the destination file. Existing unsafe data is not silently repaired.

The writer parses the serialised YAML and compares the complete typed `FrontMatter` before replacing the destination. The final line break before `---` belongs to the YAML so multiline values retain their trailing newlines. The shared YAML settings keep `<<` literal, preserve the full `u64` range and reject duplicate keys.

`noyalib` stores mapping keys as strings. Both `1:` and `"1":` can become the same key, so codelist readers and writers reject ambiguous keys throughout [sign-off records](../docs/commands/codelist.md#sign-offs). They reject non-core tags throughout the front-matter during parsing, before a tagged key can lose its tag or a tagged scalar can change type. Quoting and indentation may change on save.

## YAML command output

Use `OutputFormat::render` or `OutputFormat::print` for `--format yaml`. Both use `yaml::to_portable_string`, which `diff` also calls directly. The serializer quotes all string keys and values so YAML 1.1 readers such as PyYAML keep `No`, `2026-01-01` and `<<` as text. It escapes tabs and line breaks inside strings. The command adds the final newline outside the document's last value.

The `.codelist` writer keeps its existing front-matter style. A YAML 1.1 reader may still interpret an unquoted front-matter date as a date.

## Command Audit

| Surface | Boundary protection |
|---|---|
| `codelist` and its aliases; MCP codelist mutations; SDK codelist writes | Shared render/parse validation and atomic writes; field-aware CSV and Markdown exports |
| `lexical`, `semantic`, `lookup`, `refset`, `proximal-primitives` | Single-line display fields; string identifier streams validated before result output; shared JSON and YAML serializers |
| `lookup --owl` | Render checked constructors, concept SCTIDs and quoted literals. Omit labels that break pipe delimiters or line boundaries. Use `single_line` for unparsed text and member IDs. Preserve the raw expression and term map in JSON and YAML. |
| `fst`, `sayt` | Numeric FST identifiers; single-line selection/label text; SAYT stdio uses JSON serialization |
| `map` / `transcode` / `crosswalk` | CSV quoting and single-line TSV/text values; equivalents cells reject their internal delimiter in a code; JSON arrays preserve literal codes |
| `ecl` | Numeric expression output; compression consumes whole annotations as annotations, never as additional IDs |
| `scg` | Render only parsed expressions; check concept partitions and check digits, isolate terms between pipes, escape quotes and backslashes in concrete strings, keep numbers as text |
| `serve` | JSON serialization; `isa/` and `refset/` implicit URL slots validate a single identifier, while explicit `ecl/` remains an expression |
| `diagram` | Validate root and referenced graph identifiers before rendering; DOT/Mermaid-specific label encoding and single-line tree labels |
| `markdown` | Validate identifiers before deriving filenames; Markdown plain-text encoding for display fields; refuse nonempty destinations before reading input to prevent mixed-release exports |
| `gui` | JSON API, escaped HTML text/attributes, DOM event listeners, D3 text methods. Build OWL branches from the parsed tree with text nodes and assign link IDs through `dataset`. |
| `tui` | Render checked OWL nodes, omit unsafe pipe-delimited labels and use `single_line` for member IDs, unparsed expressions and concept display fields. |
| `bench` | Serialized structured reports; context-specific human, Markdown and HTML output |
| `info`, provenance | Single-line human metadata, lossless structured metadata |
| `cite` | One validated citation model; single-line text fields, context-specific BibTeX escaping, JSON serialization, and unconditional source-path redaction |
| `dmwb` | Single-line table/dump fields; bound SQL for data storage |
| `ndjson`, `sqlite`, `parquet`, `embed`, `read2`, `tct` | Structured artifact writers and bound SQL; no new handwritten record syntax |
| `mcp` non-codelist tools | JSON tool results and serialized transport framing |
| `trud` | TOML value serialization followed by reparsing/value verification for credential writes; normal archive path checks |
| `completions` | Scripts generated by clap; shell-specific quoting for installation hints |
| `diff`, `history`, `size`, `paths` | Structured serializers where provided; human diagnostics are not codelist or identifier-stream serializers |

This is a data-to-syntax audit, not a claim that all inputs are trustworthy or that every display format is a lossless interchange format. Arbitrary user templates are intentional formatting programs. Spreadsheet formula interpretation, third-party Markdown extensions, deployment environment configuration, and malicious existing filesystem symlinks are separate boundaries, not solved by CSV quoting or single-line display encoding.

## Regression Evidence

`published_examples_keep_named_sides_and_role_groups` in `src/owl.rs` checks that labels containing pipes or newlines cannot introduce extra operands. `lookup_owl_distinguishes_empty_unavailable_and_unparsed` in `tests/cli.rs` checks single-line display and lossless JSON and YAML for an unsupported expression containing a newline and an escape character.

`tests/codelist-boundaries.rs`, `tests/line-output-boundaries.rs`, `tests/ecl-input-boundaries.rs`, `tests/output-boundaries.rs` and `tests/cite.rs` exercise synthetic RF2 -> canonical NDJSON -> real SQLite workflows, then introduce adversarial values at the relevant boundary. Assertions cover exact membership, record counts, refusal before file replacement, preservation of original structured values, citation fingerprint agreement, source-path redaction, and logical database immutability after a move. Core codelist, citation, MCP, format, provenance and benchmark unit tests cover their shared helpers and syntax-specific encoders.

`tests/gui-boundaries.js` is a browser regression harness using the complete current GUI and mocked local APIs. It clicks parent, attribute, children-list, loaded-child and OWL controls, checking literal navigation and lack of injected execution. Its header documents execution through Playwright MCP; it is not currently part of the Cargo/CI gate. Rust tests additionally reject reintroduction of data-bearing inline handlers. `terminal_distinguishes_missing_and_unparsed_owl` checks the rendered terminal uses single-line member IDs and diagnostics and strips control characters from unparsed expressions.

New command implementations must identify their output contexts and add an adversarial-value test for any new encoder or syntax boundary. A safe parser for one format is not a sanitizer for another.
