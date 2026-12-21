// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]
#![cfg(feature = "serve")]

//! Spec-derived conformance coverage for `sct serve` (roadmap `R17b`).
//!
//! The rest of the test suite checks that the features we believe we built
//! behave as we believe they should. That is the wrong shape for catching a
//! *missing* feature: three separate `ValueSet/$expand` defects shipped while
//! every committed test passed, each one an input the server did not recognise
//! and quietly ignored, falling back to expanding the entire code system.
//!
//! So this file starts from the specification instead of from the code. It
//! enumerates every input parameter of `ValueSet/$expand`, `CodeSystem/$lookup`,
//! and `$validate-code` (both the `CodeSystem` and `ValueSet` forms) and
//! requires each one to have an explicit, asserted disposition: honoured,
//! refused, or - with a recorded reason - genuinely unable to affect the
//! result. A parameter that is merely ignored cannot pass.
//!
//! The governing invariant: **unrecognised or unsupported input must never
//! silently degrade to a broader default.**

use rusqlite::Connection;
use sct_rs::commands::ndjson::{self, RefsetMode};
use sct_rs::commands::serve::{ops, serve_listener};
use sct_rs::commands::sqlite;
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

/// Every input parameter of `ValueSet/$expand` in FHIR R4, transcribed from
/// <https://hl7.org/fhir/R4/valueset-operation-expand.html>. This list is the
/// point of the exercise: if a parameter is missing from [`DISPOSITIONS`], the
/// coverage test fails rather than leaving the gap undetected.
const R4_EXPAND_PARAMETERS: [&str; 21] = [
    "url",
    "valueSet",
    "valueSetVersion",
    "context",
    "contextDirection",
    "filter",
    "date",
    "offset",
    "count",
    "includeDesignations",
    "designation",
    "includeDefinition",
    "activeOnly",
    "excludeNested",
    "excludeNotForUI",
    "excludePostCoordinated",
    "displayLanguage",
    "exclude-system",
    "system-version",
    "check-system-version",
    "force-system-version",
];

/// What `sct serve` does with a given `$expand` parameter.
enum Disposition {
    /// Implemented: the server acts on it. The named test proves the effect;
    /// here we only assert the parameter is accepted rather than rejected.
    Honoured { covered_by: &'static str },
    /// Refused with a 4xx rather than ignored, because ignoring it would
    /// change which concepts come back - almost always by widening the set.
    Refused,
    /// Accepted and not acted on, where that genuinely cannot change the
    /// membership of the expansion. The reason is recorded here and the test
    /// proves it: the expansion with the parameter must be byte-identical to
    /// the expansion without it.
    CannotAffectResult { because: &'static str },
}

/// The declared disposition of every R4 `$expand` parameter, with a sample
/// value to exercise it.
const DISPOSITIONS: [(&str, &str, Disposition); 21] = [
    (
        "url",
        "http://snomed.info/sct?fhir_vs=isa/73211009",
        Disposition::Honoured {
            covered_by: "implicit_isa_and_refset_forms_expand_to_the_right_value_set",
        },
    ),
    (
        "valueSet",
        "ignored-inline-definition",
        Disposition::Refused,
    ),
    ("valueSetVersion", "1", Disposition::Refused),
    ("context", "Condition.code", Disposition::Refused),
    (
        "contextDirection",
        "incoming",
        Disposition::CannotAffectResult {
            because: "only meaningful alongside `context`, which is itself refused",
        },
    ),
    (
        "filter",
        "diabetes",
        Disposition::Honoured {
            covered_by: "expand_ecl_filter_and_combined",
        },
    ),
    ("date", "2020-01-01", Disposition::Refused),
    (
        "offset",
        "1",
        Disposition::Honoured {
            covered_by: "expand_pagination",
        },
    ),
    (
        "count",
        "2",
        Disposition::Honoured {
            covered_by: "expand_pagination",
        },
    ),
    (
        "includeDesignations",
        "true",
        Disposition::Honoured {
            covered_by: "expand_include_designations_returns_fsn_and_synonyms",
        },
    ),
    (
        "designation",
        "http://snomed.info/sct|900000000000003001",
        Disposition::Honoured {
            covered_by: "expand_designation_filters_which_designations_are_returned",
        },
    ),
    (
        "includeDefinition",
        "true",
        Disposition::Honoured {
            covered_by: "expand_include_definition_emits_the_implicit_constraint_filter",
        },
    ),
    (
        "activeOnly",
        "false",
        Disposition::Honoured {
            covered_by: "expand_active_only_filters_the_fast_path_descendant_body",
        },
    ),
    (
        "excludeNested",
        "true",
        Disposition::CannotAffectResult {
            because: "expansions from this server are always flat, so nesting is already excluded",
        },
    ),
    (
        "excludeNotForUI",
        "true",
        Disposition::CannotAffectResult {
            because: "this server never emits abstract or navigation-only entries",
        },
    ),
    (
        "excludePostCoordinated",
        "true",
        Disposition::CannotAffectResult {
            because: "this server returns pre-coordinated concept ids only",
        },
    ),
    (
        "displayLanguage",
        "en-GB",
        Disposition::Honoured {
            covered_by: "expand_display_language_is_reported_on_expansion_parameter",
        },
    ),
    ("exclude-system", "http://loinc.org", Disposition::Refused),
    (
        "system-version",
        "http://snomed.info/sct|2026-01-01",
        Disposition::Honoured {
            covered_by: "check_system_version_passes_on_match_and_fails_on_mismatch",
        },
    ),
    (
        "check-system-version",
        "http://snomed.info/sct|2026-01-01",
        Disposition::Honoured {
            covered_by: "check_system_version_passes_on_match_and_fails_on_mismatch",
        },
    ),
    (
        "force-system-version",
        "http://snomed.info/sct|2026-01-01",
        Disposition::Refused,
    ),
];

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z")
}

fn build_db() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let ndjson = dir.path().join("syn.ndjson");
    let db = dir.path().join("syn.db");
    ndjson::run(ndjson::Args {
        rf2_dirs: vec![fixture_dir()],
        locale: "en-GB".to_string(),
        output: Some(ndjson.clone()),
        include_inactive: false,
        refsets: RefsetMode::Simple,
    })
    .unwrap();
    sqlite::run(sqlite::Args {
        input: ndjson,
        output: Some(db.clone()),
        transitive_closure: false,
        include_self: false,
    })
    .unwrap();
    (dir, db)
}

fn conn(db: &PathBuf) -> Connection {
    Connection::open(db).unwrap()
}

fn start_server() -> String {
    start_server_with_registry(false)
}

fn start_server_with_registry(stored: bool) -> String {
    let (dir, db) = build_db();
    let registry = stored.then(|| {
        let list = sct_rs::sdk::parse_codelist(
            "---\nid: guarded\ntitle: Guarded clinical concepts\ndescription: HTTP conformance fixture\n\
             terminology: SNOMED CT\ncreated: 2026-01-01\nupdated: 2026-01-01\n\
             version: 2\nstatus: active\nlicence: CC-BY-4.0\ncopyright: test\n\
             appropriate_use: testing\nmisuse: clinical use\n\
             canonical_url: https://example.org/ValueSet/guarded-canonical\n---\n\n# concepts\n\
             22298006 Myocardial infarction\n46635009 Type 1 diabetes mellitus\n",
        )
        .unwrap();
        sct_rs::sdk::write_codelist(&list, dir.path().join("guarded.codelist")).unwrap();
        dir.path().to_path_buf()
    });
    // The database lives as long as the process; the server borrows it.
    std::mem::forget(dir);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        serve_listener(db, "/", registry, None, 4, Vec::new(), listener).unwrap();
    });
    let base = format!("http://127.0.0.1:{port}");
    for _ in 0..50 {
        if ureq::get(&format!("{base}/metadata")).call().is_ok() {
            return base;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    panic!("server did not come up");
}

fn get(url: &str) -> (u16, String) {
    match ureq::get(url).call() {
        Ok(resp) => {
            let status = resp.status().as_u16();
            (status, resp.into_body().read_to_string().unwrap())
        }
        Err(ureq::Error::StatusCode(code)) => (code, String::new()),
        Err(e) => panic!("request to {url} failed: {e}"),
    }
}

/// The baseline expansion every parameter is judged against: a small, stable
/// implicit value set.
const BASELINE: &str = "url=http%3A%2F%2Fsnomed.info%2Fsct%3Ffhir_vs%3Disa%2F73211009";

const STORED_EXPAND: &str =
    "ValueSet/$expand?url=https%3A%2F%2Fexample.org%2FValueSet%2Fguarded-canonical";
const INSTANCE_EXPAND: &str = "ValueSet/guarded/$expand?";

fn conformance_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into()
}

fn fhir_request(agent: &ureq::Agent, method: &str, url: &str, body: &str) -> (u16, Value) {
    let response = match method {
        "GET" => agent.get(url).force_send_body().send(body),
        "POST" => agent
            .post(url)
            .header("Content-Type", "application/fhir+json")
            .send(body),
        _ => panic!("unsupported test method {method}"),
    }
    .unwrap_or_else(|e| panic!("{method} {url}: {e}"));
    let status = response.status().as_u16();
    assert_eq!(
        response
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next(),
        Some("application/fhir+json"),
        "{method} {url}: HTTP {status}"
    );
    let text = response.into_body().read_to_string().unwrap();
    (
        status,
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{method} {url}: {e}: {text}")),
    )
}

fn assert_refusal(status: u16, outcome: &Value, diagnostic: &str, context: &str) {
    assert_eq!(status, 400, "{context}: {outcome}");
    assert_eq!(
        outcome["resourceType"], "OperationOutcome",
        "{context}: {outcome}"
    );
    assert!(outcome.get("expansion").is_none(), "{context}: {outcome}");
    assert_eq!(
        outcome["issue"][0]["severity"], "error",
        "{context}: {outcome}"
    );
    assert!(
        outcome["issue"].as_array().unwrap().iter().any(|issue| {
            issue["diagnostics"]
                .as_str()
                .is_some_and(|text| text.contains(diagnostic))
        }),
        "{context}: expected diagnostic naming {diagnostic:?}: {outcome}"
    );
}

fn batch_request(agent: &ureq::Agent, base: &str, kind: &str, entries: Vec<Value>) -> Vec<Value> {
    let bundle = serde_json::json!({"resourceType": "Bundle", "type": kind, "entry": entries});
    let (status, response) = fhir_request(agent, "POST", &format!("{base}/"), &bundle.to_string());
    assert_eq!(status, 200, "{response}");
    assert_eq!(response["resourceType"], "Bundle");
    assert_eq!(response["type"], "batch-response");
    let results = response["entry"].as_array().unwrap();
    assert_eq!(results.len(), bundle["entry"].as_array().unwrap().len());
    results.clone()
}

#[test]
fn expand_refused_inputs_cover_type_and_instance_http_routes() {
    let base = start_server_with_registry(true);
    let agent = conformance_agent();
    let implicit = format!("ValueSet/$expand?{BASELINE}");
    for route in [implicit.as_str(), STORED_EXPAND, INSTANCE_EXPAND] {
        for method in ["GET", "POST"] {
            for (name, sample, disposition) in &DISPOSITIONS {
                if !matches!(disposition, Disposition::Refused) {
                    continue;
                }
                for value in [*sample, ""] {
                    let url = format!("{base}/{route}&{name}={}", urlencode(value));
                    let (status, outcome) = fhir_request(&agent, method, &url, "");
                    assert_refusal(status, &outcome, name, &format!("{method} {url}"));
                }
            }
        }
    }
}

#[test]
fn expand_batch_refused_inputs_precede_pagination_and_resolution() {
    let base = start_server_with_registry(true);
    let agent = conformance_agent();
    let implicit = format!("ValueSet/$expand?{BASELINE}");
    for route in [
        implicit.as_str(),
        STORED_EXPAND,
        "ValueSet/$expand?url=https://example.org/missing",
    ] {
        for pagination in ["", "&count=invalid", "&offset=-1"] {
            for (name, sample, disposition) in &DISPOSITIONS {
                if !matches!(disposition, Disposition::Refused) {
                    continue;
                }
                for value in [*sample, ""] {
                    let url = format!("{route}&{name}={}{pagination}", urlencode(value));
                    let results = batch_request(
                        &agent,
                        &base,
                        "batch",
                        vec![serde_json::json!({"request": {"method": "GET", "url": url}})],
                    );
                    assert_refusal(
                        results[0]["response"]["status"]
                            .as_str()
                            .unwrap()
                            .parse()
                            .unwrap(),
                        &results[0]["resource"],
                        name,
                        &url,
                    );
                }
            }
        }
    }
}

#[test]
fn expand_http_refusals_precede_missing_ids_and_invalid_pagination() {
    let base = start_server_with_registry(true);
    let agent = conformance_agent();
    for route in [
        INSTANCE_EXPAND,
        "ValueSet/missing/$expand?",
        STORED_EXPAND,
        "ValueSet/$expand?url=https://example.org/missing",
    ] {
        for pagination in ["", "&count=invalid", "&offset=-1"] {
            for (name, sample, disposition) in &DISPOSITIONS {
                if !matches!(disposition, Disposition::Refused) {
                    continue;
                }
                let url = format!("{base}/{route}&{name}={}{pagination}", urlencode(sample));
                let (status, outcome) = fhir_request(&agent, "GET", &url, "");
                assert_refusal(status, &outcome, name, &url);
            }
        }
    }
    for route in [
        "ValueSet/missing/$expand?",
        "ValueSet/$expand?url=https://example.org/missing",
    ] {
        let (status, outcome) = fhir_request(&agent, "GET", &format!("{base}/{route}"), "");
        assert_eq!(status, 404, "{outcome}");
        assert_eq!(outcome["resourceType"], "OperationOutcome");
    }
}

#[test]
fn expand_get_bodies_are_not_silently_discarded() {
    let base = start_server_with_registry(true);
    let agent = conformance_agent();
    let implicit = format!("ValueSet/$expand?{BASELINE}");
    for route in [
        implicit.as_str(),
        STORED_EXPAND,
        INSTANCE_EXPAND,
        "ValueSet/missing/$expand?",
    ] {
        for pagination in ["", "&count=invalid", "&offset=-1"] {
            for body in [
                r#"{"resourceType":"Parameters","parameter":[{"name":"valueSet","resource":{"resourceType":"ValueSet"}}]}"#,
                "not JSON",
            ] {
                let url = format!("{base}/{route}{pagination}");
                let (status, outcome) = fhir_request(&agent, "GET", &url, body);
                assert_refusal(status, &outcome, "body", &url);
            }
        }
    }
}

fn operation_parameters(entries: Vec<Value>) -> String {
    serde_json::json!({"resourceType": "Parameters", "parameter": entries}).to_string()
}

fn result_parameter<'a>(response: &'a Value, name: &str) -> Option<&'a Value> {
    response["parameter"]
        .as_array()?
        .iter()
        .find(|parameter| parameter["name"] == name)
}

#[test]
fn standard_post_parameters_reach_every_shipped_operation() {
    let base = start_server_all();
    let agent = conformance_agent();
    let cases = [
        (
            "CodeSystem/$lookup",
            operation_parameters(vec![
                serde_json::json!({"name": "system", "valueUri": "http://snomed.info/sct"}),
                serde_json::json!({"name": "code", "valueCode": "22298006"}),
                serde_json::json!({"name": "property", "valueCode": "parent"}),
            ]),
            "Parameters",
        ),
        (
            "CodeSystem/$validate-code",
            operation_parameters(vec![
                serde_json::json!({"name": "url", "valueUri": "http://snomed.info/sct"}),
                serde_json::json!({"name": "code", "valueCode": "22298006"}),
            ]),
            "Parameters",
        ),
        (
            "CodeSystem/$subsumes",
            operation_parameters(vec![
                serde_json::json!({"name": "system", "valueUri": "http://snomed.info/sct"}),
                serde_json::json!({"name": "codeA", "valueCode": "73211009"}),
                serde_json::json!({"name": "codeB", "valueCode": "46635009"}),
            ]),
            "Parameters",
        ),
        (
            "ValueSet/$expand",
            operation_parameters(vec![
                serde_json::json!({"name": "url", "valueUri": "http://snomed.info/sct?fhir_vs=ecl/<<73211009"}),
                serde_json::json!({"name": "count", "valueInteger": 10}),
            ]),
            "ValueSet",
        ),
        (
            "ValueSet/$validate-code",
            operation_parameters(vec![
                serde_json::json!({"name": "url", "valueUri": "http://snomed.info/sct?fhir_vs=ecl/<<73211009"}),
                serde_json::json!({"name": "system", "valueUri": "http://snomed.info/sct"}),
                serde_json::json!({"name": "code", "valueCode": "46635009"}),
            ]),
            "Parameters",
        ),
        (
            "ConceptMap/$translate",
            operation_parameters(vec![
                serde_json::json!({"name": "system", "valueUri": "http://snomed.info/sct"}),
                serde_json::json!({"name": "code", "valueCode": "22298006"}),
                serde_json::json!({"name": "targetsystem", "valueUri": "http://hl7.org/fhir/sid/icd-10"}),
            ]),
            "Parameters",
        ),
    ];

    for (path, body, resource_type) in cases {
        let (status, response) = fhir_request(&agent, "POST", &format!("{base}/{path}"), &body);
        assert_eq!(status, 200, "POST {path}: {response}");
        assert_eq!(response["resourceType"], resource_type, "POST {path}");
    }
}

#[test]
fn post_query_values_must_match_body_values_exactly() {
    let base = start_server();
    let agent = conformance_agent();
    let matching = operation_parameters(vec![
        serde_json::json!({"name": "code", "valueCode": "22298006"}),
        serde_json::json!({"name": "property", "valueCode": "parent"}),
    ]);
    let (status, response) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/CodeSystem/$lookup?code=22298006&property=parent"),
        &matching,
    );
    assert_eq!(status, 200, "{response}");

    let conflicting = operation_parameters(vec![serde_json::json!({
        "name": "code",
        "valueCode": "46635009"
    })]);
    let (status, outcome) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/CodeSystem/$lookup?code=22298006"),
        &conflicting,
    );
    assert_refusal(
        status,
        &outcome,
        "conflicting `code`",
        "query/body conflict",
    );
    assert_eq!(
        outcome["issue"][0]["expression"][0],
        "Parameters.parameter[0]"
    );
}

#[test]
fn post_parameters_reject_malformed_and_unsupported_structured_values() {
    let base = start_server();
    let agent = conformance_agent();
    for (body, diagnostic) in [
        ("not JSON".to_string(), "not valid JSON"),
        (
            serde_json::json!({"resourceType": "ValueSet"}).to_string(),
            "must be a Parameters resource",
        ),
        (
            serde_json::json!({
                "resourceType": "Parameters",
                "paramater": [{"name": "url", "valueUri": "https://example.org/missing"}]
            })
            .to_string(),
            "unsupported element `paramater`",
        ),
        (
            operation_parameters(vec![serde_json::json!({
                "name": "coding",
                "valueCoding": {"system": "http://snomed.info/sct", "code": 22298006}
            })]),
            "valueCoding",
        ),
    ] {
        let (status, outcome) =
            fhir_request(&agent, "POST", &format!("{base}/CodeSystem/$lookup"), &body);
        assert_refusal(status, &outcome, diagnostic, diagnostic);
    }
}

#[test]
fn structured_coding_uses_the_same_validation_and_mapping_contracts() {
    use serde_json::json;
    let base = start_server_all();
    let agent = conformance_agent();
    let post = |path: &str, items| {
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/{path}"),
            &operation_parameters(items),
        )
    };
    let system = "http://snomed.info/sct";
    let mi = json!({"name":"coding","valueCoding":{"system":system,"code":"22298006"}});
    let (status, out) = post("CodeSystem/$lookup", vec![mi.clone()]);
    assert_eq!(status, 200, "{out}");
    assert!(out["parameter"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "display" && p["valueString"] == "Myocardial infarction"));
    let (status, out) = post(
        "CodeSystem/$subsumes",
        vec![
            json!({"name":"codingA","valueCoding":{"system":system,"code":"73211009"}}),
            json!({"name":"codingB","valueCoding":{"system":system,"code":"46635009"}}),
        ],
    );
    assert_eq!(status, 200, "{out}");
    assert_eq!(out["parameter"][0]["valueCode"], "subsumes");
    let concept = json!({"name":"codeableConcept","valueCodeableConcept":{"text":"Diabetes","coding":[
        {"system":"http://example.org/codes","code":"unknown"},
        {"system":system,"code":"99999999"}, {"system":system,"code":"46635009"}]}});
    for path in ["CodeSystem/$validate-code", "ValueSet/$validate-code?url=http%3A%2F%2Fsnomed.info%2Fsct%3Ffhir_vs%3Decl%2F%3C%3C73211009"] {
        let (status,out)=post(path,vec![concept.clone()]);
        assert_eq!(status,200,"{out}");
        assert_eq!(out["parameter"][0]["valueBoolean"],true);
        let mut wrong=concept.clone();
        wrong["valueCodeableConcept"]["coding"][2]["display"]=json!("Wrong display");
        let (status,out)=post(path,vec![wrong]);
        assert_eq!(status,200,"{out}");
        assert_eq!(out["parameter"][0]["valueBoolean"],false);
    }
    let (status, out) = post(
        "ConceptMap/$translate",
        vec![
            mi.clone(),
            json!({"name":"targetsystem","valueUri":"http://hl7.org/fhir/sid/icd-10"}),
        ],
    );
    assert_eq!(status, 200, "{out}");
    assert!(out.to_string().contains("I219"), "{out}");
    for (path, items) in [
        ("CodeSystem/$lookup?code=46635009", vec![mi.clone()]),
        ("CodeSystem/$lookup", vec![mi.clone(), mi.clone()]),
        ("CodeSystem/$validate-code", vec![concept, mi.clone()]),
        ("CodeSystem/$lookup?version=wrong", vec![mi.clone()]),
        ("CodeSystem/$lookup?system=http://example.org", vec![mi]),
        (
            "CodeSystem/$validate-code",
            vec![json!({"name":"codeableConcept","valueCodeableConcept":{"coding":[]}})],
        ),
    ] {
        let (status, out) = post(path, items);
        assert_eq!(status, 400, "{path}: {out}");
        assert_eq!(out["resourceType"], "OperationOutcome");
    }
}

#[test]
fn discovery_reports_real_release_and_supported_expansion_controls() {
    let base = start_server();
    let (_, body) = get(&format!("{base}/metadata"));
    let cap: Value = serde_json::from_str(&body).unwrap();
    assert!(cap["software"]["releaseDate"].as_str().is_some());
    assert!(declares_interaction(&cap, "ValueSet", "read"));
    let (_, body) = get(&format!("{base}/metadata?mode=terminology"));
    let terms: Value = serde_json::from_str(&body).unwrap();
    let parameters = terms["expansion"]["parameter"].as_array().unwrap();
    assert!(parameters.iter().any(|p| p["name"] == "activeOnly"));
    assert_eq!(terms["expansion"]["hierarchical"], true);
    for name in [
        "tx-resource",
        "force-system-version",
        "default-valueset-version",
        "useSupplement",
    ] {
        assert!(
            parameters
                .iter()
                .any(|p| p["name"] == name && p["documentation"].is_string()),
            "{name}"
        );
    }
    let (status, body) = get(&format!(
        "{base}/$versions?_format=json&nocache=1797157104770"
    ));
    assert_eq!(status, 200);
    let versions: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(versions["parameter"][0]["valueCode"], "4.0");
}

