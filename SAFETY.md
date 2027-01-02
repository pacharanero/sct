# Clinical safety

**Status: initial safety record, prepared 15 November 2026, awaiting maintainer and clinical-safety review.** This is not an approved clinical safety case, a risk-acceptance decision, regulatory certification or a declaration of DCB0129/DCB0160 compliance. Foundation adoption and passing CI do not confer those approvals.

## Document control

| Field | Current record |
| --- | --- |
| Product and repository | `sct`, [pacharanero/sct](https://github.com/pacharanero/sct) |
| Version / configuration item | The repository revision containing this file, including its manifests, lockfiles, tests and specifications. The latest published release at preparation is v0.29.1; subsequent source changes are not thereby clinically approved. Each deployment must also identify its terminology artefacts, model and configuration. |
| Organisation and role | Maintained by Marcus Baw; Foundation adoption by OPEN HEALTH TECHNOLOGY CIC is approved but operational transfer is pending. See [GOVERNANCE.md](GOVERNANCE.md). The legal manufacturer/supplier and deployment roles are not determined by this statement. |
| Safety-case status | `draft` - an initial record, not a completed safety argument. |
| Clinical Safety Officer | [PENDING: appointment, organisation and professional registration]. No appointment is inferred from the maintainer's qualifications. |
| Hazard log | [Initial hazards below](#initial-hazards-and-limitations); no separate approved hazard log exists. |
| Documentation tier | [PENDING: appropriate clinical-safety review]. Keeping an initial record in one file is not a determination that the product or its integrations are low-risk. |
| Last CSO review | [PENDING]. The preparation and convention-review dates are not clinical review dates. |
| Revision history | Git commits and pull requests record changes. A merge, tag or release is not clinical approval; approval requires the reviewer, scope, outcome and evidence recorded explicitly. |

Convention comparison performed 15 November 2026 against [SAFETY.md specification 2.0.0-draft](https://github.com/pacharanero/SAFETY.md/blob/af40549/spec/specification.md) and its [current starter template](https://github.com/pacharanero/SAFETY.md/blob/af40549/templates/SAFETY.md). That upstream convention is itself draft. This record adopts its role/domain separation and pending-evidence approach, not a claim of complete conformance. No risk-scoring scale is selected by this documentation review.

## Purpose, users and environment

`sct` is a local-first clinical terminology toolchain for developers, terminology specialists, informaticians and clinicians who can review its outputs. It builds queryable artefacts from licensed RF2 releases and supports terminology lookup, search, hierarchy and ECL queries, mappings and codelist authoring through CLI, SDK, MCP, FHIR and experimental user interfaces. See the [README](README.md) for the implemented surfaces.

The documented purpose is terminology processing, exploration and integration, not independent diagnosis, prescribing, treatment selection or emergency decision-making. There is no patient-specific population or care pathway validated by this record. A concept match, map or codelist is not a clinical recommendation, and downstream automation can still affect patients even when `sct` itself only handles terminology.

Native SQLite/FST queries run locally. Release downloads, URL codelist imports and Ollama-backed features involve explicit network access; Ollama may be configured on a remote host. The experimental GUI still fetches public CDN assets. Local-first is not a confidentiality guarantee for every surface. Patient-identifiable data is not needed for terminology builds or regression tests; do not submit it in issues, logs or safety reports, or send it to an embedding/LLM endpoint without the deployment's separate information-governance approval.

## Responsibilities and current assurance

- **Project coordination:** Marcus Baw, the existing maintainer, is the contact for reviewing this record and arranging safety follow-up. This does not appoint him as Clinical Safety Officer or record his acceptance of clinical risk.
- **Clinical Safety Officer and formal safety sign-off:** no appointment or sign-off is recorded here. These remain human decisions under the [Foundation transition](spec/foundation-transition.md).
- **Deploying and integrating organisations:** assess the actual intended use, data, users, clinical workflow, failure handling and applicable obligations before outputs affect care. Supplier and deployer responsibilities must be established explicitly; neither an open-source licence nor this document settles them.
- **Evidence limits:** the [named guarantees inventory](spec/named-guarantees.md) records partial coverage and gaps. The [FHIR/ECL conformance record](spec/fhir-conformance.md) distinguishes regression tests, structural validation and external terminology interoperability. `sct serve` implements a SNOMED-focused FHIR R4 subset, not a generally certified terminology server. The ECL subset and refusals are documented in [spec/ecl.md](spec/ecl.md).

No approved safety case, complete hazard log or deployment-specific safety plan is asserted. The concerns below are an initial identification exercise, not a completed risk assessment.

### Role declaration

| Role | Applies? | Person / organisation and evidence |
| --- | --- | --- |
| Maintainer | Yes | Marcus Baw; [project governance](GOVERNANCE.md). Maintainer authority is not clinical risk-acceptance authority. |
| Manufacturer | [PENDING] | Responsible legal entity and applicability require human assessment of intended purpose and supply arrangements; do not infer either an exemption or an appointment from open-source publication. |
| Supplier | [PENDING] | Software publication and any future contracted supply must be assessed explicitly. Foundation adoption alone does not identify every supplier responsibility. |
| Deployer / health organisation | [PENDING: deployment-specific] | No particular care deployment or accountable health organisation is assessed here. |
| Operator | [PENDING: deployment-specific] | The party running a CLI, server, model endpoint or integrated service must be identified in its operational safety records. |
| Relevant IT provider | Not assessed | Applicability of the relevant health/care information-standard duties requires a separate human assessment; this role is not synonymous with maintainer or CSO. |

### Applicable standards and assurance domains

These are assessment domains, not assertions that every framework applies. Human reviewers must record applicability, accountable owners and evidence for the actual product and context. Clinical risk, medical-device regulation, interoperability, security and data protection must not be collapsed into one compliance claim or assigned wholesale to the CSO.

| Domain | Standard / framework to assess | Applicability and current evidence | Accountable owner |
| --- | --- | --- | --- |
| Clinical risk management in manufacture | DCB0129 | [PENDING]. This record and regression tests are inputs, not a Clinical Safety Case Report. | [PENDING: responsible manufacturer and CSO] |
| Clinical risk management in deployment/use | DCB0160 | [PENDING: context-specific]. Supplier evidence does not replace a deployer's workflow assessment. | [PENDING: deploying organisation and CSO] |
| Medical-device obligations and risk management | Applicable UK MDR / EU MDR or IVD framework; ISO 14971 where relevant | [PENDING]. See [applicability review](#medical-device-and-dcb-applicability-review); no device classification or ISO conformity claim is made. | [PENDING: regulatory decision-maker] |
| Health/care information standards | Health and Social Care Act 2012 Part 9 as amended; Data (Use and Access) Act 2025 context | Not assessed. Identify applicable standards, notices and duties for the relevant role and service rather than treating the legislation as a certification. | [PENDING: responsible legal/standards owner] |
| Interoperability, portability and access to information | Documented FHIR R4/ECL subset and artefact/output contracts; applicable deployment information standards | [Engineering evidence](spec/fhir-conformance.md) exists for named contracts only. It does not establish complete interoperability or statutory compliance. | Marcus Baw coordinates technical evidence; deployment/standards accountability [PENDING]. |
| Information security | Applicable organisational controls; DSPT, ISO 27001 or Cyber Essentials where required | [SECURITY.md](SECURITY.md) defines reporting. No framework certification or completed deployment security assessment is asserted. | [PENDING: accountable security owner] |
| Data protection, AI/ML and secondary use | UK GDPR / Data Protection Act 2018 as amended; relevant DUAA2025 provisions and local IG requirements | [PENDING: deployment-specific]. Query text, remote models, logs, exported codelists and downstream analytics need context-specific review; no DPIA or processing-role assessment is established here. | [PENDING: controller/processor and IG accountability] |

## Initial hazards and limitations

Identifiers `SCT-H01` onwards are stable and must not be reused. All entries are **open, unassessed**. Initial and residual severity, likelihood and risk are **not assessed**; no residual risk is accepted. Marcus Baw is the coordination contact, not an assigned clinical risk owner. A qualified reviewer must agree the assessment method, owners and controls for an actual use context.

| ID | Failure mechanism and potential clinical consequence | Existing controls or evidence, and remaining limits |
| --- | --- | --- |
| SCT-H01 | Wrong edition, stale release, mismatched derived artefacts or corrupted input changes the available concepts; a downstream cohort or coding decision omits or includes the wrong people. | [RF2 discovery tests](tests/rf2-layering.rs) cover missing layers, nested files and ZIP roots. Scanning cannot establish release completeness. [CLI overwrite tests](tests/cli/output-overwrite.rs) check that conflicting output paths leave the tested inputs intact. See [provenance guarantees](spec/named-guarantees.md#4-provenance-and-artefact-identity) and the companion and canonical-fingerprint rollback tests in `tests/end_to_end.rs`. Coverage is not complete across formats, and older artefacts may lack identity metadata. Record software, edition, release, build options and artefact identity; independently review upgrades before use. |
| SCT-H02 | An ECL/refset interpretation or unsupported construct silently changes a result set, leading to an incorrect codelist or decision-support population. | The [ECL contract](spec/ecl.md), `tests/ecl_eval.rs`, `tests/ecl-history-binding.rs` and `tests/ecl-refset-operands.rs` cover named behaviours. Recent refset regressions show why simple and compound paths need parity tests. Fixture coverage is not proof for every query or release; clinically review the expression and representative inclusions/exclusions. |
| SCT-H03 | Inactive concepts, historical changes or unavailable evidence are mistaken for current concepts or proof that no history exists; legacy records are missed or recoded incorrectly. | [History evidence tests](tests/history_evidence.rs) protect explicit-history refusal when evidence was not loaded. Ordinary lookup remains lenient and can still conflate unavailable evidence with genuinely empty fields (`R94`). Active-only builds omit retired concepts; history supplements do not reconstruct full historical hierarchy membership. Review lifecycle, build coverage and time context rather than interpreting an empty answer as absence of disease or history. |
| SCT-H04 | A search rank, similarity score or LLM explanation is treated as clinically validated meaning, producing an incorrect selected code. | [Semantic search limitations](docs/commands/semantic.md#known-limitations) document observed failures; hybrid retrieval is experimental. Typeahead partial-word expansion is bounded and intersects concept-level postings that may come from different descriptions; fixture regressions cover representative cases but do not establish clinical relevance or completeness. Lexical matching is not proof of clinical equivalence either. Review the identifier, fully specified name, descriptions, hierarchy and relevant clinical context. Neither an embedding score nor an LLM's use of real identifiers removes the need for review. |
| SCT-H05 | A mapping is missed, or a mapping projection or historical association is treated as a one-to-one clinically equivalent replacement; information is lost or the wrong code is substituted. | [Mapping semantics](spec/cross-terminology-mapping.md) and `tests/transcode.rs` retain or test specific map claims. [CLI tests](tests/cli/byte-order-marks.rs) check that a UTF-8 byte order mark on the first or a later line does not hide a known synthetic mapping. SDK code projections do not expose all correlation claims, and deterministic ordering does not express clinical preference. Review unmapped inputs, source/target releases, direction, correlation, advice, assurance and ambiguity before recoding. |
| SCT-H06 | A network-exposed service, remote model or exported artefact leaks data or an unavailable service is mistaken for an empty clinical answer. | Read-only database openers, request bounds and deadline cleanup tests reduce specific risks; they do not provide a complete deployment security or availability case. Review [deployment guidance](spec/deployment.md), network endpoints and access controls; distinguish errors/timeouts from valid empty sets and apply a reviewed downtime procedure. See [SECURITY.md](SECURITY.md) for private reporting. |

## Checks before outputs affect care

1. Establish the intended clinical workflow, accountable organisation and appropriate clinical-safety/regulatory review; record who authorises use.
2. Pin software and terminology versions, confirm loaded capabilities and build options, and retain the input/provenance needed to reproduce the result.
3. Validate representative queries, codelists and mappings against independently reviewed expected results, including negative cases, inactive concepts and missing evidence. Synthetic fixtures alone cannot validate a local clinical use case.
4. Preserve uncertainty, map direction and lifecycle evidence through downstream interfaces. Do not interpret failed, truncated, unavailable or unreviewed results as clinical absence or equivalence.

For FHIR text-filter expansions, a filter exceeding the server's match limit is refused with `too-costly` rather than returned as a partial expansion. This is a fail-closed control, not proof that a successful expansion is clinically suitable; see [server limits](docs/commands/serve.md). Regression evidence includes the filter-only and ECL-intersection cap tests in `tests/serve.rs`.
5. Document human review, release/change control, monitoring and a recovery or downtime process. Reassess after changes to software, terminology, models, queries or integrations.

For SCT-H02, `membership_matches_bounded_ecl_for_simple_and_compound_sets` in `tests/serve.rs` compares FHIR point membership with full ECL evaluation on the synthetic release, with and without a closure. `expansion_totals_match_across_page_boundaries` checks ordered membership and totals including zero-count and out-of-range pages. These checks cover implementation consistency, not clinical suitability.

For SCT-H01 and SCT-H02, the [refset list tests](tests/cli/empty-results.rs) distinguish a loaded refset, an import that skipped simple memberships and a missing membership table. A successful empty list describes the local database. It cannot establish that the source release contains no refsets.

For SCT-H02, a zero result limit could make a populated refset or a known term appear absent. The [result limit checks](spec/named-guarantees.md#3-strict-unsupported-input-handling) cover CLI, MCP and GUI search errors and exact counts for refset comparisons. A positive limit can hide alternative matches. Omit `--limit` in `fst search` to see every exact match. The first SCTID among concepts sharing a term has no clinical priority.

For codelist authoring, the `codelist_comments_tsv_*` tests in `tests/cli.rs` check that each comment stays with its SCTID across deduplication and that malformed rows, conflicting notes or unresolved new concepts leave the file unchanged. A comment records the author's rationale. Its clinical accuracy still requires review.

Changing the type of a sign-off value could misrepresent a review decision. The [codelist writer](spec/output-boundaries.md#codelist-persistence) checks that the saved metadata parses back to the same typed values. Tests in `src/codelist.rs` cover legacy review records, nested fields and SDK writes. `cli_refuses_to_rewrite_ambiguous_or_tagged_signoffs` in `tests/codelist-boundaries.rs` checks that a refused edit leaves the file byte-for-byte unchanged. These checks cannot verify who signed a list or whether the review was sufficient.

`pooled_membership_rechecks_external_hierarchy_and_schema_changes` exercises a warm HTTP connection pool while another connection edits the source hierarchy, rebuilds the closure and drops an invalidation trigger. Direct and batch subsumption in both directions must agree with simple ECL membership. Structural checks are reused only for the same connection and SQLite schema version. Each read snapshot still checks the closure completion marker before using the index.

`validation_reads_designations_only_for_a_supplied_display` checks preferred terms, fully specified names, synonyms and mismatches for installed CodeSystem, stored ValueSet and ECL validation. A malformed synonym list fails a supplied display check with a server error. Successful code-only validation does not establish the integrity of unused designations.

`active_descendant_pages_preserve_totals_and_designations_across_inactive_rows` compares paged active descendants against the unrestricted synthetic expansion with the known inactive concept removed. It checks ordering, designations and exact totals, including empty pages.

For structured FHIR inputs, `structured_coding_uses_the_same_validation_and_mapping_contracts` in `tests/fhir_conformance.rs` checks conflicting identities, version rejection, per-coding display validation and multiple codings on synthetic data. A successful validation of one coding does not establish equivalence between the supplied codings.

`batch_resources_are_explicit_and_request_local` and `batch_validation_preserves_positions_and_rejects_selector_overrides` in `tests/fhir_conformance.rs` check that a supplied terminology cannot persist across requests, override a shared selector or shift a sibling's result position. Transient validation describes the supplied resources only. Their content is not trusted clinical evidence.

`transient_value_sets_agree_on_membership_paging_and_versions` checks explicit version resolution, membership, exclusions and activity filtering across request-local expansion and validation. It exercises missing, ambiguous and unsupported definitions and checks that a subsequent request cannot resolve the supplied ValueSet.

`transient_hierarchy_imports_languages_and_pins_agree` checks that an exclusion in one system preserves the same code in another, rejects cyclic imports and distinguishes a German designation from an English display. `transient_nested_intersections_and_work_limits` checks nested intersections and refusal at the traversal limits. `transient_versions_are_shared_across_imports_and_batch_items` checks default, forced, conflicting and ambiguous version selections and the display returned by batch validation. These synthetic fixtures exercise supplied terminology only.

`transient_overloaded_codes_keep_versions_and_alternatives_separate` tests that a version-specific exclusion cannot remove another version of the same code, and that reversing the order of alternatives preserves the valid coding. `transient_abstract_flags_and_nested_property_pages` distinguishes an absent boolean from false, checks refusal of abstract codes when requested and verifies that paging a hierarchy cannot reintroduce its parent.

`transient_overloaded_codes_keep_versions_and_alternatives_separate` also checks that an unavailable version and a failed version check produce a negative validation result with issues indexed to the submitted coding. `transient_language_precedence_and_unsupported_extensions` checks language selection across the operation, ValueSet and request header and refusal of unsupported expansion parameters.

The transient version tests check that an explicit historical coding selects its own display under a whole-system wildcard and that an applied default or check appears in expansion metadata. Explicit exclusions and forced versions take precedence.

The multi-coding test also checks both orders of an unknown code paired with a member. The member is reported, but the unknown code makes validation fail and its indexed expression identifies the offending coding.

`transient_merge_is_explicit_and_exclusions_stay_in_system` checks that merging versions requires an explicit instruction, numeric versions of a repeated code appear newest first when kept separate and exclusions never remove an identically coded member of another system.

`transient_deprecation_warns_without_removing_membership` checks that expansion preserves a member's deprecation marker and distinguishes a deprecated member warning from draft resource information. A positive membership result is not an endorsement of a code for new clinical use.

`transient_supplements_are_additive_and_version_bound` checks the same translated display in expansion and validation, a typed property and refusals for extra codes, mismatched versions and attempts to alter activity.

`transient_search_filters_members_before_paging` checks that a search cannot reintroduce excluded members, total counts include matches outside the current page and draft status survives expansion.

`transient_case_folding_is_system_scoped_and_unambiguous` checks that case-insensitive validation, hierarchy roots and exclusions use the same declared spelling. Ambiguous folded codes fail before evaluation.

`transient_validation_controls_require_unambiguous_membership` checks that inference cannot choose between competing systems and that a lenient display policy cannot override an active-only restriction.

`transient_unknown_system_preserves_the_failed_coding_path` checks that a valid coding cannot hide an unknown CodeSystem or a ValueSet used as a system. The response identifies the offending `CodeableConcept.coding` index.

`transient_missing_dependency_never_uses_partial_membership` checks missing exclusions in expansion, validation and batch validation. A display from a supplied CodeSystem can accompany a negative validation result. It does not establish membership in a ValueSet whose dependencies could not be resolved.

`transient_default_language_fallback_is_explicit` checks that a valid default-language display is accepted with an information issue only when a requested translation is unavailable. It rejects unrelated designations and the default text when a requested translation exists.

`transient_whole_value_filters_agree_and_reject_malformed_constraints` checks whole-value matching and conjunction across expansion and validation. It verifies the error location for a missing filter value, invalid-pattern refusal and the request-wide pattern limit.

`transient_unpaged_expansion_never_returns_a_partial_set` checks the 1,000-member boundary, refusal of a larger unpaged result and retrieval of the final member and its definition with explicit pagination.

`transient_code_system_operations_use_only_the_selected_definition` checks direct CodeSystem lookup and validation, including parent identity, version mismatch and the distinction between unknown codes and ValueSet membership errors.

`transient_inline_fragments_are_private_to_the_owner` checks that a contained ValueSet resolves by local ID, duplicate IDs fail and removing the contained definition cannot reuse it from a previous request.

The nested expansion, definition and supplement tests check typed properties in the R4 cross-version extensions. These include an explicit false value, which must not be serialised as a missing property.

`transient_translation_preserves_direction_and_rejects_unsafe_edges` checks that reverse lookup preserves the declared direction of a narrower mapping. Ambiguous groups, conditional mappings and mappings outside a supplied source ValueSet fail the request.

For SCT-H04, `exact_preference_requires_a_unique_active_label_before_truncation` checks that the opt-in [hybrid preference](docs/commands/search.md#hybrid-experimental-weighted-fusion) respects label collisions, inactive entries and synonym-only matches. An edition may omit other meanings and the FST folds case. An exact match cannot establish clinical intent. The [benchmark controls](spec/commands/bench.md#exact-preferred-term-controls-r14r15) include a query that leaves chronicity unspecified.

The [paired benchmark](spec/commands/bench.md#paired-hybrid-comparison-r14r15) holds the three source rankings fixed. `check_paired_cutoff` in `tests/embed_semantic.rs` shows how a gain and a loss can cancel in the overall hit rate, and how the matched concept can change at the same rank. Review the changed cases against the intended clinical meaning.

For SCT-H01 and SCT-H04, a malformed embedding batch can shift vector values between concepts. A zero or overflowing norm can leave unrelated concepts tied on score. [Embedding checks](spec/commands/embed.md#ollama-batching) and [synthetic regressions](tests/embed_semantic.rs) cover the build, query and stored-vector paths. A numerically valid vector can still belong to the wrong concept. If an older build may have used a faulty endpoint, verify the source and model and rebuild before relying on its results.

For SCT-H05, `concept_map_search_and_read_preserve_simple_associations` and `concept_map_canonical_limits_translation` in `tests/fhir_conformance.rs` check one-to-many `relatedto` associations, direction and map selection across reads and direct and batch translation. Installed ConceptMap views exclude conditional and separately imported maps. Their absence from discovery says nothing about whether a clinical mapping exists. Review each target and its activity before use.

`transient_fragment_never_confirms_an_absent_code` checks that a partial expansion identifies the fragment and marks the expansion as unclosed, only known members validate, and a fragment cannot exclude codes from another set. An absent code produces an indeterminate `OperationOutcome` for primitive codes, inferred systems, structured codings and membership-only checks, including in a batch. See the [Q18 decision](spec/fhir-conformance.md#fragment-validation) and [clinical risks, client guidance and implementation comparison](docs/commands/serve.md#unknown-codes-in-fragments).

`transient_language_precedence_and_unsupported_extensions` checks that a strict display language preference with no matching text leaves the display absent. The original text remains available as a labelled designation.

`transient_validation_controls_require_unambiguous_membership` and `transient_membership_only_keeps_coding_identity_and_version` check that an ambiguous or absent system cannot yield a positive validation. Explicit membership-only validation checks the submitted system, version and code. It does not validate display text or certify every alternative coding.

`transient_historical_designations_cannot_become_the_preferred_display` checks that withdrawn terms retain their status in requested designations and never replace the current display. A matching historical term produces a warning. A supplement cannot identify a coding system.

`transient_full_validation_checks_alternatives_outside_the_composition` checks an alternative coding against its supplied CodeSystem even when that system is outside the ValueSet. A valid member cannot hide a second coding with an unknown code or a wrong display.

`installed_version_pins_require_the_exact_edition_and_release` and `installed_inline_versions_are_enforced_before_expansion_and_validation` check that each SNOMED version supplied for an inline group or validation request agrees with the loaded release. A matching date in another edition, missing provenance, a conflicting exclusion or a contradictory second pin cannot authorise evaluation. A shared mismatch rejects the entire batch.

For pinned inline ValueSets, `installed_inline_versions_are_enforced_before_expansion_and_validation` also checks that the response distinguishes the ValueSet definition version from the SNOMED release. The release identifies the content consulted even when validation returns `result=false`.

`--include-inactive-by-default` is an explicit operator choice for historical review. `explicit_active_only_overrides_the_installed_server_default` and `expand_active_only_filters_the_compound_ecl_path` check that clients can still require active codes, counts agree with pages and a known retired concept carries `inactive=true`.

`operator_limits_bound_plain_pages_and_keep_enrichment_capped` and `maximum_expansion_accepts_a_boolean_and_respects_explicit_counts` cover `allowMaximumSizeExpansion`. The operator controls the maximum. Clients still need to check totals and retrieve further pages before treating a result as complete.

`pinned_snomed_pages_share_identity_but_not_membership_controls` checks that paging preserves the expansion identifier, changing the activity filter changes it, and a count-only response identifies the release used. `valueset-unclosed` distinguishes the available pre-coordinated identifiers from the wider set of possible SNOMED expressions.

`inline_ecl_rejects_ambiguous_operators_and_invalid_concept_ids` checks that malformed constraints cannot produce a successful expansion or validation. `ecl_wildcard_uses_the_active_hierarchy_not_detached_records` distinguishes a FHIR ECL wildcard from the whole database with and without closure. `history_binding_sdk_and_cli` checks that association membership returns the source rather than its replacement.

`inline_constraint_non_members_keep_the_verified_display` checks that a known concept outside an ECL constraint returns its preferred term alongside a negative result and a versioned membership issue, for both individual and batch validation.

`group_boundaries_preserved_across_interfaces` moves the same morphology into a different RF2 group. The grouped query loses its match in the SDK, CLI, codelist and FHIR paths. An ungrouped conjunction still matches. `group_zero_is_not_a_role_group` and `counted_relationships_are_distinct_from_counted_groups` check absence, repeated attributes and group counts. These results depend on the completeness of the loaded concept-valued relationships. A zero count on an incomplete release cannot establish clinical absence.

`postcoordinated_validation_checks_components_groups_and_coding_identity` checks individual and batch responses, with and without a closure table. A misleading annotation, wrong range or ambiguous combination must not establish membership. The [bounded expression profile](spec/ecl.md#post-coordinated-codings) does not check every MRCM rule or establish that a structure can take laterality. A positive result is evidence of structural membership only. Clinical authoring requires independent validation of the model and intended meaning.

The [offline SCG formatter](docs/commands/scg.md) can reproduce an incorrect annotation. Its output carries no evidence that the term matches the identifier or that the combination is clinically meaningful. `published_examples_keep_focus_and_group_boundaries` checks that formatting preserves the grouping of two procedure sites. The FHIR test above also checks the 4,096-byte limit and refuses unsupported structures that parse offline, even against a wildcard constraint.

For SCT-H01 and SCT-H02, mistaking a stated axiom for an inferred relationship or reversing a subclass axiom could change a cohort definition. [`lookup --owl`](spec/owl.md) labels the two views separately and retains unparsed members with a diagnostic. `owl_layers_supersede_by_member_without_changing_inferred_relationships` checks that retiring a stated role group leaves inferred ECL membership unchanged. `owl_lookup_rechecks_release_and_import_marker_on_each_read` and `owl_evidence_requires_a_snapshot_and_allows_an_empty_one` check stale, missing and empty evidence. Review the source expression, its direction and the release before using it. Parsing cannot establish completeness, clinical equivalence or compliance with the concept model.

The [interactive views](spec/owl.md#interactive-concept-views) read each definition with its concept in one SQLite snapshot. `stated_owl_follows_selection_and_back_without_changing_search` checks that the terminal replaces the previous definition on navigation. `tests/gui-boundaries.js` checks that a late browser reply cannot replace a newer selection. `explorer_rechecks_owl_evidence_and_preserves_inferred_data_on_error` checks that a failed read leaves the inferred view available and does not become a negative finding about stated axioms.

`transient_whole_release_difference_can_be_version_specific` checks the default code difference between two complete releases and the explicit version-specific alternative. `transient_core_imports_respect_supplied_identities_and_versions` checks that a conflicting pin cannot silently select a bundled R4 list. Unknown enumerated members of complete systems are omitted. A fragment still cannot establish absence.

`subsumption_checks_exact_identifiers_in_both_directions` checks that indexed and recursive subsumption require both submitted identifiers to exist, including for equivalence. A numeric alias or a dangling closure row cannot establish a relationship. The indexed query observes one SQLite snapshot and reuses the prepared statement, not previous answers.

For SCT-H06, `workers_keep_admission_skip_cancelled_jobs_and_recover_from_panics` checks the single-worker queue under cancellation and failure. `database_overload_is_refused_and_recovers` and `run_db_blocking_interrupts_queries_at_the_deadline` check overload refusal, expired work and SQL interruption. A worker failure must not become a negative terminology result.

The [read-only query tests](spec/named-guarantees.md#1-read-only-database-queries) check known answers and compare synthetic database files across terminal sessions, GUI API requests and FHIR operations. `fhir_routes_leave_the_database_and_codelists_unchanged` also checks method refusals under `/fhir`. These comparisons cannot rule out transient writes. The strict directory checks use DELETE journal mode; the sidecar policy for default WAL builds remains open.

For SCT-H01, even read-only SQLite access can initialise shared memory. A hard link from `-shm` to the database could truncate the terminology during a lookup. The [SDK regression test](tests/sdk.rs) checks refusal before SQLite opens and verifies that a reader still sees a live writer's committed change. [CLI collision tests](tests/cli/output-overwrite.rs) also cover indirect inputs such as included codelists, and [TRUD tests](tests/trud_api.rs) check both release archives before a pipeline writes. Deployers must reserve SQLite journal names and keep paths stable during use. File metadata alone cannot identify every unrelated file at a journal path.

### Supplier / deployer evidence interface

No particular deployer or evidence transfer is recorded. A link to an available document is not evidence that a receiving organisation requested, received, reviewed or accepted it. Those handover states remain `[PENDING]` until recorded for a named deployment.

| Evidence item | Available project material | Handover / review state |
| --- | --- | --- |
| Manufacturer clinical safety case report | Not available; this draft is not a substitute. | [PENDING: applicability, responsible supplier, request, receipt and clinical review] |
| Risk-control measures and assumptions transferred to the deployer | [Hazards and limitations](#initial-hazards-and-limitations) and [pre-use checks](#checks-before-outputs-affect-care), including human review, version pinning and handling unavailable evidence. | [PENDING: deployment-specific allocation and verification of controls] |
| Residual risk communication | Risks remain unassessed; no residual-risk acceptance exists. | [PENDING: assessment, communication and named acceptance authority] |
| Release notes and known issues | [CHANGELOG.md](CHANGELOG.md), [roadmap](spec/roadmap.md), query/search/mapping specifications. | [PENDING: confirmation of the exact deployed release and review of its limitations] |
| Instructions and operational configuration | [README](README.md), [deployment guidance](spec/deployment.md), and command documentation. No medical-device IFU is designated. | [PENDING: local procedures, approved configuration and user training] |

## Medical-device and DCB applicability review

This section is a **pending assessment record**, not a conclusion that the tool is or is not a medical device. Terminology infrastructure can be incorporated into software with a medical intended purpose. Actual product claims, integration and market matter; describing a component as a development tool is not an automatic exemption.

| Field | Current record |
| --- | --- |
| Intended purpose, users, setting and clinical claims | Described above from the current repository; requires maintainer confirmation and assessment for each proposed clinical integration. No patient-specific benefit, diagnostic accuracy or treatment claim is validated here. |
| Decision-maker and responsible role | Not yet recorded. Marcus Baw coordinates obtaining the appropriate human assessment; no CSO or regulatory appointment is implied. |
| Decision date | No applicability decision taken in this record. Initial document dated 15 November 2026. |
| Evidence considered | Current README, query/mapping/search specifications and the primary guidance linked below, accessed 15 November 2026. No specialist legal/regulatory advice is recorded. |
| Conclusion | Requires human assessment; no device classification, market authorisation or DCB compliance determination is made. |
| Actions and coordination | Marcus Baw to confirm intended use, responsible decision-maker and clinical-safety roles; assess medical-device and DCB0129/DCB0160 obligations for the relevant context and obtain specialist advice where needed. Record the outcome and required safety artefacts before claiming suitability for clinical deployment. |
| Next review | Due before any new patient-specific clinical claim or deployment approval and as part of Foundation onboarding; a named reviewer and calendar review date remain to be agreed. |
| Reassessment triggers | Changes to intended purpose, users, populations, clinical claims, patient-specific inputs/outputs, decision support, models, device integration, deployment setting or market. Update the record before releasing changes that could alter the conclusion. |

Primary guidance reviewed:

- [MHRA: borderline products and medical-device classification](https://www.gov.uk/guidance/borderline-products-how-to-tell-if-your-product-is-a-medical-device): intended purpose, mode of action and public claims inform the determination.
- [MHRA: regulating medical devices in the UK](https://www.gov.uk/guidance/regulating-medical-devices-in-the-uk): applicable obligations and routes depend on the product and market; this record is not regulatory advice.
- [NHS England: step-by-step DCB0129/DCB0160 applicability guidance](https://digital.nhs.uk/services/clinical-safety/applicability-of-dcb-0129-and-dcb-0160/step-by-step-guidance): assess applicability in the actual development/deployment context. Medical-device applicability and clinical risk management are separate questions.

## Reporting and maintenance

For a suspected clinically consequential wrong answer, stop relying on the affected output in the relevant workflow, retain the software/data versions and a safe reproduction, and notify the maintainer. Public issues may contain only non-sensitive synthetic reproductions. Use the private route in [SECURITY.md](SECURITY.md) for security findings, sensitive details or a safety report that cannot safely be made public. Follow the deploying organisation's incident and urgent patient-safety procedures separately; this repository is not an emergency reporting service.

Review safety-relevant changes against the hazard IDs above in the same pull request. Update this record when controls, evidence, intended use or known limitations change. Agents may maintain evidence and propose tests, but must not appoint safety officers, assign clinical risk scores, accept residual risk or assert compliance on behalf of the maintainer or Foundation.

### Review and sign-off register

| Review / decision | Person or body | Date | Outcome and evidence |
| --- | --- | --- | --- |
| Documentation comparison with SAFETY.md convention | Automated engineering assistance; not a clinical reviewer | 2026-11-15 | Structural comparison with upstream draft at `af40549`; recorded in this file's Git history. No clinical or regulatory approval. |
| Clinical safety review | [PENDING] | [PENDING] | [PENDING: named reviewer, scope, findings and review evidence] |
| Residual risk acceptance | [PENDING] | [PENDING] | None recorded. [PENDING: accountable decision-maker and justified acceptance for a defined configuration/use] |
| Clinical approval of a release/configuration | [PENDING] | [PENDING] | None recorded. Engineering release checks do not establish this approval. |

Remaining human decisions are the role allocations and applicability assessments above, the documentation tier and scoring method, individual hazard ownership and risk evaluation, and a named reviewer with an agreed review date. Keep these pending rather than completing template fields by inference. This review does not create a safety case, mandate a particular tier, or install the upstream skill bundle.
