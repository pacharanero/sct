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
//!
//! The same marker technique proves which config file is read, how the data
//! and config homes are derived from XDG settings and HOME, how the newest
//! database is chosen, and the embeddings chain. Embeddings are built and
//! queried against a local mock of Ollama's `/api/embed`.

use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{Duration, SystemTime},
};
use wiremock::matchers::{method, path as url_path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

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

/// Create the isolated directories and the fixture NDJSON; return the working
/// directory and the NDJSON path.
fn set_up(root: &Path) -> (PathBuf, PathBuf) {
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
    (root.join("work"), ndjson)
}

fn marked(label: &str) -> String {
    format!("{TERM} [{label} database]")
}

/// Write a copy of the fixture whose 22298006 preferred term names `label`.
/// The provenance line is dropped because `sct sqlite` verifies the NDJSON
/// content fingerprint, which no longer matches once a record changes.
fn write_marked_ndjson(root: &Path, ndjson: &Path, label: &str) -> PathBuf {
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
    source
}

/// Build a database that answers with the preferred term `marked(label)`.
fn build_marked_db(root: &Path, ndjson: &Path, label: &str, db: &Path) {
    let source = write_marked_ndjson(root, ndjson, label);
    fs::create_dir_all(db.parent().unwrap()).unwrap();
    run_ok(
        sct(root, root)
            .args(["sqlite", "--ndjson"])
            .arg(&source)
            .arg("--output")
            .arg(db),
    );
}

/// Write a config file whose `[paths]` section sets `key` to `target`.
fn write_paths_config(file: &Path, key: &str, target: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let config = BTreeMap::from([("paths", BTreeMap::from([(key, target)]))]);
    fs::write(file, toml::to_string(&config).expect("serialize config")).unwrap();
}

fn write_config(root: &Path, db: Option<&Path>) {
    let file = root.join("config/config.toml");
    match db {
        Some(path) => write_paths_config(&file, "db", utf8(path)),
        None => fs::write(file, "").unwrap(),
    }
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
    let (work, ndjson) = set_up(root);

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

#[test]
fn config_file_precedence_is_proved_by_the_answering_database() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let (work, ndjson) = set_up(root);

    let explicit = root.join("explicit.toml");
    let project = work.join("sct.toml");
    let config_home = root.join("config/config.toml");
    let xdg = root.join("xdg-config/sct/config.toml");
    let home = root.join("home/.config/sct/config.toml");
    for (label, file) in [
        ("explicit", &explicit),
        ("project", &project),
        ("config-home", &config_home),
        ("xdg", &xdg),
    ] {
        let db = root.join(format!("artefacts/{label}.db"));
        build_marked_db(root, &ndjson, label, &db);
        write_paths_config(file, "db", utf8(&db));
    }
    // A leading `~/` in a config value follows the child's HOME.
    build_marked_db(root, &ndjson, "home", &root.join("home/snomed/home.db"));
    write_paths_config(&home, "db", "~/snomed/home.db");
    build_marked_db(
        root,
        &ndjson,
        "data-home",
        &root.join("data/data/snomed.db"),
    );

    // 1. SCT_CONFIG wins over every discovered config file.
    assert_eq!(
        answering_term(sct(root, &work).env("SCT_CONFIG", &explicit), None),
        marked("explicit")
    );

    // 2. ./sct.toml wins over the config home.
    assert_eq!(
        answering_term(&mut sct(root, &work), None),
        marked("project")
    );

    // Files are not layered: a project config without [paths] hides the config
    // home's [paths], so resolution moves on to the data home.
    fs::write(&project, "[lookup]\nstrict_sctid_checksum = true\n").unwrap();
    assert_eq!(
        answering_term(&mut sct(root, &work), None),
        marked("data-home")
    );
    fs::remove_file(&project).unwrap();

    // 3. SCT_CONFIG_HOME, then XDG_CONFIG_HOME/sct, then HOME/.config/sct.
    assert_eq!(
        answering_term(&mut sct(root, &work), None),
        marked("config-home")
    );
    assert_eq!(
        answering_term(sct(root, &work).env_remove("SCT_CONFIG_HOME"), None),
        marked("xdg")
    );
    assert_eq!(
        answering_term(
            sct(root, &work)
                .env_remove("SCT_CONFIG_HOME")
                .env_remove("XDG_CONFIG_HOME"),
            None
        ),
        marked("home")
    );
}

#[test]
fn data_home_and_newest_database_are_proved_by_the_answering_database() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let (work, ndjson) = set_up(root);

    // Release-named files, so no canonical `snomed.db` can answer. The newest
    // file sorts first by name, so name order alone would choose wrongly.
    let newest = root.join("data/data/a-newest.db");
    let older = root.join("data/data/b-older.db");
    let cwd = work.join("z-local.db");
    for (label, db, age) in [
        ("newest", &newest, 100),
        ("older", &older, 200),
        ("cwd", &cwd, 0),
        ("xdg", &root.join("xdg-data/sct/data/release.db"), 300),
        (
            "home",
            &root.join("home/.local/share/sct/data/release.db"),
            300,
        ),
    ] {
        build_marked_db(root, &ndjson, label, db);
        set_age(db, age);
    }

    // SCT_DATA_HOME wins, and its newest file beats a newer one in the working
    // directory.
    assert_eq!(
        answering_term(&mut sct(root, &work), None),
        marked("newest")
    );

    // Equal modification times fall back to the file name, not directory order.
    set_age(&older, 100);
    assert_eq!(answering_term(&mut sct(root, &work), None), marked("older"));

    // Without SCT_DATA_HOME: XDG_DATA_HOME/sct, then HOME/.local/share/sct.
    assert_eq!(
        answering_term(sct(root, &work).env_remove("SCT_DATA_HOME"), None),
        marked("xdg")
    );
    assert_eq!(
        answering_term(
            sct(root, &work)
                .env_remove("SCT_DATA_HOME")
                .env_remove("XDG_DATA_HOME"),
            None
        ),
        marked("home")
    );

    // The working directory's newest database is the last resort.
    fs::remove_file(&newest).unwrap();
    fs::remove_file(&older).unwrap();
    assert_eq!(answering_term(&mut sct(root, &work), None), marked("cwd"));
}