/// FHIR R4 HTTP, General Parameters: `_format` overrides `Accept` even
/// when the client cannot change the header.
#[test]
fn response_format_overrides_accept_and_preserves_operation_inputs() {
    let base = start_server();
    let lookup = format!("{base}/CodeSystem/$lookup?system=http://snomed.info/sct&code=22298006");
    for format in [
        "json",
        "application/json",
        "application/fhir%2Bjson",
        "application/fhir+json",
        "Application%2FFHIR%2bJSON",
    ] {
        let url = format!("{lookup}&_format={format}");
        let (status, body) = get_any_status_with_header(&url, "Accept", "application/xml");
        assert_eq!(status, 200, "{format}: {body}");
        let out: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            result_parameter(&out, "display").unwrap()["valueString"],
            "Myocardial infarction"
        );
    }

    for (format, expected) in [
        ("xml", 406),
        ("text/xml", 406),
        ("application/xml", 406),
        ("application/fhir+xml", 406),
        ("application/fhir%2Bxml", 406),
        ("ttl", 406),
        ("text/turtle", 406),
        ("application/fhir%2Bturtle", 406),
        ("html", 406),
        ("text/html", 406),
        ("", 400),
        ("unknown", 400),
        ("application/fhir%20json", 400),
        ("json&_format=json", 400),
        ("xml&%5Fformat=json", 400),
    ] {
        let url = format!("{lookup}&_format={format}");
        let (status, body) = get_any_status_with_header(&url, "Accept", "application/json");
        assert_eq!(status, expected, "{format}: {body}");
        let out: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(out["resourceType"], "OperationOutcome");
        assert_eq!(
            out["issue"][0]["code"],
            if expected == 406 {
                "not-supported"
            } else {
                "invalid"
            }
        );
        assert_eq!(out["issue"][0]["expression"][0], "_format");
    }
}

#[test]
fn response_format_applies_to_discovery_resources_operations_and_bundles() {
    let base = start_server_with_registry(true);
    let agent = conformance_agent();
    for (method, path) in [
        ("GET", "metadata"),
        ("GET", "$versions"),
        ("GET", "CodeSystem"),
        ("GET", "CodeSystem/sct"),
        ("GET", "ValueSet"),
        ("GET", "ValueSet/guarded"),
        ("GET", "ConceptMap"),
        ("GET", "ConceptMap/ctv3-to-snomed"),
        ("GET", "CodeSystem/$lookup"),
        ("GET", "CodeSystem/$subsumes"),
        ("GET", "CodeSystem/$validate-code"),
        ("GET", "ValueSet/$validate-code"),
        ("GET", "ValueSet/$expand"),
        ("GET", "ValueSet/guarded/$expand"),
        ("GET", "ConceptMap/$translate"),
        ("POST", "ValueSet/$batch-validate-code"),
        ("POST", "ValueSet/$batch-validate"),
        ("POST", ""),
    ] {
        let url = format!("{base}/{path}?_format=xml");
        let (status, outcome) = fhir_request(&agent, method, &url, "");
        assert_eq!(status, 406, "{method} {url}: {outcome}");
        assert_eq!(outcome["issue"][0]["expression"][0], "_format");
    }

    let url = format!("{base}/ConceptMap?status=active&_format=json");
    let (status, bundle) = fhir_request(&agent, "GET", &url, "");
    assert_eq!(status, 200, "{bundle}");
    assert_eq!(bundle["link"][0]["url"], url);
    let url = format!("{base}/ConceptMap/x?_format=json&other=1");
    let (status, outcome) = fhir_request(&agent, "GET", &url, "");
    assert_refusal(status, &outcome, "ConceptMap", &url);
}

#[test]
fn response_format_is_checked_independently_for_each_batch_entry() {
    use serde_json::json;
    let base = start_server();
    let lookup = "CodeSystem/$lookup?system=http://snomed.info/sct&code=22298006";
    let entries = ["xml", "json", "json&_format=xml", "json&other=1"].map(
        |format| json!({"request":{"method":"GET","url":format!("{lookup}&_format={format}")}}),
    );
    let results = batch_request(&conformance_agent(), &base, "batch", entries.into());
    assert_eq!(results[0]["response"]["status"], "406");
    assert_eq!(
        results[0]["resource"]["issue"][0]["expression"][0],
        "_format"
    );
    assert_eq!(results[1]["response"]["status"], "200");
    assert_eq!(
        result_parameter(&results[1]["resource"], "display").unwrap()["valueString"],
        "Myocardial infarction"
    );
    assert_eq!(results[2]["response"]["status"], "400");
    assert_eq!(results[3]["response"]["status"], "400");
}

/// The supported subset of Shrimp's inline ValueSet POST (#140). A dropped
/// body would expand the whole release and still include the expected codes.
#[test]
fn response_format_keeps_inline_expansion_exact_and_query_only() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let url = format!("{base}/ValueSet/$expand?_format=json");
    let inline = operation_parameters(vec![
        json!({"name":"valueSet","resource":{"resourceType":"ValueSet","status":"active",
            "compose":{"include":[{"system":"http://snomed.info/sct",
                "filter":[{"property":"constraint","op":"=","value":">> 73211009"}]}]}}}),
        json!({"name":"property","valueString":"inactive"}),
        json!({"name":"property","valueString":"parent"}),
        json!({"name":"count","valueInteger":1000}),
    ]);
    let (status, expanded) = fhir_request(&agent, "POST", &url, &inline);
    assert_eq!(status, 200, "{expanded}");
    let mut members = codes(&expanded);
    members.sort();
    assert_eq!(members, ["138875005", "404684003", "73211009"]);
    assert_eq!(expanded["expansion"]["total"], 3);

    let (status, outcome) = fhir_request(&agent, "POST", &format!("{url}&elements=code"), &inline);
    assert_refusal(status, &outcome, "elements", &url);

    let body = operation_parameters(vec![json!({"name":"_format","valueString":"json"})]);
    let (status, outcome) = fhir_request(&agent, "POST", &url, &body);
    assert_refusal(status, &outcome, "_format", &url);
}

#[test]
fn transient_value_sets_agree_on_membership_paging_and_versions() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "https://example.org/letters";
    let url = "https://example.org/alphabet";
    let post = |op: &str, items| {
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(items),
        )
    };
    let selector = json!({"name":"url","valueUri":url});
    let cs = json!({"name":"tx-resource","resource":{"resourceType":"CodeSystem","url":system,"version":"2","caseSensitive":true,"status":"active","content":"complete","concept":[{"code":"a","display":"Alpha","concept":[{"code":"b","display":"Beta","property":[{"code":"inactive","valueBoolean":true}]}]},{"code":"c"},{"code":"d"}]}});
    let mut older = cs.clone();
    older["resource"]["version"] = json!("1");
    older["resource"]["concept"] = json!([{"code":"other"}]);
    let vs = json!({"name":"tx-resource","resource":{"resourceType":"ValueSet","url":url,"status":"active","compose":{"include":[{"system":system,"version":"2"}],"exclude":[{"system":system,"concept":[{"code":"c"}]}]}}});
    let shared = vec![selector.clone(), older, vs.clone(), cs.clone()];
    let (status, expanded) = post("expand", shared.clone());
    assert_eq!(status, 200, "{expanded}");
    let page = &expanded["expansion"];
    assert_eq!(page["total"], 3);
    assert_eq!(page["contains"][1]["code"], "b");
    assert_eq!(page["contains"][1]["inactive"], true);
    for (code, expected) in [
        ("a", true),
        ("b", true),
        ("c", false),
        ("d", true),
        ("other", false),
    ] {
        let mut items = shared.clone();
        items.push(json!({"name":"coding","valueCoding":{"system":system,"code":code}}));
        let (status, checked) = post("validate-code", items);
        assert_eq!(status, 200, "{checked}");
        assert!(checked["parameter"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == expected));
    }
    let mut items = shared.clone();
    items.push(json!({"name":"activeOnly","valueBoolean":true}));
    items.push(json!({"name":"offset","valueInteger":1}));
    let (_, filtered) = post("expand", items);
    assert_eq!(filtered["expansion"]["total"], 2);
    assert_eq!(filtered["expansion"]["contains"][0]["code"], "d");
    let mut ambiguous = shared.clone();
    ambiguous[2]["resource"]["compose"]["include"][0]
        .as_object_mut()
        .unwrap()
        .remove("version");
    assert_eq!(post("expand", ambiguous).0, 400);
    let mut bad = shared;
    bad[2]["resource"]["compose"]["include"][0]["filter"] = json!([{"op":"is-a"}]);
    assert_eq!(post("expand", bad).0, 400);
    assert_eq!(post("expand", vec![selector.clone(), vs]).0, 400);
    assert_ne!(post("expand", vec![selector]).0, 200);
}

#[test]
fn transient_hierarchy_imports_languages_and_pins_agree() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "https://example.org/tree";
    let other = "https://example.org/other";
    let tree = json!({"resourceType":"CodeSystem","url":system,"version":"1.2.0","caseSensitive":true,"content":"complete","status":"active","language":"en","hierarchyMeaning":"is-a","concept":[
        {"code":"root","concept":[{"code":"middle","concept":[{"code":"leaf","display":"Leaf","designation":[{"language":"de","value":"Blatt"}]}]}]}]});
    let second = json!({"resourceType":"CodeSystem","url":other,"status":"active","caseSensitive":true,"content":"complete","concept":[{"code":"middle"}]});
    let child = json!({"resourceType":"ValueSet","status":"active","url":"urn:child","version":"3","compose":{"include":[{"system":system,"filter":[{"property":"concept","op":"descendent-of","value":"root"}]}]}});
    let parent = json!({"resourceType":"ValueSet","status":"active","url":"urn:parent","compose":{
        "include":[{"valueSet":["urn:child|3"]},{"system":system,"filter":[{"property":"concept","op":"is-a","value":"leaf"}]},{"system":other}],
        "exclude":[{"system":system,"concept":[{"code":"middle"}]}]}});
    let post = |op: &str, child: &Value, check: &str, mut extra: Vec<Value>| {
        extra.extend([
            json!({"name":"url","valueUri":"urn:parent"}),
            json!({"name":"displayLanguage","valueCode":"de"}),
            json!({"name":"check-system-version","valueCanonical":format!("{system}|{check}")}),
        ]);
        for resource in [&tree, &second, child, &parent] {
            extra.push(json!({"name":"tx-resource","resource":resource}));
        }
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(extra),
        )
    };
    let (status, page) = post(
        "expand",
        &child,
        "1.2.x",
        vec![json!({"name":"designation","valueString":"urn:ietf:bcp:47|de"})],
    );
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["expansion"]["total"], 2);
    let entries = &page["expansion"]["contains"];
    assert_eq!(entries[0]["display"], "Blatt");
    assert_eq!(entries[0]["designation"][0]["language"], "de");
    assert_eq!(entries[1]["system"], other);
    for (coding, expected) in [
        (
            json!({"system":system,"code":"leaf","display":"Blatt"}),
            true,
        ),
        (
            json!({"system":system,"code":"leaf","display":"Leaf"}),
            false,
        ),
        (json!({"system":system,"code":"middle"}), false),
        (json!({"system":other,"code":"middle"}), true),
    ] {
        let (status, v) = post(
            "validate-code",
            &child,
            "1.2.0",
            vec![json!({"name":"coding","valueCoding":coding})],
        );
        assert_eq!(status, 200, "{v}");
        assert!(v["parameter"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == expected));
    }
    assert_eq!(post("expand", &child, "2.0.0", vec![]).0, 400);
    let mut looped = child;
    looped["compose"]["include"] = json!([{"valueSet":["urn:parent"]}]);
    let (status, outcome) = post("expand", &looped, "1.2.0", vec![]);
    assert_eq!(status, 400);
    assert!(outcome.to_string().contains("cyclic"));
}

#[test]
fn transient_versions_are_shared_across_imports_and_batch_items() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "https://example.org/versions";
    let cs = |version: &str, code: &str| json!({"resourceType":"CodeSystem","status":"active","content":"complete","caseSensitive":true,"url":system,"version":version,"language":"en","concept":[{"code":code,"display":"Tree","designation":[{"language":"de","value":"Baum"}]}]});
    let vs = |version: &str, group: Value| json!({"resourceType":"ValueSet","status":"active","url":"urn:versions","version":version,"compose":{"include":[group]}});
    let mut shared = vec![json!({"name":"url","valueUri":"urn:versions"})];
    for resource in [
        cs("1.2.1", "first"),
        cs("1.2.2", "second"),
        vs("free", json!({"system":system})),
        vs("fixed", json!({"system":system,"version":"1.2.1"})),
    ] {
        shared.push(json!({"name":"tx-resource","resource":resource}));
    }
    let post = |op: &str, extra: Vec<Value>| {
        let mut entries = shared.clone();
        entries.extend(extra);
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(entries),
        )
    };
    let select = |version: &str| json!({"name":"valueSetVersion","valueString":version});
    let pin = |name: &str, version: &str| json!({"name":name,"valueCanonical":format!("{system}|{version}")});
    for invalid in [
        vec![],
        vec![select("free")],
        vec![select("free"), pin("system-version", "1.2.x")],
        vec![select("fixed"), pin("check-system-version", "1.2.2")],
        vec![select("fixed"), pin("force-system-version", "missing")],
    ] {
        assert_eq!(post("expand", invalid).0, 400);
    }
    for (selector, control, expected) in [
        ("free", "system-version", "second"),
        ("free", "check-system-version", "second"),
        ("fixed", "system-version", "first"),
        ("fixed", "force-system-version", "second"),
    ] {
        let (status, out) = post("expand", vec![select(selector), pin(control, "1.2.2")]);
        assert_eq!(status, 200, "{out}");
        assert_eq!(out["expansion"]["contains"][0]["code"], expected);
        assert_eq!(
            out["expansion"]["parameter"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == control),
            expected == "second"
        );
    }
    let (status, out) = post(
        "batch-validate-code",
        vec![
            select("fixed"),
            pin("force-system-version", "1.2.2"),
            json!({"name":"displayLanguage","valueCode":"de"}),
            json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":[{"name":"codeableConcept","valueCodeableConcept":{"coding":[{"system":system,"version":"1.2.2","code":"second","display":"Baum"}]}}]}}),
        ],
    );
    assert_eq!(status, 200, "{out}");
    let parts = out["parameter"][0]["resource"]["parameter"]
        .as_array()
        .unwrap();
    assert!(parts
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == true));
    assert!(parts
        .iter()
        .any(|p| p["name"] == "display" && p["valueString"] == "Baum"));
}

#[test]
fn transient_nested_intersections_and_work_limits() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:tree","status":"active","caseSensitive":true,"content":"complete","concept":[{"code":"a","concept":[{"code":"b","concept":[{"code":"c"}]},{"code":"d"}]}]});
    let vs = |url: &str, include: Value| json!({"resourceType":"ValueSet","status":"active","url":url,"compose":{"include":include}});
    let post = |sets: Vec<Value>| {
        let mut params = vec![
            json!({"name":"url","valueUri":"urn:0"}),
            json!({"name":"tx-resource","resource":cs}),
        ];
        params.extend(
            sets.into_iter()
                .map(|resource| json!({"name":"tx-resource","resource":resource})),
        );
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$expand"),
            &operation_parameters(params),
        )
    };
    let (status, page) = post(vec![
        vs("urn:0", json!([{"valueSet":["urn:1","urn:2"]}])),
        vs("urn:1", json!([{"valueSet":["urn:3"]}])),
        vs(
            "urn:2",
            json!([{"system":"urn:tree","filter":[{"property":"concept","op":"child-of","value":"a"}]}]),
        ),
        vs(
            "urn:3",
            json!([{"system":"urn:tree","filter":[{"property":"concept","op":"is-a","value":"a"},{"property":"concept","op":"is-not-a","value":"d"}]}]),
        ),
    ]);
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["expansion"]["total"], 1);
    assert_eq!(page["expansion"]["contains"][0]["code"], "b");
    let mut deep: Vec<_> = (0..16)
        .map(|i| {
            vs(
                &format!("urn:{i}"),
                json!([{"valueSet":[format!("urn:{}",i+1)]}]),
            )
        })
        .collect();
    deep.push(vs("urn:16", json!([{"system":"urn:tree"}])));
    assert_eq!(post(deep).0, 400);
    let repeated = vec![json!({"system":"urn:tree"}); 256];
    let (status, error) = post(vec![vs("urn:0", json!(repeated))]);
    assert_eq!(status, 400);
    assert!(error.to_string().contains("evaluation limit"));
}

#[test]
fn transient_abstract_flags_and_nested_property_pages() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "urn:selectability";
    let cs = json!({"resourceType":"CodeSystem","url":system,"status":"active","caseSensitive":true,"content":"complete",
        "property":[{"code":"group","type":"boolean","uri":"http://hl7.org/fhir/concept-properties#notSelectable"}],
        "concept":[{"code":"parent","property":[{"code":"group","valueBoolean":true}],"concept":[{"code":"child","property":[{"code":"group","valueBoolean":false}]},{"code":"unknown"}]}]});
    let post = |op: &str, group: Value, mut extra: Vec<Value>| {
        let vs = json!({"resourceType":"ValueSet","url":"urn:test","status":"active","compose":{"include":[group]}});
        extra.extend([
            json!({"name":"url","valueUri":"urn:test"}),
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"tx-resource","resource":vs}),
        ]);
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(extra),
        )
    };
    let all = json!({"system":system});
    let tree =
        json!({"system":system,"filter":[{"property":"concept","op":"is-a","value":"parent"}]});
    let (_, nested) = post("expand", tree.clone(), vec![]);
    assert_eq!(
        nested["expansion"]["contains"][0]["contains"][1]["code"],
        "unknown"
    );
    let (_, flat) = post(
        "expand",
        tree,
        vec![json!({"name":"excludeNested","valueBoolean":true})],
    );
    assert_eq!(flat["expansion"]["contains"][2]["code"], "unknown");
    let mut controls = vec![
        json!({"name":"property","valueString":"group"}),
        json!({"name":"excludeNested","valueBoolean":false}),
    ];
    let (status, body) = post("expand", all.clone(), controls.clone());
    assert_eq!(status, 200, "{body}");
    let expansion = &body["expansion"];
    assert_eq!(expansion["total"], 3);
    let parent = &expansion["contains"][0];
    assert_eq!(parent["abstract"], true);
    assert!(expansion.get("property").is_none());
    assert_eq!(
        expansion["extension"][0]["url"],
        "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.property"
    );
    let property = &parent["contains"][0]["extension"][0];
    assert_eq!(property["url"],"http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.expansion.contains.property");
    assert_eq!(property["extension"][0]["valueCode"], "group");
    assert_eq!(property["extension"][1]["valueBoolean"], false);
    assert!(parent["contains"][1].get("extension").is_none());
    controls.push(json!({"name":"offset","valueInteger":1}));
    let (_, page) = post("expand", all.clone(), controls);
    assert_eq!(page["expansion"]["identifier"], expansion["identifier"]);
    assert_eq!(page["expansion"]["contains"][0]["code"], "child");
    for (op, value, total) in [("=", "false", 1), ("not-in", "true", 2)] {
        let (_, filtered) = post(
            "expand",
            json!({"system":system,"filter":[{"property":"group","op":op,"value":value}]}),
            vec![],
        );
        assert_eq!(filtered["expansion"]["total"], total);
        assert_eq!(filtered["expansion"]["contains"][0]["code"], "child");
    }
    for allowed in [true, false] {
        let (status, body) = post(
            "validate-code",
            all.clone(),
            vec![
                json!({"name":"coding","valueCoding":{"system":system,"code":"parent"}}),
                json!({"name":"abstract","valueBoolean":allowed}),
            ],
        );
        assert_eq!(status, 200, "{body}");
        assert!(body["parameter"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == allowed));
    }
}

#[test]
fn transient_language_precedence_and_unsupported_extensions() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:lang","caseSensitive":true,"content":"complete","status":"active","language":"en","concept":[{"code":"1","display":"Tree","designation":[{"language":"de","value":"Baum"},{"language":"fr","value":"Arbre"}]}]});
    let post = |extension: Option<&str>, explicit: Option<&str>| {
        let mut vs = json!({"resourceType":"ValueSet","url":"urn:trees","status":"active","language":"en","compose":{"include":[{"system":"urn:lang"}]}});
        if let Some(name) = extension {
            vs["compose"]["extension"] = json!([{"url":"http://hl7.org/fhir/StructureDefinition/valueset-expansion-parameter","extension":[{"url":"name","valueCode":name},{"url":"value","valueCode":"fr"}]}]);
        }
        let mut items = vec![
            json!({"name":"includeDesignations","valueBoolean":true}),
            json!({"name":"url","valueUri":"urn:trees"}),
            json!({"name":"tx-resource","resource":vs}),
            json!({"name":"tx-resource","resource":cs}),
        ];
        if let Some(lang) = explicit {
            items.push(json!({"name":"displayLanguage","valueCode":lang}));
        }
        let response = agent
            .post(format!("{base}/ValueSet/$expand"))
            .header("Content-Type", "application/fhir+json")
            .header("Accept-Language", "de")
            .send(operation_parameters(items))
            .unwrap();
        let body: Value =
            serde_json::from_str(&response.into_body().read_to_string().unwrap()).unwrap();
        body
    };
    for (ext, explicit, display) in [
        (None, None, "Baum"),
        (None, Some("de,*; q=0"), "Baum"),
        (Some("displayLanguage"), None, "Arbre"),
        (Some("displayLanguage"), Some("en"), "Tree"),
    ] {
        let out = post(ext, explicit);
        assert_eq!(out["expansion"]["contains"][0]["display"], display, "{out}");
    }
    let strict = post(None, Some("es, *;q=0"));
    let member = &strict["expansion"]["contains"][0];
    assert!(member.get("display").is_none());
    assert_eq!(member["designation"][0]["value"], "Tree");
    assert_eq!(
        post(None, Some("es, *;q=2"))["resourceType"],
        "OperationOutcome"
    );
    assert_eq!(
        post(Some("unsupported"), None)["resourceType"],
        "OperationOutcome"
    );
}

#[test]
fn transient_fragment_never_confirms_an_absent_code() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let post = |compose: Value, op: &str, inputs: Vec<Value>| {
        let cs = json!({"resourceType":"CodeSystem","url":"urn:partial","content":"fragment","status":"active","caseSensitive":true,"concept":[{"code":"x"}]});
        let vs = json!({"resourceType":"ValueSet","url":"urn:visible","status":"active","compose":compose});
        let mut entries = vec![
            json!({"name":"url","valueUri":"urn:visible"}),
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"tx-resource","resource":vs}),
        ];
        entries.extend(inputs);
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(entries),
        )
    };
    let all = json!({"include":[{"system":"urn:partial"}]});
    let (status, body) = post(all.clone(), "expand", vec![]);
    assert_eq!(status, 200, "{body}");
    let annotations = body["expansion"]["extension"].as_array().unwrap();
    assert!(annotations.iter().any(|e| e["url"]
        == "http://hl7.org/fhir/StructureDefinition/valueset-unclosed"
        && e["valueBoolean"] == true));
    assert!(annotations.iter().any(|e| e["valueString"]
        .as_str()
        .is_some_and(|v| v.contains("urn:partial"))));
    assert!(body["expansion"]["parameter"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "used-fragment" && p["valueUri"] == "urn:partial"));
    let coding =
        |code: &str| json!({"name":"coding","valueCoding":{"system":"urn:partial","code":code}});
    let (_, known) = post(all.clone(), "validate-code", vec![coding("x")]);
    assert!(known["parameter"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == true));
    let concept = json!({"name":"codeableConcept","valueCodeableConcept":{"coding":[{"system":"urn:partial","code":"y"}]}});
    let code = json!({"name":"code","valueCode":"y"});
    let cases = [
        (
            vec![
                code.clone(),
                json!({"name":"system","valueUri":"urn:partial"}),
            ],
            "code",
        ),
        (
            vec![code, json!({"name":"inferSystem","valueBoolean":true})],
            "code",
        ),
        (vec![coding("y")], "Coding.code"),
        (vec![concept.clone()], "CodeableConcept.coding[0].code"),
        (
            vec![
                concept,
                json!({"name":"valueset-membership-only","valueBoolean":true}),
            ],
            "CodeableConcept.coding[0].code",
        ),
    ];
    let check = |unknown: &Value, path: &str| {
        assert_eq!(unknown["resourceType"], "OperationOutcome", "{unknown}");
        assert!(unknown.get("parameter").is_none());
        assert_eq!(unknown["issue"][0]["expression"][0], path);
        assert!(unknown["issue"][0]["diagnostics"]
            .as_str()
            .unwrap()
            .contains("fragment"));
    };
    let mut batch = vec![];
    for (inputs, path) in &cases {
        let (status, unknown) = post(all.clone(), "validate-code", inputs.clone());
        assert_eq!(status, 400);
        check(&unknown, path);
        batch.push(json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":inputs}}));
    }
    batch.push(json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":[coding("x")]}}));
    let (status, results) = post(all, "batch-validate-code", batch);
    assert_eq!(status, 200, "{results}");
    for (index, (_, path)) in cases.iter().enumerate() {
        check(&results["parameter"][index]["resource"], path);
    }
    assert_eq!(results["parameter"][cases.len()]["resource"], known);
    assert_eq!(
        post(
            json!({"include":[{"system":"urn:partial"}],"exclude":[{"system":"urn:partial"}]}),
            "expand",
            vec![]
        )
        .0,
        400
    );
}

#[test]
fn transient_translation_preserves_direction_and_rejects_unsafe_edges() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = |url: &str, code: &str| json!({"resourceType":"CodeSystem","url":url,"status":"active","content":"complete","caseSensitive":true,"concept":[{"code":code}]});
    let map = json!({"resourceType":"ConceptMap","url":"urn:map","version":"1","status":"active","group":[{"source":"urn:from","target":"urn:to","element":[{"code":"a","target":[{"code":"b","equivalence":"narrower"}]}]}]});
    let post = |reverse: bool, maps: Vec<Value>| {
        let mut params = vec![
            json!({"name":"sourceSystem","valueUri":"urn:from"}),
            json!({"name":"targetSystem","valueUri":"urn:to"}),
            if reverse {
                json!({"name":"targetCode","valueCode":"b"})
            } else {
                json!({"name":"sourceCode","valueCode":"a"})
            },
        ];
        for r in maps
            .into_iter()
            .chain([cs("urn:from", "a"), cs("urn:to", "b")])
        {
            params.push(json!({"name":"tx-resource","resource":r}));
        }
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ConceptMap/$translate"),
            &operation_parameters(params),
        )
    };
    for reverse in [false, true] {
        let (status, result) = post(reverse, vec![map.clone()]);
        assert_eq!(status, 200, "{result}");
        let parts = result["parameter"][0]["part"].as_array().unwrap();
        assert!(parts
            .iter()
            .any(|p| p["name"] == "concept" && p["valueCoding"]["code"] == "b"));
        assert!(parts.iter().any(|p| p["valueCode"] == "narrower"));
        assert_eq!(
            parts
                .iter()
                .any(|p| p["name"] == "source" && p["valueCoding"]["code"] == "a"),
            reverse
        );
    }
    assert_eq!(post(false, vec![map.clone(), map.clone()]).0, 400);
    let mut conditional = map.clone();
    conditional["group"][0]["element"][0]["target"][0]["dependsOn"] =
        json!([{"property":"urn:condition","value":"required"}]);
    assert_eq!(post(false, vec![conditional]).0, 400);
    let mut scoped = map;
    scoped["sourceUri"] = json!("urn:empty");
    let empty = json!({"resourceType":"ValueSet","url":"urn:empty","status":"active","compose":{"include":[{"system":"urn:from"}],"exclude":[{"system":"urn:from"}]}});
    assert_eq!(post(true, vec![scoped, empty]).0, 400);
}

