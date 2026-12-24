// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

//! R112 and R99: prove the discovery order in `spec/path-resolution.md` through
//! the results of `sct lookup` and `sct semantic`. Each candidate artefact has
//! a distinct preferred term for the same concept from the synthetic RF2 release.

mod loopback;

use assert_cmd::Command;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CONCEPT: &str = "22298006";
const TERM: &str = "Myocardial infarction";

fn marked(label: &str) -> String {
    format!("{TERM} [{label}]")
}

fn sct(root: &Path, cwd: &Path) -> Command {
    let mut command = loopback::sct();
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

struct Fixture {
    root: tempfile::TempDir,
    work: PathBuf,
    concept: Value,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for dir in ["home", "xdg-config", "xdg-data", "work"] {
            fs::create_dir(root.path().join(dir)).unwrap();
        }
        let rf2 = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z");
        let output = sct(root.path(), root.path())
            .args(["ndjson", "--rf2"])
            .arg(rf2)
            .args(["--locale", "en-GB", "--output", "-"])
            .assert()
            .success();
        let ndjson = std::str::from_utf8(&output.get_output().stdout).unwrap();
        let mut matches = ndjson
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("fixture NDJSON"))
            .filter(|row| row["id"] == CONCEPT);
        let concept = matches.next().expect("fixture contains 22298006");
        assert!(matches.next().is_none(), "duplicate {CONCEPT}");
        assert_eq!(concept["preferred_term"], TERM);
        Self {
            work: root.path().join("work"),
            root,
            concept,
        }
    }

    // Feed each builder just the marked row. The original provenance fingerprint
    // would be invalid after editing, and a single hit keeps ranking out of scope.
    fn builder(&self, action: &str, label: &str, output: &Path) -> Command {
        let mut row = self.concept.clone();
        row["preferred_term"] = marked(label).into();
        fs::create_dir_all(output.parent().unwrap()).unwrap();
        let mut command = sct(self.root.path(), self.root.path());
        command
            .args([action, "--ndjson", "-", "--output"])
            .arg(output)
            .write_stdin(format!("{row}\n"));
        command
    }

    fn build_db(&self, label: &str, db: &Path) {
        self.builder("sqlite", label, db).assert().success();
    }

    fn lookup(&self) -> Command {
        let mut command = sct(self.root.path(), &self.work);
        command.args(["lookup", CONCEPT, "--format", "json"]);
        command
    }
}

fn write_paths_config(file: &Path, key: &str, target: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let config = BTreeMap::from([("paths", BTreeMap::from([(key, target)]))]);
    fs::write(file, toml::to_string(&config).unwrap()).unwrap();
}

fn utf8(path: &Path) -> &str {
    path.to_str().expect("UTF-8 test path")
}

fn set_age(path: &Path, seconds: u64) {
    // A fixed reference makes equal ages exactly equal modification times.
    let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 - seconds);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

fn answer(command: &mut Command) -> Value {
    let output = command.assert().success();
    serde_json::from_slice(&output.get_output().stdout).expect("one JSON document")
}

#[track_caller]
fn assert_lookup(command: &mut Command, label: &str) {
    let concept = answer(command);
    assert_eq!(concept["id"], CONCEPT);
    assert_eq!(concept["fsn"], "Myocardial infarction (disorder)");
    assert_eq!(concept["preferred_term"], marked(label));
}

fn refusal(command: &mut Command) -> String {
    let output = command.assert().failure().stdout("");
    String::from_utf8(output.get_output().stderr.clone()).expect("UTF-8 diagnostic")
}

fn assert_search_order(stderr: &str, steps: &[&str]) {
    // Require a separate line for each location. Both globs end in the same suffix.
    let mut lines = stderr.lines();
    for step in steps {
        assert!(
            lines.any(|line| line.contains(step)),
            "missing or out of order: {step:?} in {stderr}"
        );
    }
}

