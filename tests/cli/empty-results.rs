// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R99: successful queries with no matches still produce one structured document.

use super::{build_db, build_db_from, build_fst_from, build_ndjson_with, read_yaml_1_1, sct};
use assert_cmd::assert::Assert;
use predicates::prelude::*;
use serde_json::{json, Value};
use std::path::Path;

const EXAMPLE_REFSET: &str = "991381000000107";

/// Compare the complete documents, including any provenance wrapper.
fn json_and_yaml(run: impl Fn(&str) -> Assert) -> Value {
    let json = run("json").success();
    let yaml = run("yaml").success();
    let value: Value =
        serde_json::from_slice(&json.get_output().stdout).unwrap_or_else(|e| panic!("{e}: {json}"));
    assert_eq!(read_yaml_1_1(&yaml.get_output().stdout), value, "{yaml}");
    value
}

#[test]
fn refset_list_without_refsets_keeps_the_notice_off_stdout() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson_with(tmp.path(), &["--refsets", "none"]);
    let db = build_db_from(&ndjson);
    let list = |args: &[&str]| {
        sct()
            .args(["refset", "list", "--db"])
            .arg(&db)
            .args(args)
            .assert()
            .stderr(predicate::str::contains("No refset members loaded"))
            .stderr(predicate::str::contains("--refsets simple"))
    };

    list(&[]).success().stdout("");
    list(&["--template", "{id}"]).success().stdout("");
    list(&["--provenance"]).success().stdout("");
    let alias = list(&["--json"])
        .success()
        .stderr(predicate::str::contains("deprecated"));
    assert_eq!(
        serde_json::from_slice::<Value>(&alias.get_output().stdout).unwrap(),
        json!([])
    );

    let plain = json_and_yaml(|format| list(&["--format", format]));
    assert_eq!(plain, json!([]));
    let wrapped = json_and_yaml(|format| list(&["--format", format, "--provenance"]));
    assert_eq!(wrapped["refsets"], plain);
    assert_eq!(wrapped["_provenance"]["release_date"], "2026-01-01");
}

#[test]
fn refset_list_reports_loaded_members_and_propagates_query_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let list = |format: &str| {
        sct()
            .args(["refset", "list", "--format", format, "--db"])
            .arg(&db)
            .assert()
    };
    let rows = json_and_yaml(|format| list(format).stderr(""));
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["id"], EXAMPLE_REFSET);
    assert_eq!(rows[0]["member_count"], 2);

    // A missing table must never look like a successful empty list.
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute("DROP TABLE refset_members", [])
        .unwrap();
    for format in ["json", "yaml"] {
        list(format)
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains("refset_members"));
    }
}

#[test]
fn empty_query_results_are_one_structured_document() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson_with(tmp.path(), &["--refsets", "none"]);
    let db = build_db_from(&ndjson);
    let index = build_fst_from(&ndjson);
    let nothing = "definitely-no-such-concept";
    let gb_english = "900000000000508004";

    // The refset concept is present, but we skipped its two memberships.
    // The last column is the JSON pointer to the collection in both formats.
    let cases: &[(&[&str], &Path, &str)] = &[
        (&["refset", "members", EXAMPLE_REFSET, "--db"], &db, ""),
        (
            &["refset", "profile", EXAMPLE_REFSET, "--db"],
            &db,
            "/hierarchies",
        ),
        (
            &["refset", "compare", EXAMPLE_REFSET, gb_english, "--db"],
            &db,
            "/in_both/members",
        ),
        (&["lexical", nothing, "--db"], &db, ""),
        (&["search", "lexical", nothing, "--db"], &db, ""),
        (&["search", "fuzzy", nothing, "--index"], &index, "/results"),
        (
            &["ecl", "expand", "22298006 MINUS 22298006", "--db"],
            &db,
            "",
        ),
    ];
    for &(args, path, pointer) in cases {
        let value = json_and_yaml(|format| {
            sct()
                .args(args)
                .arg(path)
                .args(["--format", format])
                .assert()
        });
        assert_eq!(
            value.pointer(pointer),
            Some(&json!([])),
            "{args:?}: {value}"
        );
    }
}

/// A zero limit used to say that a populated refset or a known term had no matches.
#[test]
fn zero_limits_are_refused_instead_of_reported_as_no_matches() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson_with(tmp.path(), &[]);
    let db = build_db_from(&ndjson);
    let index = build_fst_from(&ndjson);
    // Two members in the RF2 Simple refset; 22298006 is Myocardial infarction.
    let cases: &[(&[&str], &Path, &str)] = &[
        (
            &["refset", "members", EXAMPLE_REFSET, "--db"],
            &db,
            "46635009",
        ),
        (&["lexical", "myocardial", "--db"], &db, "22298006"),
        (
            &["search", "lexical", "myocardial", "--db"],
            &db,
            "22298006",
        ),
        (
            &["search", "fuzzy", "myocardial", "--index"],
            &index,
            "22298006",
        ),
        (
            &["fst", "search", "myocardial", "--prefix", "--index"],
            &index,
            "22298006",
        ),
    ];
    for &(args, path, id) in cases {
        let run = |limit: &str| sct().args(args).arg(path).args(["--limit", limit]).assert();
        run("1").success().stdout(predicate::str::contains(id));
        run("0")
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains("must be at least 1"));
    }

    // The comparison keeps its exact count when it lists no members.
    let counts = json_and_yaml(|format| {
        sct()
            .args(["refset", "compare", EXAMPLE_REFSET, EXAMPLE_REFSET, "--db"])
            .arg(&db)
            .args(["--limit", "0", "--format", format])
            .assert()
    });
    assert_eq!(counts["in_both"], json!({ "count": 2, "members": [] }));
}
