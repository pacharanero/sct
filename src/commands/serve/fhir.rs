// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! FHIR R4 response builders and the error type, hand-rolled with `serde_json`
//! (no FHIR model crate). See `spec/commands/serve.md`.

use serde_json::{json, Value};

/// SNOMED CT code system URI.
pub const SNOMED_SYSTEM: &str = "http://snomed.info/sct";

/// Map a FHIR code-system URI (or a bare `sct` internal name) to the internal
/// terminology key used by the crossmap engine. `None` for unsupported systems.
pub fn system_to_internal(system: &str) -> Option<&'static str> {
    match system {
        SNOMED_SYSTEM | "snomed" => Some("snomed"),
        "http://hl7.org/fhir/sid/icd-10" | "http://hl7.org/fhir/sid/icd-10-uk" | "icd10" => {
            Some("icd10")
        }
        "https://fhir.hl7.org.uk/Id/opcs-4" | "http://hl7.org/fhir/sid/ex-opcs4" | "opcs4" => {
            Some("opcs4")
        }
        "http://read.info/ctv3" | "ctv3" => Some("ctv3"),
        "http://read.info/readv2" | "read2" => Some("read2"),
        _ => None,
    }
}

/// The canonical FHIR code-system URI for an internal terminology key.
pub fn internal_to_system(internal: &str) -> &str {
    match internal {
        "snomed" => SNOMED_SYSTEM,
        "icd10" => "http://hl7.org/fhir/sid/icd-10",
        "opcs4" => "https://fhir.hl7.org.uk/Id/opcs-4",
        "ctv3" => "http://read.info/ctv3",
        "read2" => "http://read.info/readv2",
        other => other,
    }
}

/// An error that maps to an HTTP status plus a FHIR `OperationOutcome`.
#[derive(Debug)]
pub struct FhirError {
    pub(super) terminology: Option<(&'static str, &'static str)>,
    pub status: u16,
    pub code: &'static str,
    pub diagnostics: String,
    pub expression: Vec<String>,
}

impl FhirError {
    pub fn not_found(d: impl Into<String>) -> Self {
        Self {
            status: 404,
            terminology: None,
            code: "not-found",
            diagnostics: d.into(),
            expression: Vec::new(),
        }
    }
    pub fn invalid(d: impl Into<String>) -> Self {
        Self {
            status: 400,
            terminology: None,
            code: "invalid",
            diagnostics: d.into(),
            expression: Vec::new(),
        }
    }
    pub fn exception(d: impl Into<String>) -> Self {
        Self {
            status: 500,
            terminology: None,
            code: "exception",
            diagnostics: d.into(),
            expression: Vec::new(),
        }
    }
    pub fn timeout(d: impl Into<String>) -> Self {
        Self {
            status: 408,
            terminology: None,
            code: "timeout",
            diagnostics: d.into(),
            expression: Vec::new(),
        }
    }
    /// FHIR's own vocabulary for "this would be too expensive to compute"
    /// (`OperationOutcome.issue.code` `too-costly`), distinct from `timeout`:
    /// the server refused up front rather than starting and running out of
    /// time. Used when a compound ECL/filter expansion would materialise more
    /// results than the server keeps in memory at once (see `EvalLimits` in
    /// `crate::ecl::eval`, roadmap `R53`).
    pub fn too_costly(d: impl Into<String>) -> Self {
        Self {
            status: 403,
            terminology: None,
            code: "too-costly",
            diagnostics: d.into(),
            expression: Vec::new(),
        }
    }
    /// Attach a FHIRPath location to an issue caused by one request element.
    pub fn at(mut self, expression: impl Into<String>) -> Self {
        self.expression.push(expression.into());
        self
    }
    /// The `OperationOutcome` body for this error.
    pub fn outcome(&self) -> Value {
        let mut outcome = operation_outcome("error", self.code, &self.diagnostics);
        if let Some((kind, id)) = self.terminology {
            let issue = &mut outcome["issue"][0];
            issue.as_object_mut().unwrap().remove("diagnostics");
            issue["details"] = json!({"text":self.diagnostics});
            if kind != "too-costly" {
                issue["details"]["coding"] = json!([{"system":"http://hl7.org/fhir/tools/CodeSystem/tx-issue-type","code":kind}]);
            }
            issue["extension"] = json!([{"url":"http://hl7.org/fhir/StructureDefinition/operationoutcome-message-id","valueString":id}]);
        }
        if !self.expression.is_empty() {
            outcome["issue"][0]["expression"] = json!(self.expression);
        }
        outcome
    }
}