#[test]
fn database_precedence_is_proved_by_the_answering_database() {
    let fixture = Fixture::new();
    let root = fixture.root.path();
    let flag = root.join("artefacts/flag.db");
    let env = root.join("artefacts/env.db");
    let cwd = fixture.work.join("snomed.db");
    let config = root.join("artefacts/config's db.db");
    let canonical = root.join("data/data/snomed.db");
    for (label, db) in [
        ("flag", &flag),
        ("env", &env),
        ("cwd", &cwd),
        ("config", &config),
        ("data-home", &canonical),
    ] {
        fixture.build_db(label, db);
    }
    let config_file = root.join("config/config.toml");
    write_paths_config(&config_file, "db", utf8(&config));

    assert_lookup(
        fixture.lookup().env("SCT_DB", &env).arg("--db").arg(&flag),
        "flag",
    );
    assert_lookup(fixture.lookup().env("SCT_DB", &env), "env");

    // An explicit missing target must fail even with valid fallbacks.
    let missing = root.join("artefacts/missing.db");
    let stderr = refusal(fixture.lookup().env("SCT_DB", &missing));
    assert!(stderr.contains("$SCT_DB"), "{stderr}");
    assert!(stderr.contains(utf8(&missing)), "{stderr}");

    assert_lookup(&mut fixture.lookup(), "cwd");
    fs::remove_file(&cwd).unwrap();
    assert_lookup(&mut fixture.lookup(), "config");
    fs::remove_file(&config_file).unwrap();
    assert_lookup(&mut fixture.lookup(), "data-home");
}

#[test]
fn config_file_precedence_is_proved_by_the_answering_database() {
    let fixture = Fixture::new();
    let root = fixture.root.path();
    let explicit = root.join("explicit.toml");
    let project = fixture.work.join("sct.toml");
    for (label, file) in [
        ("explicit", &explicit),
        ("project", &project),
        ("config-home", &root.join("config/config.toml")),
        ("xdg", &root.join("xdg-config/sct/config.toml")),
    ] {
        let db = root.join(format!("artefacts/{label}.db"));
        fixture.build_db(label, &db);
        write_paths_config(file, "db", utf8(&db));
    }
    // A leading `~/` in a config value follows the child's HOME.
    fixture.build_db("home", &root.join("home/snomed/home.db"));
    let home = root.join("home/.config/sct/config.toml");
    write_paths_config(&home, "db", "~/snomed/home.db");
    fixture.build_db("data-home", &root.join("data/data/snomed.db"));

    assert_lookup(fixture.lookup().env("SCT_CONFIG", &explicit), "explicit");
    assert_lookup(&mut fixture.lookup(), "project");

    // Files are not layered: a project config without [paths] hides the
    // config home's [paths], so resolution moves on to the data home.
    fs::write(&project, "[lookup]\nstrict_sctid_checksum = true\n").unwrap();
    assert_lookup(&mut fixture.lookup(), "data-home");
    fs::remove_file(&project).unwrap();

    assert_lookup(&mut fixture.lookup(), "config-home");
    assert_lookup(fixture.lookup().env_remove("SCT_CONFIG_HOME"), "xdg");
    assert_lookup(
        fixture
            .lookup()
            .env_remove("SCT_CONFIG_HOME")
            .env_remove("XDG_CONFIG_HOME"),
        "home",
    );
}

#[test]
fn data_home_and_newest_database_are_proved_by_the_answering_database() {
    let fixture = Fixture::new();
    let root = fixture.root.path();
    let data = root.join("data").join("data");
    let canonical = data.join("snomed.db");
    let newest = data.join("a-newest.db");
    let older = data.join("b-older.db");
    let local = fixture.work.join("a-local.db");
    let other = fixture.work.join("z-local.db");
    for (label, db, age) in [
        ("canonical", &canonical, 500),
        ("newest", &newest, 100),
        ("older", &older, 200),
        ("local", &local, 0),
        ("other", &other, 300),
        ("xdg", &root.join("xdg-data/sct/data/release.db"), 300),
        (
            "home",
            &root.join("home/.local/share/sct/data/release.db"),
            300,
        ),
    ] {
        fixture.build_db(label, db);
        set_age(db, age);
    }

    // The canonical name beats a newer release, which in turn beats a newer
    // working-directory file. In both directories the newest name sorts first.
    assert_lookup(&mut fixture.lookup(), "canonical");
    fs::remove_file(&canonical).unwrap();
    assert_lookup(&mut fixture.lookup(), "newest");
    // At equal modification times the lexicographically last name wins.
    set_age(&older, 100);
    assert_lookup(&mut fixture.lookup(), "older");

    assert_lookup(fixture.lookup().env_remove("SCT_DATA_HOME"), "xdg");
    assert_lookup(
        fixture
            .lookup()
            .env_remove("SCT_DATA_HOME")
            .env_remove("XDG_DATA_HOME"),
        "home",
    );

    fs::remove_file(&newest).unwrap();
    fs::remove_file(&older).unwrap();
    assert_lookup(&mut fixture.lookup(), "local");
    set_age(&local, 400);
    assert_lookup(&mut fixture.lookup(), "other");
    fs::remove_file(&local).unwrap();
    fs::remove_file(&other).unwrap();
    assert_search_order(
        &refusal(&mut fixture.lookup()),
        &[
            "No SNOMED CT database found",
            "--db <path>",
            "$SCT_DB",
            "./snomed.db",
            "config [paths]",
            utf8(&canonical),
            &format!("{} (newest)", data.join("*.db").display()),
            "./*.db (newest)",
        ],
    );
}