#[test]
fn transient_inline_fragments_are_private_to_the_owner() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:letters","content":"complete","status":"active","caseSensitive":true,"concept":[{"code":"a"},{"code":"b"}]});
    let child = json!({"resourceType":"ValueSet","id":"one","status":"active","compose":{"include":[{"system":"urn:letters","concept":[{"code":"b"}]}]}});
    let mut vs = json!({"resourceType":"ValueSet","status":"active","contained":[child],"compose":{"include":[{"valueSet":["#one"]}]}});
    let post = |v: &Value| {
        let entries = vec![
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"valueSet","resource":v}),
        ];
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$expand"),
            &operation_parameters(entries),
        )
    };
    let (status, body) = post(&vs);
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["expansion"]["total"], 1);
    assert_eq!(body["expansion"]["contains"][0]["code"], "b");
    vs["contained"] = json!([child, child]);
    assert_eq!(post(&vs).0, 400);
    vs.as_object_mut().unwrap().remove("contained");
    assert_eq!(post(&vs).0, 400);
}

#[test]
fn transient_historical_designations_cannot_become_the_preferred_display() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let status = |s: &str| json!([{"url":"http://hl7.org/fhir/StructureDefinition/structuredefinition-standards-status","valueCode":s}]);
    let cs = json!({"resourceType":"CodeSystem","url":"urn:terms","status":"active","content":"complete","language":"en","caseSensitive":true,"concept":[{"code":"x","display":"Current","extension":status("deprecated"),"designation":[{"language":"es","value":"Anterior","extension":status("withdrawn")}]}]});
    let post = |path: &str, mut entries: Vec<Value>| {
        entries.push(json!({"name":"tx-resource","resource":cs}));
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/{path}"),
            &operation_parameters(entries),
        )
    };
    let (http, result) = post(
        "CodeSystem/$validate-code",
        vec![
            json!({"name":"coding","valueCoding":{"system":"urn:terms","code":"x","display":"Anterior"}}),
        ],
    );
    assert_eq!(http, 200, "{result}");
    let parts = result["parameter"].as_array().unwrap();
    assert!(parts
        .iter()
        .any(|p| p["name"] == "display" && p["valueString"] == "Current"));
    assert!(parts
        .iter()
        .any(|p| p["name"] == "status" && p["valueCode"] == "deprecated"));
    assert!(result.to_string().contains("INACTIVE_DISPLAY_FOUND"));
    let (_, exp) = post(
        "ValueSet/$expand",
        vec![
            json!({"name":"url","valueUri":"urn:set"}),
            json!({"name":"tx-resource","resource":{"resourceType":"ValueSet","status":"active","url":"urn:set","compose":{"include":[{"system":"urn:terms"}]}}}),
            json!({"name":"includeDesignations","valueBoolean":true}),
            json!({"name":"displayLanguage","valueCode":"es"}),
        ],
    );
    let item = &exp["expansion"]["contains"][0];
    assert_eq!(item["display"], "Current");
    assert_eq!(item["designation"][0]["extension"], status("withdrawn"));
    let (http, bad) = post(
        "CodeSystem/$validate-code",
        vec![
            json!({"name":"coding","valueCoding":{"system":"urn:extra","code":"x"}}),
            json!({"name":"tx-resource","resource":{"resourceType":"CodeSystem","status":"active","url":"urn:extra","content":"supplement","supplements":"urn:terms"}}),
        ],
    );
    assert_eq!(http, 200, "{bad}");
    assert!(bad["parameter"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == false));
    assert!(bad.to_string().contains("CODESYSTEM_CS_NO_SUPPLEMENT"));
}

#[test]
fn transient_code_system_operations_use_only_the_selected_definition() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:tree","version":"1","name":"Tree","status":"active","content":"complete","caseSensitive":true,"language":"en","concept":[{"code":"root","concept":[{"code":"leaf","display":"Leaf","definition":"Terminal node"}]}]});
    let post = |op: &str, code: &str, version: &str| {
        let entries = vec![
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"coding","valueCoding":{"system":"urn:tree","code":code,"version":version}}),
        ];
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/CodeSystem/${op}"),
            &operation_parameters(entries),
        )
    };
    let (status, body) = post("lookup", "leaf", "1");
    assert_eq!(status, 200, "{body}");
    let parts = body["parameter"].as_array().unwrap();
    assert!(parts
        .iter()
        .any(|p| p["name"] == "definition" && p["valueString"] == "Terminal node"));
    assert!(parts.iter().any(|p| p["name"] == "property"
        && p["part"][0]["valueCode"] == "parent"
        && p["part"][1]["valueCode"] == "root"));
    assert_eq!(post("lookup", "leaf", "2").0, 400);
    assert_eq!(post("lookup", "unknown", "1").0, 404);
    for (code, expected) in [("leaf", true), ("unknown", false)] {
        let (status, body) = post("validate-code", code, "1");
        assert_eq!(status, 200, "{body}");
        assert!(body["parameter"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == expected));
        assert!(!body.to_string().contains("not-in-vs"));
    }
}

#[test]
fn transient_unpaged_expansion_never_returns_a_partial_set() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let post = |size: usize, mut entries: Vec<Value>| {
        let codes = (0..size)
            .map(|i| json!({"code":format!("x{i}"),"definition":format!("Definition {i}")}))
            .collect::<Vec<_>>();
        entries.extend([json!({"name":"url","valueUri":"urn:set"}),json!({"name":"tx-resource","resource":{"resourceType":"ValueSet","url":"urn:set","status":"active","compose":{"include":[{"system":"urn:items"}]}}}),json!({"name":"tx-resource","resource":{"resourceType":"CodeSystem","url":"urn:items","caseSensitive":true,"content":"complete","status":"active","concept":codes}})]);
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$expand"),
            &operation_parameters(entries),
        )
    };
    let (status, full) = post(1000, vec![]);
    assert_eq!(status, 200);
    assert_eq!(
        full["expansion"]["contains"].as_array().unwrap().len(),
        1000
    );
    let (status, refused) = post(1001, vec![]);
    assert_eq!(status, 403);
    assert_eq!(refused["issue"][0]["code"], "too-costly");
    assert!(refused.get("expansion").is_none());
    let (status, last) = post(
        1001,
        vec![
            json!({"name":"count","valueInteger":1}),
            json!({"name":"offset","valueInteger":1000}),
            json!({"name":"property","valueString":"definition"}),
        ],
    );
    assert_eq!(status, 200);
    assert_eq!(last["expansion"]["total"], 1001);
    assert_eq!(
        last["expansion"]["contains"][0]["extension"][0]["extension"][1]["valueString"],
        "Definition 1000"
    );
}

#[test]
fn transient_whole_value_filters_agree_and_reject_malformed_constraints() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:labels","status":"active","caseSensitive":true,"content":"complete","property":[{"code":"tag","type":"code","uri":"urn:tag"}],"concept":[{"code":"a1","property":[{"code":"tag","valueCode":"red"}]},{"code":"a12","property":[{"code":"tag","valueCode":"reddish"}]},{"code":"b"}]});
    let post = |filters: Value, code: Option<&str>| {
        let vs = json!({"resourceType":"ValueSet","url":"urn:filtered","status":"active","compose":{"include":[{"system":"urn:labels","filter":filters}]}});
        let mut entries = vec![
            json!({"name":"url","valueUri":"urn:filtered"}),
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"tx-resource","resource":vs}),
        ];
        let operation = if let Some(code) = code {
            entries
                .push(json!({"name":"coding","valueCoding":{"system":"urn:labels","code":code}}));
            "validate-code"
        } else {
            "expand"
        };
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${operation}"),
            &operation_parameters(entries),
        )
    };
    let filter = json!({"property":"code","op":"regex","value":"a[0-9]|b"});
    for op in ["=", "regex"] {
        let filters = json!([filter,{"property":"tag","op":op,"value":"red"}]);
        let (status, page) = post(filters.clone(), None);
        assert_eq!(status, 200, "{page}");
        assert_eq!(page["expansion"]["total"], 1);
        assert_eq!(page["expansion"]["contains"][0]["code"], "a1");
        for (code, expected) in [("a1", true), ("a12", false), ("b", false)] {
            let (_, body) = post(filters.clone(), Some(code));
            assert!(body["parameter"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "result" && p["valueBoolean"] == expected));
        }
    }
    let (_, body) = post(json!([filter,{"property":"tag","op":"="}]), None);
    assert_eq!(
        body["issue"][0]["expression"][0],
        "ValueSet.compose.include[0].filter[1]"
    );
    assert_eq!(
        post(json!([{"property":"code","op":"regex","value":"["}]), None).0,
        400
    );
    assert_eq!(post(json!(vec![filter; 17]), None).0, 403);
}

#[test]
fn transient_default_language_fallback_is_explicit() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:lang","status":"active","content":"complete","caseSensitive":true,"language":"en","concept":[{"code":"a","display":"Tree","designation":[{"language":"en","value":"Sapling"},{"language":"fr","value":"Arbre"}]}]});
    let vs = json!({"resourceType":"ValueSet","url":"urn:set","status":"active","compose":{"include":[{"system":"urn:lang"}]}});
    for (language, text, result, severity) in [
        ("de", "Tree", true, "information"),
        ("de", "Sapling", true, "information"),
        ("de", "Arbre", false, "error"),
        ("fr", "Tree", false, "error"),
    ] {
        let entries = vec![
            json!({"name":"url","valueUri":"urn:set"}),
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"tx-resource","resource":vs}),
            json!({"name":"displayLanguage","valueCode":language}),
            json!({"name":"codeableConcept","valueCodeableConcept":{"coding":[{"system":"urn:lang","code":"a","display":text}]}}),
        ];
        let (status, body) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$validate-code"),
            &operation_parameters(entries),
        );
        assert_eq!(status, 200, "{body}");
        let parts = body["parameter"].as_array().unwrap();
        assert!(parts
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == result));
        let issue = &parts.iter().find(|p| p["name"] == "issues").unwrap()["resource"]["issue"][0];
        assert_eq!(issue["severity"], severity);
        assert_eq!(issue["expression"][0], "CodeableConcept.coding[0].display");
    }
}

#[test]
fn transient_missing_dependency_never_uses_partial_membership() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:letters","version":"1","content":"complete","status":"active","caseSensitive":true,"concept":[{"code":"a","display":"Alpha"}]});
    for missing in [
        json!({"valueSet":["urn:missing"]}),
        json!({"system":"urn:letters","version":"2"}),
    ] {
        let vs = json!({"resourceType":"ValueSet","url":"urn:partial","status":"active","compose":{"include":[{"system":"urn:letters"}],"exclude":[missing]}});
        let mut entries = vec![
            json!({"name":"url","valueUri":"urn:partial"}),
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"tx-resource","resource":vs}),
        ];
        let post = |op: &str, params| {
            fhir_request(
                &agent,
                "POST",
                &format!("{base}/ValueSet/${op}"),
                &operation_parameters(params),
            )
        };
        let (status, error) = post("expand", entries.clone());
        assert!(matches!(status, 400 | 404));
        assert_eq!(error["resourceType"], "OperationOutcome");
        let coding = json!({"name":"coding","valueCoding":{"system":"urn:letters","version":"1","code":"a"}});
        let mut batch = entries.clone();
        batch.push(json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":[coding]}}));
        entries.push(coding);
        let (status, body) = post("validate-code", entries);
        assert_eq!(status, 200, "{body}");
        let (status, batched) = post("batch-validate-code", batch);
        assert_eq!(status, 200, "{batched}");
        assert_eq!(batched["parameter"][0]["resource"], body);
        let parts = body["parameter"].as_array().unwrap();
        assert!(parts
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == false));
        assert!(parts
            .iter()
            .any(|p| p["name"] == "issues" && p["resource"]["issue"][0]["code"] == "not-found"));
    }
}

#[test]
fn transient_unknown_system_preserves_the_failed_coding_path() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let post = |system: &str| {
        let params = vec![
            json!({"name":"url","valueUri":"urn:set"}),
            json!({"name":"tx-resource","resource":{"resourceType":"ValueSet","url":"urn:set","status":"active","compose":{"include":[{"system":"urn:known"}]}}}),
            json!({"name":"tx-resource","resource":{"resourceType":"CodeSystem","url":"urn:known","status":"active","caseSensitive":true,"content":"complete","concept":[{"code":"x"}]}}),
            json!({"name":"codeableConcept","valueCodeableConcept":{"coding":[{"system":"urn:known","code":"x"},{"system":system,"code":"x"}]}}),
        ];
        let (status, body) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$validate-code"),
            &operation_parameters(params),
        );
        assert_eq!(status, 200, "{body}");
        body
    };
    for (system, kind) in [("urn:missing", "not-found"), ("urn:set", "invalid-data")] {
        let body = post(system);
        let parts = body["parameter"].as_array().unwrap();
        assert!(parts
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == false));
        assert_eq!(
            parts
                .iter()
                .any(|p| p["name"] == "x-unknown-system" && p["valueCanonical"] == system),
            kind == "not-found"
        );
        let issues = parts.iter().find(|p| p["name"] == "issues").unwrap()["resource"]["issue"]
            .as_array()
            .unwrap();
        assert!(issues
            .iter()
            .any(|i| i["details"]["coding"][0]["code"] == kind
                && i["expression"][0] == "CodeableConcept.coding[1].system"));
    }
}

#[test]
fn transient_full_validation_checks_alternatives_outside_the_composition() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = |system: &str| json!({"resourceType":"CodeSystem","url":system,"version":"1","status":"active","content":"complete","caseSensitive":true,"concept":[{"code":"ok","display":"Valid"}]});
    let vs = json!({"resourceType":"ValueSet","url":"urn:one","status":"active","compose":{"include":[{"system":"urn:a"}]}});
    for (code, display, bad_field) in [
        ("ok", "Valid", None),
        ("unknown", "Valid", Some("code")),
        ("ok", "Wrong", Some("display")),
    ] {
        let cc = json!({"coding":[{"system":"urn:a","code":"ok"},{"system":"urn:b","code":code,"display":display}]});
        let params = vec![
            json!({"name":"url","valueUri":"urn:one"}),
            json!({"name":"tx-resource","resource":vs}),
            json!({"name":"tx-resource","resource":cs("urn:a")}),
            json!({"name":"tx-resource","resource":cs("urn:b")}),
            json!({"name":"codeableConcept","valueCodeableConcept":cc}),
        ];
        let (http, out) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$validate-code"),
            &operation_parameters(params),
        );
        assert_eq!(http, 200, "{out}");
        let parts = out["parameter"].as_array().unwrap();
        assert!(
            parts
                .iter()
                .any(|p| p["name"] == "result" && p["valueBoolean"] == bad_field.is_none()),
            "{out}"
        );
        if let Some(field) = bad_field {
            let errors = parts.iter().find(|p| p["name"] == "issues").unwrap()["resource"]["issue"]
                .as_array()
                .unwrap();
            assert!(errors.iter().any(|i| i["severity"] == "error"
                && i["expression"][0] == format!("CodeableConcept.coding[1].{field}")));
        }
    }
}

#[test]
fn transient_membership_only_keeps_coding_identity_and_version() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let post = |subject: Value, membership: bool| {
        let cs = json!({"resourceType":"CodeSystem","url":"urn:a","version":"1","status":"active","caseSensitive":true,"content":"complete","concept":[{"code":"x","display":"Correct"}]});
        let vs = json!({"resourceType":"ValueSet","url":"urn:test","status":"active","compose":{"include":[{"system":"urn:a","version":"1"}]}});
        let params = vec![
            json!({"name":"url","valueUri":"urn:test"}),
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"tx-resource","resource":vs}),
            json!({"name":"valueset-membership-only","valueBoolean":membership}),
            subject,
        ];
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$validate-code"),
            &operation_parameters(params),
        )
    };
    let single = json!({"name":"coding","valueCoding":{"code":"x"}});
    let (status, missing) = post(single.clone(), false);
    assert_eq!(status, 200, "{missing}");
    assert!(missing.to_string().contains("Coding.code"));
    assert!(missing["parameter"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == false));
    assert_eq!(post(single, true).0, 400);
    for (version, only, expected) in [("1", false, false), ("1", true, true), ("2", true, false)] {
        let cc = json!({"coding":[{"system":"urn:b","code":"x"},{"system":"urn:a","version":version,"code":"x","display":"Incorrect"}]});
        let (status, out) = post(
            json!({"name":"codeableConcept","valueCodeableConcept":cc}),
            only,
        );
        assert_eq!(status, 200, "{out}");
        let parts = out["parameter"].as_array().unwrap();
        assert!(
            parts
                .iter()
                .any(|p| p["name"] == "result" && p["valueBoolean"] == expected),
            "{out}"
        );
        assert!(parts.iter().any(|p| p["valueCodeableConcept"] == cc));
        if only && !expected {
            assert!(out.to_string().contains("CodeableConcept.coding[1].code"));
        }
    }
}

#[test]
fn transient_validation_controls_require_unambiguous_membership() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let post = |code: &str, mut params: Vec<Value>| {
        let vs = json!({"resourceType":"ValueSet","url":"urn:both","status":"active","compose":{"include":[{"system":"urn:a"},{"system":"urn:b"}]}});
        params.extend([
            json!({"name":"url","valueUri":"urn:both"}),
            json!({"name":"tx-resource","resource":vs}),
            json!({"name":"code","valueCode":code}),
            json!({"name":"inferSystem","valueBoolean":true}),
        ]);
        for system in ["urn:a", "urn:b"] {
            let mut concepts = vec![json!({"code":"shared"})];
            if system == "urn:a" {
                concepts.push(json!({"code":"old","display":"Old","property":[{"code":"inactive","valueBoolean":true}]}));
            }
            params.push(json!({"name":"tx-resource","resource":{"resourceType":"CodeSystem","url":system,"status":"active","caseSensitive":true,"content":"complete","concept":concepts}}));
        }
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$validate-code"),
            &operation_parameters(params),
        )
    };
    let (status, ambiguous) = post("shared", vec![]);
    assert_eq!(status, 200, "{ambiguous}");
    let parts = ambiguous["parameter"].as_array().unwrap();
    assert!(parts.iter().all(|p| p["name"] != "system"));
    assert!(parts
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == false));
    assert!(ambiguous.to_string().contains("cannot-infer"));
    assert_eq!(
        post("old", vec![json!({"name":"system","valueUri":"urn:a"})]).0,
        400
    );
    for (active, lenient, expected) in [
        (false, false, false),
        (false, true, true),
        (true, true, false),
    ] {
        let (status, body) = post(
            "old",
            vec![
                json!({"name":"activeOnly","valueBoolean":active}),
                json!({"name":"lenient-display-validation","valueBoolean":lenient}),
                json!({"name":"display","valueString":"wrong"}),
            ],
        );
        assert_eq!(status, 200, "{body}");
        let params = body["parameter"].as_array().unwrap();
        assert!(params
            .iter()
            .any(|p| p["name"] == "system" && p["valueUri"] == "urn:a"));
        assert!(params
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == expected));
    }
    let (_, body) = post("missing", vec![]);
    assert!(body["parameter"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == false));
}

#[test]
fn transient_case_folding_is_system_scoped_and_unambiguous() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "urn:case";
    let cs = json!({"resourceType":"CodeSystem","url":system,"status":"active","content":"complete","caseSensitive":false,
        "concept":[{"code":"Root","concept":[{"code":"Child"},{"code":"Sibling"}]}]});
    let vs = json!({"resourceType":"ValueSet","url":"urn:letters","status":"active","compose":{
        "include":[{"system":system,"filter":[{"property":"concept","op":"descendent-of","value":"ROOT"}]}],
        "exclude":[{"system":system,"concept":[{"code":"sibling"}]}]}});
    let post = |cs: &Value, code: Option<&str>| {
        let mut params = vec![
            json!({"name":"url","valueUri":"urn:letters"}),
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"tx-resource","resource":vs}),
        ];
        let op = if let Some(code) = code {
            params.push(json!({"name":"coding","valueCoding":{"system":system,"code":code}}));
            "validate-code"
        } else {
            "expand"
        };
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(params),
        )
    };
    let (status, page) = post(&cs, None);
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["expansion"]["total"], 1);
    assert_eq!(page["expansion"]["contains"][0]["code"], "Child");
    for (code, canonical, expected) in [("cHILD", "Child", true), ("SIBLING", "Sibling", false)] {
        let (_, body) = post(&cs, Some(code));
        let params = body["parameter"].as_array().unwrap();
        assert!(params
            .iter()
            .any(|p| p["name"] == "code" && p["valueCode"] == code));
        assert!(params
            .iter()
            .any(|p| p["name"] == "normalized-code" && p["valueCode"] == canonical));
        assert!(params
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == expected));
    }
    let mut ambiguous = cs.clone();
    ambiguous["concept"]
        .as_array_mut()
        .unwrap()
        .push(json!({"code":"child"}));
    assert_eq!(post(&ambiguous, None).0, 400);
    let mut exact = cs;
    exact["caseSensitive"] = json!(true);
    assert_eq!(post(&exact, None).0, 400);
}