/// A FHIR `OperationOutcome` with a single issue.
pub fn operation_outcome(severity: &str, code: &str, diagnostics: &str) -> Value {
    json!({
        "resourceType": "OperationOutcome",
        "issue": [{ "severity": severity, "code": code, "diagnostics": diagnostics }],
    })
}

/// Wrap a list of `parameter` entries in a FHIR `Parameters` resource.
pub fn parameters(parameter: Vec<Value>) -> Value {
    let mut body = json!({ "resourceType": "Parameters" });
    body["parameter"] = Value::Array(parameter);
    body
}

/// A `$lookup` `property` entry whose value is a coded concept (parent / child /
/// ancestor), with a human-readable description part.
pub fn property_concept(code: &str, sctid: &str, display: &str) -> Value {
    json!({
        "name": "property",
        "part": [
            { "name": "code", "valueCode": code },
            { "name": "value", "valueCode": sctid },
            { "name": "description", "valueString": display },
        ],
    })
}

/// A `$lookup` `designation` entry (FSN or synonym).
pub fn designation(type_id: &str, type_label: &str, term: &str) -> Value {
    json!({
        "name": "designation",
        "part": [
            { "name": "use", "valueCoding": { "system": SNOMED_SYSTEM, "code": type_id, "display": type_label } },
            { "name": "value", "valueString": term },
        ],
    })
}

/// A `ValueSet.expansion.contains.designation` object (FSN or synonym).
///
/// This deliberately differs from [`designation`], which wraps the same data
/// in a `Parameters.parameter` entry for `CodeSystem/$lookup`.
pub fn expansion_designation(type_id: &str, type_label: &str, term: &str) -> Value {
    json!({
        "use": { "system": SNOMED_SYSTEM, "code": type_id, "display": type_label },
        "value": term,
    })
}

