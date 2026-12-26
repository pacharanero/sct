// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

//! Embed + semantic-search smoke test (R17, Option A): drive `sct embed` and
//! `sct semantic` through the real binary against a mocked Ollama `/api/embed`
//! endpoint. A deterministic token-hash embedding stands in for
//! nomic-embed-text, so the test is hermetic (no Ollama, no model download) and
//! validates the *plumbing* - request batching, the Arrow round-trip with its
//! model/dimension metadata, and cosine top-k ranking - rather than the real
//! model's semantic quality. Because `sct embed`/`sct semantic` both accept
//! `--ollama-url`, no source seam is needed.
//!
//! The mock embeds a bag-of-hashed-tokens per input text (L2-normalised), so
//! texts that share words score high under cosine. The query "heart attack"
//! therefore surfaces Myocardial infarction (22298006), whose document text
//! carries the synonym "Heart attack".

mod database;
mod loopback;

use assert_cmd::Command;
use database::Snapshot;
use loopback::sct;
use predicates::prelude::*;
use sct_rs::provenance::{self, COMPANION_HISTORY, COMPANION_PAYLOAD_REFSETS};
use std::path::{Path, PathBuf};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const DIM: usize = 768;

fn rf2_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z")
}

/// Deterministic stand-in for a real embedding: hash each content token into a
/// fixed-dimension bag-of-words, then L2-normalise. Shared tokens -> high
/// cosine. The `search_document:` / `search_query:` prefixes `sct` adds are
/// stripped so only content words drive similarity.
fn embed_text(text: &str) -> Vec<f32> {
    let content = text
        .strip_prefix("search_document: ")
        .or_else(|| text.strip_prefix("search_query: "))
        .unwrap_or(text);

    let mut v = vec![0f32; DIM];
    for token in content
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
    {
        // FNV-1a over the lowercased token.
        let mut h: u64 = 0xcbf29ce484222325;
        for b in token.to_ascii_lowercase().bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        v[(h as usize) % DIM] += 1.0;
    }

    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
}

/// Answers Ollama `/api/embed`: `{model, input:[texts]}` -> `{embeddings:[vecs]}`,
/// computing one deterministic vector per input text.
struct EmbedResponder;

impl Respond for EmbedResponder {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap_or_default();
        let embeddings: Vec<Vec<f32>> = body["input"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|t| embed_text(t.as_str().unwrap_or("")))
                    .collect()
            })
            .unwrap_or_default();
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "embeddings": embeddings }))
    }
}

/// Run a blocking `assert_cmd` command off the async reactor.
async fn run(cmd: Command) -> assert_cmd::assert::Assert {
    let mut cmd = cmd;
    tokio::task::spawn_blocking(move || cmd.assert())
        .await
        .expect("assert task joins")
}