#[test]
fn transient_search_filters_members_before_paging() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:local","content":"complete","status":"active","caseSensitive":true,"concept":[
        {"code":"a","display":"Other"},{"code":"b","display":"Test result"},{"code":"c","designation":[{"language":"en","value":"Test report"}]},{"code":"test-d"},{"code":"test-excluded"}]});
    let vs = json!({"resourceType":"ValueSet","url":"urn:results","status":"draft","compose":{"include":[{"system":"urn:local"}],"exclude":[{"system":"urn:local","concept":[{"code":"test-excluded"}]}]}});
    let post = |text: &str, offset: usize, count: usize| {
        let params = vec![
            json!({"name":"url","valueUri":"urn:results"}),
            json!({"name":"tx-resource","resource":cs}),
            json!({"name":"tx-resource","resource":vs}),
            json!({"name":"filter","valueString":text}),
            json!({"name":"offset","valueInteger":offset}),
            json!({"name":"count","valueInteger":count}),
        ];
        let (status, body) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$expand"),
            &operation_parameters(params),
        );
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "draft");
        body
    };
    let page = post("TEST", 1, 1);
    assert_eq!(page["expansion"]["total"], 3);
    assert_eq!(page["expansion"]["contains"][0]["code"], "c");
    let totals = post("test", 0, 0);
    assert!(totals["expansion"].get("contains").is_none());
    assert_eq!(
        totals["expansion"]["identifier"],
        page["expansion"]["identifier"]
    );
    let empty = post("excluded", 0, 5);
    assert_eq!(empty["expansion"]["total"], 0);
    assert_ne!(
        empty["expansion"]["identifier"],
        page["expansion"]["identifier"]
    );
}

#[test]
fn transient_supplements_are_additive_and_version_bound() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:base","version":"1","language":"en","status":"active","caseSensitive":true,"content":"complete","concept":[{"code":"x","display":"Tree"}]});
    let vs = json!({"resourceType":"ValueSet","url":"urn:trees","status":"active","compose":{"include":[{"system":"urn:base"}]}});
    let supplement = json!({"resourceType":"CodeSystem","status":"active","url":"urn:extra","version":"2","content":"supplement","supplements":"urn:base|1","property":[{"code":"score","type":"integer","uri":"urn:score"}],"concept":[{"code":"x","designation":[{"language":"de","value":"Baum"}],"property":[{"code":"score","valueInteger":12}]}]});
    let post = |op: &str, s: &Value| {
        let mut params = vec![
            json!({"name":"url","valueUri":"urn:trees"}),
            json!({"name":"useSupplement","valueCanonical":"urn:extra|2"}),
            json!({"name":"displayLanguage","valueCode":"de"}),
        ];
        for r in [&cs, &vs, s] {
            params.push(json!({"name":"tx-resource","resource":r}));
        }
        params.push(if op == "expand" {
            json!({"name":"property","valueString":"score"})
        } else {
            json!({"name":"coding","valueCoding":{"system":"urn:base","code":"x","display":"Baum"}})
        });
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(params),
        )
    };
    let (status, body) = post("expand", &supplement);
    assert_eq!(status, 200, "{body}");
    let member = &body["expansion"]["contains"][0];
    assert_eq!(member["display"], "Baum");
    assert_eq!(member["extension"][0]["extension"][1]["valueInteger"], 12);
    let (_, checked) = post("validate-code", &supplement);
    assert!(checked["parameter"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == true));
    for (path, value) in [
        ("/supplements", "urn:base|0"),
        ("/concept/0/code", "new"),
        ("/property/0/code", "inactive"),
    ] {
        let mut bad = supplement.clone();
        *bad.pointer_mut(path).unwrap() = json!(value);
        assert_eq!(post("validate-code", &bad).0, 400);
    }
}

#[test]
fn transient_deprecation_warns_without_removing_membership() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = json!({"resourceType":"CodeSystem","url":"urn:status","status":"draft","caseSensitive":true,"content":"complete","concept":[{"code":"old"}]});
    let vs = json!({"resourceType":"ValueSet","url":"urn:old","status":"active","compose":{"include":[{"system":"urn:status","concept":[{"code":"old","extension":[{"url":"http://hl7.org/fhir/StructureDefinition/valueset-deprecated","valueCode":"true"}]}]}]}});
    let entries = vec![
        json!({"name":"url","valueUri":"urn:old"}),
        json!({"name":"tx-resource","resource":cs}),
        json!({"name":"tx-resource","resource":vs}),
        json!({"name":"coding","valueCoding":{"system":"urn:status","code":"old"}}),
    ];
    let (status, expanded) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/ValueSet/$expand"),
        &operation_parameters(entries[..3].to_vec()),
    );
    assert_eq!(status, 200, "{expanded}");
    assert_eq!(
        expanded["expansion"]["contains"][0]["extension"],
        vs["compose"]["include"][0]["concept"][0]["extension"]
    );
    let (status, out) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/ValueSet/$validate-code"),
        &operation_parameters(entries),
    );
    assert_eq!(status, 200, "{out}");
    let parts = out["parameter"].as_array().unwrap();
    assert!(parts
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == true));
    let issues = parts.iter().find(|p| p["name"] == "issues").unwrap()["resource"]["issue"]
        .as_array()
        .unwrap();
    for (level, word) in [("warning", "deprecated"), ("information", "draft")] {
        assert!(issues.iter().any(
            |i| i["severity"] == level && i["details"]["text"].as_str().unwrap().contains(word)
        ));
    }
}

#[test]
fn transient_core_imports_respect_supplied_identities_and_versions() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let canonical = "http://hl7.org/fhir/ValueSet/administrative-gender";
    let system = "http://hl7.org/fhir/administrative-gender";
    let expand = |import: &str, extra: Option<Value>| {
        let vs = json!({"resourceType":"ValueSet","url":"urn:test:subset","status":"active","compose":{"include":[{"valueSet":[import]}],"exclude":[{"system":system,"concept":[{"code":"unknown"}]}]}});
        let mut params = vec![
            json!({"name":"url","valueUri":"urn:test:subset"}),
            json!({"name":"tx-resource","resource":vs}),
        ];
        if let Some(r) = extra {
            params.push(json!({"name":"tx-resource","resource":r}));
        }
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$expand"),
            &operation_parameters(params),
        )
    };
    let (status, result) = expand(canonical, None);
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["expansion"]["total"], 3);
    assert!(!codes(&result).iter().any(|c| c == "unknown"));
    assert_ne!(expand(&format!("{canonical}|9.9"), None).0, 200);
    let shadow = json!({"resourceType":"CodeSystem","status":"active","url":system,"version":"9.9","caseSensitive":true,"content":"complete","concept":[{"code":"x"}]});
    assert_ne!(expand(canonical, Some(shadow)).0, 200);
    let (status, result) = expand(canonical, None);
    assert_eq!(status, 200);
    assert_eq!(result["expansion"]["total"], 3);
}

#[test]
fn transient_whole_release_difference_can_be_version_specific() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "urn:test:editions";
    let release = |version: &str, extra: &str| json!({"resourceType":"CodeSystem","url":system,"version":version,"status":"active","content":"complete","caseSensitive":true,"concept":[{"code":"common"},{"code":extra}]});
    for (explicit, expected) in [(false, 1), (true, 2)] {
        let mut vs = json!({"resourceType":"ValueSet","url":"urn:test:diff","status":"active","compose":{"include":[{"system":system,"version":"2.0.0"}],"exclude":[{"system":system,"version":"1.0.0"}]}});
        if explicit {
            vs["compose"]["extension"] = json!([{"url":"http://hl7.org/fhir/StructureDefinition/valueset-expansion-parameter","extension":[{"url":"name","valueCode":"versionsMatch"},{"url":"value","valueString":"false"}]}]);
        }
        let mut params = vec![json!({"name":"url","valueUri":"urn:test:diff"})];
        for r in [vs, release("1.0.0", "old"), release("2.0.0", "new")] {
            params.push(json!({"name":"tx-resource","resource":r}));
        }
        let (status, result) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$expand"),
            &operation_parameters(params),
        );
        assert_eq!(status, 200, "{result}");
        assert_eq!(result["expansion"]["total"], expected);
        assert!(codes(&result).iter().any(|c| c == "new"));
    }
}

#[test]
fn transient_merge_is_explicit_and_exclusions_stay_in_system() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let cs = |system: &str, v: &str| json!({"resourceType":"CodeSystem","url":system,"status":"active","caseSensitive":true,"content":"complete","version":v,"concept":[{"code":"x","display":v}]});
    for (merge, exclude, count) in [
        (false, true, 2),
        (true, true, 1),
        (true, false, 2),
        (false, false, 3),
    ] {
        let mut vs = json!({"resourceType":"ValueSet","url":"urn:merged","status":"active","compose":{
            "extension":[{"url":"http://hl7.org/fhir/StructureDefinition/valueset-expansion-parameter","extension":[{"url":"name","valueCode":"versionsMatch"},{"url":"value","valueString":merge.to_string()}]}],
            "include":[{"system":"urn:a","version":"1.9.0"},{"system":"urn:a","version":"1.10.0"},{"system":"urn:b"}]}});
        if exclude {
            vs["compose"]["exclude"] = json!([{"system":"urn:a","version":"1.9.0"}]);
        }
        let mut params = vec![json!({"name":"url","valueUri":"urn:merged"})];
        for r in [
            vs,
            cs("urn:a", "1.10.0"),
            cs("urn:a", "1.9.0"),
            cs("urn:b", "1.0.0"),
        ] {
            params.push(json!({"name":"tx-resource","resource":r}));
        }
        let (status, body) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$expand"),
            &operation_parameters(params),
        );
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["expansion"]["total"], count);
        let entries = body["expansion"]["contains"].as_array().unwrap();
        assert_eq!(entries.last().unwrap()["system"], "urn:b");
        if count >= 2 {
            assert_eq!(entries[0]["version"], "1.10.0");
        }
        if count == 3 {
            assert_eq!(entries[1]["version"], "1.9.0");
        }
    }
}

#[test]
fn transient_overloaded_codes_keep_versions_and_alternatives_separate() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "urn:overloaded";
    let cs = |version: &str, display: &str| json!({"resourceType":"CodeSystem","url":system,"version":version,"status":"active","caseSensitive":true,"content":"complete","versionAlgorithmCoding":{"system":"http://hl7.org/fhir/version-algorithm","code":"semver"},"concept":[{"code":"x","display":display}]});
    let vs = |version: &str, compose: Value| json!({"resourceType":"ValueSet","url":"urn:versions","version":version,"status":"active","compose":compose});
    let selected = vs(
        "1.0.0",
        json!({"include":[{"system":system,"version":"1.9.0"},{"system":system,"version":"1.10.0"}],"exclude":[{"system":system,"version":"1.9.0","concept":[{"code":"x"}]}]}),
    );
    let latest = vs(
        "2.0.0",
        json!({"include":[{"system":system,"version":"1.x.x"}]}),
    );
    let post = |op: &str, mut extra: Vec<Value>| {
        extra.push(json!({"name":"url","valueUri":"urn:versions"}));
        for resource in [
            selected.clone(),
            latest.clone(),
            cs("1.10.0", "New"),
            cs("1.9.0", "Old"),
        ] {
            extra.push(json!({"name":"tx-resource","resource":resource}));
        }
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(extra),
        )
    };
    let pin = json!({"name":"default-valueset-version","valueCanonical":"urn:versions|1.0.0"});
    let (status, missing) = post(
        "expand",
        vec![json!({"name":"valueSetVersion","valueString":"3.0.0"})],
    );
    assert_eq!(status, 404);
    assert_eq!(
        missing["issue"][0]["details"]["coding"][0]["code"],
        "not-found"
    );
    assert!(missing["issue"][0]["details"]["text"]
        .as_str()
        .unwrap()
        .contains("urn:versions|3.0.0"));
    let check = json!({"name":"check-system-version","valueCanonical":"urn:overloaded|1.8.x"});
    let (status, refused) = post("expand", vec![check.clone()]);
    assert_eq!(status, 400);
    assert_eq!(
        refused["issue"][0]["details"]["coding"][0]["code"],
        "version-error"
    );
    let (status, checked) = post(
        "validate-code",
        vec![
            check,
            json!({"name":"codeableConcept","valueCodeableConcept":{"coding":[{"system":system,"version":"1.8.0","code":"x"}]}}),
        ],
    );
    assert_eq!(status, 200, "{checked}");
    let parts = checked["parameter"].as_array().unwrap();
    assert!(parts
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == false));
    assert!(parts
        .iter()
        .any(|p| p["name"] == "x-caused-by-unknown-system"
            && p["valueCanonical"] == "urn:overloaded|1.8.0"));
    let issues = parts.iter().find(|p| p["name"] == "issues").unwrap()["resource"]["issue"]
        .as_array()
        .unwrap();
    for kind in ["not-found", "vs-invalid", "version-error"] {
        assert!(issues
            .iter()
            .any(|i| i["details"]["coding"][0]["code"] == kind
                && i["expression"][0]
                    .as_str()
                    .unwrap()
                    .starts_with("CodeableConcept.coding[0].")));
    }
    let (status, page) = post("expand", vec![pin.clone()]);
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["expansion"]["total"], 1);
    assert_eq!(page["expansion"]["contains"][0]["version"], "1.10.0");
    let (_, latest) = post("expand", vec![]);
    assert_eq!(latest["version"], "2.0.0");
    assert_eq!(latest["expansion"]["contains"][0]["display"], "New");
    let old = json!({"system":system,"version":"1.9.0","code":"x","display":"Old"});
    let (_, historical) = post(
        "validate-code",
        vec![json!({"name":"coding","valueCoding":old})],
    );
    let outcome = historical["parameter"].as_array().unwrap();
    assert!(outcome
        .iter()
        .any(|p| p["name"] == "result" && p["valueBoolean"] == true));
    assert!(outcome
        .iter()
        .any(|p| p["name"] == "display" && p["valueString"] == "Old"));
    let new = json!({"system":system,"version":"1.10.0","code":"x","display":"New"});
    let unknown = json!({"system":system,"code":"missing"});
    for (codings, index) in [(json!([new, unknown]), 1), (json!([unknown, new]), 0)] {
        let (status, body) = post(
            "validate-code",
            vec![
                pin.clone(),
                json!({"name":"codeableConcept","valueCodeableConcept":{"coding":codings}}),
            ],
        );
        assert_eq!(status, 200, "{body}");
        let parts = body["parameter"].as_array().unwrap();
        assert!(parts
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == false));
        assert!(parts
            .iter()
            .any(|p| p["name"] == "code" && p["valueCode"] == "x"));
        let issues = parts.iter().find(|p| p["name"] == "issues").unwrap()["resource"]["issue"]
            .as_array()
            .unwrap();
        assert!(issues.iter().any(|i| i["severity"] == "error"
            && i["expression"][0] == format!("CodeableConcept.coding[{index}].code")));
    }
    for (codings, valid) in [
        (json!([old]), false),
        (json!([old, new]), true),
        (json!([new, old]), true),
    ] {
        let cc = json!({"coding":codings});
        let (status, body) = post(
            "validate-code",
            vec![
                pin.clone(),
                json!({"name":"codeableConcept","valueCodeableConcept":cc}),
            ],
        );
        assert_eq!(status, 200, "{body}");
        let parts = body["parameter"].as_array().unwrap();
        assert!(parts
            .iter()
            .any(|p| p["name"] == "result" && p["valueBoolean"] == valid));
        assert!(parts
            .iter()
            .any(|p| p["name"] == "codeableConcept" && p["valueCodeableConcept"] == cc));
        if valid {
            assert!(parts
                .iter()
                .any(|p| p["name"] == "version" && p["valueString"] == "1.10.0"));
        }
    }
    assert_eq!(
        post(
            "validate-code",
            vec![
                json!({"name":"codeableConcept","valueCodeableConcept":{"coding":[new]}}),
                json!({"name":"coding","valueCoding":old})
            ]
        )
        .0,
        400
    );
}

#[test]
fn batch_validation_preserves_positions_and_rejects_selector_overrides() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let post = |route: &str, entries| {
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${route}"),
            &operation_parameters(entries),
        )
    };
    let selector = json!({"name":"url","valueUri":"http://snomed.info/sct?fhir_vs=ecl/<<73211009"});
    let item = |code: &str| json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":[{"name":"code","valueCode":code},{"name":"system","valueCanonical":"http://snomed.info/sct"}]}});
    let mut bad = item("46635009");
    bad["resource"]["parameter"][0] = selector.clone();
    let entries = vec![selector.clone(), item("46635009"), bad, item("22298006")];
    for route in ["batch-validate-code", "batch-validate"] {
        let (status, result) = post(route, entries.clone());
        assert_eq!(status, 200, "{result}");
        let rows = result["parameter"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["resource"]["parameter"][0]["valueBoolean"], true);
        assert_eq!(rows[1]["resource"]["resourceType"], "OperationOutcome");
        assert_eq!(rows[2]["resource"]["parameter"][0]["valueBoolean"], false);
    }
    assert_eq!(post("batch-validate-code", vec![selector.clone()]).0, 400);
    let mut too_many = vec![item("46635009"); 101];
    too_many.push(selector);
    assert_eq!(post("batch-validate-code", too_many).0, 400);
}

#[test]
fn batch_resources_are_explicit_and_request_local() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "https://example.org/letters";
    let url = "https://example.org/vowels";
    let post = |entries| {
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$batch-validate-code"),
            &operation_parameters(entries),
        )
    };
    let selector = json!({"name":"url","valueUri":url});
    let cs = json!({"name":"tx-resource","resource":{"resourceType":"CodeSystem","url":system,"caseSensitive":true,"status":"active","content":"complete","concept":[{"code":"a","display":"A"},{"code":"b","display":"B"}]}});
    let vs = json!({"name":"tx-resource","resource":{"resourceType":"ValueSet","url":url,"status":"active","compose":{"include":[{"system":system,"concept":[{"code":"a"}]}]}}});
    let item = |code: &str| json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":[{"name":"coding","valueCoding":{"system":system,"code":code}}]}});
    let (status, body) = post(vec![
        cs.clone(),
        vs.clone(),
        selector.clone(),
        item("a"),
        item("b"),
    ]);
    assert_eq!(status, 200, "{body}");
    for (i, expected) in [true, false].iter().enumerate() {
        let result = body["parameter"][i]["resource"]["parameter"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "result")
            .unwrap();
        assert_eq!(&result["valueBoolean"], expected);
    }
    assert_eq!(post(vec![selector.clone(), item("a")]).0, 404);
    let mut unsupported = vs.clone();
    unsupported["resource"]["compose"]["exclude"] =
        json!([{"system":system,"filter":[{"op":"unsupported"}]}]);
    assert_eq!(
        post(vec![cs.clone(), unsupported, selector.clone(), item("a")]).0,
        400
    );
    assert_eq!(post(vec![cs.clone(), cs, vs, selector, item("a")]).0, 400);
}

#[test]
fn ecosystem_primitive_aliases_keep_uri_and_code_constraints() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let post = |path: &str, entries| {
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/{path}"),
            &operation_parameters(entries),
        )
    };
    let url = json!({"name":"url","valueUrl":"http://snomed.info/sct?fhir_vs=isa/73211009"});
    let (status, response) = post(
        "ValueSet/$expand",
        vec![
            url.clone(),
            json!({"name":"property","valueString":"ancestor"}),
        ],
    );
    assert_eq!(status, 200, "{response}");
    assert_eq!(response["expansion"]["total"], 3);
    assert_eq!(
        post(
            "ValueSet/$expand",
            vec![url, json!({"name":"property","valueString":" ancestor"})]
        )
        .0,
        400
    );
    let code = json!({"name":"code","valueCode":"22298006"});
    for (system, status) in [
        ("http://snomed.info/sct", 200),
        ("http://snomed.info/sct|bad", 400),
    ] {
        assert_eq!(
            post(
                "CodeSystem/$validate-code",
                vec![code.clone(), json!({"name":"url","valueCanonical":system})]
            )
            .0,
            status
        );
    }
    let (status, response) = post(
        "ValueSet/$validate-code",
        vec![
            code,
            json!({"name":"url","valueUri":"http://snomed.info/sct?fhir_vs=ecl/22298006"}),
            json!({"name":"systemVersion","valueCode":"wrong"}),
        ],
    );
    assert_eq!(status, 400);
    assert!(response.to_string().contains("wrong"), "{response}");
}

#[test]
fn post_parameters_enforce_r4_types_and_cardinalities() {
    let base = start_server_all();
    let agent = conformance_agent();
    let cases = [
        (
            "CodeSystem/$lookup",
            serde_json::json!({"name": "code", "valueString": "22298006"}),
            "must use `valueCode`",
        ),
        (
            "CodeSystem/$validate-code",
            serde_json::json!({"name": "url", "valueCode": "http://snomed.info/sct"}),
            "must use `valueUri`",
        ),
        (
            "CodeSystem/$subsumes",
            serde_json::json!({"name": "codeA", "valueInteger": 73211009}),
            "must use `valueCode`",
        ),
        (
            "ValueSet/$expand",
            serde_json::json!({"name": "count", "valueCode": "10"}),
            "must use `valueInteger`",
        ),
        (
            "ValueSet/$validate-code",
            serde_json::json!({"name": "systemVersion", "valueUri": "2026-01-01"}),
            "must use `valueString`",
        ),
        (
            "ConceptMap/$translate",
            serde_json::json!({"name": "reverse", "valueString": "false"}),
            "must use `valueBoolean`",
        ),
    ];
    for (path, entry, diagnostic) in cases {
        let body = operation_parameters(vec![entry]);
        let (status, outcome) = fhir_request(&agent, "POST", &format!("{base}/{path}"), &body);
        assert_refusal(status, &outcome, diagnostic, path);
        assert_eq!(
            outcome["issue"][0]["expression"][0],
            match path {
                "CodeSystem/$lookup" => "Parameters.parameter[0].valueString",
                "CodeSystem/$validate-code" => "Parameters.parameter[0].valueCode",
                "CodeSystem/$subsumes" => "Parameters.parameter[0].valueInteger",
                "ValueSet/$expand" => "Parameters.parameter[0].valueCode",
                "ValueSet/$validate-code" => "Parameters.parameter[0].valueUri",
                "ConceptMap/$translate" => "Parameters.parameter[0].valueString",
                _ => unreachable!(),
            },
            "{path}: {outcome}"
        );
    }

    let repeated = operation_parameters(vec![
        serde_json::json!({"name": "code", "valueCode": "22298006"}),
        serde_json::json!({"name": "code", "valueCode": "46635009"}),
    ]);
    let (status, outcome) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/CodeSystem/$lookup"),
        &repeated,
    );
    assert_refusal(status, &outcome, "must not be repeated", "repeated code");
    assert_eq!(
        outcome["issue"][0]["expression"][0],
        "Parameters.parameter[1]"
    );

    let repeatable = operation_parameters(vec![
        serde_json::json!({"name": "code", "valueCode": "22298006"}),
        serde_json::json!({"name": "property", "valueCode": "parent"}),
        serde_json::json!({"name": "property", "valueCode": "child"}),
    ]);
    let (status, response) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/CodeSystem/$lookup"),
        &repeatable,
    );
    assert_eq!(status, 200, "{response}");
}

#[test]
fn operation_boundary_rejects_lexically_invalid_fhir_primitives() {
    let base = start_server_all();
    let agent = conformance_agent();
    for (path, entry, diagnostic, expression) in [
        (
            "CodeSystem/$lookup",
            serde_json::json!({"name": "code", "valueCode": "bad  code"}),
            "valid FHIR code",
            "Parameters.parameter[0].valueCode",
        ),
        (
            "CodeSystem/$validate-code",
            serde_json::json!({"name": "url", "valueUri": "https://example.org/bad url"}),
            "valid FHIR uri",
            "Parameters.parameter[0].valueUri",
        ),
        (
            "ValueSet/$expand",
            serde_json::json!({"name": "system-version", "valueCanonical": "bad canonical"}),
            "valid FHIR canonical",
            "Parameters.parameter[0].valueCanonical",
        ),
        (
            "ConceptMap/$translate",
            serde_json::json!({"name": "targetsystem", "valueUri": "http://example.org/bad target"}),
            "valid FHIR uri",
            "Parameters.parameter[0].valueUri",
        ),
        (
            "CodeSystem/$lookup",
            serde_json::json!({"name": "version", "valueString": ""}),
            "valid FHIR string",
            "Parameters.parameter[0].valueString",
        ),
        (
            "CodeSystem/$validate-code",
            serde_json::json!({"name": "url", "valueUri": "http://["}),
            "valid FHIR uri",
            "Parameters.parameter[0].valueUri",
        ),
    ] {
        let body = operation_parameters(vec![entry]);
        let (status, outcome) = fhir_request(&agent, "POST", &format!("{base}/{path}"), &body);
        assert_refusal(status, &outcome, diagnostic, path);
        assert_eq!(outcome["issue"][0]["expression"][0], expression, "{path}");
    }
}