/// The `/metadata` CapabilityStatement.
pub fn capability_statement(
    software_version: &str,
    impl_url: &str,
    translate_available: bool,
) -> Value {
    let mut resources = vec![
        json!({
            "type": "CodeSystem",
            // `GET /CodeSystem` (search-type) and `GET /CodeSystem/{id}` (read)
            // are both routed unconditionally (`code_system_search` /
            // `code_system_read` in `src/commands/serve/mod.rs`) but were missing
            // from this CapabilityStatement entirely - an omission `R17c`'s
            // conformance test (`tests/fhir_conformance.rs`) now catches.
            "interaction": [
                { "code": "read" },
                { "code": "search-type" },
            ],
            "operation": [
                { "name": "lookup", "definition": "http://hl7.org/fhir/OperationDefinition/CodeSystem-lookup" },
                { "name": "validate-code", "definition": "http://hl7.org/fhir/OperationDefinition/CodeSystem-validate-code" },
                { "name": "subsumes", "definition": "http://hl7.org/fhir/OperationDefinition/CodeSystem-subsumes" },
            ],
        }),
        json!({
            "type": "ValueSet",
            "interaction": [{"code":"read"}, {"code":"search-type"}],
            "operation": [
                { "name": "expand", "definition": "http://hl7.org/fhir/OperationDefinition/ValueSet-expand" },
                { "name": "validate-code", "definition": "http://hl7.org/fhir/OperationDefinition/ValueSet-validate-code" },
                { "name": "batch-validate-code", "definition": "https://pacharanero.github.io/sct/commands/serve/#batch-validation" },
                { "name": "batch-validate", "definition": "https://pacharanero.github.io/sct/commands/serve/#batch-validation" },
            ],
        }),
    ];
    let search: Vec<_> = super::conceptmaps::SEARCH
        .iter()
        .map(|(name, kind)| json!({"name":name,"type":kind}))
        .collect();
    let mut maps = json!({
        "type":"ConceptMap",
        "interaction":[{"code":"read"},{"code":"search-type"}],
        "searchParam":search,
    });
    if translate_available {
        maps["operation"] = json!([{"name":"translate","definition":"http://hl7.org/fhir/OperationDefinition/ConceptMap-translate"}]);
    }
    resources.push(maps);

    let mut software = json!({"name":"sct", "version":software_version});
    // Only a matching release heading is evidence for the software date.
    // The statement date and the SNOMED edition date are different things.
    let heading = format!("## [{software_version}] - ");
    if let Some(date) = include_str!("../../../CHANGELOG.md")
        .lines()
        .find_map(|line| line.strip_prefix(&heading))
    {
        software["releaseDate"] = json!(date);
    }
    // CodeSystems can be supplied as tx-resource even on an installation
    // without crossmaps. TestCaseVersion is a claim of passing the suite,
    // not the version we run: see spec/fhir-conformance.md (Q18).
    let mut statement = json!({
        "resourceType": "CapabilityStatement",
        "extension": [{
            "url":"http://hl7.org/fhir/uv/application-feature/StructureDefinition/feature",
            "extension":[
                {"url":"definition","valueCanonical":"http://hl7.org/fhir/uv/tx-ecosystem/FeatureDefinition/CodeSystemAsParameter"},
                {"url":"value","valueBoolean":true}
            ]
        }],
        "url": format!("{impl_url}/metadata"),
        "name": "SctCapabilityStatement",
        "title": "sct FHIR R4 terminology server",
        "version": software_version,
        "status": "active",
        "date": chrono::Utc::now().format("%Y-%m-%d").to_string(),
        "fhirVersion": "4.0.1",
        "kind": "instance",
        "format": ["application/fhir+json", "json"],
        "software": software,
        "implementation": {
            "description": "SNOMED CT FHIR R4 terminology server backed by SQLite",
            "url": impl_url,
        },
        "rest": [{
            "mode": "server",
            "operation": [{"name":"versions", "definition":"http://hl7.org/fhir/OperationDefinition/CapabilityStatement-versions"}],
            "interaction": [{ "code": "batch" }],
            "resource": resources,
        }],
    });
    // The ecosystem IG uses this spelling for R4 discovery. $translate
    // is mandatory alongside ValueSet and ConceptMap read and search.
    if translate_available {
        statement["instantiates"] =
            json!(["http://hl7.org/fhir/CapabilityStatement/terminology-server"]);
    }
    statement
}

/// The `/metadata?mode=terminology` TerminologyCapabilities statement - the
/// terminology-specific counterpart to the CapabilityStatement, advertising the
/// code systems served and the expansion / validation / translation features.
pub fn terminology_capabilities(
    software_version: &str,
    impl_url: &str,
    translate_available: bool,
) -> Value {
    let mut tc = json!({
        "resourceType": "TerminologyCapabilities",
        "name": "SctTerminologyCapabilities",
        "title": "sct SNOMED CT terminology capabilities",
        "version": software_version,
        "status": "active",
        // `date` is required in R4; use the day the statement is served.
        "date": chrono::Utc::now().format("%Y-%m-%d").to_string(),
        "kind": "instance",
        "software": { "name": "sct", "version": software_version },
        "implementation": {
            "description": "SNOMED CT FHIR R4 terminology server backed by SQLite",
            "url": impl_url,
        },
        "codeSystem": [{ "uri": SNOMED_SYSTEM }],
        "expansion": { "hierarchical": true, "paging": true, "parameter": [
            {"name":"activeOnly"}, {"name":"check-system-version"}, {"name":"count"},
            {"name":"default-valueset-version", "documentation":"Default version for an unpinned request-local ValueSet."},
            {"name":"designation"}, {"name":"displayLanguage"}, {"name":"excludeNested"},
            {"name":"filter"},
            {"name":"force-system-version", "documentation":"Select a supplied CodeSystem version for request-local expansion only."},
            {"name":"includeDefinition"}, {"name":"includeDesignations"},
            {"name":"offset"}, {"name":"property"}, {"name":"system-version"},
            {"name":"tx-resource", "documentation":"POST a CodeSystem or ValueSet for this request. A single whole-system or filtered include supports nested expansion. Installed SNOMED CT expansions are flat."},
            {"name":"useSupplement", "documentation":"Select a supplied supplement for a request-local CodeSystem."}
        ] },
        "codeSearch": "all",
        "validateCode": { "translations": translate_available },
    });
    if translate_available {
        tc["translation"] = json!({ "needsMap": true });
    }
    tc
}