fn assert_same_ranked_cases(json: &serde_json::Value, yaml: &serde_json::Value) {
    // JSON and YAML can use different numbers of decimal places for the
    // same f32. Compare scores at search precision and every other field exactly.
    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct RankedCase {
        expected_score: Option<f32>,
        results: Vec<RankedResult>,
        #[serde(flatten)]
        fields: serde_json::Value,
    }
    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct RankedResult {
        score: f32,
        #[serde(flatten)]
        fields: serde_json::Value,
    }
    let cases = |doc: &serde_json::Value| {
        serde_json::from_value::<Vec<RankedCase>>(doc["cases"].clone()).unwrap()
    };
    assert_eq!(cases(json), cases(yaml));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn embed_then_semantic_surfaces_myocardial_infarction() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/embed"))
        .respond_with(EmbedResponder)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/version"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "version": "test-ollama"
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "models": [{
                "name": "nomic-embed-text:latest",
                "digest": "sha256:test-nomic"
            }]
        })))
        .mount(&server)
        .await;

    let tmp = tempfile::tempdir().unwrap();
    let ndjson = tmp.path().join("syn.ndjson");
    let db = tmp.path().join("syn.db");
    let fst = tmp.path().join("syn.fst");
    let arrow = tmp.path().join("syn.arrow");

    // 1. Build NDJSON from the committed RF2 fixture (no network).
    let mut c = sct();
    c.args(["ndjson", "--rf2"])
        .arg(rf2_fixture())
        .args(["--locale", "en-GB", "--refsets", "all", "--output"])
        .arg(&ndjson);
    run(c).await.success();

    // 2. Build the lexical and fuzzy artefacts used by retrieval comparison.
    let mut c = sct();
    c.args(["sqlite", "--ndjson"])
        .arg(&ndjson)
        .arg("--output")
        .arg(&db);
    run(c).await.success();

    let mut c = sct();
    c.args(["fst", "build", "--ndjson"])
        .arg(&ndjson)
        .arg("--output")
        .arg(&fst);
    run(c).await.success();

    // 3. Embed via the mocked Ollama endpoint -> Arrow file.
    let mut c = sct();
    c.args(["embed", "--input"])
        .arg(&ndjson)
        .arg("--ollama-url")
        .arg(server.uri())
        .arg("--output")
        .arg(&arrow);
    run(c).await.success();
    assert!(arrow.exists(), "embeddings Arrow file should be written");
    let reader =
        arrow::ipc::reader::FileReader::try_new(std::fs::File::open(&arrow).unwrap(), None)
            .unwrap();
    assert_eq!(
        reader.schema().metadata().get("sct.embedding_profile"),
        Some(&"nomic-embed-text-v1.5/sct-1".to_string())
    );
    assert_eq!(
        reader.schema().metadata().get("sct.embedding_model_digest"),
        Some(&"sha256:test-nomic".to_string())
    );
    let arrow_provenance =
        provenance::from_arrow_metadata(&reader.schema().metadata().into()).unwrap();
    let input = std::fs::read_to_string(&ndjson).unwrap();
    let input_provenance =
        provenance::try_parse_ndjson_line(input.lines().next().unwrap()).unwrap();
    assert_eq!(arrow_provenance, input_provenance);
    assert!(arrow_provenance.companion(COMPANION_HISTORY).is_some());
    assert!(arrow_provenance
        .companion(COMPANION_PAYLOAD_REFSETS)
        .is_some());

    // `sct info` reads the same Arrow schema metadata through a separate
    // conversion path (`info.rs`, not `semantic.rs`'s `read_arrow_metadata`),
    // so it gets its own real round-trip check rather than relying on the
    // assertions above to stand in for it. The release identity travels
    // ndjson -> embed's Arrow metadata -> info's reading of it, so asserting
    // the real fixture's release date proves the content survives the trip,
    // not just that the command exits successfully.
    let mut c = sct();
    c.arg("info").arg(&arrow);
    run(c)
        .await
        .success()
        .stdout(predicate::str::contains("Format:           Arrow IPC"))
        .stdout(predicate::str::contains("Release date:     2026-01-01"))
        .stdout(predicate::str::contains("Embeddings:"))
        .stdout(predicate::str::contains("Dimension:"));

    // 4. Semantic search for a synonym-phrase; MI (22298006) must surface.
    let mut c = sct();
    c.args(["semantic", "--embeddings"])
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args(["--ids", "--limit", "5", "heart attack"]);
    run(c)
        .await
        .success()
        .stdout(predicate::str::contains("22298006"));

    // 5. Batch stdin sends both queries in one Ollama request and emits one
    // structured document whose item order matches stdin.
    let mut c = sct();
    c.args(["semantic", "--embeddings"])
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args(["--format", "json", "--limit", "3", "-"])
        .write_stdin("heart attack\ndiabetes\n");
    let output = tokio::task::spawn_blocking(move || c.output().unwrap())
        .await
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let items = value["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["input"], "heart attack");
    assert_eq!(items[0]["result"][0]["id"], "22298006");
    assert_eq!(items[1]["input"], "diabetes");

    let requests = server.received_requests().await.unwrap();
    let last: serde_json::Value = serde_json::from_slice(&requests.last().unwrap().body).unwrap();
    assert_eq!(last["input"].as_array().unwrap().len(), 2);
    assert_eq!(last["input"][0], "search_query: heart attack");
    assert_eq!(last["input"][1], "search_query: diabetes");

    // 6. The semantic benchmark reuses the same batched query and Arrow scan
    // path, retaining ranked evidence in its machine-readable report.
    let corpus = tmp.path().join("semantic-corpus.yaml");
    std::fs::write(
        &corpus,
        r#"version: 1
name: "Off" # A YAML 1.1 reader would turn the bare name into false.
cases:
  - id: synonym-heart-attack
    query: heart attack
    expected_ids: ["22298006"]
    classes: [synonym-dilution]
  - id: synonym-sugar-diabetes
    query: sugar diabetes
    expected_ids: ["73211009"]
    classes: [colloquial-language]
  - id: exact-mi
    query: Myocardial infarction
    expected_ids: ["22298006"]
    classes: [exact-term]
"#,
    )
    .unwrap();
    let benchmark = |format: &str, compare: bool| {
        let mut c = sct();
        c.args(["bench", "--no-provenance", "semantic", "--embeddings"])
            .arg(&arrow)
            .arg("--ollama-url")
            .arg(server.uri())
            .arg("--corpus")
            .arg(&corpus)
            .args(["--warmup", "0", "--limit", "5", "--format", format]);
        if compare {
            c.arg("--db").arg(&db).arg("--index").arg(&fst);
        }
        run(c)
    };
    let json = benchmark("json", false).await.success();
    let report: serde_json::Value = serde_json::from_slice(&json.get_output().stdout).unwrap();
    let yaml = benchmark("yaml", false).await.success();
    let config = noyalib::ParserConfig::new().version(noyalib::YamlVersion::V1_1);
    let decoded: serde_json::Value =
        noyalib::from_slice_with_config(&yaml.get_output().stdout, &config).unwrap();
    assert_eq!(decoded["corpus"]["name"], "Off");
    for key in [
        "schema_version",
        "corpus",
        "artifact",
        "ollama",
        "policy",
        "metrics",
        "metrics_by_class",
    ] {
        assert_eq!(decoded[key], report[key], "{key}");
    }
    assert_same_ranked_cases(&report, &decoded);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["corpus"]["case_count"], 3);
    assert_eq!(report["metrics_by_class"]["exact-term"]["cases"], 1);
    assert_eq!(report["artifact"]["vector_count"], 24);
    assert_eq!(report["artifact"]["dimensions"], DIM);
    assert_eq!(report["artifact"]["model_digest_verified"], true);
    assert_eq!(report["ollama"]["version"], "test-ollama");
    assert_eq!(report["ollama"]["model_digest"], "sha256:test-nomic");
    assert_eq!(report["artifact"]["provenance_suppressed"], true);
    assert!(report["artifact"]["edition"].is_null());
    assert_eq!(report["cases"][0]["rank"], 1);
    assert_eq!(report["cases"][0]["results"][0]["id"], "22298006");

    // R99: the comparison and hybrid search both open SQLite. All fixture
    // files, including the corpus, are now in place for the directory check.
    let baseline = Snapshot::delete_mode(&db);

    // Opt-in comparison keeps the dense report and adds exact ranked evidence
    // for lexical, fuzzy, and weighted reciprocal-rank fusion.
    let json = benchmark("json", true).await.success();
    baseline.assert_unchanged("sct bench semantic --db --format json");
    let report: serde_json::Value = serde_json::from_slice(&json.get_output().stdout).unwrap();
    let yaml = benchmark("yaml", true).await.success();
    baseline.assert_unchanged("sct bench semantic --db --format yaml");
    let decoded: serde_json::Value = noyalib::from_slice(&yaml.get_output().stdout).unwrap();
    assert_eq!(decoded["schema_version"], 2);
    // JSON is a YAML subset. Use the same float decoder for this exact
    // comparison: serde_json's default reader rounds 1/65 one ULP lower.
    let reference: serde_json::Value = noyalib::from_slice(&json.get_output().stdout).unwrap();
    for key in ["artifacts", "policy", "strategies"] {
        assert_eq!(
            decoded["comparison"][key], reference["comparison"][key],
            "{key}"
        );
    }
    assert_eq!(report["schema_version"], 2);
    for strategy in ["dense", "lexical", "fuzzy", "hybrid"] {
        let ranking = &report["comparison"]["strategies"][strategy];
        let exact = &ranking["metrics_by_class"]["exact-term"];
        assert_eq!(exact["cases"], 1, "{strategy}");
        assert_eq!(ranking["cases"][2]["id"], "exact-mi");
        let rank = ranking["cases"][2]["rank"].as_u64().unwrap();
        assert_eq!(
            exact["mean_reciprocal_rank_at_cutoff"],
            1.0 / rank as f64,
            "{strategy}"
        );
    }
    assert_eq!(
        report["comparison"]["policy"]["method"],
        "weighted-reciprocal-rank-fusion-v1"
    );
    assert_eq!(
        report["comparison"]["artifacts"]["release_id_verified"],
        true
    );
    assert_eq!(
        report["comparison"]["strategies"]["dense"]["cases"][0]["rank"],
        1
    );
    assert_eq!(
        report["comparison"]["strategies"]["lexical"]["cases"][0]["rank"],
        1
    );
    assert_eq!(
        report["comparison"]["strategies"]["fuzzy"]["cases"][0]["rank"],
        1
    );
    assert_eq!(
        report["comparison"]["strategies"]["hybrid"]["cases"][0]["rank"],
        1
    );
    assert_eq!(
        report["comparison"]["strategies"]["hybrid"]["cases"][0]["results"][0]["source_ranks"]
            ["dense"],
        1
    );

    // 6b. `sct search hybrid` fuses the same three rankings, reports which
    // searches found each concept, and never silently drops the dense part.
    let mut c = sct();
    c.args(["search", "hybrid", "--db"])
        .arg(&db)
        .arg("--index")
        .arg(&fst)
        .arg("--embeddings")
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args(["--format", "json", "--limit", "5", "heart attack"]);
    let output = tokio::task::spawn_blocking(move || c.output().unwrap())
        .await
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["results"][0]["id"], "22298006");
    assert_eq!(value["results"][0]["source_ranks"]["dense"], 1);
    assert_eq!(value["fusion"]["rrf_k"], 60);
    assert_eq!(value["fusion"]["dense_weight"], 1.0);
    assert!(value["results"][0].get("exact_preferred").is_none());
    baseline.assert_unchanged("sct search hybrid");

    // Exact preferred terms and synonym-only hits must remain distinguishable
    // across both public consumers of the same fusion policy.
    let mut exact_results = Vec::new();
    for comparison in [false, true] {
        let mut c = sct();
        if comparison {
            c.args(["bench", "semantic", "--corpus"])
                .arg(&corpus)
                .args(["--warmup", "0"]);
        } else {
            c.args(["search", "hybrid", "Myocardial infarction", "--depth", "5"]);
        }
        c.arg("--db")
            .arg(&db)
            .arg("--index")
            .arg(&fst)
            .arg("--embeddings")
            .arg(&arrow)
            .arg("--ollama-url")
            .arg(server.uri())
            .args(["--prefer-exact", "--format", "json", "--limit", "5"]);
        let output = tokio::task::spawn_blocking(move || c.output().unwrap())
            .await
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let hit = if comparison {
            baseline.assert_unchanged("sct bench semantic --prefer-exact");
            let cases = &report["comparison"]["strategies"]["hybrid"]["cases"];
            assert!(cases[0]["results"][0].get("exact_preferred").is_none());
            &cases[2]["results"][0]
        } else {
            baseline.assert_unchanged("sct search hybrid --prefer-exact");
            assert_eq!(report["fusion"]["prefer_exact"], true);
            &report["results"][0]
        };
        assert_eq!(hit["id"], "22298006");
        assert_eq!(hit["exact_preferred"], true);
        exact_results.push(hit["source_ranks"].clone());
    }
    assert_eq!(exact_results[0], exact_results[1]);

    let mut c = sct();
    c.args(["search", "hybrid", "--db"])
        .arg(&db)
        .arg("--index")
        .arg(&fst)
        .arg("--embeddings")
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args(["--ids", "--limit", "3", "heart attack"]);
    run(c)
        .await
        .success()
        .stdout(predicate::str::contains("22298006"));
    baseline.assert_unchanged("sct search hybrid --ids");

    let mut c = sct();
    c.args(["search", "hybrid", "--db"])
        .arg(&db)
        .arg("--index")
        .arg(&fst)
        .arg("--embeddings")
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args(["--format", "json", "--limit", "2", "-"])
        .write_stdin("heart attack\ndiabetes\n");
    let output = tokio::task::spawn_blocking(move || c.output().unwrap())
        .await
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["items"].as_array().unwrap().len(), 2);
    assert_eq!(value["items"][0]["input"], "heart attack");
    assert_eq!(value["items"][0]["result"][0]["id"], "22298006");
    baseline.assert_unchanged("sct search hybrid -");

    // With Ollama unreachable it fails loudly instead of degrading ...
    let mut c = sct();
    c.args(["search", "hybrid", "--db"])
        .arg(&db)
        .arg("--index")
        .arg(&fst)
        .arg("--embeddings")
        .arg(&arrow)
        .args(["--ollama-url", "http://127.0.0.1:1", "heart attack"]);
    run(c)
        .await
        .failure()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("does not fall back"));
    baseline.assert_unchanged("sct search hybrid (Ollama unreachable)");

    // ... unless the dense part is explicitly left out.
    let mut c = sct();
    c.args(["search", "hybrid", "--db"])
        .arg(&db)
        .arg("--index")
        .arg(&fst)
        .arg("--embeddings")
        .arg(&arrow)
        .args([
            "--ollama-url",
            "http://127.0.0.1:1",
            "--dense-weight",
            "0",
            "--ids",
            "heart attack",
        ]);
    run(c)
        .await
        .success()
        .stdout(predicate::str::contains("22298006"));
    baseline.assert_unchanged("sct search hybrid --dense-weight 0");

    check_semantic_mcp(&db, &arrow, &server.uri(), &baseline).await;

    // 7. The CLI rejects oversized batches before contacting Ollama.
    let request_count = server.received_requests().await.unwrap().len();
    let mut c = sct();
    c.args(["semantic", "--embeddings"])
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args(["--format", "json", "-"])
        .write_stdin(
            (0..=100)
                .map(|index| format!("query {index}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    run(c)
        .await
        .failure()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(
            "queries batch cannot exceed 100 entries",
        ));
    assert_eq!(
        server.received_requests().await.unwrap().len(),
        request_count
    );

    // 8. A malformed multi-query Ollama response fails before structured
    // stdout is written.
    let malformed_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/embed"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "embeddings": [vec![0.0f32; DIM]]
        })))
        .mount(&malformed_server)
        .await;
    let mut c = sct();
    c.args(["semantic", "--embeddings"])
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(malformed_server.uri())
        .args(["--format", "json", "-"])
        .write_stdin("heart attack\ndiabetes\n");
    run(c)
        .await
        .failure()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(
            "returned 1 embeddings for 2 inputs",
        ));
}

