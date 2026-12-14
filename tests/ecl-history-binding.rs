// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

//! Issue #132: history binds to its subexpression, not an enclosing refinement.

use rusqlite::{Connection, OpenFlags};
use sct_rs::commands::{ndjson, sqlite};
use sct_rs::sdk::Snomed;
use std::error::Error;
use std::path::PathBuf;
use std::process::Command;

const MI: &[&str] = &["22298006"];
const WITH_HISTORY: &[&str] = &["22298006", "9468002"];
#[rustfmt::skip]
const CASES: &[(&str, &[&str])] = &[
    ("<<404684003 : 363698007 = 74281007", MI),
    ("<<404684003 : 363698007 = 74281007 {{ + HISTORY-MOD }}", MI),
    ("<<404684003 : 363698007 = (74281007) {{ + HISTORY-MOD }}", MI),
    ("<<404684003 : 363698007 = (74281007 {{ + HISTORY-MOD }})", MI),
    ("(<<404684003 : 363698007 = 74281007) {{ + HISTORY-MOD }}", WITH_HISTORY),
    ("<<404684003 {{ + HISTORY-MOD }} : 363698007 = 74281007", MI),
    ("<<404684003 : 363698007 {{ + HISTORY-MOD }} = 74281007", MI),
    ("<<404684003 : 363698007 = 74281007 {{ + HISTORY-MOD }}, 116676008 = 55641003", MI),
    ("<<404684003 : 363698007 = 74281007 {{ + HISTORY-MOD }} AND 116676008 = 55641003", MI),
    ("<<404684003 : 363698007 = 74281007 {{ + HISTORY (900000000000526001) }}", MI),
    ("(<<404684003 : 363698007 = 74281007) {{ + HISTORY (900000000000526001) }}", WITH_HISTORY),
    ("(<<404684003 : 363698007 = 74281007) {{ + HISTORY (900000000000527005) }}", MI),
    ("<<404684003 : { 363698007 = 74281007 {{ + HISTORY-MOD }}, 116676008 = 55641003 }", MI),
    ("(<<404684003 : { 363698007 = 74281007, 116676008 = 55641003 }) {{ + HISTORY-MOD }}", WITH_HISTORY),
];

