# Named user-visible guarantees (`R99-inventory`)

This is the read-only inventory stage of `R99` (see [`ods-inspired-assurance.md`](ods-inspired-assurance.md#r99---named-guarantees-and-hostile-environment-tests)). It links five guarantees to their enforcement points and existing tests, records the exact scope those tests prove, and lists the remaining gaps. It does not treat implementation inspection as test evidence or describe unimplemented behaviour as a tested guarantee.

Judgement labels: **enforced** means tests fail on drift for every surface in the stated scope; **partial** means only named surfaces are enforced; **gap** means no enforcing test exists.

## 1. Read-only database queries

Promise ([`AGENTS.md`](../AGENTS.md), Core Invariants): query commands open SQLite read-only. The approved direct read-write commands are `sqlite`, `tct`, `size` after its TCT-build prompt or explicit `--build-tct`, and `read2 import`. `bench --pipeline` and `trud download --pipeline` orchestrate approved builders to create new derived databases.

The shared enforcement point is `sdk::open_db_readonly`, reached by `commands::open_db_readonly`; it uses `SQLITE_OPEN_READ_ONLY` and `PRAGMA query_only`. Both interactive explorers use this helper through `commands::explorer::open_db`. The read-write commands use separate, visible openers.

Existing tests:

- `commands::tests::readonly_open_does_not_create_missing_file` and `commands::tests::readonly_open_rejects_writes` prove the shared command helper neither creates a missing file nor permits a write.
- `sdk::tests::readonly_open_does_not_create_missing_file` proves the SDK helper does not create a missing path.
- `explorer_matches_sdk_stated_and_inferred_views` checks the interactive connection's read-only flag and `PRAGMA query_only` before reading the synthetic fixture.
- `open_is_read_only_and_missing_paths_are_not_created` proves that opening a missing path through the public SDK fails without creating it; it does not independently test write rejection.

The exhaustive matches in [`src/main.rs`](../src/main.rs) and the command modules bind each handler to its [maximum SQLite access](../src/commands/dispatch.rs) before it runs. Dispatch declares what the selected mode may do. The connection openers enforce read-only access. A declaration alone cannot detect a handler that bypasses its opener.

| Class | Commands and subcommands |
|---|---|
| `ReadOnly` | `ecl`, `diagram`, `cite`, `mcp`, `info` on `.db`, `codelist add`, `validate`, `stats`, `search` and `export` with ECL or maps, `refset`, `map`, performance `bench` without `--pipeline`, `bench semantic` with `--db` and `--index`, `lookup`, `history`, `proximal-primitives`, `lexical`, `search lexical`, `search hybrid`, JSON/YAML `size` without `--build-tct`, `tui`, `gui`, `serve` |
| `PromptToWrite` | Text `size` without `--build-tct` can offer a TCT build or repair when stdin and stderr are terminals. It stays read-only unless the user agrees. |
| `Write` | `sqlite`, `tct`, `size --build-tct`, `read2 import` |
| `Pipeline` | `bench --pipeline` reads the benchmark database and builds a separate temporary database. `trud download` builds a derived database with `--pipeline`, `--pipeline-full` or `--multi-terminology`. |
| `NoDatabase` | `scg`, `ndjson`, `parquet`, `markdown`, `fst`, `sayt`, `embed`, `diff`, other `info` and `codelist` modes, `trud` without a pipeline, `paths`, `semantic`, `search semantic`, `search fuzzy`, `bench semantic` without retrieval comparison, `completions`, `dmwb` |

Some commands in the reader class legitimately write other artefacts: codelist mutations write codelist files under their configured boundary, and MCP can expose those codelist mutations. That does not permit them to mutate the terminology database.

Judgement: **partial**.

- **Dispatch (`R99`).** `every_leaf_declares_its_database_access` walks the compiled Clap tree, parses a minimal invocation of each leaf and checks the selected policy without executing the handler. It expects a reader for `--db` and no database otherwise, with explicit exceptions for writers, prompts and optional comparisons or exports. `database_access_tracks_the_selected_mode` checks mode switches and the standalone `bench` and `completions` commands. Run `cargo test --features full --bin sct` to include all optional commands.
- **CLI read-command immutability (`R113`).** `tests/cli.rs::read_commands_leave_a_delete_mode_database_unchanged` builds the synthetic RF2 fixture with `sct ndjson` and `sct sqlite`, switches that copy to DELETE journal mode and closes the setup connection before taking a baseline of every file in the directory. It then runs three real processes with an explicit `--db` and an isolated `SCT_DATA_HOME`: `sct lookup 22298006 --format json` (Myocardial infarction, finding site 74281007), `sct search lexical myocardial` (exactly 22298006) and `sct ecl expand "<< 73211009"` (exactly 44054006, 46635009, 73211009). After each process exits, the database bytes must be identical and no file may have been added or removed. This is a final-state check: it does not prove that no transient write occurred while a process ran, and it says nothing about the default WAL-mode build, whose sidecar policy remains open under `R106a`.
- **One-shot CLI readers (`R99`).** `tests/cli.rs::one_shot_readers_leave_a_delete_mode_database_unchanged` applies the same final-state comparison to a `--refsets all --include-inactive` build. It checks fixture results for `lexical`, `history`, every `refset` subcommand, `map`, `ecl compress`, `diagram`, `proximal-primitives`, `cite`, `info`, `size`, `bench` (SDK and CLI profiles) and `codelist add`, `validate`, `stats` and `export`. The export cases require the ICD-10 map for 46635009 and the ECL expression `<<73211009`. Plain CSV export reads only the codelist. `size` runs in text mode with non-terminal stdin and must leave the transitive closure unbuilt. As a control, `sct tct` runs last and must change the database bytes.
- **Hybrid retrieval (`R99`).** `tests/embed_semantic.rs::embed_then_semantic_surfaces_myocardial_infarction` uses a local mock Ollama endpoint and matching synthetic SQLite, FST and Arrow files. It checks the directory after each `bench semantic` comparison and `search hybrid` invocation, including the unavailable-endpoint case. Both `R99` tests share the `R113` limits on transient writes and WAL-mode builds. They exercise representative invocations of each command, with no claim about every combination of flags and formats.
- **Terminal sessions (`R99`).** [Interactive CLI tests](../tests/cli/interactive.rs) run real children on private pseudo-terminals on Linux and macOS. Cancelling `codelist search` preserves the codelist; selecting the first result records 22298006 (Myocardial infarction). With `tui` enabled, a search opens that concept, its stated OWL and its size estimate. Each session must leave the DELETE-mode fixture directory unchanged. Declining `size`'s TCT prompt or sending EOF has the same requirement. Answering yes must change the database and make the TCT usable.
- **GUI API (`R99`).** `gui_api_leaves_the_database_unchanged` runs `sct gui --no-open` with the `gui` feature. It checks search, concept detail including stated OWL, hierarchy, children, parents, graph and size responses. It compares the DELETE-mode fixture directory after each response and after shutdown. It does not run a browser or exercise the GUI's network dependencies.
- **HTTP method refusal (`R106`).** `tests/serve.rs::http_resource_routes_refuse_mutation_without_altering_terminology` sends `PUT`, `PATCH`, `DELETE` and resource-level `POST` to the CodeSystem, ValueSet and ConceptMap collections, filtered searches and instances. Each must return `405` with `Allow: GET, HEAD`. The same methods inside `batch` and `transaction` Bundles, with and without resource payloads, must produce a `400` `OperationOutcome` per entry. GET and POST `$lookup` of 22298006 must still work. After shutdown the database and codelists must be byte-identical. `http_non_wal_resource_mutation_refusal_creates_no_sidecars` repeats the matrix in DELETE journal mode and permits no new sibling files.
- **FHIR reads (`R99`).** [`fhir_routes_leave_the_database_and_codelists_unchanged`](../tests/serve/read-only.rs) runs `sct serve --fhir-base /fhir` with a matching FST, DELETE-mode database and local codelists. It checks both metadata modes, `$versions`, collection searches and instance reads, autocomplete, instance `$expand` and both batch validation routes. It checks `$lookup`, both `$validate-code` operations, `$subsumes`, implicit `$expand` and `$translate` via GET, POST `Parameters` and entries in both Bundle types. The checks include the 73211009 diabetes subtree and the ICD-10 mapping of 22298006. The fixture directories must match after each successful request, each route's method refusals and shutdown. The test checks `Allow` for each route, including where POST is a supported read. It covers representative requests, without enumerating every parameter or transient resource combination.
- **HTTP refusal timing.** Direct writes with bodies use `Expect: 100-continue` so the server can refuse the method before upload without racing a body write on Windows. These tests check the method and `Allow` header even when the server never reads the payload. The Bundle tests send complete request bodies. Neither test retries a mutation.
- **Gap - read-only WAL sidecars (`R106a`).** The builder produces a WAL-mode database. Read-only SQLite opens can create persistent `-wal`/`-shm` siblings; this was observed for `sct serve` and a diagnostic `sct lookup` run, not exhaustively established for every reader. The WAL-mode HTTP test allows only these two new siblings and requires an empty final WAL. Together with the byte-identical database comparison this proves the checked final state, not the absence of transient writes. It does not meet the original no-new-sidecars criterion for default builds. The DELETE-mode test meets that criterion for its explicitly prepared fixture only. Changing the builder's final journal mode or adopting immutable readers requires a separate human decision about concurrent writers, live WAL visibility and read-only-directory behaviour; neither policy is changed here. Residual work remains in the roadmap rather than being treated as completed.
- **MCP tools (`R99`).** `tests/mcp-protocol.rs::every_tool_leaves_a_delete_mode_database_unchanged` starts `sct mcp` on a `--refsets all` build without a transitive closure. It calls each tool in the default catalogue once, checks the returned fields and compares the database directory after each call and after shutdown. Missing, duplicate and untested tools fail the test. Only `codelist_new`, `codelist_add` and `codelist_remove` may advertise `readOnlyHint: false`. Each must change the requested codelist. All other tools must leave the codelist directory unchanged. As a control, `sct tct` must change the database bytes. `tests/embed_semantic.rs` checks the optional `snomed_semantic_search` tool against a mock Ollama endpoint and compares the directory containing the database and embeddings. The `R113` limits on transient writes and WAL-mode builds apply. The comparisons cover successful calls in a single session.

## 2. Offline native queries

Promise ([`README.md`](../README.md), [`AGENTS.md`](../AGENTS.md), [`spec.md`](spec.md)): native SDK and SQLite/FST-backed query paths have no external network dependency. Non-semantic MCP terminology tools share those local paths. This does not mean the entire binary is forbidden from opening sockets.

Explicit network-capable surfaces:

- `sct trud` accesses the NHS TRUD API to list and download releases.
- `sct codelist import <https URL>` and codelist URL includes fetch user-supplied resources and may populate the URL cache.
- `sct embed`, `sct semantic`, `sct search semantic` and `sct bench semantic` call a configured Ollama HTTP endpoint, which defaults to loopback but may be remote. `sct search hybrid` also calls it unless `--dense-weight 0` disables dense retrieval.
- `sct serve` and `sct gui` listen locally; `sct serve` also owns the HTTP autocomplete adapter. Listeners are adapters over local data rather than outbound query dependencies.
- `sct mcp --embeddings` registers `snomed_semantic_search`, which calls the configured Ollama endpoint; MCP without that explicit option exposes only local terminology and codelist tools.
- The current experimental GUI automatically fetches CSS and JavaScript from public CDNs. This is a known exception to the intended offline GUI contract and is tracked by `R38`/`GUI-2`, not an enforced guarantee today.

Existing tests:

- `codelist_composition_rejects_url_includes_offline` proves SDK composition refuses URL includes rather than performing implicit I/O.
- `tests/trud_api.rs` exercises the deliberate TRUD client against a local mock and proves its success and failure contracts without Internet access.
- SDK tests query supplied SQLite/FST artefacts directly and contain no HTTP configuration surface.

Judgement: **partial**.

- **Gap - native-query no-egress test.** No integration test runs the SQLite/FST query matrix or non-semantic MCP tools in a network-denied sandbox or against a tripwire proxy and proves success without outbound attempts. Loopback listeners must be distinguished from outbound Internet access.
- **Gap - network-client inventory drift.** No test constrains HTTP client construction to the explicit surfaces above. A source-policy test may be useful, but it must account for listener `TcpStream` use and dependencies rather than blindly grep for socket words.
- **Explicit client failures (`R99`).** `tests/embed_semantic.rs` checks empty stdout, diagnostic stderr and exit code 1 for `embed`, `semantic`, `search semantic`, `search hybrid` and `bench semantic` when Ollama is unreachable. The `--ollama-url` help describes which text a remote host receives. **Gap:** URL codelist import lacks an equivalent failure test.
- **Embedding integrity.** `embed_refuses_damaged_batches_and_keeps_the_existing_file` checks that a malformed second batch stops further requests and leaves the fixture directory unchanged. `semantic_refuses_damaged_query_batches_before_output` and `semantic_refuses_unusable_stored_vectors_before_output` cover query and Arrow failures. See [Ollama batching](commands/embed.md#ollama-batching) for the numerical limits.
- **Gap - experimental GUI egress.** The CDN dependency must be removed and verified before GUI queries can join the offline guarantee.

## 3. Strict unsupported-input handling

Promise ([`roadmap.md`](roadmap.md), `R17`; [`output-boundaries.md`](output-boundaries.md)): unrecognised or unsupported input must be refused rather than silently broadened, ignored, or represented inaccurately.

Existing tests by real surface:

- ECL: `group_boundaries_preserved_across_interfaces`, `group_zero_is_not_a_role_group`, `counted_relationships_are_distinct_from_counted_groups`, `nested_groups_are_rejected_by_sdk_and_cli`, `nested_groups_are_a_client_error_over_fhir`, `unsupported_ecl_errors_clearly`, lexer refusal tests for unsupported filters, and `compression_rejects_malformed_input_on_stdin_and_in_arguments`.
- Evidence gates: `simple_build_refuses_explicit_history_requests`, `sct_history_command_refuses_a_build_without_association_evidence`, and `simple_build_refuses_classification_maps_but_keeps_legacy_maps`.
- Builds: `all_mode_refuses_to_silently_drop_companion_streams_on_stdout` and `unsupported_filters_and_profiles_are_refused_by_name`.
- FHIR: the parameter-disposition tests in `tests/fhir_conformance.rs`, `every_implicit_valueset_form_resolves_or_is_refused`, `expand_property_unknown_name_is_refused`, `http_expand_refuses_a_body_it_cannot_read_rather_than_expanding_everything`, and `commands::serve::tests::expand_refuses_inputs_it_would_otherwise_silently_ignore`.
- Config and CLI: `unrecognised_config_key_disables_the_whole_file_and_says_so`, `unknown_subcommand_is_arg_error`, `ids_conflicts_with_explicit_structured_formats`, and `bench_semantic_rejects_inapplicable_parent_options`.
- Data/output boundaries: `output_boundaries_markdown_rejects_unsafe_ids_and_preserves_files`, `imports_reject_hostile_terms_without_creating_or_overwriting_destination`, `text_records_keep_delimiters_out_of_values_but_json_preserves_them`, and `nonempty_output_is_rejected_before_opening_input` are representative enforcing tests. Their source files contain additional boundary-specific cases, but a file reference alone is not evidence for an unrelated guarantee.
- **Output paths (`R99`).** [CLI overwrite tests](../tests/cli/output-overwrite.rs) check refusal and unchanged file bytes. They cover RF2 ZIPs and recognised Snapshot files, NDJSON and its companions, the five derived builders, structured `diff`, codelist edits, exports and nested includes, `diagram`, `bench`, completion installation and `read2 import`. They also check active configuration, redirected inputs and a refresh whose cache file appears later as a local include.
    - Existing regular files are compared by identity. The CLI suite covers hard links and redirected file input on Unix and Windows. Unix tests also cover directory links to RF2, companions at both names of a linked NDJSON stream and native path bytes for NDJSON and SQLite.
    - `sqlite_cannot_use_secondary_inputs_as_shared_memory` uses a 32 KiB input at the real journal path. The [SDK tests](../tests/sdk.rs) cover linked and undersized sidecars, caller-supplied connections and visibility of a live WAL. The [Python tests](../python/tests/test_bindings.py) check that an unsafe path raises `DatabaseError`.
    - A new SQLite database requires unused journal names. For an existing database, checks reject links, non-regular files and non-empty files smaller than SQLite's minimum header or shared-memory region. Only the literal `:memory:` bypasses filesystem checks. `sqlite_never_normalises_an_unresolved_name_into_an_unchecked_database` covers names such as `missing/../fixture.db` and `:memory:/`. These metadata checks cannot establish ownership of an arbitrary regular file. The WAL policy in `R106a` is unchanged.
    - MCP records stdin's file identity before the transport starts reading. On Windows, querying the pipe during a codelist edit can block until the client sends another request. [Protocol tests](../tests/mcp-protocol.rs) require replies while the pipe stays open and check refusal when a codelist is a hard link to redirected input. `codelist_edits_protect_the_servers_input_files` covers the database and embeddings.
    - [Mock TRUD tests](../tests/trud_api.rs) check key-file and stdin protection during authentication, collisions across both downloads and pipeline stages before fetching archive bytes, and planned names that coincide before either exists. [Benchmark tests](../benchmarks/history/test_output_paths.py) cover local SQLite and conformance reports, chart sources, validator downloads and profiling logs.
    - `codelist resolve` may flatten its top-level list in place. A benchmark may replace its baseline after reading it. Pipes and devices are outside the regular-file check.
    - The guard covers paths the command controls. Shell redirection can truncate an input before `sct` starts. Another process changing paths between the check and the write is outside this guarantee.

MCP exposes lookup/search/hierarchy/refset/map and codelist tools, not generic ECL or history tools. Its typed-contract and schema-conformance tests prove request/response shape; map evidence-refusal is covered by `map_no_mappings_names_the_rebuild_reason_for_unloaded_classification_maps`. Any future parity matrix must enumerate actual registered tools rather than assume every CLI command has an MCP twin.

Judgement: **partial**.

- **Advertised arguments (`R99`).** `every_leaf_refuses_unadvertised_arguments_and_values` in `src/main.rs` walks the compiled Clap tree. Each leaf must refuse an unknown option, and each option with fixed values must refuse an unlisted one with exit code 2. Every listed value and alias must still parse. An option named `--format`, `--from` or `--to` must declare its values, so it cannot fall back to free text.
    - `codelist_import_refuses_an_unknown_format_without_fetching_the_source` checks that a bad `--from` is refused before a URL is contacted. `fixed_choices_keep_their_aliases_case_rules_and_rf2_explanation` covers the import, export and map choices through the real binary.
    - `codelist export --include-maps` stays open to any terminology, because the database decides which maps exist. Unknown names warn and leave an empty column. `--model` is checked by the command that uses it and exits 1. Positional values and formats that parse but do not apply to the selected mode are not covered.
- **Gap - cross-surface semantic parity.** Shared capabilities need representative refusal tests through each adapter that actually exposes them: SDK, CLI, FHIR, MCP, Python, GUI, or TUI. This is capability-driven, not a Cartesian product over nonexistent operations.
- **Gap - GUI/TUI controls.** Existing GUI boundary tests cover output encoding; unsupported user-input behaviour is not yet inventoried against the planned GUI/TUI controls.

## 4. Provenance and artefact identity

Intent ([`cite.md`](cite.md), [`ods-inspired-assurance.md`](ods-inspired-assurance.md), `R98`): provenance should be represented and verifiable where an artefact format claims to carry it. The current implementation does not yet promise that every derived presentation carries the complete canonical identity.

### Carriage

| Format | Current carriage | Existing evidence | Judgement |
|---|---|---|---|
| NDJSON | Header carries `Provenance`, including source paths, release identity, content fingerprint, and companion evidence | `ndjson_line_roundtrip` serialises a header with every current field populated (content fingerprint, both payload/history companion descriptors, composite source paths, and string values containing quotes, backslashes, embedded newlines/tabs and Unicode) through the existing NDJSON representation, asserts it stays a single line, and asserts full structural equality after `try_parse_ndjson_line`. `ndjson_legacy_header_without_fingerprint_or_companions_uses_defaults` pins the legacy defaults (no fingerprint, empty companions) for a literal older header; `ndjson_line_rejects_concept_record` proves a concept row is not accepted as a header. This is metadata-carriage evidence for the header line, not validation of the concept records or companion streams | enforced |
| SQLite | The builder verifies fingerprints and imports provenance and companion markers from NDJSON | `sqlite_restores_full_ndjson_provenance` builds the synthetic fixture with `--refsets all`, checks the main fingerprint and non-empty `payload_refsets`, `history` and `owl_expressions` descriptors, reopens the database read-only and compares `read_sqlite` with the full header. This includes source paths, `sct_version`, `created_at` and a known-concept check. Byte-identical rebuilds remain open (`R98`). `owl_companion_is_required_and_verified_before_commit` checks rollback for missing or modified OWL data. Other companion tests in `tests/end_to_end.rs` and `provenance_and_known_concept_are_typed` cover companion handling and imported core provenance fields. `tampered_canonical_ndjson_cannot_replace_existing_database` and `tampered_canonical_ndjson_does_not_publish_new_database` check that a concept edit under an unchanged fingerprint fails, preserves existing data, metadata and companion rows, and leaves no file at a new destination | partial |
| FST | Serialises and restores the full current `Provenance` value | `full_provenance_round_trips_through_the_container` builds and reopens indexes with stored labels enabled and disabled, from a header with every current field populated (including the canonical content fingerprint and both payload/history companion descriptors), and asserts structural equality. Its legacy-header case (no fingerprint or companions) preserves the header and adds only the fingerprint calculated from the input records, independently of the FST output | enforced |
| Arrow | Schema metadata carries the provenance payload fields, including JSON-encoded source paths and companion descriptors; `_type` is reconstructed as the canonical NDJSON tag (`R97`) | Full structured equality for a fully populated value through the metadata map and through a written-and-reopened IPC file, legacy map/file defaults, equality with the input header on a real `sct embed` output, and an `info` release-date check. See [Arrow evidence](#arrow-evidence) | enforced |
| Parquet | The exporter consumes concept records and does not embed the NDJSON header | No carriage implementation; this is an `R98` design/implementation decision, not a missing round-trip test | gap |
| Markdown | The exporter consumes concept records and writes per-concept presentation files without the NDJSON header | No carriage implementation; this is an `R98` design/implementation decision, not a missing round-trip test | gap |

#### Arrow evidence

`provenance::to_arrow_metadata` writes the payload fields as `sct.*` strings, with `source_paths` and `companions` JSON-encoded. An absent fingerprint is omitted. `from_arrow_metadata` restores the fields and reconstructs `_type`; a missing or malformed `sct.companions` reads as an empty list. This records the existing compatibility policy, not a new validation rule.

- **Metadata map:** `arrow_metadata_round_trips_fully_populated_provenance` asserts full structural equality for the shared `fully_populated_provenance()` value used by the NDJSON round trip: canonical fingerprint, both `payload_refsets` and `history` descriptors, composite source paths, and quote/backslash/newline/tab/Unicode strings, with `_type` reconstructed as `sct_provenance` rather than stored. `arrow_legacy_metadata_without_fingerprint_or_companions_uses_defaults` pins a pre-`R97` map (no fingerprint or companion keys) to `None` and an empty list. `arrow_metadata_without_companions_key_reads_empty` and `arrow_metadata_with_malformed_companions_reads_empty` pin the existing compatibility defaults.
- **IPC file:** `arrow_ipc_file_round_trips_fully_populated_provenance` writes the same fully populated metadata into a one-batch Arrow IPC file with `FileWriter`, reopens it with `FileReader`, and asserts full structural equality; `arrow_ipc_legacy_file_without_fingerprint_or_companions_uses_defaults` does the same for a legacy file. These files are built by the test, not by `sct embed`'s writer. Separately, `tests/embed_semantic.rs::embed_then_semantic_surfaces_myocardial_infarction` runs `sct embed` against a mocked Ollama endpoint, reopens its output and asserts structural equality with its synthetic RF2 input's NDJSON header, including both descriptors.
- **Consumers:** the same test checks that `sct info`'s separate reader shows the fixture release date. It does not assert provenance from `sct semantic` or `sct bench semantic`; the benchmark checks cover `--no-provenance` suppression.

Carried descriptors are not validation of companion files, and these tests do not establish full-field provenance equality for every Arrow consumer or every possible input to `sct embed`.

### Verification

SQLite import verifies or records the canonical content fingerprint and restores the complete typed header (`sqlite_restores_full_ndjson_provenance`); regression tests reject a deliberately mismatched canonical fingerprint for both an existing and a new destination, and companion sidecars are checked before publication. An NDJSON artefact without a header (or without a declared fingerprint) is still accepted and fingerprinted on import, so this check detects tampering only where the artefact declares its identity. FST carries full provenance, and a round-trip test asserts full structured equality for a fully populated header and compatibility with a legacy header. Arrow round-trip tests assert full structured equality through the metadata map and a written-and-reopened IPC file, plus legacy defaults; the embeddings-file test also checks equality with its input header. Surviving descriptors are not validation of companion files: an Arrow file carries no companion streams. There is no cross-format identity manifest or rebuild-equivalence contract yet; that is the explicit scope of `R98`.

Fresh SQLite builds reserve their destination with exclusive creation before opening it. Failed loads remove the newly reserved database and journal files after the connection closes; an existing destination is never owned by this cleanup guard. A new destination with pre-existing `-wal`, `-shm` or `-journal` files is refused without deleting those files. `malformed_fresh_build_cleans_up_but_preserves_orphan_sidecars` covers that refusal and malformed-input cleanup; guard unit tests cover reservation errors, existing files, dangling symlinks and successful disarming. Cleanup failures produce stderr warnings rather than being silently ignored. These checks do not establish safety against another process concurrently replacing files in the output directory.

### Presentation

`bench_no_provenance_withholds_release_identity` proves one suppression path, while `human_footer_neutralises_controls_without_changing_json` proves footer escaping does not alter structured data. `ProvenanceFlags` is wired into a subset of query commands, and `should_show` has TTY text, redirected text, and structured-output branches without a complete unit matrix.

Judgement: **partial**.

- **Gap - `R98` format contract.** Decide whether Parquet and Markdown should embed canonical identity, carry a sidecar manifest, or remain explicitly provenance-free presentations before writing tests for behaviour that does not exist.
- **Gap - presentation registry.** Enumerate which commands promise `--provenance` and `--no-provenance`, then test only those commands and modes.
- **Gap - adapter identity.** FHIR `meta` and MCP responses are not tested for release-identity agreement with CLI/SDK provenance, and their intended claims need defining before enforcement.

## 5. stdout, stderr, and exit status

Promise (`AGENTS.md`; `R59`): machine-readable data goes to stdout; hints, progress, warnings, and not-found messages go to stderr. Command-specific exit contracts distinguish success, unresolved input where documented, and Clap usage errors.

Existing tests:

- `cli_stdout_stderr_exit_code_discipline` is the umbrella regression test for five lookup/lexical cases.
- `refset_info_missing_refset_fails` and `refset_profile_missing_refset_fails` both explicitly assert exit code 1 and empty stdout.
- `ndjson_stdout_is_a_valid_canonical_artefact`, `lookup_ctv3_structured_output_is_one_valid_document`, and `lexical_stdin_batch_emits_one_structured_document` prove complete structured documents for their named paths.
- `malformed_envelopes_notifications_and_eof_have_jsonrpc_semantics` and `unread_stdout_applies_end_to_end_backpressure` protect MCP's stdout JSON-RPC transport.
- `dropped_send_finishes_the_frame_before_the_next_message` interrupts an MCP send after one byte and checks both complete JSON lines. `dropped_send_before_writing_releases_the_request_slot` and `failed_frame_closes_the_writer_and_releases_the_request_slot` cover cancellation before transmission and a broken pipe. `dropped_receive_keeps_the_pending_rejection` cancels a read while the writer is busy and again after one byte. Parse errors, invalid envelopes, duplicate IDs and overload must each produce one complete error and leave existing request slots intact. The writer holds one exclusive lock through flush, even if `rmcp` drops the sending future.
- `yaml_output_preserves_release_dates_ecl_operators_and_terms` reads `info`, `ecl compress` and `lookup` output with `noyalib`'s YAML 1.1 preset. `diff_yaml_stdout_preserves_trailing_newlines_in_the_last_field` checks a final multiline value. `embed_then_semantic_surfaces_myocardial_infarction` checks that `bench semantic` preserves the corpus name `Off`. The [shared writer](output-boundaries.md#yaml-command-output) tests check quoting and tab escapes where PyYAML differs from that preset.
- [Empty query tests](../tests/cli/empty-results.rs) compare the complete JSON and YAML documents for `refset`, `lexical`, `search lexical`, `search fuzzy` and `ecl expand` queries with no matches. `refset list` must send the rebuild hint to stderr, preserve the requested provenance and distinguish an empty result from a populated list or a failed query.
- `text_records_keep_delimiters_out_of_values_but_json_preserves_them` and the other named tests in `tests/line-output-boundaries.rs` protect line-oriented output boundaries.

Judgement: **partial**.

- **Gap - per-command output contract.** `ecl`, `codelist`, `map`, `diagram`, `history`, `info`, build commands, and acquisition/import commands are not represented in one exhaustive output/exit registry. A useful matrix must use each command's advertised formats rather than assume a global JSON/YAML/TSV set.
- **Gap - warnings plus structured data.** Only selected paths prove that a stderr warning leaves stdout as exactly one parseable document.
- **Gap - progress output.** No targeted test proves that progress from stdout-producing build/export paths stays entirely on stderr.
- **Gap - terminal conditions.** No matrix varies terminal presence, width, `TERM`, and `NO_COLOR` while checking parseable stdout and bounded presentation.

## 6. Isolation harness

- `s/version++` runs both test suites with `SCT_DB` unset and an isolated `SCT_DATA_HOME`.
- CI does not set a repository-wide isolated data home; it relies on a clean hosted runner. That is useful operationally but is not an enforced hostile-environment test.
- **Child processes (`R99`).** Integration suites start `sct` through `tests/child/mod.rs`. The helper removes `SCT_*`, `XDG_*`, `TRUD_API_KEY`, `EDITOR` and `VISUAL`, and gives each command a private temporary home and working directory. Tests add back the settings they need. The thread that builds the command owns its temporary directories and must stay alive until the command finishes.
- `tests/child-isolation.rs` checks competing environment variables and discovery files against an unprotected control. It also checks that files left for one command cannot affect another. A source check flags direct Cargo binary references in other Rust suites and nested helpers. Library calls inside the test process still inherit the runner's settings. Tests for unexpected writes must inspect their own directories.
- The same helper sets `NO_PROXY` for loopback addresses. This keeps requests to mock Ollama and TRUD servers away from an inherited proxy. It does not block outbound connections.
- **Path discovery (`R112`, `R99`).** `tests/db-selection.rs` controls `HOME`, XDG and `SCT_*` discovery settings per child. It builds competing files from synthetic RF2 concept 22298006 (Myocardial infarction). Each file has a distinct preferred term, so `sct lookup` and `sct semantic` results identify the file used.
  - `database_precedence_is_proved_by_the_answering_database` checks `--db` > `SCT_DB` > `./snomed.db` > `[paths].db` > the data-home `snomed.db`.
  - `config_file_precedence_is_proved_by_the_answering_database` checks `SCT_CONFIG` > `./sct.toml` > `SCT_CONFIG_HOME` > `XDG_CONFIG_HOME/sct` > `HOME/.config/sct`. A project config without `[paths]` hides the config home's `[paths]`. A leading `~/` follows the child's `HOME`.
  - `data_home_and_newest_database_are_proved_by_the_answering_database` checks `SCT_DATA_HOME` > `XDG_DATA_HOME/sct` > `HOME/.local/share/sct`. A canonical database beats a newer release, and the working directory's newest database comes last.
  - `embeddings_precedence_is_proved_by_the_answering_file` checks the [embeddings order](path-resolution.md#embeddings-resolution) through `sct semantic`. Neither a missing `SCT_EMBEDDINGS` target nor an empty search sends a request to the mock Ollama server.
  - Both file types have cases for equal modification times, competing working-directory files and failure with empty stdout. A missing environment override target must appear in the diagnostic even with valid fallbacks. An empty search must list every location in order.
  - Gaps: unexpected writes, embeddings discovery by `search hybrid` and `bench semantic`, and a missing file named by `SCT_CONFIG`. The [config specification](path-resolution.md#config-file-resolution) leaves that last case open.

## Suggested sequence for the rest of `R99`

1. Test refusal of unsupported inputs and outputs on each adapter. Cover each command's advertised formats beyond argument parsing.
2. Test for unintended outbound connections from native SQLite/FST/SDK queries and check the inventory of explicit network clients.
3. Keep Parquet/Markdown identity decisions under `R98` until their carriage contract is specified.
4. Test terminal width, redirected output, progress reporting and unexpected filesystem writes across representative commands.