/// R99: the optional tool needs the same Arrow file and mock as the CLI.
/// The snapshot covers the codelist root, database and embeddings together.
async fn check_semantic_mcp(db: &Path, arrow: &Path, ollama_url: &str, baseline: &Snapshot<'_>) {
    use rmcp::{model::CallToolRequestParams, ServiceExt};
    use std::process::Stdio;

    let mut child = tokio::process::Command::from(loopback::sct_std())
        .args(["mcp", "--db"])
        .arg(db)
        .arg("--embeddings")
        .arg(arrow)
        .args(["--ollama-url", ollama_url, "--codelist-root"])
        .arg(db.parent().unwrap())
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let transport = (child.stdout.take().unwrap(), child.stdin.take().unwrap());
    let mut client = ().serve(transport).await.unwrap();
    let request = CallToolRequestParams::new("snomed_semantic_search")
        .with_arguments(rmcp::object!({ "query": "heart attack", "limit": 1 }));
    let result = client.call_tool(request).await.unwrap();
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let content = result.structured_content.unwrap();
    assert_eq!(content["data"][0]["id"], "22298006");
    assert_eq!(
        content["data"][0]["preferred_term"],
        "Myocardial infarction"
    );
    baseline.assert_unchanged("snomed_semantic_search");
    client.close().await.unwrap();
    assert!(child.wait().await.unwrap().success());
    baseline.assert_unchanged("sct mcp --embeddings");
}