/// Answer `/api/embed` with one identical unit vector per input. Each
/// embeddings file holds a single concept, so ranking plays no part.
fn embed_response(request: &Request) -> ResponseTemplate {
    let body: Value = serde_json::from_slice(&request.body).expect("embed request JSON");
    let inputs = body["input"].as_array().expect("embed inputs").len();
    let mut vector = vec![0f32; 768];
    vector[0] = 1.0;
    ResponseTemplate::new(200)
        .set_body_json(serde_json::json!({ "embeddings": vec![vector; inputs] }))
}

#[test]
fn embeddings_precedence_is_proved_by_the_answering_file() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let server = runtime.block_on(async {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(url_path("/api/embed"))
            .respond_with(embed_response)
            .mount(&server)
            .await;
        server
    });
    let url = server.uri();
    let requests = || {
        runtime
            .block_on(server.received_requests())
            .expect("request recording")
            .len()
    };

    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let (work, ndjson) = set_up(root);

    let flag = root.join("artefacts/flag.arrow");
    let env = root.join("artefacts/env.arrow");
    let cwd = work.join("snomed-embeddings.arrow");
    let config = root.join("artefacts/config's embeddings.arrow");
    let canonical = root.join("data/data/snomed-embeddings.arrow");
    let newest = root.join("data/data/a-newest.arrow");
    let older = root.join("data/data/b-older.arrow");
    let cwd_newest = work.join("release-embeddings.arrow");
    for (label, arrow, age) in [
        ("flag", &flag, 500),
        ("env", &env, 500),
        ("cwd", &cwd, 500),
        ("config", &config, 500),
        ("canonical", &canonical, 500),
        ("newest", &newest, 100),
        ("older", &older, 200),
        ("cwd-newest", &cwd_newest, 0),
    ] {
        let source = write_marked_ndjson(root, &ndjson, label);
        let concept = fs::read_to_string(&source)
            .unwrap()
            .lines()
            .find(|line| line.contains(&marked(label)))
            .expect("marked concept")
            .to_owned();
        fs::write(&source, concept + "\n").unwrap();
        fs::create_dir_all(arrow.parent().unwrap()).unwrap();
        run_ok(
            sct(root, root)
                .args(["embed", "--ollama-url", &url, "--input"])
                .arg(&source)
                .arg("--output")
                .arg(arrow),
        );
        set_age(arrow, age);
    }
    let config_file = root.join("config/config.toml");
    write_paths_config(&config_file, "embeddings", utf8(&config));

    let semantic = |command: &mut Command| {
        command
            .args(["semantic", "heart attack", "--format", "json"])
            .args(["--no-provenance", "--ollama-url", &url])
            .output()
            .expect("run sct")
    };
    let answer = |command: &mut Command| {
        let output = semantic(command);
        assert!(
            output.status.success(),
            "sct semantic failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let results: Value = serde_json::from_slice(&output.stdout).expect("semantic emits JSON");
        assert_eq!(results.as_array().expect("result array").len(), 1);
        assert_eq!(results[0]["id"], CONCEPT);
        results[0]["preferred_term"]
            .as_str()
            .expect("preferred term")
            .to_owned()
    };
    // Discovery failures must be reported before any query leaves the process.
    let refusal = |command: &mut Command| {
        let before = requests();
        let output = semantic(command);
        assert!(!output.status.success(), "missing embeddings must fail");
        assert!(
            output.stdout.is_empty(),
            "stdout must be empty: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert_eq!(requests(), before, "no embedding request may be sent");
        String::from_utf8(output.stderr).expect("UTF-8 stderr")
    };

    // 1-2. --embeddings, then SCT_EMBEDDINGS, win over everything discovered.
    let mut flagged = sct(root, &work);
    flagged.env("SCT_EMBEDDINGS", &env);
    flagged.arg("semantic").arg("--embeddings").arg(&flag);
    flagged.args(["heart attack", "--format", "json", "--no-provenance"]);
    flagged.args(["--ollama-url", &url]);
    let output = run_ok(&mut flagged);
    let results: Value = serde_json::from_slice(&output.stdout).expect("semantic emits JSON");
    assert_eq!(results[0]["preferred_term"], marked("flag"));
    assert_eq!(
        answer(sct(root, &work).env("SCT_EMBEDDINGS", &env)),
        marked("env")
    );

    // A missing SCT_EMBEDDINGS target fails despite the valid fallbacks.
    let missing = root.join("artefacts/missing.arrow");
    let stderr = refusal(sct(root, &work).env("SCT_EMBEDDINGS", &missing));
    assert!(stderr.contains("$SCT_EMBEDDINGS"), "{stderr}");
    assert!(stderr.contains(utf8(&missing)), "{stderr}");

    // 3-7. Remove each winner in turn to reveal the next rule.
    assert_eq!(answer(&mut sct(root, &work)), marked("cwd"));
    fs::remove_file(&cwd).unwrap();
    assert_eq!(answer(&mut sct(root, &work)), marked("config"));
    fs::remove_file(&config_file).unwrap();
    assert_eq!(answer(&mut sct(root, &work)), marked("canonical"));
    fs::remove_file(&canonical).unwrap();
    assert_eq!(answer(&mut sct(root, &work)), marked("newest"));
    fs::remove_file(&newest).unwrap();
    fs::remove_file(&older).unwrap();
    assert_eq!(answer(&mut sct(root, &work)), marked("cwd-newest"));
    fs::remove_file(&cwd_newest).unwrap();

    // Nothing left: the diagnostic names each step that was tried.
    let stderr = refusal(&mut sct(root, &work));
    for step in [
        "No embeddings file found",
        "--embeddings <path>",
        "$SCT_EMBEDDINGS",
        "./snomed-embeddings.arrow",
        "config [paths]",
        "*.arrow (newest)",
        "./*.arrow (newest)",
    ] {
        assert!(stderr.contains(step), "missing {step:?} in: {stderr}");
    }
}