/// The definition (`compose` plus identifying metadata) of the *implicit*
/// SNOMED CT value set an `$expand` request named, for `includeDefinition=true`.
/// Follows the templates in the R4 SNOMED CT code-system page: an ECL-defined
/// set is a `constraint`/`=` filter, and the bare `?fhir_vs` form is the whole
/// code system with no filter.
///
/// `version` is deliberately omitted. SNOMED's URI specification requires a
/// version to be the full `http://snomed.info/sct/[sctid]/version/[YYYYMMDD]`
/// form, and explicitly says a bare release date is not safe to publish as
/// one. `sct` records the release date but not the edition's module SCTID, so
/// it cannot construct a conformant version URI - and emitting a
/// non-conformant one would be worse than omitting it. The loaded release is
/// still discoverable via `$lookup` and `/metadata`.
pub fn implicit_valueset_definition(ecl: Option<&str>) -> Value {
    const COPYRIGHT: &str = "This value set includes content from SNOMED CT, which is copyright \u{a9} 2002+ International Health Terminology Standards Development Organisation (SNOMED International), and distributed by agreement between SNOMED International and HL7. Implementer use of SNOMED CT is not covered by this agreement";
    match ecl {
        Some(ecl) => json!({
            "url": format!("{SNOMED_SYSTEM}?fhir_vs=ecl/{ecl}"),
            "name": format!("SNOMED CT Concepts matching {ecl}"),
            "description": format!("All SNOMED CT concepts that match the expression constraint {ecl}"),
            "copyright": COPYRIGHT,
            "compose": {
                "include": [{
                    "system": SNOMED_SYSTEM,
                    "filter": [{ "property": "constraint", "op": "=", "value": ecl }],
                }],
            },
        }),
        None => json!({
            "url": format!("{SNOMED_SYSTEM}?fhir_vs"),
            "name": "SNOMED CT Concepts",
            "description": "All SNOMED CT concepts",
            "copyright": COPYRIGHT,
            "compose": { "include": [{ "system": SNOMED_SYSTEM }] },
        }),
    }
}

/// The definition of the implicit `?fhir_vs=refset` value set - the set of
/// SNOMED CT reference sets - for `includeDefinition=true`. Unlike
/// [`implicit_valueset_definition`]'s forms, this set has no is-a-shaped ECL
/// constraint to publish as a `compose.include.filter`: `sct` answers it from
/// `crate::refset::list_refsets`, restricted to reference sets with at least
/// one member loaded in this edition, not the full is-a closure under
/// "Reference set" that the bare R4 form nominally describes. `compose`
/// therefore omits a filter, the same as the whole-code-system form, and the
/// `description` states the actual scope rather than overclaiming one.
pub fn implicit_refsets_valueset_definition() -> Value {
    const COPYRIGHT: &str = "This value set includes content from SNOMED CT, which is copyright \u{a9} 2002+ International Health Terminology Standards Development Organisation (SNOMED International), and distributed by agreement between SNOMED International and HL7. Implementer use of SNOMED CT is not covered by this agreement";
    json!({
        "url": format!("{SNOMED_SYSTEM}?fhir_vs=refset"),
        "name": "SNOMED CT Reference Sets",
        "description": "Every SNOMED CT reference set with at least one member loaded in this edition",
        "copyright": COPYRIGHT,
        "compose": { "include": [{ "system": SNOMED_SYSTEM }] },
    })
}

