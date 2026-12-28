// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Exercise the FHIR router through a running child, including the separate
//! Bundle dispatcher. Keep the SQLite, FST and codelist fixtures under watch.

use super::{
    build_db_all, child, codelist_dir, contains_codes, mutation_resource, param_bool, param_code,
    param_str, Server, Snapshot,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn refuse_mutations(server: &Server, route: &str, allowed: &[&str]) {
    let url = format!("{}{route}", server.base);
    let payload = mutation_resource(route).to_string();
    let agent = &server.agent;
    for method in ["PUT", "PATCH", "DELETE", "POST"] {
        if allowed.contains(&method) {
            continue;
        }
        // Allow refusal from the headers alone. A late body write can race
        // the 405 response and abort the socket on Windows. Never retry.
        let resp = match method {
            "PUT" => agent
                .put(&url)
                .header("Expect", "100-continue")
                .header("Content-Type", "application/fhir+json")
                .send(payload.as_str()),
            "PATCH" => agent
                .patch(&url)
                .header("Expect", "100-continue")
                .header("Content-Type", "application/json-patch+json")
                .send(r#"[{"op":"replace","path":"/status","value":"retired"}]"#),
            "POST" => agent
                .post(&url)
                .header("Expect", "100-continue")
                .header("Content-Type", "application/fhir+json")
                .send(payload.as_str()),
            "DELETE" => agent.delete(&url).call(),
            other => panic!("unhandled mutation method {other}"),
        }
        .unwrap_or_else(|error| panic!("{method} {url}: {error}"));
        assert_eq!(resp.status(), 405, "{method} {url} must be refused");
        let allow = resp
            .headers()
            .get("allow")
            .unwrap_or_else(|| panic!("{method} {url}: 405 without Allow"))
            .to_str()
            .unwrap();
        assert_eq!(
            allow.split(',').map(str::trim).collect::<BTreeSet<_>>(),
            allowed.iter().copied().collect(),
            "{method} {url}: unexpected Allow: {allow}"
        );
        resp.into_body().read_to_vec().unwrap();
    }
}

#[test]
fn fhir_routes_leave_the_database_and_codelists_unchanged() {
    let (_dir, db) = build_db_all();
    child::sct()
        .args(["fst", "build", "--ndjson"])
        .arg(db.with_extension("ndjson"))
        .arg("--output")
        .arg(db.with_extension("fst"))
        .assert()
        .success();
    let lists = codelist_dir();
    let database = Snapshot::delete_mode(&db);
    let codelists = Snapshot::capture(lists.path());
    let server = Server::start(
        child::sct_std()
            .args(["serve", "--fhir-base", "/fhir", "--pool-size", "2", "--db"])
            .arg(&db)
            .arg("--codelists")
            .arg(lists.path()),
    );
    assert!(server.base.ends_with("/fhir"), "{}", server.base);
    let fixture = Fixture {
        server: &server,
        database: &database,
        codelists: &codelists,
    };
    fixture.discovery_and_resources();
    fixture.operations_and_bundles();
    fixture.batch_validation();
    server.stop();
    database.assert_unchanged("serve shutdown");
    codelists.assert_unchanged("serve shutdown");
}

struct Fixture<'a> {
    server: &'a Server,
    database: &'a Snapshot<'a>,
    codelists: &'a Snapshot<'a>,
}

impl Fixture<'_> {
    fn unchanged(&self, route: &str) {
        self.database.assert_unchanged(route);
        self.codelists.assert_unchanged(route);
    }

    fn query(&self, path: &str, post: Option<&Value>) -> Value {
        let result = self.server.json(path, post);
        self.unchanged(path);
        result
    }

    fn methods(&self, path: &str, allowed: &[&str]) {
        refuse_mutations(self.server, path, allowed);
        self.unchanged(path);
    }

    fn discovery_and_resources(&self) {
        for (path, kind) in [
            ("/metadata", "CapabilityStatement"),
            ("/metadata?mode=terminology", "TerminologyCapabilities"),
        ] {
            let metadata = self.query(path, None);
            assert_eq!(metadata["resourceType"], kind);
            assert_eq!(metadata["implementation"]["url"], self.server.base);
            self.methods(path, &["GET", "HEAD"]);
        }
        for (collection, id) in [
            ("CodeSystem", "sct"),
            ("ValueSet", "diabetes"),
            ("ConceptMap", "ctv3-to-snomed"),
        ] {
            let search = format!("/{collection}");
            let instance = format!("{search}/{id}");
            let bundle = self.query(&search, None);
            assert!(
                bundle["entry"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| e["resource"]["id"] == id),
                "{search}: {bundle}"
            );
            let resource = self.query(&instance, None);
            assert_eq!(resource["resourceType"], collection);
            assert_eq!(resource["id"], id);
            self.methods(&search, &["GET", "HEAD"]);
            self.methods(&instance, &["GET", "HEAD"]);
        }
        let result = self.query("/autocomplete?q=myocardial", None);
        assert!(result["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["id"] == "22298006"));
        self.methods("/autocomplete", &["GET", "HEAD"]);
    }

    fn operations_and_bundles(&self) {
        let empty = json!({"resourceType": "Parameters"});
        for body in [None, Some(&empty)] {
            let versions = self.query("/$versions", body);
            assert_eq!(param_code(&versions, "version"), Some("4.0"));
            let expanded = self.query("/ValueSet/diabetes/$expand", body);
            let mut codes = contains_codes(&expanded);
            codes.sort();
            assert_eq!(codes, ["44054006", "46635009"]);
        }
        for path in ["/$versions", "/ValueSet/diabetes/$expand"] {
            self.methods(path, &["GET", "HEAD", "POST"]);
        }

        // Exercise the same six installed operations as GET, POST Parameters,
        // and GET entries in both accepted Bundle types.
        let mut entries = Vec::new();
        for op in OPERATIONS {
            let query = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(op.inputs.iter().map(|(name, _, value)| (name, value)))
                .finish();
            let path = format!("{}?{query}", op.route);
            let params: Vec<_> = op
                .inputs
                .iter()
                .map(|(name, kind, value)| json!({"name":name, (*kind):value}))
                .collect();
            let body = json!({"resourceType":"Parameters", "parameter":params});
            (op.check)(&self.query(&path, None));
            (op.check)(&self.query(op.route, Some(&body)));
            self.methods(op.route, &["GET", "HEAD", "POST"]);
            entries.push(json!({"request":{"method":"GET","url":path.trim_start_matches('/')}}));
        }
        // Axum nests the root route at the base itself, without a trailing slash.
        for kind in ["batch", "transaction"] {
            let bundle = json!({"resourceType":"Bundle","type":kind,"entry":entries});
            let result = self.query("", Some(&bundle));
            let responses = result["entry"].as_array().unwrap();
            assert_eq!(responses.len(), OPERATIONS.len());
            for (entry, op) in responses.iter().zip(OPERATIONS) {
                assert_eq!(entry["response"]["status"], "200", "{}: {entry}", op.route);
                (op.check)(&entry["resource"]);
            }
        }
        self.methods("", &["POST"]);
    }

    fn batch_validation(&self) {
        let item = |code: &str| {
            json!({"name":"validation", "resource":{
                "resourceType":"Parameters", "parameter":[
                    {"name":"code","valueCode":code},
                    {"name":"system","valueUri":SNOMED}
                ]
            }})
        };
        let body = json!({"resourceType":"Parameters","parameter":[
            {"name":"url","valueUri":DIABETES}, item("46635009"), item("22298006")
        ]});
        for route in [
            "/ValueSet/$batch-validate-code",
            "/ValueSet/$batch-validate",
        ] {
            let result = self.query(route, Some(&body));
            let rows = result["parameter"].as_array().unwrap();
            assert_eq!(rows.len(), 2);
            assert_eq!(param_bool(&rows[0]["resource"], "result"), Some(true));
            assert_eq!(param_bool(&rows[1]["resource"], "result"), Some(false));
            self.methods(route, &["POST"]);
        }
    }
}

const SNOMED: &str = "http://snomed.info/sct";
const DIABETES: &str = "http://snomed.info/sct?fhir_vs=ecl/<<73211009";

struct Operation {
    route: &'static str,
    inputs: &'static [(&'static str, &'static str, &'static str)],
    check: fn(&Value),
}