#[test]
fn embed_rejects_an_unadapted_model_before_reading_input() {
    let mut command = sct();
    command
        .args([
            "embed",
            "--ndjson",
            "does-not-exist.ndjson",
            "--model",
            "mxbai-embed-large",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "is not supported by sct's model-aware adapters",
        ))
        .stderr(predicate::str::contains("embeddinggemma"));
}

/// Answers the one-text probe correctly, then damages the first vectors of every
/// larger batch. The build must notice after the probe has passed.
struct DamagedBatchResponder(fn(&mut Vec<serde_json::Value>));

impl Respond for DamagedBatchResponder {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
        let mut embeddings: Vec<serde_json::Value> = body["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(|text| serde_json::json!(embed_text(text.as_str().unwrap())))
            .collect();
        if embeddings.len() > 1 {
            (self.0)(&mut embeddings);
        }
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "embeddings": embeddings }))
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn embed_refuses_damaged_batches_and_keeps_the_existing_file() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = tmp.path().join("syn.ndjson");
    let mut c = sct();
    c.args(["ndjson", "--rf2"])
        .arg(rf2_fixture())
        .arg("--output")
        .arg(&ndjson);
    run(c).await.success();

    type Damage = fn(&mut Vec<serde_json::Value>);
    let cases: [(&str, Damage, &str); 4] = [
        // The total length is unchanged, so only a per-vector check can see it.
        (
            "value moved between neighbours",
            |vectors| {
                let moved = vectors[0].as_array_mut().unwrap().pop().unwrap();
                vectors[1].as_array_mut().unwrap().insert(0, moved);
            },
            "returned 767 dimensions for input 1",
        ),
        (
            "short vector",
            |vectors| {
                vectors[1].as_array_mut().unwrap().pop();
            },
            "returned 767 dimensions for input 2",
        ),
        (
            "missing vector",
            |vectors| {
                vectors.pop();
            },
            "embeddings for",
        ),
        // Valid JSON, but too large for the stored f32.
        (
            "overflowing value",
            |vectors| vectors[0][0] = serde_json::json!(1e300),
            "non-finite value for input 1",
        ),
    ];

    for (name, damage, expected) in cases {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/embed"))
            .respond_with(DamagedBatchResponder(damage))
            .mount(&server)
            .await;
        let arrow = tmp.path().join("existing.arrow");
        std::fs::write(&arrow, b"previous build").unwrap();

        let mut c = sct();
        c.args(["embed", "--input"])
            .arg(&ndjson)
            .arg("--ollama-url")
            .arg(server.uri())
            .arg("--output")
            .arg(&arrow);
        let result = run(c).await;
        let output = result.get_output();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{name}: {stderr}");
        assert!(output.stdout.is_empty(), "{name}: stdout must be empty");
        assert!(
            stderr.contains("embedding batch starting at concept 0") && stderr.contains(expected),
            "{name}: {stderr}"
        );
        assert_eq!(
            std::fs::read(&arrow).unwrap(),
            b"previous build",
            "{name}: the existing file must survive"
        );
    }
}

