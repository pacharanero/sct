// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R99, SCT-H05: a UTF-8 byte order mark must not hide the first mapping.

use super::{build_db, build_fst, build_ndjson, sct};
use predicates::prelude::*;
use std::fs;
use std::path::Path;

const BOM: &str = "\u{feff}";
const EXAMPLE_REFSET: &str = "991381000000107";

/// Run the command on plain and marked stdin, require identical output and
/// return it.
fn same_answer(args: &[&str], db: Option<&Path>, lines: &[&str]) -> String {
    let run = |prefix: &str| {
        let mut command = sct();
        command.args(args);
        if let Some(db) = db {
            command.arg("--db").arg(db);
        }
        let input: String = lines.iter().map(|l| format!("{prefix}{l}\n")).collect();
        let assert = command.write_stdin(input).assert().success();
        let output = assert.get_output();
        (
            String::from_utf8(output.stdout.clone()).unwrap(),
            String::from_utf8(output.stderr.clone()).unwrap(),
        )
    };
    let plain = run("");
    assert_eq!(run(BOM), plain, "{args:?}");
    plain.0
}

#[test]
fn queries_read_marked_stdin_as_plain_text() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let db = Some(db.as_path());
    // Marks on both lines are what joining two marked files produces.
    let ids = ["22298006", "46635009"];

    let mapped = same_answer(
        &["map", "--to", "ctv3", "-f", "csv"],
        db,
        &["22298006", "73211009"],
    );
    assert!(mapped.contains("\n22298006,X200,22298006,"), "{mapped}");
    assert!(mapped.contains("\n73211009,C10..,73211009,"), "{mapped}");
    let found = same_answer(&["lookup", "-", "-f", "json"], db, &ids);
    assert!(found.contains("Type 1 diabetes mellitus"), "{found}");
    let found = same_answer(&["lexical", "-", "-f", "json"], db, &["infarction"]);
    assert!(found.contains("\"22298006\""), "{found}");

    let refset = [EXAMPLE_REFSET];
    let members = same_answer(&["refset", "members", "-", "--ids"], db, &refset);
    assert_eq!(members, "46635009\n44054006\n");
    for verb in ["info", "profile"] {
        let output = same_answer(&["refset", verb, "-", "-f", "json"], db, &refset);
        let json: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(json["items"][0]["input"], EXAMPLE_REFSET);
    }

    let drawn = same_answer(&["diagram", "-"], db, &["22298006"]);
    assert!(
        drawn.starts_with("Myocardial infarction (22298006)"),
        "{drawn}"
    );
    let expanded = same_answer(&["ecl", "expand", "-"], db, &["<<22298006"]);
    assert_eq!(expanded, "22298006\n");
    let compressed = same_answer(&["ecl", "compress", "-"], db, &ids);
    assert!(ids.iter().all(|id| compressed.contains(id)), "{compressed}");
    let parsed = same_answer(&["scg", "-"], None, &["22298006"]);
    assert!(parsed.contains("22298006"), "{parsed}");
}

#[test]
fn fst_queries_ignore_marks_on_each_line() {
    let tmp = tempfile::tempdir().unwrap();
    let index = build_fst(tmp.path());
    let index = index.to_str().unwrap();
    let queries = ["infarct", "asthma"];
    let hits = same_answer(&["sayt", "--stdio", "--index", index], None, &queries);
    assert!(hits.contains("\"55641003\""), "{hits}");
    let fuzzy = same_answer(
        &["search", "fuzzy", "-", "--index", index, "-f", "json"],
        None,
        &queries,
    );
    let value: serde_json::Value = serde_json::from_str(&fuzzy).unwrap();
    assert_eq!(value["items"][1]["input"], "asthma");
}

#[test]
fn scg_reports_byte_offsets_in_the_original_input() {
    // The invalid '!' follows the three BOM bytes, eight digits and a space.
    sct()
        .args(["scg", "-"])
        .write_stdin(format!("{BOM}22298006 !"))
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("SCG error at byte 12:"));
}

#[test]
fn canonical_ndjson_rejects_a_leading_mark() {
    let tmp = tempfile::tempdir().unwrap();
    let path = build_ndjson(tmp.path());
    sct().arg("info").arg(&path).assert().success();
    let plain = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{BOM}{plain}")).unwrap();
    sct()
        .arg("info")
        .arg(&path)
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("parsing NDJSON record"));
}

#[test]
fn files_with_marks_keep_their_first_record() {
    use sct_rs::sdk::{read_codelist, ConceptLine};

    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let codes = tmp.path().join("codes.txt");
    fs::write(&codes, format!("{BOM}# header\r\n{BOM}22298006\r\n")).unwrap();
    let map = || {
        let mut command = sct();
        command.args(["map", "--to", "ctv3", "-f", "csv", "--input"]);
        command.arg(&codes).arg("--db").arg(&db);
        command.assert().success()
    };
    let expected = "input,target,snomed,display\n22298006,X200,22298006,Myocardial infarction\n";
    map().stdout(expected);
    fs::write(&codes, format!("{BOM}22298006\n")).unwrap();
    map().stdout(expected);

    let list = tmp.path().join("marked.codelist");
    sct()
        .args(["codelist", "new", "--title", "Marked", "--no-edit"])
        .arg(&list)
        .assert()
        .success();
    let original = fs::read_to_string(&list).unwrap();
    fs::write(&list, format!("{BOM}{original}")).unwrap();
    sct()
        .args(["codelist", "add"])
        .arg(&list)
        .args(["-", "--db"])
        .arg(&db)
        .write_stdin(format!("{BOM}# comment\n{BOM}22298006\n"))
        .assert()
        .success();

    let value_set = sct()
        .args(["codelist", "export", "--format", "fhir-json"])
        .arg(&list)
        .assert()
        .success();
    let source = tmp.path().join("marked.json");
    let mut marked = BOM.as_bytes().to_vec();
    marked.extend(&value_set.get_output().stdout);
    fs::write(&source, marked).unwrap();
    let imported = tmp.path().join("imported.codelist");
    sct()
        .args(["codelist", "import", "--from", "fhir-json"])
        .args([&imported, &source])
        .assert()
        .success();

    for path in [&list, &imported] {
        let ids: Vec<_> = read_codelist(path)
            .unwrap()
            .body
            .into_iter()
            .filter_map(|line| match line {
                ConceptLine::Active { id, .. } => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, ["22298006"], "{}", path.display());
    }
}