/// Merge a value set's definition into an expansion resource, in place. The
/// definition's lifecycle `status` replaces the expansion builder's default;
/// other existing expansion fields win, and `resourceType`/`expansion` are
/// never copied from the definition.
pub fn attach_definition(expansion: &mut Value, definition: Value) {
    let (Some(target), Some(source)) = (expansion.as_object_mut(), definition.as_object()) else {
        return;
    };
    for (key, value) in source {
        if key == "resourceType" || key == "expansion" {
            continue;
        }
        if key == "status" {
            target.insert(key.clone(), value.clone());
        } else {
            target.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }
}

/// A FHIR `ValueSet` with an `expansion`. `contains` entries are pre-built.
/// `display_language`, when `Some`, is the resolved language actually used
/// for `display`/designation strings (see
/// [`resolve_display_language`](super::ops::resolve_display_language)) and is
/// echoed back as an `expansion.parameter` entry per the `$expand` operation
/// definition, so a client can tell whether its requested `displayLanguage`
/// was honoured or fell back to `sct`'s single loaded locale.
pub fn value_set_expansion(
    total: usize,
    offset: usize,
    count: usize,
    contains: Vec<Value>,
    display_language: Option<&str>,
) -> Value {
    let mut parameter = vec![json!({ "name": "count", "valueInteger": count })];
    if let Some(lang) = display_language {
        parameter.push(json!({ "name": "displayLanguage", "valueCode": lang }));
    }
    // Passing existing Values through json! serialises and rebuilds every node.
    let mut body = json!({
        "resourceType": "ValueSet",
        "status": "active",
        "expansion": {
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "total": total,
            "offset": offset,
        },
    });
    body["expansion"]["parameter"] = Value::Array(parameter);
    body["expansion"]["contains"] = Value::Array(contains);
    body
}

/// The stable id of the single `CodeSystem` resource this server serves
/// (`GET /CodeSystem/{id}`).
pub const CODE_SYSTEM_ID: &str = "sct";

/// The `CodeSystem` resource describing the loaded SNOMED CT code system.
///
/// `content` is always `"not-present"`: unlike a small local code system,
/// `sct` never embeds the concept list in this resource - the concepts
/// themselves are reached through `CodeSystem/$lookup`, `$validate-code`,
/// `$subsumes`, and `ValueSet/$expand`.
///
/// SNOMED CT versions must identify an edition using the URI form
/// `http://snomed.info/sct/[module]/version/[date]`. The database records the
/// release date but not the edition module SCTID, so this resource omits
/// `version` rather than publishing the unsafe date-only form. `count` is also
/// omitted: a database built without `--include-inactive` is a valid partial
/// projection, and its row count is not the total concepts defined by the code
/// system.
pub fn code_system() -> Value {
    json!({
        "resourceType": "CodeSystem",
        "id": CODE_SYSTEM_ID,
        "url": SNOMED_SYSTEM,
        "name": "SNOMEDCT",
        "title": "SNOMED CT",
        "status": "active",
        "content": "not-present",
    })
}

/// A FHIR `Bundle` of type `searchset` wrapping `(fullUrl, resource)` pairs.
pub fn bundle_searchset(resources: Vec<(String, Value)>) -> Value {
    let entry: Vec<Value> = resources
        .into_iter()
        .map(|(full_url, resource)| json!({ "fullUrl": full_url, "resource": resource }))
        .collect();
    json!({
        "resourceType": "Bundle",
        "type": "searchset",
        "total": entry.len(),
        "entry": entry,
    })
}

/// A `batch-response` Bundle: one entry per request entry, in order, each with a
/// `response.status` and the operation's result `resource` (or an
/// OperationOutcome). Pre-built entries are passed in.
pub fn bundle_batch_response(entries: Vec<Value>) -> Value {
    json!({
        "resourceType": "Bundle",
        "type": "batch-response",
        "entry": entries,
    })
}