fn build(tct: bool) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("synthetic.ndjson");
    let db = dir.path().join("synthetic.db");
    ndjson::run(ndjson::Args {
        rf2_dirs: vec![PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z")],
        locale: "en-GB".into(),
        output: Some(input.clone()),
        // Keep history sources present so SDK/CLI and FHIR see the same universe.
        include_inactive: true,
        refsets: ndjson::RefsetMode::All,
    })
    .unwrap();
    sqlite::run(sqlite::Args {
        input,
        output: Some(db.clone()),
        transitive_closure: tct,
        include_self: false,
    })
    .unwrap();

    let sdk = Snomed::open(&db).unwrap();
    assert_eq!(sdk.has_transitive_closure(), tct);
    for (id, name, active) in [
        ("22298006", "Myocardial infarction", true),
        ("74281007", "Myocardium structure", true),
        ("9468002", "Inactive example disorder", false),
    ] {
        let concept = sdk.concept(id).unwrap().expect("fixture concept present");
        assert_eq!(concept.preferred_term, name, "{id}");
        assert_eq!(concept.active, active, "{id}");
    }
    // Independent fixture evidence, not an oracle derived from ECL evaluation.
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    for (attribute, value) in [("363698007", "74281007"), ("116676008", "55641003")] {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM concept_relationships
             WHERE source_id = ?1 AND type_id = ?2 AND destination_id = ?3 AND group_num = 1",
                ["22298006", attribute, value],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM concept_history
         WHERE source_id = ?1 AND association = ?2 AND target_id = ?3",
            ["9468002", "replaced_by", "22298006"],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    (dir, db)
}

fn check(
    failures: &mut Vec<String>,
    context: &str,
    actual: Result<Vec<String>, String>,
    expected: &[&str],
) {
    match actual {
        Ok(mut ids) => {
            ids.sort();
            if ids != expected {
                failures.push(format!("{context}: expected {expected:?}, got {ids:?}"));
            }
        }
        Err(error) => failures.push(format!("{context}: {error}")),
    }
}

#[test]
fn history_binding_sdk_and_cli() {
    let mut failures = Vec::new();
    for tct in [false, true] {
        let (dir, db) = build(tct);
        let sdk = Snomed::open(&db).unwrap();
        // MemberOf returns the inactive source, not the active replacement.
        assert_eq!(sdk.expand("^900000000000526001").unwrap(), ["9468002"]);
        for &(expression, expected) in CASES {
            check(
                &mut failures,
                &format!("SDK tct={tct}: {expression}"),
                sdk.expand(expression).map_err(|e| e.to_string()),
                expected,
            );
            let output = Command::new(env!("CARGO_BIN_EXE_sct"))
                .args(["ecl", "expand", expression, "--format", "json", "--db"])
                .arg(&db)
                .current_dir(dir.path())
                .env("SCT_DATA_HOME", dir.path())
                .output()
                .unwrap();
            let actual = if output.status.success() {
                serde_json::from_slice::<Vec<String>>(&output.stdout).map_err(|e| e.to_string())
            } else {
                Err(String::from_utf8_lossy(&output.stderr).into_owned())
            };
            check(
                &mut failures,
                &format!("CLI tct={tct}: {expression}"),
                actual,
                expected,
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[cfg(feature = "serve")]
#[test]
fn history_binding_fhir_preserves_active_only() {
    use sct_rs::commands::serve::ops;

    let mut failures = Vec::new();
    for tct in [false, true] {
        let (_dir, db) = build(tct);
        let mut conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        for &(expression, expected) in CASES {
            for active_only in [false, true] {
                let expected = if active_only { MI } else { expected };
                let context = format!("FHIR tct={tct} active_only={active_only}: {expression}");
                let actual = ops::expand(
                    &mut conn,
                    Some(expression),
                    None,
                    100,
                    0,
                    false,
                    active_only,
                    None,
                    None,
                )
                .map_err(|e| format!("{e:?}"))
                .map(|value| {
                    if value["expansion"]["total"] != serde_json::json!(expected.len()) {
                        failures.push(format!("{context}: incorrect total: {value}"));
                    }
                    value["expansion"]["contains"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|entry| entry["code"].as_str().unwrap().to_owned())
                        .collect()
                });
                check(&mut failures, &context, actual, expected);
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// R92: move one real fixture row to a different group. Only the grouped
/// query should lose the match and hence its historical source.
#[test]
fn group_boundaries_preserved_across_interfaces() {
    let grouped =
        "<<404684003 : { 363698007 = 74281007 {{ + HISTORY-MOD }}, 116676008 = 55641003 }";
    let flat = "<<404684003 : 363698007 = 74281007, 116676008 = 55641003";
    for tct in [false, true] {
        let (dir, db) = build(tct);
        for split in [false, true] {
            if split {
                let c = Connection::open(&db).unwrap();
                assert_eq!(c.execute("UPDATE concept_relationships SET group_num=2 WHERE source_id='22298006' AND type_id='116676008'",[]).unwrap(),1);
            }
            let sdk = Snomed::open(&db).unwrap();
            let expected = if split { &[][..] } else { MI };
            assert_eq!(sdk.expand(grouped).unwrap(), expected);
            assert_eq!(sdk.expand(flat).unwrap(), MI);
            #[cfg(feature = "serve")]
            {
                use sct_rs::commands::serve::ops;
                let mut conn =
                    Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
                let vs = ops::expand(
                    &mut conn,
                    Some(grouped),
                    None,
                    100,
                    0,
                    false,
                    true,
                    None,
                    None,
                )
                .unwrap();
                assert_eq!(vs["expansion"]["total"], expected.len());
                let result =
                    ops::validate_code_in_ecl(&mut conn, grouped, MI[0], None, None).unwrap();
                assert_eq!(result["parameter"][0]["valueBoolean"], !split);
            }
            let codelist = dir.path().join(format!("group-{split}.codelist"));
            let run = |args: &[&str]| {
                Command::new(env!("CARGO_BIN_EXE_sct"))
                    .args(args)
                    .current_dir(dir.path())
                    .env("SCT_DATA_HOME", dir.path())
                    .output()
                    .unwrap()
            };
            let path = codelist.to_str().unwrap();
            let database = db.to_str().unwrap();
            let out = run(&[
                "ecl", "expand", grouped, "--format", "json", "--db", database,
            ]);
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(
                serde_json::from_slice::<Vec<String>>(&out.stdout).unwrap(),
                expected
            );
            assert!(run(&[
                "codelist",
                "new",
                path,
                "--title",
                "Role groups",
                "--no-edit"
            ])
            .status
            .success());
            let out = run(&["codelist", "add", path, "--ecl", grouped, "--db", database]);
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let list = sct_rs::sdk::read_codelist(&codelist).unwrap();
            assert_eq!(
                list.body
                    .iter()
                    .filter_map(|line| line.sctid())
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }
}

// Never flatten a nested group even when its contents would otherwise match.
const NESTED_WITH_HISTORY: &[&str] = &[
    "<<404684003 : { { 363698007 = 74281007 {{ + HISTORY-MOD }} }, 116676008 = 55641003 }",
    "(<<404684003 : { 363698007 = 74281007, { 116676008 = 55641003 } }) {{ + HISTORY-MOD }}",
];

#[test]
fn nested_groups_are_rejected_by_sdk_and_cli() {
    let mut failures = Vec::new();
    for tct in [false, true] {
        let (dir, db) = build(tct);
        let sdk = Snomed::open(&db).unwrap();
        let codelist = dir.path().join("grouped.codelist");
        let created = Command::new(env!("CARGO_BIN_EXE_sct"))
            .args(["codelist", "new"])
            .arg(&codelist)
            .args(["--title", "Grouped refinement guard", "--no-edit"])
            .current_dir(dir.path())
            .env("SCT_DATA_HOME", dir.path())
            .output()
            .unwrap();
        assert!(
            created.status.success(),
            "{}",
            String::from_utf8_lossy(&created.stderr)
        );
        let original_codelist = std::fs::read(&codelist).unwrap();
        for &expression in NESTED_WITH_HISTORY {
            match sdk.expand(expression) {
                Ok(ids) => failures.push(format!(
                    "SDK tct={tct}: {expression}: expected an error, got {ids:?}"
                )),
                Err(error) => {
                    if !error.to_string().contains("unsupported ECL construct") {
                        failures.push(format!(
                            "SDK tct={tct}: {expression}: expected 'unsupported ECL construct', got: {error}"
                        ));
                    }
                    let mut source: &(dyn Error + 'static) = &error;
                    let mut typed_source_found = false;
                    loop {
                        if source.is::<sct_rs::ecl::eval::UnsupportedConstructError>() {
                            typed_source_found = true;
                            break;
                        }
                        let Some(next) = source.source() else {
                            break;
                        };
                        source = next;
                    }
                    if !typed_source_found {
                        failures.push(format!(
                            "SDK tct={tct}: {expression}: typed unsupported-construct source was not preserved"
                        ));
                    }
                }
            }

            let output = Command::new(env!("CARGO_BIN_EXE_sct"))
                .args(["ecl", "expand", expression, "--format", "json", "--db"])
                .arg(&db)
                .current_dir(dir.path())
                .env("SCT_DATA_HOME", dir.path())
                .output()
                .unwrap();
            if output.status.success() {
                failures.push(format!(
                    "CLI tct={tct}: {expression}: expected failure, got: {}",
                    String::from_utf8_lossy(&output.stdout)
                ));
                continue;
            }
            if !output.stdout.is_empty() {
                failures.push(format!(
                    "CLI tct={tct}: {expression}: expected empty stdout on failure, got: {}",
                    String::from_utf8_lossy(&output.stdout)
                ));
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.contains("unsupported ECL construct") {
                failures.push(format!(
                    "CLI tct={tct}: {expression}: expected 'unsupported ECL construct' on stderr, got: {stderr}"
                ));
            }

            let output = Command::new(env!("CARGO_BIN_EXE_sct"))
                .args(["codelist", "add"])
                .arg(&codelist)
                .args(["--ecl", expression, "--db"])
                .arg(&db)
                .current_dir(dir.path())
                .env("SCT_DATA_HOME", dir.path())
                .output()
                .unwrap();
            if output.status.success() {
                failures.push(format!(
                    "codelist tct={tct}: {expression}: expected failure, got: {}",
                    String::from_utf8_lossy(&output.stdout)
                ));
            }
            if !output.stdout.is_empty() {
                failures.push(format!(
                    "codelist tct={tct}: {expression}: expected empty stdout on failure, got: {}",
                    String::from_utf8_lossy(&output.stdout)
                ));
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.contains("unsupported ECL construct") {
                failures.push(format!(
                    "codelist tct={tct}: {expression}: expected 'unsupported ECL construct' on stderr, got: {stderr}"
                ));
            }
            if std::fs::read(&codelist).unwrap() != original_codelist {
                failures.push(format!(
                    "codelist tct={tct}: {expression}: failed evaluation modified the codelist"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[cfg(feature = "serve")]
#[test]
fn nested_groups_are_a_client_error_over_fhir() {
    use sct_rs::commands::serve::ops;

    let mut failures = Vec::new();
    for tct in [false, true] {
        let (_dir, db) = build(tct);
        let mut conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        for &expression in NESTED_WITH_HISTORY {
            for active_only in [false, true] {
                let context = format!("FHIR tct={tct} active_only={active_only}: {expression}");
                match ops::expand(
                    &mut conn,
                    Some(expression),
                    None,
                    100,
                    0,
                    false,
                    active_only,
                    None,
                    None,
                ) {
                    Ok(value) => failures.push(format!(
                        "{context}: expected an OperationOutcome error, got a set: {value}"
                    )),
                    Err(error) => {
                        if error.status != 400 {
                            failures.push(format!(
                                "{context}: expected HTTP 400, got {}: {}",
                                error.status, error.diagnostics
                            ));
                        }
                        if error.code != "invalid" {
                            failures.push(format!(
                                "{context}: expected issue code 'invalid', got {}",
                                error.code
                            ));
                        }
                        if !error.diagnostics.contains("unsupported ECL construct") {
                            failures.push(format!(
                                "{context}: expected diagnostics naming the unsupported construct, got: {}",
                                error.diagnostics
                            ));
                        }
                        let outcome = error.outcome();
                        if outcome["resourceType"] != "OperationOutcome"
                            || outcome["issue"][0]["code"] != "invalid"
                        {
                            failures.push(format!(
                                "{context}: expected an invalid OperationOutcome, got: {outcome}"
                            ));
                        }
                    }
                }
            }

            let error = ops::validate_code_in_ecl(&mut conn, expression, "22298006", None, None)
                .expect_err("nested groups should be refused");
            if error.status != 400
                || error.code != "invalid"
                || !error.diagnostics.contains("unsupported ECL construct")
            {
                failures.push(format!(
                    "FHIR validate-code tct={tct}: {expression}: expected 400/invalid unsupported-construct error, got {}/{}/{}",
                    error.status, error.code, error.diagnostics
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// R102a: an explicit `HISTORY (X)` names the reference set by id, so it must
/// still apply when `X` itself is absent from `concepts`.
#[test]
fn explicit_history_refset_absent_from_concepts() {
    for tct in [false, true] {
        let (_dir, db) = build(tct);
        {
            let conn = Connection::open(&db).unwrap();
            let n = conn
                .execute("DELETE FROM concepts WHERE id = '900000000000526001'", [])
                .unwrap();
            assert_eq!(n, 1);
        }
        let sdk = Snomed::open(&db).unwrap();
        let base = "(<<404684003 : 363698007 = 74281007)";
        for supplement in ["HISTORY-MOD", "HISTORY (900000000000526001)"] {
            let mut ids = sdk
                .expand(&format!("{base} {{{{ + {supplement} }}}}"))
                .unwrap();
            ids.sort();
            assert_eq!(ids, WITH_HISTORY, "tct={tct} {supplement}");
        }
        // Same semantics at every depth of AND / OR / MINUS.
        let a = "900000000000526001";
        let b = "900000000000527005";
        for (refsets, expected) in [
            (format!("{a} AND {a}"), WITH_HISTORY),
            (format!("{a} OR {a}"), WITH_HISTORY),
            (format!("{a} OR {b}"), WITH_HISTORY),
            (format!("({a} OR {b}) MINUS {b}"), WITH_HISTORY),
            (format!("{a} MINUS {b}"), WITH_HISTORY),
            (format!("{a} MINUS {a}"), MI),
            (format!("{a} AND {b}"), MI),
            (format!("{b} MINUS {a}"), MI),
        ] {
            let mut ids = sdk
                .expand(&format!("{base} {{{{ + HISTORY ({refsets}) }}}}"))
                .unwrap();
            ids.sort();
            assert_eq!(ids, expected, "tct={tct} HISTORY ({refsets})");
        }
        // A different refset still excludes the REPLACED BY association.
        let ids = sdk
            .expand(&format!("{base} {{{{ + HISTORY (900000000000527005) }}}}"))
            .unwrap();
        assert_eq!(ids, MI);
    }
}