#[test]
fn operation_boundary_rejects_unknown_and_malformed_query_parameters() {
    let base = start_server();
    let agent = conformance_agent();
    for (path, diagnostic) in [
        (
            "CodeSystem/$lookup?code=22298006&unknown=value",
            "query parameter `unknown` is not defined",
        ),
        (
            "ValueSet/$expand?includeDesignations=TRUE",
            "must be a FHIR boolean",
        ),
        ("ValueSet/$expand?count=1&count=2", "must not be repeated"),
        (
            "CodeSystem/$lookup?code=bad%20%20code",
            "valid FHIR code",
        ),
        (
            "CodeSystem/$validate-code?url=https%3A%2F%2Fexample.org%2Fbad%20url&code=22298006",
            "valid FHIR uri",
        ),
        (
            "ValueSet/$expand?url=http%3A%2F%2Fsnomed.info%2Fsct%3Ffhir_vs&system-version=bad%20canonical",
            "valid FHIR canonical",
        ),
        ("ValueSet/$expand?count=01", "must be a FHIR integer"),
        ("ValueSet/$expand?count=-0", "must be a FHIR integer"),
        ("ValueSet/$expand?count=%2B0", "must be a FHIR integer"),
        (
            "CodeSystem/$validate-code?url=http%3A%2F%2F%5B&code=22298006",
            "valid FHIR uri",
        ),
    ] {
        let (status, outcome) = fhir_request(&agent, "GET", &format!("{base}/{path}"), "");
        assert_refusal(status, &outcome, diagnostic, path);
    }

    let malformed_encoding_routes = ["CodeSystem/$lookup?code=%ZZ", "CodeSystem/$lookup?code=%FF"];
    for route in malformed_encoding_routes {
        let (status, outcome) = fhir_request(&agent, "GET", &format!("{base}/{route}"), "");
        assert_refusal(status, &outcome, "percent-encoding", route);
    }
    let results = batch_request(
        &agent,
        &base,
        "batch",
        malformed_encoding_routes
            .into_iter()
            .map(|url| serde_json::json!({"request": {"method": "GET", "url": url}}))
            .collect(),
    );
    for result in results {
        assert_refusal(
            result["response"]["status"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap(),
            &result["resource"],
            "percent-encoding",
            "batch malformed query encoding",
        );
    }

    let body = operation_parameters(vec![serde_json::json!({
        "name": "unknown",
        "valueString": "value"
    })]);
    let (status, outcome) =
        fhir_request(&agent, "POST", &format!("{base}/CodeSystem/$lookup"), &body);
    assert_refusal(
        status,
        &outcome,
        "parameter `unknown` is not defined",
        "unknown POST parameter",
    );
}

#[test]
fn postcoordinated_validation_checks_components_groups_and_coding_identity() {
    use serde_json::json;
    let agent = conformance_agent();
    for indexed in [false, true] {
        let (_dir, db) = build_db();
        let mut c = conn(&db);
        // The small synthetic edition omits the intermediate range concepts.
        c.execute_batch("INSERT INTO concepts (id,fsn,preferred_term,synonyms,active,module,effective_time) VALUES
            ('442083009','Site range','Site range','[]',1,'',''), ('49755003','Morphology range','Morphology range','[]',1,'','');
            INSERT INTO concept_isa VALUES ('74281007','442083009'),('442083009','123037004'),('55641003','49755003'),('49755003','123037004');").unwrap();
        // A matching synthetic synonym makes size the only reason to refuse
        // the second code. The extra space is legal between SCG tokens.
        let site_code = "404684003:363698007=74281007";
        let synonym = "x".repeat(4096 - site_code.len() - 2);
        c.execute(
            "UPDATE concepts SET synonyms = ?1 WHERE id = '74281007'",
            [json!([synonym]).to_string()],
        )
        .unwrap();
        if indexed {
            sct_rs::commands::tct::build(&mut c, false).unwrap();
        }
        drop(c);
        let base = start_server_on(db);
        let post = |constraint: &str, code: &str, batch: bool, display: Option<&str>| {
            let system = "http://snomed.info/sct";
            let set = json!({"resourceType":"ValueSet","status":"active","url":"urn:findings","version":"2","compose":{"include":[{"system":system,"version":"2026-01-01","filter":[{"property":"constraint","op":"=","value":constraint}]}]}});
            let mut params = vec![
                json!({"name":"valueSet","resource":set}),
                json!({"name":"system-version","valueUri":format!("{system}|2026-01-01")}),
            ];
            let mut subject = vec![
                json!({"name":"code","valueCode":code}),
                json!({"name":"system","valueUri":system}),
            ];
            if let Some(d) = display {
                subject.push(json!({"name":"display","valueString":d}));
            }
            let op = if batch {
                params.push(json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":subject}}));
                "batch-validate-code"
            } else {
                params.extend(subject);
                "validate-code"
            };
            let (status, out) = fhir_request(
                &agent,
                "POST",
                &format!("{base}/ValueSet/${op}"),
                &operation_parameters(params),
            );
            if batch {
                assert_eq!(status, 200, "{out}");
                (status, out["parameter"][0]["resource"].clone())
            } else {
                (status, out)
            }
        };
        let site = "404684003 : 363698007 = 74281007 |Myocardium structure|";
        let at_limit = format!("{site_code}|{synonym}|");
        let over_limit = format!("{site_code} |{synonym}|");
        assert_eq!(at_limit.len(), 4096);
        assert_eq!(over_limit.len(), 4097);
        sct_rs::scg::parse(&over_limit).unwrap();
        let (status, out) = post("*", &at_limit, false, None);
        assert_eq!(status, 200, "{out}");
        assert_eq!(
            result_parameter(&out, "result").unwrap()["valueBoolean"],
            true
        );
        let (status, out) = post("*", &over_limit, false, None);
        assert_eq!(status, 400, "{out}");
        assert_eq!(out["resourceType"], "OperationOutcome");
        let grouped = "404684003 : {363698007=74281007,116676008=55641003}";
        let group_query =
            "<404684003 : [1..1] { [1..1] 363698007 = <<123037004, 116676008 = 55641003 }";
        for (expression, code, member) in [
            (group_query, grouped, true),
            (group_query, site, false),
            ("<404684003 : 363698007 = *", site, true),
            ("<404684003 : { 363698007 = * }", site, false),
            ("<404684003 : [2..*] 363698007 = *", grouped, false),
            ("* MINUS <<404684003", site, false),
            ("<<404684003 MINUS <<73211009", site, true),
            ("<<!404684003", site, false),
            (">>404684003", site, false),
            ("404684003", site, false),
        ] {
            for batch in [false, true] {
                let (status, out) = post(expression, code, batch, None);
                assert_eq!(status, 200, "{out}");
                assert_eq!(
                    result_parameter(&out, "result").unwrap()["valueBoolean"],
                    member,
                    "{expression}: {out}"
                );
                assert_eq!(result_parameter(&out, "code").unwrap()["valueCode"], code);
                let display = result_parameter(&out, "display").unwrap()["valueString"]
                    .as_str()
                    .unwrap();
                assert!(
                    display.contains("363698007|Finding site|=74281007|Myocardium structure|"),
                    "{display}"
                );
                if !member {
                    let issue = &result_parameter(&out, "issues").unwrap()["resource"]["issue"][0];
                    assert_eq!(issue["details"]["coding"][0]["code"], "not-in-vs");
                    assert!(issue["details"]["text"]
                        .as_str()
                        .unwrap()
                        .contains("urn:findings|2"));
                }
            }
        }
        let (_, incorrect) = post("*", site, false, Some("unverified"));
        assert_eq!(
            result_parameter(&incorrect, "result").unwrap()["valueBoolean"],
            false
        );
        for malformed in [
            "404684003:363698007=74281007|wrong|",
            "404684003:363698007=55641003",
            "404684003:363698007=24028007",
            "404684003:363698007=*",
            "404684003:363698007=74281007 OR 55641003",
            "404684003:{363698007=74281007,363698007=74281007}",
            "404684003:{{363698007=74281007}}",
            "404684003:404684003=74281007",
            "22298006:363698007=74281007",
        ] {
            let (status, out) = post("*", malformed, false, None);
            assert_eq!(status, 400, "{malformed}: {out}");
            assert_eq!(out["resourceType"], "OperationOutcome");
        }
        // These parse offline. Even a wildcard must refuse the whole coding
        // if the server would have to discard any part to validate it.
        for unsupported in [
            "===404684003:363698007=74281007",
            "<<<404684003:363698007=74281007",
            "404684003+22298006:363698007=74281007",
            "404684003:363698007=74281007,116676008=55641003",
            "404684003:363698007=74281007{116676008=55641003}",
            "404684003:{363698007=74281007}{116676008=55641003}",
            "404684003:{363698007=74281007,116676008=55641003,272741003=24028007}",
            "404684003:363698007=(74281007)",
            "404684003:363698007=#74281007",
            "404684003:363698007=\"74281007\"",
            "404684003:363698007=TRUE",
        ] {
            sct_rs::scg::parse(unsupported).unwrap();
            for batch in [false, true] {
                let (status, out) = post("*", unsupported, batch, None);
                assert_eq!(
                    status,
                    if batch { 200 } else { 400 },
                    "{unsupported}: {out}"
                );
                assert_eq!(
                    out["resourceType"], "OperationOutcome",
                    "{unsupported}: {out}"
                );
            }
        }
    }
}

#[test]
fn inline_constraint_non_members_keep_the_verified_display() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "http://snomed.info/sct";
    let set = json!({"resourceType":"ValueSet","status":"active","url":"urn:diabetes","version":"1","compose":{"include":[{"system":system,"filter":[{"property":"constraint","op":"=","value":"<<73211009"}]}]}});
    let subject = vec![
        json!({"name":"code","valueCode":"22298006"}),
        json!({"name":"system","valueUri":system}),
        json!({"name":"display","valueString":"Incorrect"}),
    ];
    for batch in [false, true] {
        let mut params = vec![json!({"name":"valueSet","resource":set})];
        let op = if batch {
            params.push(json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":subject}}));
            "batch-validate-code"
        } else {
            params.extend(subject.clone());
            "validate-code"
        };
        let (http, out) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(params),
        );
        assert_eq!(http, 200, "{out}");
        let result = if batch {
            &out["parameter"][0]["resource"]
        } else {
            &out
        };
        assert_eq!(
            result_parameter(result, "result").unwrap()["valueBoolean"],
            false
        );
        assert_eq!(
            result_parameter(result, "display").unwrap()["valueString"],
            "Myocardial infarction"
        );
        let issue = &result_parameter(result, "issues").unwrap()["resource"]["issue"][0];
        assert_eq!(issue["details"]["coding"][0]["code"], "not-in-vs");
        assert_eq!(issue["expression"][0], "code");
        assert!(issue["details"]["text"]
            .as_str()
            .unwrap()
            .contains("urn:diabetes|1"));
    }
}

#[test]
fn inline_ecl_rejects_ambiguous_operators_and_invalid_concept_ids() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    for (expr, status) in [
        ("<<404684003 OR 22298006 AND 73211009", 400),
        ("<<404684003 OR (22298006 AND 73211009)", 200),
        ("<99999999", 400),
        ("<<", 400),
    ] {
        let vs = json!({"resourceType":"ValueSet","status":"active","compose":{"include":[{"system":"http://snomed.info/sct","filter":[{"property":"constraint","op":"=","value":expr}]}]}});
        for op in ["expand", "validate-code"] {
            let mut params = vec![json!({"name":"valueSet","resource":vs})];
            if op == "validate-code" {
                params.push(json!({"name":"code","valueCode":"22298006"}));
            }
            let (http, out) = fhir_request(
                &agent,
                "POST",
                &format!("{base}/ValueSet/${op}"),
                &operation_parameters(params),
            );
            assert_eq!(http, status, "{expr}: {out}");
            if status == 400 {
                assert_eq!(
                    out["issue"][0]["extension"][0]["valueString"],
                    "INVALID_ECL"
                );
                assert!(out["issue"][0]["details"]["text"]
                    .as_str()
                    .unwrap()
                    .contains(expr));
            }
        }
    }
}

#[test]
fn pinned_snomed_pages_share_identity_but_not_membership_controls() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let release = "http://snomed.info/sct|2026-01-01";
    let expand = |mut params: Vec<Value>| {
        params.push(json!({"name":"system-version","valueUri":release}));
        let (status, body) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$expand"),
            &operation_parameters(params),
        );
        assert_eq!(status, 200, "{body}");
        body["expansion"].clone()
    };
    let url = json!({"name":"url","valueUri":"http://snomed.info/sct?fhir_vs"});
    let all = expand(vec![url.clone()]);
    assert!(all["identifier"].as_str().unwrap().starts_with("urn:uuid:"));
    assert!(result_parameter(&all, "count").is_none());
    for key in ["used-codesystem", "system-version"] {
        assert_eq!(result_parameter(&all, key).unwrap()["valueUri"], release);
    }
    assert!(all["extension"].as_array().unwrap().iter().any(|e| e["url"]
        == "http://hl7.org/fhir/StructureDefinition/valueset-unclosed"
        && e["valueBoolean"] == true));
    let totals = expand(vec![url.clone(), json!({"name":"count","valueInteger":0})]);
    assert_eq!(totals["identifier"], all["identifier"]);
    assert_eq!(totals["total"], all["total"]);
    assert!(totals.get("contains").is_none());
    assert_eq!(
        result_parameter(&totals, "count").unwrap()["valueInteger"],
        0
    );
    let page = expand(vec![
        url.clone(),
        json!({"name":"count","valueInteger":1}),
        json!({"name":"offset","valueInteger":1}),
    ]);
    assert_eq!(page["identifier"], all["identifier"]);
    assert_eq!(page["contains"][0], all["contains"][1]);
    let historical = expand(vec![url, json!({"name":"activeOnly","valueBoolean":false})]);
    assert_ne!(historical["identifier"], all["identifier"]);
    let listed = expand(vec![
        json!({"name":"valueSet","resource":{"resourceType":"ValueSet","status":"active","compose":{"include":[{"system":"http://snomed.info/sct","concept":[{"code":"22298006"}]}]}}}),
    ]);
    assert!(listed.get("extension").is_none());
    assert_eq!(listed["contains"][0]["display"], "Myocardial infarction");
}

#[test]
fn maximum_expansion_accepts_a_boolean_and_respects_explicit_counts() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let url = format!("{base}/ValueSet/$expand");
    let post = |flag: Value, count: Option<u32>| {
        let mut entries = vec![
            json!({"name":"url","valueUri":"http://snomed.info/sct?fhir_vs"}),
            flag,
        ];
        if let Some(n) = count {
            entries.push(json!({"name":"count","valueInteger":n}));
        }
        fhir_request(&agent, "POST", &url, &operation_parameters(entries))
    };
    for (flag, count, expected) in [
        (false, None, 100),
        (true, None, 1000),
        (true, Some(0), 0),
        (true, Some(1), 1),
        (true, Some(3000), 1000),
    ] {
        let (status, out) = post(
            json!({"name":"allowMaximumSizeExpansion","valueBoolean":flag}),
            count,
        );
        assert_eq!(status, 200, "{out}");
        let exp = &out["expansion"];
        let size = exp["parameter"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "count")
            .unwrap();
        assert_eq!(size["valueInteger"], expected);
        assert!(exp["total"].as_u64().unwrap() > 1);
        assert!(codes(&out).len() <= expected);
    }
    assert_eq!(
        post(
            json!({"name":"allowMaximumSizeExpansion","valueString":"true"}),
            None
        )
        .0,
        400
    );
}

#[test]
fn installed_inline_versions_are_enforced_before_expansion_and_validation() {
    use serde_json::json;
    let base = start_server();
    let agent = conformance_agent();
    let system = "http://snomed.info/sct";
    let loaded = "2026-01-01";
    let pin = |v: &str| json!({"name":"system-version","valueUri":format!("{system}|{v}")});
    let tree = json!({"include":[{"system":system,"version":loaded,"filter":[{"property":"constraint","op":"=","value":"<<73211009"}]}]});
    let post = |op: &str, compose: &Value, mut controls: Vec<Value>| {
        controls.push(json!({"name":"valueSet","resource":{"resourceType":"ValueSet","status":"active","version":"definition-2","compose":compose}}));
        let subject = vec![
            json!({"name":"system","valueUri":system}),
            json!({"name":"code","valueCode":"46635009"}),
        ];
        match op {
            "expand"=>controls.push(json!({"name":"includeDefinition","valueBoolean":true})),
            "validate-code"=>controls.extend(subject),
            "batch-validate-code"=>controls.push(json!({"name":"validation","resource":{"resourceType":"Parameters","parameter":subject}})),
            _=>unreachable!(),
        }
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/${op}"),
            &operation_parameters(controls),
        )
    };
    let uuid = json!({"name":"uuid","valueUuid":"urn:uuid:00000000-0000-4000-8000-000000000001"});
    for op in ["expand", "validate-code", "batch-validate-code"] {
        let (status, out) = post(op, &tree, vec![pin(loaded), uuid.clone()]);
        assert_eq!(status, 200, "{op}: {out}");
        if op == "expand" {
            assert_eq!(out["compose"], tree);
            assert_eq!(out["version"], "definition-2");
            assert!(out["expansion"]["parameter"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "used-codesystem"
                    && p["valueUri"] == format!("{system}|{loaded}")));
            assert!(codes(&out).iter().any(|code| code == "46635009"));
        } else {
            let result = if op == "validate-code" {
                &out
            } else {
                &out["parameter"][0]["resource"]
            };
            assert_eq!(
                result_parameter(result, "version").unwrap()["valueString"],
                loaded
            );
            assert_eq!(
                result_parameter(result, "system").unwrap()["valueUri"],
                system
            );
            assert_eq!(
                result_parameter(result, "code").unwrap()["valueCode"],
                "46635009"
            );
            assert_eq!(
                result_parameter(result, "result").unwrap()["valueBoolean"],
                true,
                "{out}"
            );
        }
        let mut wrong = tree.clone();
        wrong["include"][0]["version"] = json!("2099-01-01");
        let (status, err) = post(op, &wrong, vec![pin(loaded), uuid.clone()]);
        assert_refusal(status, &err, "include[0].version", op);
        assert!(err["issue"][0]["expression"][0]
            .as_str()
            .unwrap()
            .ends_with("compose.include[0].version"));
        let (status, err) = post(op, &tree, vec![pin(loaded), pin("2099-01-01")]);
        assert_refusal(status, &err, "system-version", op);
        let other = json!({"include":[{"system":system,"version":loaded,"concept":[{"code":"46635009"}]}],"exclude":[{"system":system,"version":"2099-01-01","concept":[{"code":"73211009"}]}]});
        let (status, err) = post(op, &other, vec![]);
        assert_refusal(status, &err, "exclude[0].version", op);
    }
    assert_eq!(post("expand", &tree, vec![uuid.clone(), uuid]).0, 400);
    // The release comes from the verified group even without a request pin.
    // The response identifies the alternative that actually matched.
    let body = operation_parameters(vec![
        json!({"name":"valueSet","resource":{"resourceType":"ValueSet","status":"active","compose":tree}}),
        json!({"name":"codeableConcept","valueCodeableConcept":{"coding":[{"system":system,"code":"22298006"},{"system":system,"code":"46635009"}]}}),
    ]);
    let (status, selected) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/ValueSet/$validate-code"),
        &body,
    );
    assert_eq!(status, 200, "{selected}");
    assert_eq!(
        result_parameter(&selected, "version").unwrap()["valueString"],
        loaded
    );
    assert_eq!(
        result_parameter(&selected, "code").unwrap()["valueCode"],
        "46635009"
    );
    assert_eq!(
        post(
            "validate-code",
            &tree,
            vec![json!({"name":"uuid","valueUuid":"not-a-uuid"})]
        )
        .0,
        400
    );
    for bad in [
        json!(null),
        json!(123),
        json!(""),
        json!(" 2026-01-01"),
        json!("2026-01-01|other"),
    ] {
        let mut invalid = tree.clone();
        invalid["include"][0]["version"] = bad;
        assert_eq!(post("expand", &invalid, vec![]).0, 400);
    }
    for bad in [
        pin(""),
        pin("2026-01-01#other"),
        pin("2026-01-01|other"),
        json!({"name":"system-version","valueUri":"http://example.org/other|2026-01-01"}),
        json!({"name":"system-version","valueString":format!("{system}|{loaded}")}),
    ] {
        assert_eq!(post("expand", &tree, vec![bad]).0, 400);
    }
    let (status, err) = post(
        "validate-code",
        &tree,
        vec![
            pin(loaded),
            json!({"name":"systemVersion","valueString":"2099-01-01"}),
        ],
    );
    assert_refusal(status, &err, "systemVersion", "validate-code");
}