const OPERATIONS: &[Operation] = &[
    Operation {
        route: "/CodeSystem/$lookup",
        inputs: &[
            ("system", "valueUri", SNOMED),
            ("code", "valueCode", "22298006"),
        ],
        check: |v| assert_eq!(param_str(v, "display"), Some("Myocardial infarction")),
    },
    Operation {
        route: "/CodeSystem/$validate-code",
        inputs: &[
            ("url", "valueUri", SNOMED),
            ("code", "valueCode", "22298006"),
        ],
        check: |v| assert_eq!(param_bool(v, "result"), Some(true)),
    },
    Operation {
        route: "/CodeSystem/$subsumes",
        inputs: &[
            ("codeA", "valueCode", "73211009"),
            ("codeB", "valueCode", "46635009"),
        ],
        check: |v| assert_eq!(param_code(v, "outcome"), Some("subsumes")),
    },
    Operation {
        route: "/ValueSet/$expand",
        inputs: &[("url", "valueUri", DIABETES)],
        check: |v| {
            let mut codes = contains_codes(v);
            codes.sort();
            assert_eq!(codes, ["44054006", "46635009", "73211009"]);
        },
    },
    Operation {
        route: "/ValueSet/$validate-code",
        inputs: &[
            ("url", "valueUri", DIABETES),
            ("code", "valueCode", "46635009"),
        ],
        check: |v| assert_eq!(param_bool(v, "result"), Some(true)),
    },
    Operation {
        route: "/ConceptMap/$translate",
        inputs: &[
            ("system", "valueUri", SNOMED),
            ("code", "valueCode", "22298006"),
            ("targetsystem", "valueUri", "http://hl7.org/fhir/sid/icd-10"),
        ],
        check: |v| {
            assert_eq!(param_bool(v, "result"), Some(true));
            assert!(
                v["parameter"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|p| p["name"] == "match")
                    .flat_map(|p| p["part"].as_array().unwrap())
                    .any(|part| part["name"] == "concept"
                        && part["valueCoding"]["system"] == "http://hl7.org/fhir/sid/icd-10"
                        && part["valueCoding"]["code"] == "I219"),
                "{v}"
            );
        },
    },
];