#[track_caller]
fn assert_semantic(command: &mut Command, label: &str) {
    let results = answer(command);
    assert_eq!(results.as_array().expect("result array").len(), 1);
    assert_eq!(results[0]["id"], CONCEPT);
    assert_eq!(results[0]["preferred_term"], marked(label));
}

async fn refusal_before_ollama(command: &mut Command, server: &MockServer) -> String {
    let before = server.received_requests().await.unwrap().len();
    let stderr = refusal(command);
    let after = server.received_requests().await.unwrap().len();
    assert_eq!(
        after, before,
        "discovery failed but Ollama received a request"
    );
    stderr
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn embeddings_precedence_is_proved_by_the_answering_file() {
    // The probe, single-concept build and query each need one unit vector.
    let server = MockServer::start().await;
    let mut vector = vec![0f32; 768];
    vector[0] = 1.0;
    Mock::given(method("POST"))
        .and(path("/api/embed"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "embeddings": [vector]
        })))
        .mount(&server)
        .await;

    let fixture = Fixture::new();
    let root = fixture.root.path();
    let data = root.join("data").join("data");
    let flag = root.join("artefacts/flag.arrow");
    let env = root.join("artefacts/env.arrow");
    let cwd = fixture.work.join("snomed-embeddings.arrow");
    let config = root.join("artefacts/config's embeddings.arrow");
    let canonical = data.join("snomed-embeddings.arrow");
    let newest = data.join("a-newest.arrow");
    let older = data.join("b-older.arrow");
    let local = fixture.work.join("a-local.arrow");
    let other = fixture.work.join("z-local.arrow");
    for (label, arrow, age) in [
        ("flag", &flag, 500),
        ("env", &env, 500),
        ("cwd", &cwd, 500),
        ("config", &config, 500),
        ("canonical", &canonical, 500),
        ("newest", &newest, 100),
        ("older", &older, 200),
        ("local", &local, 0),
        ("other", &other, 300),
    ] {
        fixture
            .builder("embed", label, arrow)
            .arg("--ollama-url")
            .arg(server.uri())
            .assert()
            .success();
        set_age(arrow, age);
    }
    let config_file = root.join("config/config.toml");
    write_paths_config(&config_file, "embeddings", utf8(&config));

    let semantic = || {
        let mut command = sct(root, &fixture.work);
        command
            .args(["semantic", "heart attack", "--format", "json"])
            .args(["--no-provenance", "--ollama-url"])
            .arg(server.uri());
        command
    };
    assert_semantic(
        semantic()
            .env("SCT_EMBEDDINGS", &env)
            .arg("--embeddings")
            .arg(&flag),
        "flag",
    );
    assert_semantic(semantic().env("SCT_EMBEDDINGS", &env), "env");

    let missing = root.join("artefacts/missing.arrow");
    let stderr = refusal_before_ollama(semantic().env("SCT_EMBEDDINGS", &missing), &server).await;
    assert!(stderr.contains("$SCT_EMBEDDINGS"), "{stderr}");
    assert!(stderr.contains(utf8(&missing)), "{stderr}");

    // Remove each winner in turn to reveal the next rule.
    assert_semantic(&mut semantic(), "cwd");
    fs::remove_file(&cwd).unwrap();
    assert_semantic(&mut semantic(), "config");
    fs::remove_file(&config_file).unwrap();
    assert_semantic(&mut semantic(), "canonical");
    fs::remove_file(&canonical).unwrap();
    assert_semantic(&mut semantic(), "newest");
    set_age(&older, 100);
    assert_semantic(&mut semantic(), "older");
    fs::remove_file(&newest).unwrap();
    fs::remove_file(&older).unwrap();
    assert_semantic(&mut semantic(), "local");
    set_age(&local, 400);
    assert_semantic(&mut semantic(), "other");
    fs::remove_file(&local).unwrap();
    fs::remove_file(&other).unwrap();

    let stderr = refusal_before_ollama(&mut semantic(), &server).await;
    assert_search_order(
        &stderr,
        &[
            "No embeddings file found",
            "--embeddings <path>",
            "$SCT_EMBEDDINGS",
            "./snomed-embeddings.arrow",
            "config [paths]",
            utf8(&canonical),
            &format!("{} (newest)", data.join("*.arrow").display()),
            "./*.arrow (newest)",
        ],
    );
}
