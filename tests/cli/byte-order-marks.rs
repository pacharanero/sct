// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R99: a UTF-8 byte order mark from a Windows tool must not change the answer.

use super::{build_db, build_fst, sct};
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

    let mapped = same_answer(&["map", "--to", "ctv3", "-f", "csv"], db, &ids);
    assert!(mapped.contains("\n22298006,X200,22298006,"), "{mapped}");
    let found = same_answer(&["lookup", "-", "-f", "json"], db, &ids);
    assert!(found.contains("Type 1 diabetes mellitus"), "{found}");
    let found = same_answer(&["lexical", "-", "-f", "json"], db, &["infarction"]);
    assert!(found.contains("\"22298006\""), "{found}");

    let refset = [EXAMPLE_REFSET];
    let members = same_answer(&["refset", "members", "-", "--ids"], db, &refset);
    assert_eq!(members, "46635009\n44054006\n");
    same_answer(&["refset", "info", "-", "-f", "json"], db, &refset);
    same_answer(&["refset", "profile", "-", "-f", "json"], db, &refset);

    let drawn = same_answer(&["diagram", "-"], db, &["22298006"]);
    assert!(
        drawn.starts_with("Myocardial infarction (22298006)"),
        "{drawn}"
    );
    let expanded = same_answer(&["ecl", "expand", "-"], db, &["<<22298006"]);
    assert_eq!(expanded, "22298006\n");
    let compressed = same_answer(&["ecl", "compress", "-"], db, &["22298006"]);
    assert!(compressed.contains("22298006"), "{compressed}");
    let parsed = same_answer(&["scg", "-"], None, &["22298006"]);
    assert!(parsed.contains("22298006"), "{parsed}");
}

#[test]
fn sayt_answers_a_marked_first_query() {
    let tmp = tempfile::tempdir().unwrap();
    let index = build_fst(tmp.path());
    let index = index.to_str().unwrap();
    let hits = same_answer(&["sayt", "--stdio", "--index", index], None, &["infarct"]);
    assert!(hits.contains("\"55641003\""), "{hits}");
}

#[test]
fn files_with_marks_keep_their_first_record() {
    use sct_rs::sdk::{read_codelist, ConceptLine};

    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let codes = tmp.path().join("codes.txt");
    std::fs::write(&codes, format!("{BOM}# header\n22298006\n")).unwrap();
    let map = || {
        let mut command = sct();
        command.args(["map", "--to", "ctv3", "-f", "csv", "--input"]);
        command.arg(&codes).arg("--db").arg(&db);
        command.assert().success()
    };
    let expected = "input,target,snomed,display\n22298006,X200,22298006,Myocardial infarction\n";
    map().stdout(expected);
    std::fs::write(&codes, format!("{BOM}22298006\n")).unwrap();
    map().stdout(expected);

    let list = tmp.path().join("marked.codelist");
    sct()
        .args(["codelist", "new", "--title", "Marked", "--no-edit"])
        .arg(&list)
        .assert()
        .success();
    sct()
        .args(["codelist", "add"])
        .arg(&list)
        .args(["-", "--db"])
        .arg(&db)
        .write_stdin(format!("{BOM}22298006\n"))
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
    std::fs::write(&source, marked).unwrap();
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
