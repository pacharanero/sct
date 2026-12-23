// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

//! R93: explicit history operations are gated on the provenance-bound `history`
//! companion marker, not on the always-present `concept_history` table.

use assert_cmd::Command;
use sct_rs::commands::{ndjson, sqlite};
use sct_rs::sdk::{Snomed, Terminology};
use std::path::{Path, PathBuf};

fn sct() -> Command {
    Command::cargo_bin("sct").expect("sct binary builds")
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z")
}

fn build(rf2: &Path, refsets: ndjson::RefsetMode) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("synthetic.ndjson");
    let db = dir.path().join("synthetic.db");
    ndjson::run(ndjson::Args {
        rf2_dirs: vec![rf2.to_path_buf()],
        locale: "en-GB".into(),
        output: Some(input.clone()),
        include_inactive: true,
        refsets,
    })
    .unwrap();
    sqlite::run(sqlite::Args {
        input,
        output: Some(db.clone()),
        transitive_closure: false,
        include_self: false,
    })
    .unwrap();
    (dir, db)
}

fn expand(db: &Path, expr: &str) -> Result<Vec<String>, String> {
    let mut ids = Snomed::open(db)
        .unwrap()
        .expand(expr)
        .map_err(|e| e.to_string())?;
    ids.sort();
    Ok(ids)
}

#[test]
fn simple_build_refuses_explicit_history_requests() {
    let (_dir, db) = build(&fixture(), ndjson::RefsetMode::Simple);
    let sdk = Snomed::open(&db).unwrap();

    let error = expand(&db, "22298006 {{ + HISTORY-MIN }}").unwrap_err();
    assert!(error.contains("--refsets all"), "unexpected error: {error}");
    assert!(sdk.history("9468002").is_err());
    assert!(sdk
        .map_forwarding_history(Terminology::Ctv3, "X", Terminology::Snomed)
        .is_err());

    // Requests that do not ask for history are unaffected.
    assert_eq!(expand(&db, "22298006").unwrap(), vec!["22298006"]);
    assert!(sdk.map(Terminology::Ctv3, "X", Terminology::Snomed).is_ok());
    assert!(sdk.concept_history("9468002").unwrap().is_some());
}

/// `sct history` exists to report retirement and replacement, so it is a surface
/// that explicitly requests history. Printing an inactive concept with no
/// replacements reads as "no replacement exists", and an empty
/// `historical_associations` array is indistinguishable by a script from a
/// genuinely unassociated concept, so the command refuses instead.
#[test]
fn sct_history_command_refuses_a_build_without_association_evidence() {
    let (_dir, db) = build(&fixture(), ndjson::RefsetMode::Simple);

    let output = sct()
        .args(["history", "9468002", "--db"])
        .arg(&db)
        .assert()
        .failure()
        .get_output()
        .clone();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--refsets all"),
        "unexpected error: {stderr}"
    );
    assert!(
        output.stdout.is_empty(),
        "a refusal must not also print a partial record: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );

    // Ordinary lookup stays lenient on the same build: R93 must not make a
    // concept's active status depend on `--refsets all`.
    sct()
        .args(["lookup", "9468002", "--db"])
        .arg(&db)
        .assert()
        .success();
}

#[test]
fn all_refsets_build_supplies_history() {
    let (_dir, db) = build(&fixture(), ndjson::RefsetMode::All);
    assert_eq!(
        expand(&db, "195967001 {{ + HISTORY-MIN }}").unwrap(),
        vec!["195967001", "9468002"]
    );
    assert_eq!(
        Snomed::open(&db).unwrap().history("9468002").unwrap().len(),
        2
    );
}

#[test]
fn owl_evidence_requires_a_snapshot_and_allows_an_empty_one() {
    let dir = tempfile::tempdir().unwrap();
    let rf2 = dir.path().join("rf2");
    copy_dir(&fixture(), &rf2);
    let snapshot = walk(&rf2)
        .into_iter()
        .find(|p| p.to_string_lossy().contains("OWLExpressionSnapshot"))
        .unwrap();
    let full = snapshot.with_file_name("sct2_sRefset_OWLExpressionFull_SYN_20260101.txt");
    std::fs::rename(&snapshot, &full).unwrap();
    let (_built, db) = build(&rf2, ndjson::RefsetMode::All);
    let sdk = Snomed::open(&db).unwrap();
    assert!(matches!(
        sdk.concept_with_owl("22298006"),
        Err(sct_rs::sdk::SctError::OwlUnavailable)
    ));

    let text = std::fs::read_to_string(full).unwrap();
    std::fs::write(&snapshot, text.lines().next().unwrap()).unwrap();
    let (_built, db) = build(&rf2, ndjson::RefsetMode::All);
    let sdk = Snomed::open(&db).unwrap();
    let (_, definition) = sdk.concept_with_owl("22298006").unwrap().unwrap();
    assert!(definition.axioms.is_empty());
    assert!(definition.terms.is_empty());
}