#[test]
fn embed_rejects_a_zero_batch_size_as_a_usage_error() {
    sct()
        .args([
            "embed",
            "--ndjson",
            "does-not-exist.ndjson",
            "--batch-size",
            "0",
        ])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("--batch-size"));
}

/// The unreachable-server contract for `sct embed` and `sct semantic`: exit 1,
/// nothing on stdout and the address on stderr, with any existing file intact.
#[test]
fn unreachable_ollama_fails_with_empty_stdout() {
    // Port 9 (discard) is never served by these tests.
    let url = "http://127.0.0.1:9";
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = tmp.path().join("syn.ndjson");
    let arrow = tmp.path().join("existing.arrow");
    std::fs::write(&ndjson, "").unwrap();
    std::fs::write(&arrow, b"previous build").unwrap();

    let mut embed = sct();
    embed
        .args(["embed", "--ollama-url", url, "--input"])
        .arg(&ndjson)
        .arg("--output")
        .arg(&arrow);
    let mut semantic = sct();
    semantic
        .args(["semantic", "heart attack", "--ollama-url", url])
        .arg("--embeddings")
        .arg(&arrow);
    for mut command in [embed, semantic] {
        command
            .assert()
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains(format!(
                "Could not reach Ollama at {url}"
            )));
    }
    assert_eq!(std::fs::read(&arrow).unwrap(), b"previous build");
}