#[test]
fn inline_valuesets_share_expansion_and_membership_semantics() {
    let base = start_server();
    let agent = conformance_agent();
    let explicit = serde_json::json!({
        "resourceType": "ValueSet",
        "id": "inline-test",
        "url": "https://example.org/ValueSet/inline",
        "version": "1.0",
        "name": "InlineTest",
        "title": "Inline test ValueSet",
        "status": "draft",
        "experimental": true,
        "date": "2026-10-14",
        "publisher": "Baw Medical Ltd",
        "description": "Inline definition metadata regression",
        "immutable": true,
        "purpose": "Conformance testing",
        "copyright": "Synthetic test content",
        "compose": {"include": [{
            "system": "http://snomed.info/sct",
            "concept": [
                {"code": "22298006", "display": "Myocardial infarction"},
                {"code": "73211009", "display": "Diabetes mellitus"},
                {"code": "46635009", "display": "Type 1 diabetes mellitus"},
                {"code": "9468002", "display": "Inactive example disorder"}
            ]
        }], "exclude": [{
            "system": "http://snomed.info/sct",
            "concept": [{"code": "46635009"}]
        }]}
    });
    let expand_body = operation_parameters(vec![
        serde_json::json!({"name": "valueSet", "resource": explicit.clone()}),
        serde_json::json!({"name": "count", "valueInteger": 10}),
        serde_json::json!({"name": "includeDefinition", "valueBoolean": true}),
    ]);
    let (status, expanded) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/ValueSet/$expand"),
        &expand_body,
    );
    assert_eq!(status, 200, "{expanded}");
    assert_eq!(expanded["status"], "draft");
    assert_eq!(expanded["expansion"]["total"], 2);
    assert_eq!(
        codes(&expanded),
        vec!["22298006".to_string(), "73211009".to_string()]
    );
    for (field, expected) in [
        ("id", serde_json::json!("inline-test")),
        (
            "url",
            serde_json::json!("https://example.org/ValueSet/inline"),
        ),
        ("version", serde_json::json!("1.0")),
        ("name", serde_json::json!("InlineTest")),
        ("title", serde_json::json!("Inline test ValueSet")),
        ("experimental", serde_json::json!(true)),
        ("date", serde_json::json!("2026-10-14")),
        ("publisher", serde_json::json!("Baw Medical Ltd")),
        (
            "description",
            serde_json::json!("Inline definition metadata regression"),
        ),
        ("immutable", serde_json::json!(true)),
        ("purpose", serde_json::json!("Conformance testing")),
        ("copyright", serde_json::json!("Synthetic test content")),
    ] {
        assert_eq!(
            expanded[field], expected,
            "missing inline {field}: {expanded}"
        );
    }
    assert_eq!(expanded["compose"], explicit["compose"]);

    let active_page = operation_parameters(vec![
        serde_json::json!({"name": "valueSet", "resource": explicit.clone()}),
        serde_json::json!({"name": "count", "valueInteger": 1}),
        serde_json::json!({"name": "offset", "valueInteger": 1}),
    ]);
    let (status, active_page) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/ValueSet/$expand"),
        &active_page,
    );
    assert_eq!(status, 200, "{active_page}");
    assert_eq!(codes(&active_page), ["73211009"]);
    assert_eq!(active_page["expansion"]["total"], 2);
    assert_eq!(active_page["expansion"]["offset"], 1);
    assert_eq!(active_page["expansion"]["parameter"][0]["valueInteger"], 1);

    let include_inactive = operation_parameters(vec![
        serde_json::json!({"name": "valueSet", "resource": explicit.clone()}),
        serde_json::json!({"name": "activeOnly", "valueBoolean": false}),
        serde_json::json!({"name": "count", "valueInteger": 10}),
    ]);
    let (status, expanded) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/ValueSet/$expand"),
        &include_inactive,
    );
    assert_eq!(status, 200, "{expanded}");
    assert_eq!(expanded["expansion"]["total"], 3);
    assert_eq!(
        codes(&expanded),
        ["22298006", "73211009", "9468002"],
        "activeOnly=false must retain an explicitly listed inactive concept"
    );

    for (code, expected) in [("22298006", true), ("46635009", false), ("9468002", true)] {
        let body = operation_parameters(vec![
            serde_json::json!({"name": "valueSet", "resource": explicit.clone()}),
            serde_json::json!({"name": "code", "valueCode": code}),
            serde_json::json!({"name": "system", "valueUri": "http://snomed.info/sct"}),
        ]);
        let (status, response) = fhir_request(
            &agent,
            "POST",
            &format!("{base}/ValueSet/$validate-code"),
            &body,
        );
        assert_eq!(status, 200, "{response}");
        assert_eq!(
            result_parameter(&response, "result").unwrap()["valueBoolean"],
            expected
        );
    }

    let ecl = serde_json::json!({
        "resourceType": "ValueSet",
        "status": "active",
        "compose": {"include": [{
            "system": "http://snomed.info/sct",
            "filter": [{"property": "constraint", "op": "=", "value": "<<73211009"}]
        }]}
    });
    let body = operation_parameters(vec![
        serde_json::json!({"name": "valueSet", "resource": ecl}),
        serde_json::json!({"name": "count", "valueInteger": 10}),
    ]);
    let (status, expanded) =
        fhir_request(&agent, "POST", &format!("{base}/ValueSet/$expand"), &body);
    assert_eq!(status, 200, "{expanded}");
    assert_eq!(codes(&expanded).len(), 3);

    for (value_set, diagnostic) in [
        (
            serde_json::json!({
                "resourceType": "ValueSet",
                "compose": {"include": [{"system": "http://snomed.info/sct"}]}
            }),
            "valueSet.status` is required",
        ),
        (
            serde_json::json!({
                "resourceType": "ValueSet",
                "status": "active",
                "url": 123,
                "compose": {"include": [{"system": "http://snomed.info/sct"}]}
            }),
            "valueSet.url` must be a string",
        ),
        (
            serde_json::json!({
                "resourceType": "ValueSet",
                "status": "active",
                "url": "https://example.org/bad url",
                "compose": {"include": [{"system": "http://snomed.info/sct"}]}
            }),
            "valueSet.url` must be a valid FHIR uri",
        ),
        (
            serde_json::json!({
                "resourceType": "ValueSet",
                "status": "active",
                "compose": {"include": [{
                    "system": "http://snomed.info/sct",
                    "concept": [{"code": "22298006", "display": 123}]
                }]}
            }),
            ".display` must be a string",
        ),
        (
            serde_json::json!({
                "resourceType": "ValueSet",
                "status": "active",
                "compose": {
                    "inactive": true,
                    "include": [{"system": "http://snomed.info/sct"}]
                }
            }),
            "compose.inactive",
        ),
        (
            serde_json::json!({
                "resourceType": "ValueSet",
                "status": "active",
                "compose": {"include": [{
                    "system": "http://snomed.info/sct",
                    "version": "2099-01-01"
                }]}
            }),
            ".version",
        ),
        (
            serde_json::json!({
                "resourceType": "ValueSet",
                "status": "active",
                "compose": {"include": [{
                    "system": "http://snomed.info/sct",
                    "concept": [{
                        "code": "22298006",
                        "designation": [{"language": "en", "value": "Heart attack"}]
                    }]
                }]}
            }),
            ".designation",
        ),
    ] {
        let body = operation_parameters(vec![serde_json::json!({
            "name": "valueSet",
            "resource": value_set
        })]);
        let (status, outcome) =
            fhir_request(&agent, "POST", &format!("{base}/ValueSet/$expand"), &body);
        assert_refusal(status, &outcome, diagnostic, diagnostic);
    }

    let conflict = operation_parameters(vec![
        serde_json::json!({"name": "valueSet", "resource": explicit}),
        serde_json::json!({"name": "url", "valueUri": "http://snomed.info/sct?fhir_vs"}),
    ]);
    let (status, outcome) = fhir_request(
        &agent,
        "POST",
        &format!("{base}/ValueSet/$expand"),
        &conflict,
    );
    assert_refusal(
        status,
        &outcome,
        "either `url` or inline `valueSet`",
        "conflicting ValueSet selectors",
    );
}

#[test]
fn expand_stored_positive_controls_preserve_members_and_options() {
    let base = start_server_with_registry(true);
    let agent = conformance_agent();
    for route in [STORED_EXPAND, INSTANCE_EXPAND] {
        for method in ["GET", "POST"] {
            for body in ["", " \n\t "] {
                let url = format!("{base}/{route}");
                let (status, resource) = fhir_request(&agent, method, &url, body);
                assert_eq!(status, 200, "{resource}");
                assert_eq!(codes(&resource), ["22298006", "46635009"]);
                assert_eq!(resource["expansion"]["total"], 2);
                assert!(resource.get("compose").is_none());
                for member in resource["expansion"]["contains"].as_array().unwrap() {
                    assert!(member.get("designation").is_none());
                }
                let (status, page) = fhir_request(
                    &agent,
                    method,
                    &format!(
                        "{url}&count=1&offset=1&includeDefinition=true&includeDesignations=true"
                    ),
                    body,
                );
                assert_eq!(status, 200, "{page}");
                assert_eq!(codes(&page), ["46635009"]);
                assert_eq!(page["expansion"]["total"], 2);
                assert_eq!(page["expansion"]["offset"], 1);
                assert_eq!(page["title"], "Guarded clinical concepts");
                assert_eq!(
                    page["url"],
                    "https://example.org/ValueSet/guarded-canonical"
                );
                assert_eq!(
                    page["compose"]["include"][0]["concept"]
                        .as_array()
                        .unwrap()
                        .len(),
                    2
                );
                assert!(!page["expansion"]["contains"][0]["designation"]
                    .as_array()
                    .unwrap()
                    .is_empty());
            }
            for active_only in ["true", "false"] {
                let (status, resource) = fhir_request(
                    &agent,
                    method,
                    &format!("{base}/{route}&activeOnly={active_only}"),
                    "",
                );
                assert_eq!(status, 200, "{resource}");
                assert_eq!(codes(&resource), ["22298006", "46635009"]);
                assert_eq!(resource["expansion"]["total"], 2);
            }
            let (status, empty) =
                fhir_request(&agent, method, &format!("{base}/{route}&count=0"), "");
            assert_eq!(status, 200, "{empty}");
            assert_eq!(empty["expansion"]["total"], 2);
            assert!(codes(&empty).is_empty());
            let (status, filtered) = fhir_request(
                &agent,
                method,
                &format!(
                    "{base}/{route}&designation={}",
                    urlencode("http://snomed.info/sct|900000000000003001")
                ),
                "",
            );
            assert_eq!(status, 200, "{filtered}");
            assert_eq!(codes(&filtered), ["22298006", "46635009"]);
            for member in filtered["expansion"]["contains"].as_array().unwrap() {
                let designations = member["designation"].as_array().unwrap();
                assert_eq!(designations.len(), 1, "{member}");
                assert_eq!(designations[0]["use"]["code"], "900000000000003001");
            }
            for pin in ["system-version", "check-system-version"] {
                for (version, expected) in [("2026-01-01", 200), ("2099-01-01", 400)] {
                    let url = format!(
                        "{base}/{route}&{pin}={}",
                        urlencode(&format!("http://snomed.info/sct|{version}"))
                    );
                    let (status, resource) = fhir_request(&agent, method, &url, "");
                    assert_eq!(status, expected, "{url}: {resource}");
                    if expected == 200 {
                        assert_eq!(codes(&resource), ["22298006", "46635009"]);
                    } else {
                        assert_refusal(status, &resource, version, &url);
                    }
                }
            }
        }
    }
    let implicit = format!("{base}/ValueSet/$expand?{BASELINE}");
    for body in ["", " \n\t "] {
        let (status, resource) = fhir_request(&agent, "GET", &implicit, body);
        assert_eq!(status, 200);
        let mut members = codes(&resource);
        members.sort();
        assert_eq!(members, ["44054006", "46635009", "73211009"]);
    }
    let body = operation_parameters(vec![
        serde_json::json!({"name": "count", "valueInteger": 1}),
        serde_json::json!({"name": "offset", "valueInteger": 1}),
    ]);
    let (status, expanded) =
        fhir_request(&agent, "POST", &format!("{base}/{INSTANCE_EXPAND}"), &body);
    assert_eq!(status, 200, "{expanded}");
    assert_eq!(codes(&expanded), ["46635009"]);
    let results = batch_request(
        &agent,
        &base,
        "batch",
        vec![serde_json::json!({
            "request": {"method": "GET", "url": INSTANCE_EXPAND}
        })],
    );
    assert_eq!(results[0]["response"]["status"], "404");
}

#[test]
fn batch_and_transaction_reject_entry_resources_at_shared_boundary() {
    let base = start_server_all();
    let agent = conformance_agent();
    let routes = [
        format!("CodeSystem/$lookup?{LOOKUP_BASELINE}"),
        format!("CodeSystem/$validate-code?{VALIDATE_CODE_BASELINE}"),
        format!("CodeSystem/$subsumes?{SUBSUMES_BASELINE}"),
        format!("ValueSet/$expand?{BASELINE}"),
        format!("ValueSet/$validate-code?{VS_VALIDATE_CODE_BASELINE}"),
        format!("ConceptMap/$translate?{TRANSLATE_BASELINE}"),
    ];
    for kind in ["batch", "transaction"] {
        for payload in [
            serde_json::json!({"resourceType":"Parameters","parameter":[{"name":"code","valueCode":"46635009"}]}),
            serde_json::json!({"resourceType":"ValueSet"}),
            Value::Null,
            serde_json::json!("arbitrary text"),
        ] {
            let mut entries = Vec::new();
            let mut expected = Vec::new();
            for url in &routes {
                let (status, resource) = fhir_request(&agent, "GET", &format!("{base}/{url}"), "");
                assert_eq!(status, 200, "{url}: {resource}");
                expected.push(resource);
                entries.push(
                    serde_json::json!({"request":{"method":"GET","url":url},"resource":payload}),
                );
                entries.push(serde_json::json!({"request":{"method":"GET","url":url}}));
            }
            let results = batch_request(&agent, &base, kind, entries);
            for (i, url) in routes.iter().enumerate() {
                let rejected = &results[2 * i];
                assert_refusal(
                    rejected["response"]["status"]
                        .as_str()
                        .unwrap()
                        .parse()
                        .unwrap(),
                    &rejected["resource"],
                    "resource",
                    &format!("{kind}: {url}: {payload}"),
                );
                let accepted = &results[2 * i + 1];
                assert_eq!(accepted["response"]["status"], "200", "{accepted}");
                if url.starts_with("ValueSet/$expand") {
                    let mut members = codes(&accepted["resource"]);
                    members.sort();
                    assert_eq!(members, ["44054006", "46635009", "73211009"]);
                    assert_eq!(accepted["resource"]["expansion"]["total"], 3);
                } else {
                    assert_eq!(accepted["resource"], expected[i], "{kind}: {url}");
                }
            }
        }
    }
}

/// The list of parameters we reason about must match the specification's,
/// exactly. A parameter R4 defines but this table omits is precisely the kind
/// of gap that shipped three wrong-answer defects.
#[test]
fn every_r4_expand_parameter_has_a_declared_disposition() {
    let declared: Vec<&str> = DISPOSITIONS.iter().map(|(name, _, _)| *name).collect();
    for spec_param in R4_EXPAND_PARAMETERS {
        assert!(
            declared.contains(&spec_param),
            "R4 defines `{spec_param}` on $expand but it has no declared disposition; \
             decide whether sct honours it, refuses it, or provably cannot be affected by it"
        );
    }
    for name in &declared {
        assert!(
            R4_EXPAND_PARAMETERS.contains(name),
            "`{name}` is not an R4 $expand parameter"
        );
    }
    assert_eq!(declared.len(), R4_EXPAND_PARAMETERS.len());
}

/// Each parameter must actually behave the way the table claims. This is the
/// test that would have caught all three shipped defects: a parameter the
/// server silently ignores can satisfy neither `Refused` nor - once its
/// results are compared against the baseline - `CannotAffectResult`.
#[test]
fn every_expand_parameter_behaves_as_declared() {
    let base = start_server();

    let (status, body) = get(&format!("{base}/ValueSet/$expand?{BASELINE}"));
    assert_eq!(status, 200, "baseline expansion should succeed");
    let baseline: Value = serde_json::from_str(&body).unwrap();
    let baseline_codes = codes(&baseline);
    assert_eq!(
        baseline_codes.len(),
        3,
        "baseline should be the three Diabetes concepts, not the whole code system"
    );

    for (name, value, disposition) in &DISPOSITIONS {
        let url = format!(
            "{base}/ValueSet/$expand?{BASELINE}&{name}={}",
            urlencode(value)
        );
        let (status, body) = get(&url);

        match disposition {
            Disposition::Refused => {
                assert!(
                    (400..500).contains(&status),
                    "`{name}` must be refused, not ignored - got HTTP {status}. Ignoring it \
                     would let the server answer a narrower request with a broader result"
                );
            }
            Disposition::Honoured { covered_by } => {
                assert!(
                    status == 200 || (400..500).contains(&status),
                    "`{name}` returned HTTP {status}; expected it to be acted on \
                     (see `{covered_by}`)"
                );
            }
            Disposition::CannotAffectResult { because } => {
                assert_eq!(
                    status, 200,
                    "`{name}` is declared harmless to ignore, so it should be accepted"
                );
                let with: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(
                    codes(&with),
                    baseline_codes,
                    "`{name}` is declared unable to affect the result because {because}, \
                     but the expansion membership changed"
                );
            }
        }
    }
}

/// The five implicit SNOMED CT value set URL forms defined by the R4 SNOMED CT
/// page. Each must resolve to its own value set or be refused - never silently
/// substituted for a different one.
#[test]
fn every_implicit_valueset_form_resolves_or_is_refused() {
    let base = start_server();

    let total = |query: &str| -> (u16, Option<u64>) {
        let (status, body) = get(&format!("{base}/ValueSet/$expand?url={}", urlencode(query)));
        if status != 200 {
            return (status, None);
        }
        let v: Value = serde_json::from_str(&body).unwrap();
        (status, v["expansion"]["total"].as_u64())
    };

    let (_, everything) = total("http://snomed.info/sct?fhir_vs");
    let everything = everything.expect("the bare form is the whole code system");

    // `isa/` and `refset/` must name their own value set, not the whole system.
    let (status, isa) = total("http://snomed.info/sct?fhir_vs=isa/73211009");
    assert_eq!(status, 200);
    let isa = isa.unwrap();
    assert!(
        isa < everything,
        "isa/ resolved to the whole code system ({isa} of {everything})"
    );

    let (status, refset) = total("http://snomed.info/sct?fhir_vs=refset/900000000000497000");
    assert_eq!(status, 200, "refset/ should resolve");
    assert!(
        refset.unwrap() < everything,
        "refset/ resolved to the whole code system"
    );

    let (status, _) = total("http://snomed.info/sct?fhir_vs=ecl/<<73211009");
    assert_eq!(status, 200);

    // The bare `refset` form - the set of reference sets - is implemented
    // (`R90`): a strict subset of the whole code system, not a 400.
    let (status, refsets) = total("http://snomed.info/sct?fhir_vs=refset");
    assert_eq!(status, 200, "`?fhir_vs=refset` should now resolve");
    assert!(
        refsets.unwrap() < everything,
        "the set of reference sets should be far smaller than the whole code system"
    );

    // A form the spec defines no further shape for is still refused by name.
    let (status, _) = total("http://snomed.info/sct?fhir_vs=nonsense/1");
    assert_eq!(
        status, 400,
        "an unrecognised `fhir_vs` form must be refused, not substituted"
    );

    // Not an implicit value set at all.
    let (status, _) = total("http://example.org/ValueSet/nope");
    assert_eq!(status, 404, "an unknown value set must not expand");
}

/// Every input parameter of `CodeSystem/$lookup` in FHIR R4, transcribed from
/// <https://hl7.org/fhir/R4/codesystem-operation-lookup.html>. As with
/// [`R4_EXPAND_PARAMETERS`], a parameter missing from [`LOOKUP_DISPOSITIONS`]
/// fails the coverage test below rather than leaving the gap undetected.
const R4_LOOKUP_PARAMETERS: [&str; 7] = [
    "code",
    "system",
    "version",
    "coding",
    "date",
    "displayLanguage",
    "property",
];

/// The declared disposition of every R4 `$lookup` parameter, with a sample
/// value to exercise it. Unlike the `$expand` table, the `Honoured` sample
/// values here are deliberately the ones that *match* the loaded database
/// (matching `code`, matching `system`, matching `version`): the interesting
/// failure mode - a mismatched `system`/`version` being silently ignored
/// rather than refused - is proven by the dedicated
/// `lookup_system_and_version_pass_on_match_and_fail_on_mismatch` test, the
/// same split `check_system_version_passes_on_match_and_fails_on_mismatch`
/// uses for `$expand`.
const LOOKUP_DISPOSITIONS: [(&str, &str, Disposition); 7] = [
    (
        "code",
        "22298006",
        Disposition::Honoured {
            covered_by: "lookup_display_designations_parents",
        },
    ),
    (
        "system",
        "http://snomed.info/sct",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "version",
        "2026-01-01",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "coding",
        "http://snomed.info/sct|22298006",
        Disposition::Refused,
    ),
    ("date", "2020-01-01", Disposition::Refused),
    (
        "displayLanguage",
        "en-GB",
        Disposition::CannotAffectResult {
            because: "this database bakes in a single locale's preferred terms and \
                      designations at `sct ndjson --locale` build time, so no requested \
                      language can change $lookup's display or designation values",
        },
    ),
    (
        "property",
        "parent",
        Disposition::Honoured {
            covered_by: "lookup_display_designations_parents",
        },
    ),
];

/// The `code` used to exercise every `$lookup` disposition: Myocardial
/// infarction, present in the synthetic fixture.
const LOOKUP_BASELINE: &str = "code=22298006";

/// The list of parameters we reason about must match the specification's,
/// exactly - the same gap-detection [`every_r4_expand_parameter_has_a_declared_disposition`]
/// exists for.
#[test]
fn every_r4_lookup_parameter_has_a_declared_disposition() {
    let declared: Vec<&str> = LOOKUP_DISPOSITIONS
        .iter()
        .map(|(name, _, _)| *name)
        .collect();
    for spec_param in R4_LOOKUP_PARAMETERS {
        assert!(
            declared.contains(&spec_param),
            "R4 defines `{spec_param}` on $lookup but it has no declared disposition; \
             decide whether sct honours it, refuses it, or provably cannot be affected by it"
        );
    }
    for name in &declared {
        assert!(
            R4_LOOKUP_PARAMETERS.contains(name),
            "`{name}` is not an R4 $lookup parameter"
        );
    }
    assert_eq!(declared.len(), R4_LOOKUP_PARAMETERS.len());
}

/// Each parameter must actually behave the way the table claims - the same
/// treatment [`every_expand_parameter_behaves_as_declared`] gives `$expand`.
#[test]
fn every_lookup_parameter_behaves_as_declared() {
    let base = start_server();

    let (status, body) = get(&format!("{base}/CodeSystem/$lookup?{LOOKUP_BASELINE}"));
    assert_eq!(status, 200, "baseline lookup should succeed");
    let baseline: Value = serde_json::from_str(&body).unwrap();

    for (name, value, disposition) in &LOOKUP_DISPOSITIONS {
        let url = format!(
            "{base}/CodeSystem/$lookup?{LOOKUP_BASELINE}&{name}={}",
            urlencode(value)
        );
        let (status, body) = get(&url);

        match disposition {
            Disposition::Refused => {
                assert!(
                    (400..500).contains(&status),
                    "`{name}` must be refused, not ignored - got HTTP {status}. Ignoring it \
                     would let the server answer with input the client didn't ask about"
                );
            }
            Disposition::Honoured { covered_by } => {
                assert!(
                    status == 200 || (400..500).contains(&status),
                    "`{name}` returned HTTP {status}; expected it to be acted on \
                     (see `{covered_by}`)"
                );
            }
            Disposition::CannotAffectResult { because } => {
                assert_eq!(
                    status, 200,
                    "`{name}` is declared harmless to ignore, so it should be accepted"
                );
                let with: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(
                    with, baseline,
                    "`{name}` is declared unable to affect the result because {because}, \
                     but the response changed"
                );
            }
        }
    }
}

/// A `system`/`version` matching the loaded release must be honoured; a
/// mismatch must be refused rather than silently answered from whatever *is*
/// loaded - the same failure mode `check_system_version_passes_on_match_and_fails_on_mismatch`
/// guards for `$expand`. Exercised at the `ops::` layer (like that test)
/// rather than over HTTP, so the refusal's diagnostics text is inspectable -
/// an error response's body is otherwise discarded by [`get`].
#[test]
fn lookup_system_and_version_pass_on_match_and_fail_on_mismatch() {
    let (_d, db) = build_db();
    let c = conn(&db);

    assert!(
        ops::check_lookup_system(Some("http://snomed.info/sct")).is_ok(),
        "a matching system must be honoured"
    );
    let err = ops::check_lookup_system(Some("http://loinc.org"))
        .expect_err("a mismatched system must not be silently ignored");
    assert_eq!(err.status, 400);
    assert!(err.diagnostics.contains("loinc.org"));

    // The synthetic fixture's recorded release date.
    let loaded = "2026-01-01";
    assert!(
        ops::check_lookup_version(&c, "version", Some(loaded)).is_ok(),
        "the loaded release's own version must be honoured"
    );
    assert!(ops::check_lookup_version_against(Some(loaded), "version", Some(loaded)).is_ok());
    let err = ops::check_lookup_version(&c, "version", Some("2099-01-01"))
        .expect_err("a mismatched version must not be silently ignored");
    assert_eq!(err.status, 400);
    assert!(
        err.diagnostics.contains("2099-01-01") && err.diagnostics.contains(loaded),
        "diagnostics should name both the demanded and the loaded version: {}",
        err.diagnostics
    );
    assert!(
        ops::check_lookup_version_against(Some(loaded), "version", Some("2099-01-01")).is_err()
    );

    // A present-but-empty `version` (`?version=`) states no requirement at
    // all, the same as omitting the parameter entirely - not a value the
    // server must fail to verify (roadmap R89).
    assert!(
        ops::check_lookup_version(&c, "version", Some("")).is_ok(),
        "an empty version must be treated as no version requirement"
    );
    assert!(
        ops::check_lookup_version(&c, "version", Some("   ")).is_ok(),
        "a whitespace-only version must be treated as no version requirement"
    );
    assert!(ops::check_lookup_version_against(None, "version", None).is_ok());
    assert!(ops::check_lookup_version_against(None, "version", Some(" ")).is_ok());

    // R4 spells this parameter `systemVersion` on `ValueSet/$validate-code`,
    // which shares this check. The diagnostic must name the parameter the
    // client actually sent, or it sends the caller looking for a `version`
    // parameter that operation does not have (roadmap R89).
    let err = ops::check_lookup_version(&c, "systemVersion", Some("2099-01-01"))
        .expect_err("a mismatched version must not be silently ignored");
    assert!(
        err.diagnostics.contains("systemVersion"),
        "diagnostics should name the parameter the client actually sent: {}",
        err.diagnostics
    );
}