#[test]
fn header_only_association_file_is_loaded_but_empty() {
    let dir = tempfile::tempdir().unwrap();
    let rf2 = dir.path().join("rf2");
    copy_dir(&fixture(), &rf2);
    let assoc = walk(&rf2)
        .into_iter()
        .find(|p| p.to_string_lossy().contains("AssociationSnapshot"))
        .expect("association file in fixture");
    let header = std::fs::read_to_string(&assoc)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .to_string();
    std::fs::write(&assoc, format!("{header}\n")).unwrap();

    let (_built, db) = build(&rf2, ndjson::RefsetMode::All);
    let sdk = Snomed::open(&db).unwrap();
    assert_eq!(
        expand(&db, "195967001 {{ + HISTORY-MIN }}").unwrap(),
        vec!["195967001"]
    );
    assert!(sdk.history("9468002").unwrap().is_empty());
    assert!(sdk
        .map_forwarding_history(Terminology::Ctv3, "X", Terminology::Snomed)
        .is_ok());

    // Loaded-but-empty is a valid build, so the dedicated command still runs and
    // simply reports no associations.
    sct()
        .args(["history", "9468002", "--db"])
        .arg(&db)
        .assert()
        .success();
}

/// R95: `crossmaps` always exists and carries CTV3/Read 2 rows, so ICD-10/OPCS-4
/// maps must be gated on the `payload_refsets` marker, not the table.
#[test]
fn simple_build_refuses_classification_maps_but_keeps_legacy_maps() {
    let (_dir, db) = build(&fixture(), ndjson::RefsetMode::Simple);
    let sdk = Snomed::open(&db).unwrap();

    let error = sdk
        .map(Terminology::Snomed, "22298006", Terminology::Icd10)
        .unwrap_err();
    let source = std::error::Error::source(&error).expect("query error carries its source");
    assert!(
        source.to_string().contains("--refsets all"),
        "unexpected error: {source}"
    );
    assert!(sdk
        .map(Terminology::Icd10, "I219", Terminology::Snomed)
        .is_err());
    // CTV3/Read 2 Simple Maps load in every mode and stay available.
    assert!(sdk
        .map(Terminology::Snomed, "22298006", Terminology::Ctv3)
        .is_ok());

    let output = sct()
        .args([
            "map", "--from", "snomed", "--to", "icd10", "22298006", "--db",
        ])
        .arg(&db)
        .assert()
        .failure()
        .get_output()
        .clone();
    assert!(String::from_utf8_lossy(&output.stderr).contains("--refsets all"));
    assert!(output.stdout.is_empty());
}

#[test]
fn all_refsets_build_maps_classifications() {
    let (_dir, db) = build(&fixture(), ndjson::RefsetMode::All);
    let mapped = Snomed::open(&db)
        .unwrap()
        .map(Terminology::Snomed, "22298006", Terminology::Icd10)
        .unwrap();
    assert_eq!(mapped.len(), 1);
    assert_eq!(mapped[0].target, "I219");
}

#[test]
fn header_only_extended_map_file_is_loaded_but_empty() {
    let dir = tempfile::tempdir().unwrap();
    let rf2 = dir.path().join("rf2");
    copy_dir(&fixture(), &rf2);
    for path in walk(&rf2) {
        let name = path.to_string_lossy().to_string();
        if name.contains("ExtendedMap") || name.contains("ComplexMap") {
            let header = std::fs::read_to_string(&path)
                .unwrap()
                .lines()
                .next()
                .unwrap()
                .to_string();
            std::fs::write(&path, format!("{header}\n")).unwrap();
        }
    }
    let (_built, db) = build(&rf2, ndjson::RefsetMode::All);
    let mapped = Snomed::open(&db)
        .unwrap()
        .map(Terminology::Snomed, "22298006", Terminology::Icd10)
        .expect("loaded-but-empty is a valid build, not a refusal");
    assert!(mapped.is_empty());
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

fn copy_dir(from: &Path, to: &Path) {
    for path in walk(from) {
        let dest = to.join(path.strip_prefix(from).unwrap());
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(&path, dest).unwrap();
    }
}