/// R11: a retired concept's status survives NDJSON -> Arrow (`sct embed`) ->
/// `sct semantic`, so a semantic-search result can be told apart from a live
/// concept the same way `sct lexical`/`sct fst search` already can.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn semantic_search_reports_a_retired_concept_as_inactive() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/embed"))
        .respond_with(EmbedResponder)
        .mount(&server)
        .await;

    let tmp = tempfile::tempdir().unwrap();
    let ndjson = tmp.path().join("syn.ndjson");
    let arrow = tmp.path().join("syn.arrow");

    let mut c = sct();
    c.args(["ndjson", "--rf2"])
        .arg(rf2_fixture())
        .args(["--include-inactive", "--output"])
        .arg(&ndjson);
    run(c).await.success();

    let mut c = sct();
    c.args(["embed", "--input"])
        .arg(&ndjson)
        .arg("--ollama-url")
        .arg(server.uri())
        .arg("--output")
        .arg(&arrow);
    run(c).await.success();

    // Query text overlaps the retired concept's own document text ("Inactive
    // example disorder"), so under the hashed bag-of-words mock it ranks
    // first by cosine similarity - a real result, not a coincidence of order.
    let mut c = sct();
    c.args(["semantic", "--embeddings"])
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args([
            "--format",
            "json",
            "--limit",
            "1",
            "inactive example disorder",
        ]);
    let output = run(c).await.success();
    let value: serde_json::Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    let top = &value.as_array().unwrap()[0];
    assert_eq!(top["id"], "9468002");
    assert_eq!(top["active"], false);

    // The same query, rendered as text, carries the shared INACTIVE marker.
    let mut c = sct();
    c.args(["semantic", "--embeddings"])
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args(["--limit", "1", "inactive example disorder"]);
    run(c)
        .await
        .success()
        .stdout(predicate::str::contains("⚠ [INACTIVE]"));

    // A query matching only an active concept carries no marker.
    let mut c = sct();
    c.args(["semantic", "--embeddings"])
        .arg(&arrow)
        .arg("--ollama-url")
        .arg(server.uri())
        .args(["--limit", "1", "heart attack"]);
    run(c)
        .await
        .success()
        .stdout(predicate::str::contains("[INACTIVE]").not());
}