/// Every input parameter of `CodeSystem/$validate-code` in FHIR R4,
/// transcribed from <https://hl7.org/fhir/R4/codesystem-operation-validate-code.html>.
/// As with [`R4_LOOKUP_PARAMETERS`], a parameter missing from
/// [`VALIDATE_CODE_DISPOSITIONS`] fails the coverage test below rather than
/// leaving the gap undetected.
const R4_VALIDATE_CODE_PARAMETERS: [&str; 10] = [
    "url",
    "codeSystem",
    "code",
    "version",
    "display",
    "coding",
    "codeableConcept",
    "date",
    "abstract",
    "displayLanguage",
];

/// The declared disposition of every R4 `CodeSystem/$validate-code`
/// parameter, with a sample value to exercise it. `url` and `version` reuse
/// the same `system`/`version` enforcement `$lookup` already has - the code
/// system this server holds is identified the same way regardless of which
/// operation is asking - so both point at the dedicated mismatch test that
/// already exercises those functions directly, rather than duplicating it.
const VALIDATE_CODE_DISPOSITIONS: [(&str, &str, Disposition); 10] = [
    (
        "url",
        "http://snomed.info/sct",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "codeSystem",
        "ignored-inline-codesystem",
        Disposition::Refused,
    ),
    (
        "code",
        "22298006",
        Disposition::Honoured {
            covered_by: "validate_code_known_and_unknown",
        },
    ),
    (
        "version",
        "2026-01-01",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "display",
        "Myocardial infarction",
        Disposition::Honoured {
            covered_by: "validate_code_known_and_unknown",
        },
    ),
    (
        "coding",
        "http://snomed.info/sct|22298006",
        Disposition::Refused,
    ),
    (
        "codeableConcept",
        "ignored-codeable-concept",
        Disposition::Refused,
    ),
    ("date", "2020-01-01", Disposition::Refused),
    (
        "abstract",
        "true",
        Disposition::CannotAffectResult {
            because: "this server never marks a SNOMED CT concept as FHIR-abstract, so no \
                      concept can be excluded or included on the strength of this flag",
        },
    ),
    (
        "displayLanguage",
        "en-GB",
        Disposition::CannotAffectResult {
            because: "this database bakes in a single locale's preferred terms and \
                      designations at `sct ndjson --locale` build time, so no requested \
                      language can change $validate-code's display or message values",
        },
    ),
];

/// The `code` used to exercise every `CodeSystem/$validate-code` disposition:
/// Myocardial infarction, present in the synthetic fixture.
const VALIDATE_CODE_BASELINE: &str = "code=22298006";

/// The list of parameters we reason about must match the specification's,
/// exactly - the same gap-detection [`every_r4_lookup_parameter_has_a_declared_disposition`]
/// exists for.
#[test]
fn every_r4_validate_code_parameter_has_a_declared_disposition() {
    let declared: Vec<&str> = VALIDATE_CODE_DISPOSITIONS
        .iter()
        .map(|(name, _, _)| *name)
        .collect();
    for spec_param in R4_VALIDATE_CODE_PARAMETERS {
        assert!(
            declared.contains(&spec_param),
            "R4 defines `{spec_param}` on CodeSystem/$validate-code but it has no declared \
             disposition; decide whether sct honours it, refuses it, or provably cannot be \
             affected by it"
        );
    }
    for name in &declared {
        assert!(
            R4_VALIDATE_CODE_PARAMETERS.contains(name),
            "`{name}` is not an R4 CodeSystem/$validate-code parameter"
        );
    }
    assert_eq!(declared.len(), R4_VALIDATE_CODE_PARAMETERS.len());
}

/// Each parameter must actually behave the way the table claims - the same
/// treatment [`every_lookup_parameter_behaves_as_declared`] gives `$lookup`.
#[test]
fn every_validate_code_parameter_behaves_as_declared() {
    let base = start_server();

    let (status, body) = get(&format!(
        "{base}/CodeSystem/$validate-code?{VALIDATE_CODE_BASELINE}"
    ));
    assert_eq!(status, 200, "baseline validate-code should succeed");
    let baseline: Value = serde_json::from_str(&body).unwrap();

    for (name, value, disposition) in &VALIDATE_CODE_DISPOSITIONS {
        let url = format!(
            "{base}/CodeSystem/$validate-code?{VALIDATE_CODE_BASELINE}&{name}={}",
            urlencode(value)
        );
        let (status, body) = get(&url);

        match disposition {
            Disposition::Refused => {
                assert!(
                    (400..500).contains(&status),
                    "`{name}` must be refused, not ignored - got HTTP {status}. Ignoring it \
                     would let the server answer with input the client didn't ask about"
                );
            }
            Disposition::Honoured { covered_by } => {
                assert!(
                    status == 200 || (400..500).contains(&status),
                    "`{name}` returned HTTP {status}; expected it to be acted on \
                     (see `{covered_by}`)"
                );
            }
            Disposition::CannotAffectResult { because } => {
                assert_eq!(
                    status, 200,
                    "`{name}` is declared harmless to ignore, so it should be accepted"
                );
                let with: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(
                    with, baseline,
                    "`{name}` is declared unable to affect the result because {because}, \
                     but the response changed"
                );
            }
        }
    }
}

/// Every input parameter of `ValueSet/$validate-code` in FHIR R4, transcribed
/// from <https://hl7.org/fhir/R4/valueset-operation-validate-code.html>.
const R4_VS_VALIDATE_CODE_PARAMETERS: [&str; 13] = [
    "url",
    "context",
    "valueSet",
    "valueSetVersion",
    "code",
    "system",
    "systemVersion",
    "display",
    "coding",
    "codeableConcept",
    "date",
    "abstract",
    "displayLanguage",
];

/// The declared disposition of every R4 `ValueSet/$validate-code` parameter.
/// `system`/`systemVersion` reuse the same code-system-identity enforcement
/// `$lookup` and the `CodeSystem` form of this operation already have, so
/// they point at the same dedicated mismatch test rather than duplicating it.
const VS_VALIDATE_CODE_DISPOSITIONS: [(&str, &str, Disposition); 13] = [
    (
        "url",
        "http://snomed.info/sct?fhir_vs=isa/73211009",
        Disposition::Honoured {
            covered_by: "valueset_validate_code_membership",
        },
    ),
    ("context", "Condition.code", Disposition::Refused),
    (
        "valueSet",
        "ignored-inline-definition",
        Disposition::Refused,
    ),
    ("valueSetVersion", "1", Disposition::Refused),
    (
        "code",
        "46635009",
        Disposition::Honoured {
            covered_by: "valueset_validate_code_membership",
        },
    ),
    (
        "system",
        "http://snomed.info/sct",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "systemVersion",
        "2026-01-01",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "display",
        "Type 1 diabetes mellitus",
        Disposition::Honoured {
            covered_by: "valueset_validate_code_checks_display_on_both_membership_paths",
        },
    ),
    (
        "coding",
        "http://snomed.info/sct|46635009",
        Disposition::Refused,
    ),
    (
        "codeableConcept",
        "ignored-codeable-concept",
        Disposition::Refused,
    ),
    ("date", "2020-01-01", Disposition::Refused),
    (
        "abstract",
        "true",
        Disposition::CannotAffectResult {
            because: "this server never marks a SNOMED CT concept as FHIR-abstract, so no \
                      concept can be excluded or included on the strength of this flag",
        },
    ),
    (
        "displayLanguage",
        "en-GB",
        Disposition::CannotAffectResult {
            because: "this database bakes in a single locale's preferred terms and \
                      designations at `sct ndjson --locale` build time, so no requested \
                      language can change $validate-code's display or message values",
        },
    ),
];

/// `code`/`url` used to exercise every `ValueSet/$validate-code` disposition:
/// Type 1 diabetes mellitus against the implicit `isa/` value set rooted at
/// Diabetes mellitus, both present in the synthetic fixture. An implicit ECL
/// value set is used rather than a stored `.codelist` one because this test
/// file's server is started with no codelist directory configured.
const VS_VALIDATE_CODE_BASELINE: &str =
    "code=46635009&url=http%3A%2F%2Fsnomed.info%2Fsct%3Ffhir_vs%3Disa%2F73211009";

/// The list of parameters we reason about must match the specification's,
/// exactly - the same gap-detection the `CodeSystem` form's coverage test has.
#[test]
fn every_r4_vs_validate_code_parameter_has_a_declared_disposition() {
    let declared: Vec<&str> = VS_VALIDATE_CODE_DISPOSITIONS
        .iter()
        .map(|(name, _, _)| *name)
        .collect();
    for spec_param in R4_VS_VALIDATE_CODE_PARAMETERS {
        assert!(
            declared.contains(&spec_param),
            "R4 defines `{spec_param}` on ValueSet/$validate-code but it has no declared \
             disposition; decide whether sct honours it, refuses it, or provably cannot be \
             affected by it"
        );
    }
    for name in &declared {
        assert!(
            R4_VS_VALIDATE_CODE_PARAMETERS.contains(name),
            "`{name}` is not an R4 ValueSet/$validate-code parameter"
        );
    }
    assert_eq!(declared.len(), R4_VS_VALIDATE_CODE_PARAMETERS.len());
}

/// Each parameter must actually behave the way the table claims - the same
/// treatment the `CodeSystem` form's behaviour test gives it.
#[test]
fn every_vs_validate_code_parameter_behaves_as_declared() {
    let base = start_server();

    let (status, body) = get(&format!(
        "{base}/ValueSet/$validate-code?{VS_VALIDATE_CODE_BASELINE}"
    ));
    assert_eq!(status, 200, "baseline validate-code should succeed");
    let baseline: Value = serde_json::from_str(&body).unwrap();

    for (name, value, disposition) in &VS_VALIDATE_CODE_DISPOSITIONS {
        let url = format!(
            "{base}/ValueSet/$validate-code?{VS_VALIDATE_CODE_BASELINE}&{name}={}",
            urlencode(value)
        );
        let (status, body) = get(&url);

        match disposition {
            Disposition::Refused => {
                assert!(
                    (400..500).contains(&status),
                    "`{name}` must be refused, not ignored - got HTTP {status}. Ignoring it \
                     would let the server answer with input the client didn't ask about"
                );
            }
            Disposition::Honoured { covered_by } => {
                assert!(
                    status == 200 || (400..500).contains(&status),
                    "`{name}` returned HTTP {status}; expected it to be acted on \
                     (see `{covered_by}`)"
                );
            }
            Disposition::CannotAffectResult { because } => {
                assert_eq!(
                    status, 200,
                    "`{name}` is declared harmless to ignore, so it should be accepted"
                );
                let with: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(
                    with, baseline,
                    "`{name}` is declared unable to affect the result because {because}, \
                     but the response changed"
                );
            }
        }
    }
}

/// Every input parameter of `CodeSystem/$subsumes` in FHIR R4, transcribed
/// from <https://hl7.org/fhir/R4/codesystem-operation-subsumes.html>. As with
/// [`R4_LOOKUP_PARAMETERS`], a parameter missing from [`SUBSUMES_DISPOSITIONS`]
/// fails the coverage test below rather than leaving the gap undetected.
const R4_SUBSUMES_PARAMETERS: [&str; 6] =
    ["codeA", "codeB", "system", "version", "codingA", "codingB"];

/// The declared disposition of every R4 `$subsumes` parameter, with a sample
/// value to exercise it. `system`/`version` reuse the same code-system-identity
/// enforcement `$lookup` and both forms of `$validate-code` already have -
/// this server holds one SNOMED CT release regardless of which operation is
/// asking - so both point at the same dedicated mismatch test rather than
/// duplicating it. `codingA`/`codingB` are structured `Coding` datatypes that
/// could name a different code system than `system`; this server only reads
/// bare `codeA`/`codeB` SCTIDs, so both are refused rather than silently
/// compared as if they were plain codes.
const SUBSUMES_DISPOSITIONS: [(&str, &str, Disposition); 6] = [
    (
        "codeA",
        "73211009",
        Disposition::Honoured {
            covered_by: "subsumes_all_outcomes",
        },
    ),
    (
        "codeB",
        "46635009",
        Disposition::Honoured {
            covered_by: "subsumes_all_outcomes",
        },
    ),
    (
        "system",
        "http://snomed.info/sct",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "version",
        "2026-01-01",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "codingA",
        "http://snomed.info/sct|73211009",
        Disposition::Refused,
    ),
    (
        "codingB",
        "http://snomed.info/sct|46635009",
        Disposition::Refused,
    ),
];

/// `codeA`/`codeB` used to exercise every `$subsumes` disposition: Diabetes
/// mellitus (73211009) subsumes Type 1 diabetes mellitus (46635009), both
/// present in the synthetic fixture.
const SUBSUMES_BASELINE: &str = "codeA=73211009&codeB=46635009";

/// The list of parameters we reason about must match the specification's,
/// exactly - the same gap-detection [`every_r4_lookup_parameter_has_a_declared_disposition`]
/// exists for.
#[test]
fn every_r4_subsumes_parameter_has_a_declared_disposition() {
    let declared: Vec<&str> = SUBSUMES_DISPOSITIONS
        .iter()
        .map(|(name, _, _)| *name)
        .collect();
    for spec_param in R4_SUBSUMES_PARAMETERS {
        assert!(
            declared.contains(&spec_param),
            "R4 defines `{spec_param}` on $subsumes but it has no declared disposition; \
             decide whether sct honours it, refuses it, or provably cannot be affected by it"
        );
    }
    for name in &declared {
        assert!(
            R4_SUBSUMES_PARAMETERS.contains(name),
            "`{name}` is not an R4 $subsumes parameter"
        );
    }
    assert_eq!(declared.len(), R4_SUBSUMES_PARAMETERS.len());
}

/// Each parameter must actually behave the way the table claims - the same
/// treatment [`every_lookup_parameter_behaves_as_declared`] gives `$lookup`.
#[test]
fn every_subsumes_parameter_behaves_as_declared() {
    let base = start_server();

    let (status, body) = get(&format!("{base}/CodeSystem/$subsumes?{SUBSUMES_BASELINE}"));
    assert_eq!(status, 200, "baseline subsumes should succeed");
    let baseline: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        baseline["parameter"][0]["valueCode"], "subsumes",
        "baseline should assert Diabetes mellitus subsumes Type 1 diabetes mellitus"
    );

    for (name, value, disposition) in &SUBSUMES_DISPOSITIONS {
        let url = format!(
            "{base}/CodeSystem/$subsumes?{SUBSUMES_BASELINE}&{name}={}",
            urlencode(value)
        );
        let (status, body) = get(&url);

        match disposition {
            Disposition::Refused => {
                assert!(
                    (400..500).contains(&status),
                    "`{name}` must be refused, not ignored - got HTTP {status}. Ignoring it \
                     would let the server answer with input the client didn't ask about"
                );
            }
            Disposition::Honoured { covered_by } => {
                assert!(
                    status == 200 || (400..500).contains(&status),
                    "`{name}` returned HTTP {status}; expected it to be acted on \
                     (see `{covered_by}`)"
                );
            }
            Disposition::CannotAffectResult { because } => {
                assert_eq!(
                    status, 200,
                    "`{name}` is declared harmless to ignore, so it should be accepted"
                );
                let with: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(
                    with, baseline,
                    "`{name}` is declared unable to affect the result because {because}, \
                     but the response changed"
                );
            }
        }
    }
}

/// Every input parameter of `ConceptMap/$translate` in FHIR R4, transcribed
/// from <https://hl7.org/fhir/R4/conceptmap-operation-translate.html>. As with
/// [`R4_LOOKUP_PARAMETERS`], a parameter missing from [`TRANSLATE_DISPOSITIONS`]
/// fails the coverage test below rather than leaving the gap undetected.
const R4_TRANSLATE_PARAMETERS: [&str; 13] = [
    "url",
    "conceptMap",
    "conceptMapVersion",
    "code",
    "system",
    "version",
    "source",
    "coding",
    "codeableConcept",
    "target",
    "targetsystem",
    "dependency",
    "reverse",
];

/// The declared disposition of every R4 `$translate` parameter, with a sample
/// value to exercise it. `code`/`system`/`targetsystem` are the parameters
/// this server actually reads, proven by [`concept_map_translate`] mapping
/// SNOMED CT to ICD-10 and back. `version` reuses the same loaded-release
/// identity check `$lookup`, both forms of `$validate-code`, and `$subsumes`
/// already have. `url` selects a local simple-map view. Installed maps have
/// no independent version, and an inline `conceptMap` is unsupported.
/// `source`/`target` are ValueSet-scoping URIs, not the same thing as
/// `targetsystem` - previously `target` was silently accepted as an alias for
/// `targetsystem`, which is wrong per the R4 definition and is now refused
/// instead. `coding`/`codeableConcept` are structured datatypes normally
/// supplied inline or in a POST body, matching how `$lookup` and both forms
/// of `$validate-code` treat their own `coding` parameter. `dependency` names
/// a context-dependent mapping this server's flat crossmap tables cannot
/// represent. `reverse` would require swapping which side of the mapping is
/// authoritative, which is not implemented.
///
/// [`concept_map_translate`]: https://github.com/pacharanero/sct/blob/main/tests/serve.rs
const TRANSLATE_DISPOSITIONS: [(&str, &str, Disposition); 13] = [
    (
        "url",
        "http://example.org/fhir/ConceptMap/some-map",
        Disposition::Honoured {
            covered_by: "concept_map_canonical_limits_translation",
        },
    ),
    (
        "conceptMap",
        "ignored-inline-conceptmap",
        Disposition::Refused,
    ),
    ("conceptMapVersion", "1.0.0", Disposition::Refused),
    (
        "code",
        "22298006",
        Disposition::Honoured {
            covered_by: "concept_map_translate",
        },
    ),
    (
        "system",
        "http://snomed.info/sct",
        Disposition::Honoured {
            covered_by: "concept_map_translate",
        },
    ),
    (
        "version",
        "2026-01-01",
        Disposition::Honoured {
            covered_by: "lookup_system_and_version_pass_on_match_and_fail_on_mismatch",
        },
    ),
    (
        "source",
        "http://snomed.info/sct?fhir_vs=isa/64572001",
        Disposition::Refused,
    ),
    (
        "coding",
        "http://snomed.info/sct|22298006",
        Disposition::Refused,
    ),
    (
        "codeableConcept",
        "ignored-inline-codeableconcept",
        Disposition::Refused,
    ),
    (
        "target",
        "http://snomed.info/sct?fhir_vs=isa/64572001",
        Disposition::Refused,
    ),
    (
        "targetsystem",
        "http://hl7.org/fhir/sid/icd-10",
        Disposition::Honoured {
            covered_by: "concept_map_translate",
        },
    ),
    ("dependency", "some-dependency", Disposition::Refused),
    ("reverse", "true", Disposition::Refused),
];

/// `system`/`code`/`targetsystem` used to exercise every `$translate`
/// disposition: SNOMED CT Myocardial infarction (22298006) translated to
/// ICD-10, present in the synthetic fixture's ExtendedMap crossmaps (which
/// need the `RefsetMode::All` build below, unlike the other operations'
/// `Simple`-mode fixture).
const TRANSLATE_BASELINE: &str =
    "system=http://snomed.info/sct&code=22298006&targetsystem=http://hl7.org/fhir/sid/icd-10";

fn build_db_all() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let ndjson = dir.path().join("syn.ndjson");
    let db = dir.path().join("syn.db");
    ndjson::run(ndjson::Args {
        rf2_dirs: vec![fixture_dir()],
        locale: "en-GB".to_string(),
        output: Some(ndjson.clone()),
        include_inactive: false,
        refsets: RefsetMode::All,
    })
    .unwrap();
    sqlite::run(sqlite::Args {
        input: ndjson,
        output: Some(db.clone()),
        transitive_closure: false,
        include_self: false,
    })
    .unwrap();
    (dir, db)
}

fn start_server_all() -> String {
    let (dir, db) = build_db_all();
    // The database lives as long as the process; the server borrows it.
    std::mem::forget(dir);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        serve_listener(db, "/", None, None, 4, Vec::new(), listener).unwrap();
    });
    let base = format!("http://127.0.0.1:{port}");
    for _ in 0..50 {
        if ureq::get(&format!("{base}/metadata")).call().is_ok() {
            return base;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    panic!("server did not come up");
}

/// The list of parameters we reason about must match the specification's,
/// exactly - the same gap-detection [`every_r4_lookup_parameter_has_a_declared_disposition`]
/// exists for.
#[test]
fn every_r4_translate_parameter_has_a_declared_disposition() {
    let declared: Vec<&str> = TRANSLATE_DISPOSITIONS
        .iter()
        .map(|(name, _, _)| *name)
        .collect();
    for spec_param in R4_TRANSLATE_PARAMETERS {
        assert!(
            declared.contains(&spec_param),
            "R4 defines `{spec_param}` on $translate but it has no declared disposition; \
             decide whether sct honours it, refuses it, or provably cannot be affected by it"
        );
    }
    for name in &declared {
        assert!(
            R4_TRANSLATE_PARAMETERS.contains(name),
            "`{name}` is not an R4 $translate parameter"
        );
    }
    assert_eq!(declared.len(), R4_TRANSLATE_PARAMETERS.len());
}

/// Each parameter must actually behave the way the table claims - the same
/// treatment [`every_lookup_parameter_behaves_as_declared`] gives `$lookup`.
#[test]
fn every_translate_parameter_behaves_as_declared() {
    let base = start_server_all();

    let (status, body) = get(&format!(
        "{base}/ConceptMap/$translate?{TRANSLATE_BASELINE}"
    ));
    assert_eq!(status, 200, "baseline translate should succeed");
    let baseline: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        baseline["parameter"][0]["valueBoolean"], true,
        "baseline should translate Myocardial infarction to an ICD-10 match"
    );

    for (name, value, disposition) in &TRANSLATE_DISPOSITIONS {
        let url = format!(
            "{base}/ConceptMap/$translate?{TRANSLATE_BASELINE}&{name}={}",
            urlencode(value)
        );
        let (status, body) = get(&url);

        match disposition {
            Disposition::Refused => {
                assert!(
                    (400..500).contains(&status),
                    "`{name}` must be refused, not ignored - got HTTP {status}. Ignoring it \
                     would let the server answer with input the client didn't ask about"
                );
            }
            Disposition::Honoured { covered_by } => {
                assert!(
                    status == 200 || (400..500).contains(&status),
                    "`{name}` returned HTTP {status}; expected it to be acted on \
                     (see `{covered_by}`)"
                );
            }
            Disposition::CannotAffectResult { because } => {
                assert_eq!(
                    status, 200,
                    "`{name}` is declared harmless to ignore, so it should be accepted"
                );
                let with: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(
                    with, baseline,
                    "`{name}` is declared unable to affect the result because {because}, \
                     but the response changed"
                );
            }
        }
    }
}

// --- R17c: CapabilityStatement/metadata accuracy -----------------------

/// One operation `build_router` in `src/commands/serve/mod.rs` actually wires
/// up, transcribed here as the source of truth `/metadata`'s CapabilityStatement
/// is judged against - the same "spec/router derived, not code-trusting"
/// discipline the parameter-disposition tables above apply to individual
/// operation parameters. `conditional` is `true` only for `ConceptMap/$translate`,
/// which `serve_listener` wires up (and `metadata` advertises) only when the
/// loaded database has a `crossmaps` table (`AppState::translate_available`);
/// every other entry here is routed unconditionally.
///
/// `GET /ValueSet` and `GET /ValueSet/{id}` (plain ValueSet read/search, as
/// opposed to `$expand`) are also routed but are deliberately out of scope for
/// this table: `R17c` names only `$expand`, `CodeSystem`/`ValueSet`
/// `$lookup`/`$validate-code`, `$subsumes`, `$translate`, and `CodeSystem` read
/// as its source of truth (see `spec/roadmap.md`).
struct RoutedOperation {
    resource: &'static str,
    name: &'static str,
    definition: &'static str,
    conditional: bool,
}

