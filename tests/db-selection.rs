// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

//! R112: database selection with competing local artefacts (`R99`).
//!
//! Five databases are built from the committed synthetic RF2 fixture, each
//! with a distinguishable preferred term for 22298006 (Myocardial infarction).
//! Every child process runs with explicit HOME, XDG and SCT settings, so the
//! developer's or runner's own artefacts can never answer. Each case asserts
//! which database answered through the `sct lookup` result itself, not through
//! a resolver message, proving the documented precedence
//! `--db` > `SCT_DB` > `./snomed.db` > `[paths].db` > the data-home `snomed.db`
//! (see `spec/path-resolution.md`).

use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const CONCEPT: &str = "22298006";
const TERM: &str = "Myocardial infarction";

fn rf2_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z")
}

/// A child `sct` process isolated from every ambient discovery input.
fn sct(root: &Path, cwd: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sct"));
    command
        .current_dir(cwd)
        .env("HOME", root.join("home"))
        .env("XDG_CONFIG_HOME", root.join("xdg-config"))
        .env("XDG_DATA_HOME", root.join("xdg-data"))
        .env("SCT_CONFIG_HOME", root.join("config"))
        .env("SCT_DATA_HOME", root.join("data"))
        .env_remove("SCT_CONFIG")
        .env_remove("SCT_DB")
        .env_remove("SCT_EMBEDDINGS");
    command
}

fn run_ok(command: &mut Command) -> Output {
    let output = command.output().expect("run sct");
    assert!(
        output.status.success(),
        "sct failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn marked(label: &str) -> String {
    format!("{TERM} [{label} database]")
}

/// Build a database whose 22298006 preferred term names `label`. The
/// provenance line is dropped because `sct sqlite` verifies the NDJSON content
/// fingerprint, which no longer matches once a record changes.
fn build_marked_db(root: &Path, ndjson: &Path, label: &str, db: &Path) {
    let text = fs::read_to_string(ndjson).expect("read fixture ndjson");
    let mut rewritten = String::new();
    let mut replaced = 0;
    for line in text.lines() {
        let mut record: Value = serde_json::from_str(line).expect("parse fixture NDJSON row");
        if record["_type"] == "sct_provenance" {
            continue;
        }
        if record["id"] == CONCEPT {
            assert_eq!(record["preferred_term"], TERM);
            record["preferred_term"] = Value::String(marked(label));
            rewritten.push_str(&record.to_string());
            replaced += 1;
        } else {
            rewritten.push_str(line);
        }
        rewritten.push('\n');
    }
    assert_eq!(replaced, 1, "the fixture should contain {CONCEPT} once");
    let source = root.join(format!("{label}.ndjson"));
    fs::write(&source, rewritten).expect("write marked ndjson");
    fs::create_dir_all(db.parent().unwrap()).unwrap();
    run_ok(
        sct(root, root)
            .args(["sqlite", "--ndjson"])
            .arg(&source)
            .arg("--output")
            .arg(db),
    );
}

fn write_config(root: &Path, db: Option<&Path>) {
    let dir = root.join("config");
    fs::create_dir_all(&dir).unwrap();
    let body = match db {
        Some(path) => {
            let path = path.to_str().expect("UTF-8 test database path");
            let config = BTreeMap::from([("paths", BTreeMap::from([("db", path)]))]);
            toml::to_string(&config).expect("serialize database config")
        }
        None => String::new(),
    };
    fs::write(dir.join("config.toml"), body).unwrap();
}

/// Run `sct lookup 22298006 --format json [extra]` and return the preferred
/// term of the database that answered.
fn answering_term(command: &mut Command, db: Option<&Path>) -> String {
    command.args(["lookup", CONCEPT, "--format", "json"]);
    if let Some(db) = db {
        command.arg("--db").arg(db);
    }
    let output = run_ok(command);
    let concept: Value = serde_json::from_slice(&output.stdout).expect("lookup emits JSON");
    assert_eq!(concept["id"], CONCEPT);
    assert_eq!(concept["fsn"], "Myocardial infarction (disorder)");
    concept["preferred_term"]
        .as_str()
        .expect("preferred term")
        .to_owned()
}

#[test]
fn database_precedence_is_proved_by_the_answering_database() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let work = root.join("work");
    for dir in ["home", "xdg-config", "xdg-data", "work"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }

    let ndjson = root.join("fixture.ndjson");
    run_ok(
        sct(root, root)
            .args(["ndjson", "--rf2"])
            .arg(rf2_fixture())
            .args(["--locale", "en-GB", "--output"])
            .arg(&ndjson),
    );

    let flag_db = root.join("artefacts/flag.db");
    let env_db = root.join("artefacts/env.db");
    let cwd_db = work.join("snomed.db");
    let config_db = root.join("artefacts/config's db.db");
    let data_db = root.join("data/data/snomed.db");
    for (label, db) in [
        ("flag", &flag_db),
        ("env", &env_db),
        ("cwd", &cwd_db),
        ("config", &config_db),
        ("data-home", &data_db),
    ] {
        build_marked_db(root, &ndjson, label, db);
    }
    write_config(root, Some(&config_db));

    // The isolated decoys stay out of the way: nothing else is discoverable.
    assert!(!work.join("sct.toml").exists());

    // 1. --db wins over every other source.
    assert_eq!(
        answering_term(sct(root, &work).env("SCT_DB", &env_db), Some(&flag_db)),
        marked("flag")
    );

    // 2. SCT_DB wins over ./snomed.db, config and the data home.
    assert_eq!(
        answering_term(sct(root, &work).env("SCT_DB", &env_db), None),
        marked("env")
    );

    // A missing SCT_DB target fails loudly rather than falling through to the
    // valid fallbacks still present.
    let missing = root.join("artefacts/missing.db");
    let output = sct(root, &work)
        .env("SCT_DB", &missing)
        .args(["lookup", CONCEPT, "--format", "json"])
        .output()
        .expect("run sct");
    assert!(!output.status.success(), "a missing SCT_DB must fail");
    assert!(
        output.stdout.is_empty(),
        "stdout must be empty: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("$SCT_DB"), "{stderr}");
    assert!(
        stderr.contains(&missing.display().to_string()),
        "the diagnostic should name the missing target: {stderr}"
    );

    // 3. ./snomed.db wins over config and the data home.
    assert_eq!(answering_term(&mut sct(root, &work), None), marked("cwd"));

    // 4. Config [paths].db wins over the data home.
    fs::remove_file(&cwd_db).unwrap();
    assert_eq!(
        answering_term(&mut sct(root, &work), None),
        marked("config")
    );

    // 5. With the higher-priority options gone, the data-home canonical DB wins.
    write_config(root, None);
    assert_eq!(
        answering_term(&mut sct(root, &work), None),
        marked("data-home")
    );
}
