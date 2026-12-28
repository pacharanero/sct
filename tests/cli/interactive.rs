// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{build_history_db, child, sct, Snapshot};
use sct_rs::sdk::{read_codelist, ConceptLine};

#[path = "../child/terminal.rs"]
mod terminal;
use terminal::interact;

#[test]
fn reviewed_selection_writes_only_the_codelist() {
    let dir = tempfile::tempdir().unwrap();
    let db = build_history_db(dir.path());
    let baseline = Snapshot::delete_mode(&db);
    let lists = tempfile::tempdir().unwrap();
    let list = lists.path().join("heart.codelist");
    sct()
        .args(["codelist", "new"])
        .arg(&list)
        .args(["--title", "Heart", "--no-edit"])
        .assert()
        .success();
    let original = Snapshot::capture(lists.path());
    let search = |keys| {
        let mut cmd = child::sct_std();
        cmd.args(["codelist", "search"])
            .arg(&list)
            .args(["myocardial", "--db"])
            .arg(&db);
        let text = interact(cmd, "Press Enter to cancel:", keys);
        assert!(
            text.contains("1. 22298006 | Myocardial infarction"),
            "{text}"
        );
        baseline.assert_unchanged("codelist search");
        text
    };
    assert!(search(b"\n").contains("No changes."));
    original.assert_unchanged("cancelled codelist search");
    assert!(search(b"1\n").contains("Recorded 1 reviewed decision"));
    let updated = read_codelist(&list).unwrap();
    assert!(updated.body.iter().any(|line| matches!(line,
        ConceptLine::Active { id, term, .. } if id == "22298006" && term == "Myocardial infarction"
    )), "{updated:?}");
    assert_eq!(std::fs::read_dir(lists.path()).unwrap().count(), 1);
}

#[cfg(feature = "tui")]
#[test]
fn tui_search_and_concept_detail_leave_the_database_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let db = build_history_db(dir.path());
    let baseline = Snapshot::delete_mode(&db);
    let mut cmd = child::sct_std();
    cmd.args(["tui", "--db"]).arg(&db);
    let text = interact(cmd, "SEARCH", b"/myocardial\r\rosq");
    for expected in ["Myocardial", "22298006", "SubClassOf", "Size:"] {
        assert!(text.contains(expected), "missing {expected}: {text:?}");
    }
    baseline.assert_unchanged("tui");
}

#[test]
fn size_requires_consent_to_build_a_closure() {
    let dir = tempfile::tempdir().unwrap();
    let db = build_history_db(dir.path());
    let baseline = Snapshot::delete_mode(&db);
    let size = |keys| {
        let mut cmd = child::sct_std();
        cmd.args(["size", "--db"]).arg(&db);
        interact(cmd, "[Y/n]", keys)
    };
    assert!(size(b"n\n").contains("Continuing without a usable TCT"));
    baseline.assert_unchanged("size after declining TCT");
    assert!(size(b"\x04").contains("Continuing without a usable TCT"));
    baseline.assert_unchanged("size after EOF at TCT prompt");
    assert!(size(b"y\n").contains("Building or repairing transitive closure"));
    assert!(std::fs::read(&db).unwrap() != baseline.files[db.file_name().unwrap()]);
    let info = sct()
        .args(["info", "--format", "json"])
        .arg(&db)
        .assert()
        .success();
    let report: serde_json::Value = serde_json::from_slice(&info.get_output().stdout).unwrap();
    assert_eq!(report["tct_usable"], true);
}