const ROUTED_OPERATIONS: [RoutedOperation; 8] = [
    RoutedOperation {
        resource: "ValueSet",
        name: "batch-validate-code",
        definition: "https://pacharanero.github.io/sct/commands/serve/#batch-validation",
        conditional: false,
    },
    RoutedOperation {
        resource: "ValueSet",
        name: "batch-validate",
        definition: "https://pacharanero.github.io/sct/commands/serve/#batch-validation",
        conditional: false,
    },
    RoutedOperation {
        resource: "CodeSystem",
        name: "lookup",
        definition: "http://hl7.org/fhir/OperationDefinition/CodeSystem-lookup",
        conditional: false,
    },
    RoutedOperation {
        resource: "CodeSystem",
        name: "validate-code",
        definition: "http://hl7.org/fhir/OperationDefinition/CodeSystem-validate-code",
        conditional: false,
    },
    RoutedOperation {
        resource: "CodeSystem",
        name: "subsumes",
        definition: "http://hl7.org/fhir/OperationDefinition/CodeSystem-subsumes",
        conditional: false,
    },
    RoutedOperation {
        resource: "ValueSet",
        name: "expand",
        definition: "http://hl7.org/fhir/OperationDefinition/ValueSet-expand",
        conditional: false,
    },
    RoutedOperation {
        resource: "ValueSet",
        name: "validate-code",
        definition: "http://hl7.org/fhir/OperationDefinition/ValueSet-validate-code",
        conditional: false,
    },
    RoutedOperation {
        resource: "ConceptMap",
        name: "translate",
        definition: "http://hl7.org/fhir/OperationDefinition/ConceptMap-translate",
        conditional: true,
    },
];

/// Every `(resource type, operation name, operation definition)` triple
/// actually declared in a CapabilityStatement's `rest[0].resource[].operation`.
fn declared_operations(capability: &Value) -> Vec<(String, String, String)> {
    capability["rest"][0]["resource"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|r| {
            let resource_type = r["type"].as_str().unwrap_or_default().to_string();
            r["operation"]
                .as_array()
                .into_iter()
                .flatten()
                .map(move |op| {
                    (
                        resource_type.clone(),
                        op["name"].as_str().unwrap_or_default().to_string(),
                        op["definition"].as_str().unwrap_or_default().to_string(),
                    )
                })
        })
        .collect()
}

/// Does the named resource's `interaction` list declare `code`? This is how
/// FHIR CapabilityStatements represent plain read/search support (as opposed
/// to a named `$operation`) - `read` for `GET /{type}/{id}`, `search-type` for
/// `GET /{type}`.
fn declares_interaction(capability: &Value, resource_type: &str, code: &str) -> bool {
    capability["rest"][0]["resource"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["type"] == resource_type)
        .flat_map(|r| r["interaction"].as_array().into_iter().flatten())
        .any(|i| i["code"] == code)
}

/// Whether `db`'s SQLite schema has a `crossmaps` table - independently
/// reimplementing the exact predicate `serve_listener` uses to compute
/// `AppState::translate_available` (see `src/commands/serve/mod.rs`), so this
/// test's expectation is derived from the database, not borrowed from the
/// production code path it is meant to check.
fn crossmaps_table_present(db: &PathBuf) -> bool {
    let c = conn(db);
    let exists: i64 = c
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'crossmaps'
            )",
            [],
            |r| r.get(0),
        )
        .unwrap();
    exists != 0
}

/// Start a server against an already-built database (unlike [`start_server`] /
/// [`start_server_all`], which build their own), so the caller can inspect the
/// database - here, for [`crossmaps_table_present`] - before handing it to the
/// server. The database lives as long as the process; the server borrows it.
fn start_server_on(db: PathBuf) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        serve_listener(db, "/", None, None, 4, Vec::new(), listener).unwrap();
    });
    let base = format!("http://127.0.0.1:{port}");
    for _ in 0..50 {
        if ureq::get(&format!("{base}/metadata")).call().is_ok() {
            return base;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    panic!("server did not come up");
}

/// Assert `/metadata`'s CapabilityStatement declares exactly [`ROUTED_OPERATIONS`]
/// (filtered by `translate_available`) - no more, no less - plus `CodeSystem`
/// read support, against a running server.
fn assert_metadata_matches_routed_operations(base: &str, translate_available: bool) {
    let (status, body) = get(&format!("{base}/metadata"));
    assert_eq!(status, 200, "/metadata should succeed");
    let capability: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(capability["resourceType"], "CapabilityStatement");

    let declared = declared_operations(&capability);
    let expected: Vec<(&str, &str, &str)> = ROUTED_OPERATIONS
        .iter()
        .filter(|op| !op.conditional || translate_available)
        .map(|op| (op.resource, op.name, op.definition))
        .collect();

    for (resource, name, definition) in &expected {
        assert!(
            declared
                .iter()
                .any(|(r, n, d)| r == resource && n == name && d == definition),
            "`/metadata` does not declare `{resource}/${name}` (`{definition}`), but the \
             server routes it - see `build_router` in `src/commands/serve/mod.rs`"
        );
    }
    assert_eq!(
        declared.len(),
        expected.len(),
        "`/metadata` declares {} operation(s) but only {} are actually routed - it is \
         advertising something the server does not implement.\n  declared: {declared:?}\n  \
         expected: {expected:?}",
        declared.len(),
        expected.len(),
    );

    let declares_concept_map = declared.iter().any(|(r, _, _)| r == "ConceptMap");
    if translate_available {
        assert_eq!(
            capability["instantiates"],
            serde_json::json!(["http://hl7.org/fhir/CapabilityStatement/terminology-server"])
        );
    } else {
        assert!(capability.get("instantiates").is_none());
    }
    assert!(capability["extension"]
        .as_array()
        .unwrap()
        .iter()
        .any(|feature| {
            feature["url"]
                == "http://hl7.org/fhir/uv/application-feature/StructureDefinition/feature"
                && feature["extension"][0]["valueCanonical"]
                    == "http://hl7.org/fhir/uv/tx-ecosystem/FeatureDefinition/CodeSystemAsParameter"
                && feature["extension"][1]["valueBoolean"] == true
        }));
    assert_eq!(
        declares_concept_map, translate_available,
        "`ConceptMap/$translate` must be advertised iff the loaded database has a `crossmaps` \
         table (translate_available={translate_available}), not unconditionally"
    );
    for resource in ["ValueSet", "ConceptMap"] {
        for code in ["read", "search-type"] {
            assert!(
                declares_interaction(&capability, resource, code),
                "{resource} {code}"
            );
        }
    }

    assert!(
        declares_interaction(&capability, "CodeSystem", "read"),
        "`/metadata` must declare a `read` interaction on `CodeSystem` - `GET /CodeSystem/{{id}}` \
         is routed unconditionally (`code_system_read` in `src/commands/serve/mod.rs`)"
    );
    assert!(
        declares_interaction(&capability, "CodeSystem", "search-type"),
        "`/metadata` must declare a `search-type` interaction on `CodeSystem` - `GET /CodeSystem` \
         is routed unconditionally (`code_system_search` in `src/commands/serve/mod.rs`)"
    );
}

/// `/metadata` must advertise exactly the operations the server implements -
/// no more, no less (roadmap `R17c`). Checked against a `Simple`-mode build,
/// where `crossmaps` still exists (populated only by SimpleMap rows - see
/// `simple_mode_omits_extended_maps` in `tests/end_to_end.rs`), so
/// `$translate` is expected to be advertised here too; the assertion is driven
/// by [`crossmaps_table_present`], not by that assumption, so it stays correct
/// even if a future change makes `Simple` mode omit the table.
#[test]
fn metadata_declares_exactly_the_routed_operations_simple_mode() {
    let (dir, db) = build_db();
    let translate_available = crossmaps_table_present(&db);
    std::mem::forget(dir);
    let base = start_server_on(db);
    assert_metadata_matches_routed_operations(&base, translate_available);
}

/// The same check as [`metadata_declares_exactly_the_routed_operations_simple_mode`]
/// against a `RefsetMode::All` build (mirroring [`every_translate_parameter_behaves_as_declared`]'s
/// own `Simple`/`All` split) - the loaded ExtendedMap crossmaps make
/// `translate_available` true here regardless of what `Simple` mode does.
#[test]
fn metadata_declares_exactly_the_routed_operations_all_mode() {
    let (dir, db) = build_db_all();
    let translate_available = crossmaps_table_present(&db);
    std::mem::forget(dir);
    let base = start_server_on(db);
    assert_metadata_matches_routed_operations(&base, translate_available);
}

/// The complementary direction to the two tests above: when the loaded
/// database has no `crossmaps` table, `translate_available` is false and
/// `/metadata` must *not* advertise `ConceptMap/$translate`. Advertising an
/// operation the server cannot honour is precisely the "inaccurate
/// self-description" `R17c` guards against - and the more dangerous direction,
/// since the two tests above only exercise the case where `crossmaps` is
/// present. The committed fixture always populates `crossmaps` (via CTV3
/// SimpleMap rows), so this state is constructed by dropping the table from a
/// built database.
#[test]
fn metadata_omits_translate_when_no_crossmaps_table() {
    let (dir, db) = build_db();
    conn(&db)
        .execute("DROP TABLE IF EXISTS crossmaps", [])
        .unwrap();
    assert!(
        !crossmaps_table_present(&db),
        "crossmaps table should have been dropped for this test"
    );
    std::mem::forget(dir);
    let base = start_server_on(db);
    assert_metadata_matches_routed_operations(&base, false);
    let agent = conformance_agent();
    let (status, bundle) = fhir_request(&agent, "GET", &format!("{base}/ConceptMap"), "");
    assert_eq!(status, 200);
    assert_eq!(bundle["total"], 0);
    assert!(bundle.get("entry").is_none());
    assert_eq!(get(&format!("{base}/ConceptMap/ctv3-to-snomed")).0, 404);
}

#[test]
fn concept_map_search_and_read_preserve_simple_associations() {
    use serde_json::json;
    let (_dir, db) = build_db_all();
    let conn = conn(&db);
    conn.execute_batch("INSERT INTO crossmaps (source_system,source_code,target_system,target_code,map_refset,map_source,map_group,map_priority)
        VALUES ('ctv3','X200','snomed','22298006','rf2-simplemap','rf2_simple_map',1,1),
               ('ctv3','X200','snomed','73211009','rf2-simplemap','rf2_simple_map',1,1),
               ('read2','sample','snomed','73211009','rf2-simplemap','rf2_simple_map',1,1)").unwrap();
    let base = start_server_on(db);
    let agent = conformance_agent();
    let maps = format!("{base}/ConceptMap");
    let url = format!("{maps}/ctv3-to-snomed");
    let fetch = |suffix: &str| fhir_request(&agent, "GET", &format!("{maps}{suffix}"), "");
    let (status, bundle) = fetch("");
    assert_eq!(status, 200);
    assert_eq!(bundle["type"], "searchset");
    assert_eq!(bundle["link"][0]["url"], maps);
    assert_eq!(bundle["total"], 2);
    let entry = &bundle["entry"][0];
    assert_eq!(entry["fullUrl"], url);
    let summary = &entry["resource"];
    assert_eq!(summary["meta"]["tag"][0]["code"], "SUBSETTED");
    assert!(summary.get("group").is_none());
    let filters = [
        "_id=ctv3-to-snomed".into(),
        "name=cTv".into(),
        "source-system=http://read.info/ctv3".into(),
        format!("url={}", urlencode(&url)),
    ];
    for filter in filters {
        let (status, selected) = fetch(&format!(
            "?{filter}&status=active&target-system=http://snomed.info/sct"
        ));
        assert_eq!(status, 200, "{filter}: {selected}");
        assert_eq!(selected["entry"], json!([entry]));
    }
    for query in [
        "?status=retired",
        "?_id=read2-to-snomed&name=Ctv",
        "?target-system=http://read.info/ctv3",
        "?url=urn:absent",
    ] {
        assert_eq!(fetch(query).1["total"], 0, "{query}");
    }
    for query in [
        "?url=",
        "?name=a&name=b",
        "?target=urn:vs",
        "?status=active,retired",
        "/ctv3-to-snomed?name=x",
    ] {
        let (status, body) = fetch(query);
        assert_eq!(status, 400, "{query}: {body}");
        assert_eq!(body["resourceType"], "OperationOutcome");
    }
    let (status, map) = fetch("/ctv3-to-snomed");
    assert_eq!(status, 200);
    for k in ["resourceType", "url", "name", "status", "id"] {
        assert_eq!(map[k], summary[k]);
    }
    assert_eq!(map["url"], url);
    assert!(map.get("version").is_none() && map.get("meta").is_none());
    assert_eq!(
        map["group"],
        json!([{"source":"http://read.info/ctv3", "target":"http://snomed.info/sct", "element":[
            {"code":"C10..","target":[{"code":"73211009","equivalence":"relatedto"}]},
            {"code":"X200","target":[{"code":"22298006","equivalence":"relatedto"},{"code":"73211009","equivalence":"relatedto"}]}
        ]}])
    );
    assert_eq!(
        fetch("/read2-to-snomed").1["group"][0]["source"],
        "http://read.info/readv2"
    );
    assert_eq!(fetch("/absent").0, 404);
    assert_eq!(agent.post(&maps).send_empty().unwrap().status(), 405);
    assert_eq!(agent.delete(&url).call().unwrap().status(), 405);
    assert_eq!(agent.put(&url).send_empty().unwrap().status(), 405);
    assert_eq!(fetch("/ctv3-to-snomed").1, map);
    conn.execute(
        "UPDATE crossmaps SET active=0 WHERE source_system='ctv3'",
        [],
    )
    .unwrap();
    assert_eq!(fetch("/ctv3-to-snomed").0, 404);
    assert_eq!(fetch("").1["total"], 1);
}

#[test]
fn concept_map_canonical_limits_translation() {
    use serde_json::json;
    let (_dir, db) = build_db_all();
    let conn = conn(&db);
    conn.execute_batch("INSERT INTO crossmaps (source_system,source_code,target_system,target_code,map_refset,map_source,map_group,map_priority,map_rule)
        VALUES ('ctv3','X200','snomed','73211009','rf2-simplemap','rf2_simple_map',1,1,'conditional'),
               ('ctv3','X200','snomed','46635009','other','rf2_extended_map',1,1,NULL),
               ('read2','X200','snomed','73211009','import','nhs_data_migration_item9',1,1,NULL)").unwrap();
    let base = start_server_on(db);
    let agent = conformance_agent();
    let url = format!("{base}/ConceptMap/ctv3-to-snomed");
    let (_, map) = fhir_request(&agent, "GET", &url, "");
    assert_eq!(
        map["group"][0]["element"][1]["target"],
        json!([{"code":"22298006","equivalence":"relatedto"}])
    );
    assert_eq!(get(&format!("{base}/ConceptMap/read2-to-snomed")).0, 404);
    let path = format!(
        "ConceptMap/$translate?system=ctv3&code=X200&targetsystem=snomed&url={}",
        urlencode(&url)
    );
    let get_path = |p: &str| fhir_request(&agent, "GET", &format!("{base}/{p}"), "");
    let (status, result) = get_path(&path);
    assert_eq!(status, 200, "{result}");
    assert_eq!(
        result["parameter"],
        json!([{"name":"result","valueBoolean":true},{"name":"match","part":[
        {"name":"equivalence","valueCode":"relatedto"},
        {"name":"concept","valueCoding":{"system":"http://snomed.info/sct","code":"22298006"}},
        {"name":"source","valueUri":url}]}])
    );
    let body = json!({"resourceType":"Parameters", "parameter":[{"name":"url","valueUri":url}, {"name":"system","valueUri":"http://read.info/ctv3"},{"name":"code","valueCode":"X200"},{"name":"targetsystem","valueUri":"http://snomed.info/sct"}]});
    assert_eq!(
        fhir_request(
            &agent,
            "POST",
            &format!("{base}/ConceptMap/$translate"),
            &body.to_string()
        )
        .1,
        result
    );
    let batch = json!({"resourceType":"Bundle","type":"batch","entry":[{"request":{"method":"GET","url":path}}]});
    assert_eq!(
        fhir_request(&agent, "POST", &format!("{base}/"), &batch.to_string()).1["entry"][0]
            ["resource"],
        result
    );
    assert_eq!(
        get_path(&path.replace("X200", "missing")).1["parameter"][0]["valueBoolean"],
        false
    );
    assert_eq!(get_path(&format!("{path}-missing")).0, 404);
    for invalid in [
        path.replace("system=ctv3", "system=read2"),
        path.replace("targetsystem=snomed", "targetsystem=icd10"),
        format!("{path}&conceptMapVersion=1"),
        format!("{path}&version=1"),
    ] {
        assert_eq!(get_path(&invalid).0, 400, "{invalid}");
    }
}

fn codes(vs: &Value) -> Vec<String> {
    vs["expansion"]["contains"]
        .as_array()
        .map(|entries| {
            entries
                .iter()
                .filter_map(|e| e["code"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// --- R17d: OperationOutcome shape conformance for error paths --------------

/// The intended `FhirError` -> HTTP mapping, transcribed from the
/// constructors in `src/commands/serve/fhir.rs` (`FhirError::not_found`,
/// `::invalid`, `::exception`, `::timeout`, `::too_costly`) plus
/// `unsupported_format` (`src/commands/serve/mod.rs`). `R17b`
/// and `R17c` caught defects where a response was well-formed but *wrong* -
/// this is the complementary failure mode: a **malformed** or
/// mismatched-status `OperationOutcome` for a genuine error path. Every issue
/// severity is `"error"`: `FhirError::outcome` never emits anything else.
struct ErrorMapping {
    scenario: &'static str,
    status: u16,
    code: &'static str,
}

const ERROR_MAPPINGS: [ErrorMapping; 6] = [
    ErrorMapping {
        scenario: "not_found",
        status: 404,
        code: "not-found",
    },
    ErrorMapping {
        scenario: "invalid",
        status: 400,
        code: "invalid",
    },
    ErrorMapping {
        scenario: "not-supported (XML-only Accept)",
        status: 406,
        code: "not-supported",
    },
    ErrorMapping {
        scenario: "exception",
        status: 500,
        code: "exception",
    },
    ErrorMapping {
        scenario: "too_costly",
        status: 403,
        code: "too-costly",
    },
    ErrorMapping {
        scenario: "timeout",
        status: 408,
        code: "timeout",
    },
];

/// Look up an [`ErrorMapping`] by its `scenario` name, so call sites read as
/// self-documenting lookups rather than magic array indices.
fn mapping(scenario: &str) -> &'static ErrorMapping {
    ERROR_MAPPINGS
        .iter()
        .find(|m| m.scenario == scenario)
        .unwrap_or_else(|| panic!("no ERROR_MAPPINGS entry named '{scenario}'"))
}

/// GET `url`, returning `(status, body)` for *any* status - unlike [`get`],
/// which discards the body on a non-2xx response. Error paths are exactly
/// what this section tests, so the `OperationOutcome` body must survive.
fn get_any_status(url: &str) -> (u16, String) {
    let resp = ureq::get(url)
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .unwrap_or_else(|e| panic!("request to {url} failed: {e}"));
    let status = resp.status().as_u16();
    let body = resp.into_body().read_to_string().unwrap();
    (status, body)
}

/// Same as [`get_any_status`] but with an extra request header, for the XML
/// `Accept` rejection path.
fn get_any_status_with_header(url: &str, name: &str, value: &str) -> (u16, String) {
    let resp = ureq::get(url)
        .header(name, value)
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .unwrap_or_else(|e| panic!("request to {url} failed: {e}"));
    let status = resp.status().as_u16();
    let body = resp.into_body().read_to_string().unwrap();
    (status, body)
}

/// Assert `body` is a well-formed single-issue `OperationOutcome` with the
/// expected `issue.severity`/`issue.code`, and that `status` matches `mapping`.
fn assert_matches_mapping(mapping: &ErrorMapping, status: u16, body: &str) {
    assert_eq!(
        status, mapping.status,
        "{}: expected HTTP {} for `{}`, got {status}",
        mapping.scenario, mapping.status, mapping.code
    );
    let outcome: Value = serde_json::from_str(body).unwrap_or_else(|e| {
        panic!(
            "{}: response body was not JSON: {e}\n{body}",
            mapping.scenario
        )
    });
    assert_eq!(
        outcome["resourceType"], "OperationOutcome",
        "{}: {outcome}",
        mapping.scenario
    );
    let issue = &outcome["issue"][0];
    assert_eq!(
        issue["severity"], "error",
        "{}: {outcome}",
        mapping.scenario
    );
    assert_eq!(
        issue["code"], mapping.code,
        "{}: {outcome}",
        mapping.scenario
    );
}

/// `GET /CodeSystem/{id}` for an id other than [`fhir::CODE_SYSTEM_ID`] (`sct`)
/// is routed unconditionally (`code_system_read`) and must answer 404 with a
/// well-formed `OperationOutcome`, not just the right status code.
#[test]
fn code_system_read_unknown_id_returns_not_found_outcome() {
    let base = start_server();
    let (status, body) = get_any_status(&format!("{base}/CodeSystem/not-sct"));
    assert_matches_mapping(mapping("not_found"), status, &body);
}

/// `CodeSystem/$lookup` without the required `code` parameter must answer 400
/// with a well-formed `OperationOutcome`.
#[test]
fn lookup_missing_code_returns_invalid_outcome() {
    let base = start_server();
    let (status, body) = get_any_status(&format!("{base}/CodeSystem/$lookup"));
    assert_matches_mapping(mapping("invalid"), status, &body);
}

/// Without a `_format` override, an XML-only Accept header gets a 406.
#[test]
fn xml_only_accept_returns_not_supported_outcome() {
    let base = start_server();
    let (status, body) =
        get_any_status_with_header(&format!("{base}/metadata"), "Accept", "application/xml");
    assert_matches_mapping(mapping("not-supported (XML-only Accept)"), status, &body);
}

/// The complementary failure mode to "known input, well-formed wrong answer":
/// a genuine backend error must still produce a well-formed `OperationOutcome`
/// with `500`/`exception`, not a raw panic, an empty body, or a non-FHIR error
/// page. Dropping `concept_isa` (mirroring `R17c`'s `crossmaps`-drop
/// technique) makes the `property=parent` lookup path fail exactly the way an
/// unexpected schema/data problem would in production, without needing to
/// corrupt the database in a way that could crash the server outright.
#[test]
fn lookup_backend_failure_returns_exception_outcome() {
    let (dir, db) = build_db();
    conn(&db)
        .execute("DROP TABLE IF EXISTS concept_isa", [])
        .unwrap();
    std::mem::forget(dir);
    let base = start_server_on(db);
    let (status, body) = get_any_status(&format!(
        "{base}/CodeSystem/$lookup?code=73211009&property=parent"
    ));
    assert_matches_mapping(mapping("exception"), status, &body);
}

/// `too_costly` (`403`) and `timeout` (`408`) cannot be driven over live HTTP
/// in this suite: `too_costly` needs more concepts than the committed
/// synthetic fixture has (`MAX_COMPOUND_ECL_RESULTS` is 100,000, see
/// `expand_caps_compound_ecl_materialisation_and_reports_too_costly` in
/// `tests/serve.rs`), and `timeout` needs either a genuinely slow query or
/// waiting out the real 30-second `REQUEST_TIMEOUT`. Both error values are
/// already proven reachable through the exact production code path
/// (parse -> bounded evaluation -> `classify_ecl_error`) by the `ops`-level
/// tests in `tests/serve.rs`; what those tests don't check is the
/// `OperationOutcome` *shape* this file is about, so this test drives the
/// same two `FhirError`s through `.outcome()` and checks it directly.
#[test]
fn too_costly_and_timeout_outcomes_match_the_transcribed_mapping() {
    let (_d, db) = build_db();
    let mut c = conn(&db);
    const ECL: &str = "<<73211009 OR 22298006";

    let too_costly =
        ops::expand_with_cap_for_tests(&mut c, Some(ECL), None, 100, 0, false, true, None, 2, None)
            .unwrap_err();
    let outcome = too_costly.outcome();
    assert_matches_mapping(
        mapping("too_costly"),
        too_costly.status,
        &serde_json::to_string(&outcome).unwrap(),
    );

    let overdue = std::time::Instant::now() - Duration::from_secs(1);
    let timeout = ops::expand_with_cap_for_tests(
        &mut c,
        Some(ECL),
        None,
        100,
        0,
        false,
        true,
        Some(overdue),
        usize::MAX,
        None,
    )
    .unwrap_err();
    let outcome = timeout.outcome();
    assert_matches_mapping(
        mapping("timeout"),
        timeout.status,
        &serde_json::to_string(&outcome).unwrap(),
    );
}
