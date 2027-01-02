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

mod child;
mod database;

use assert_cmd::Command;
use child::sct;
use database::Snapshot;
use predicates::prelude::*;
use sct_rs::provenance::{self, COMPANION_HISTORY, COMPANION_PAYLOAD_REFSETS};
use serde_json::json;
use std::path::{Path, PathBuf};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const DIM: usize = 768;

fn rf2_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z")
}

/// Reserve an ephemeral loopback port without listening on it.
fn unavailable_ollama() -> (tokio::net::TcpSocket, String) {
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    (socket, url)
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
        ResponseTemplate::new(200).set_body_json(json!({ "embeddings": embeddings }))
    }
}

async fn reply_once(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path("/api/embed"))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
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
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "version": "test-ollama"
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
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

    // 3. The 24 concepts span full batches and a shorter final batch.
    let mut c = sct();
    c.args(["embed", "--batch-size", "5", "--input"])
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
        .write_stdin("\u{feff}heart attack\n\u{feff}diabetes\n");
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
    assert!(report["comparison"].get("exact_preference").is_none());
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
        let selected: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let hit = if comparison {
            baseline.assert_unchanged("sct bench semantic --prefer-exact");
            let pair = &selected["comparison"]["exact_preference"];
            assert_eq!(pair["baseline_policy"], report["comparison"]["policy"]);
            assert_eq!(
                pair["baseline"],
                report["comparison"]["strategies"]["hybrid"]
            );
            let cases = &selected["comparison"]["strategies"]["hybrid"]["cases"];
            assert!(cases[0]["results"][0].get("exact_preferred").is_none());
            &cases[2]["results"][0]
        } else {
            baseline.assert_unchanged("sct search hybrid --prefer-exact");
            assert_eq!(selected["fusion"]["prefer_exact"], true);
            &selected["results"][0]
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
        .write_stdin("\u{feff}heart attack\n\u{feff}diabetes\n");
    let output = tokio::task::spawn_blocking(move || c.output().unwrap())
        .await
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["items"].as_array().unwrap().len(), 2);
    assert_eq!(value["items"][0]["input"], "heart attack");
    assert_eq!(value["items"][0]["result"][0]["id"], "22298006");
    assert_eq!(value["items"][1]["input"], "diabetes");
    baseline.assert_unchanged("sct search hybrid -");

    // With Ollama unreachable it fails loudly instead of degrading ...
    let (_socket, unavailable) = unavailable_ollama();
    let mut c = sct();
    c.args(["search", "hybrid", "--db"])
        .arg(&db)
        .arg("--index")
        .arg(&fst)
        .arg("--embeddings")
        .arg(&arrow)
        .args(["--ollama-url", &unavailable, "heart attack"]);
    run(c)
        .await
        .code(1)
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
            &unavailable,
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

    check_semantic_mcp(&db, &arrow, &server, &baseline).await;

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
    check_paired_cutoff(&server, &db, &fst, &arrow, &baseline).await;
}

/// Deliberately make dense retrieval favour MI over an exact diabetes query.
/// With a cutoff of one, a reordering of the retained hybrid list cannot pass.
async fn check_paired_cutoff(
    server: &MockServer,
    db: &Path,
    fst: &Path,
    arrow: &Path,
    baseline: &Snapshot<'_>,
) {
    let corpus = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(corpus.path(), r#"version: 1
name: paired
cases:
  - {id: "gain\nline", query: Diabetes mellitus, expected_ids: ["73211009"], classes: [exact-term]}
  - {id: loss, query: Diabetes mellitus, expected_ids: ["22298006"], classes: [synthetic-condition]}
  - {id: swap, query: Diabetes mellitus, expected_ids: ["22298006", "73211009"], classes: [synthetic-condition]}
  - {id: same, query: heart attack, expected_ids: ["22298006"], classes: [synonym-dilution]}
"#).unwrap();
    Mock::given(method("POST"))
        .and(path("/api/embed"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "embeddings": vec![embed_text("heart attack"); 4]
        })))
        .with_priority(1)
        .expect(3)
        .mount(server)
        .await;
    let mut reference = None;
    for format in ["json", "yaml", "text"] {
        let previous = server.received_requests().await.unwrap().len();
        let mut cmd = sct();
        cmd.args(["bench", "semantic", "--db"])
            .arg(db)
            .arg("--index")
            .arg(fst)
            .arg("--embeddings")
            .arg(arrow)
            .arg("--corpus")
            .arg(corpus.path())
            .arg("--ollama-url")
            .arg(server.uri())
            .args([
                "--warmup",
                "0",
                "--limit",
                "1",
                "--dense-weight",
                "10",
                "--prefer-exact",
                "--no-provenance",
                "--format",
                format,
            ]);
        let output = run(cmd).await.success();
        baseline.assert_unchanged("paired hybrid comparison");
        let requests = server.received_requests().await.unwrap();
        let posts: Vec<_> = requests[previous..]
            .iter()
            .filter(|r| r.url.path() == "/api/embed")
            .collect();
        assert_eq!(posts.len(), 1, "{format}");
        let batch: serde_json::Value = serde_json::from_slice(&posts[0].body).unwrap();
        assert_eq!(batch["input"].as_array().unwrap().len(), 4);
        let bytes = &output.get_output().stdout;
        if format == "text" {
            let text = std::str::from_utf8(bytes).unwrap();
            assert!(text.contains("gain line: >1 -> #1 (73211009)"), "{text}");
            assert!(text.contains("loss: #1 (22298006) -> >1"), "{text}");
            assert!(!text.contains("gain\nline"));
            continue;
        }
        let doc: serde_json::Value = noyalib::from_slice(bytes).unwrap();
        assert_eq!(doc["timings"]["arrow_scan_samples"], 1);
        assert!(doc["artifact"]["content_fingerprint"].is_null());
        let comparison = &doc["comparison"];
        let pair = &comparison["exact_preference"];
        let before = &pair["baseline"];
        let after = &comparison["strategies"]["hybrid"];
        assert_eq!(pair["baseline_policy"]["dense_weight"], 10.0);
        assert_eq!(comparison["policy"]["prefer_exact"], true);
        assert_eq!(before["metrics_by_class"]["exact-term"]["top_1_rate"], 0.0);
        assert_eq!(after["metrics_by_class"]["exact-term"]["top_1_rate"], 1.0);
        assert_eq!(before["metrics"], after["metrics"]);
        assert_eq!(
            before["cases"][0]["results"][0]["source_ranks"],
            json!({"dense":1})
        );
        assert_eq!(
            after["cases"][0]["results"][0]["source_ranks"],
            json!({"lexical":1,"fuzzy":1})
        );
        assert_eq!(
            pair["changes"],
            json!([
                {"id":"gain\nline","baseline_rank":null,"baseline_matched_id":null,"preferred_rank":1,"preferred_matched_id":"73211009"},
                {"id":"loss","baseline_rank":1,"baseline_matched_id":"22298006","preferred_rank":null,"preferred_matched_id":null},
                {"id":"swap","baseline_rank":1,"baseline_matched_id":"22298006","preferred_rank":1,"preferred_matched_id":"73211009"}
            ])
        );
        let evidence = json!([before, after, pair["changes"]]);
        if format == "json" {
            reference = Some(evidence);
        } else {
            assert_eq!(reference.as_ref(), Some(&evidence));
        }
    }
}

/// R99: the optional tool needs the same Arrow file and mock as the CLI.
/// The snapshot covers the codelist root, database and embeddings together.
async fn check_semantic_mcp(db: &Path, arrow: &Path, server: &MockServer, baseline: &Snapshot<'_>) {
    use rmcp::{model::CallToolRequestParams, ServiceExt};
    use std::process::Stdio;

    let mut child = tokio::process::Command::from(child::sct_std())
        .args(["mcp", "--db"])
        .arg(db)
        .arg("--embeddings")
        .arg(arrow)
        .args(["--ollama-url", &server.uri(), "--codelist-root"])
        .arg(db.parent().unwrap())
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let transport = (child.stdout.take().unwrap(), child.stdin.take().unwrap());
    let mut client = ().serve(transport).await.unwrap();
    let name = "snomed_semantic_search";
    let tools = client.list_tools(None).await.unwrap().tools;
    let tool = tools.iter().find(|tool| tool.name == name).unwrap();
    assert_eq!(tool.input_schema["properties"]["limit"]["minimum"], 1);

    let request = |limit: u32| {
        CallToolRequestParams::new(name)
            .with_arguments(rmcp::object!({ "query": "heart attack", "limit": limit }))
    };
    let before = server.received_requests().await.unwrap().len();
    let zero = client.call_tool(request(0)).await.unwrap();
    assert_eq!(zero.is_error, Some(true), "{zero:?}");
    assert!(zero.structured_content.unwrap()["error"]
        .as_str()
        .unwrap()
        .contains("invalid arguments for snomed_semantic_search"));
    assert_eq!(server.received_requests().await.unwrap().len(), before);

    let result = client.call_tool(request(1)).await.unwrap();
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let content = result.structured_content.unwrap();
    assert_eq!(content["data"].as_array().unwrap().len(), 1);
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn embed_rejects_a_failed_probe_before_reading_concepts() {
    let tmp = tempfile::tempdir().unwrap();
    let arrow = tmp.path().join("new.arrow");
    for (response, expected) in [
        (ResponseTemplate::new(404), "ollama pull embeddinggemma"),
        (ResponseTemplate::new(503), "Ollama returned HTTP 503"),
        (
            ResponseTemplate::new(200).set_body_json(json!({"embeddings": [vec![0; DIM]]})),
            "zero or near-zero norm",
        ),
    ] {
        let server = MockServer::start().await;
        reply_once(&server, response).await;
        let mut c = sct();
        c.args(["embed", "--input", "-", "--model", "embeddinggemma"])
            .arg("--ollama-url")
            .arg(server.uri())
            .arg("--output")
            .arg(&arrow)
            .write_stdin("invalid NDJSON\n");
        run(c)
            .await
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains(expected))
            .stderr(predicate::str::contains("Could not reach").not());
        assert!(!arrow.exists());
    }
}

/// Run the same two-input failures through the document and query paths.
fn damaged_batches() -> impl Iterator<Item = (ResponseTemplate, &'static str)> {
    let good = embed_text("heart attack");
    let short = &good[..DIM - 1];
    [
        // The total length is unchanged, so only a per-vector check can see it.
        (
            json!([short, vec![0.5; DIM + 1]]),
            "returned 767 dimensions for input 1",
        ),
        (json!([good, short]), "returned 767 dimensions for input 2"),
        (json!([good]), "expected 2, received 1"),
        // 1e300 overflows on conversion to f32, 1e30 only when squared.
        (json!([good, vec![1e300; DIM]]), "non-finite squared norm"),
        (json!([good, vec![1e30; DIM]]), "non-finite squared norm"),
        (json!([good, vec![0; DIM]]), "zero or near-zero norm"),
    ]
    .into_iter()
    .map(|(embeddings, expected)| {
        let response = ResponseTemplate::new(200).set_body_json(json!({"embeddings": embeddings}));
        (response, expected)
    })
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

    let arrow = tmp.path().join("existing.arrow");
    std::fs::write(&arrow, b"previous build").unwrap();
    let baseline = Snapshot::capture(tmp.path());
    for (response, expected) in damaged_batches() {
        let server = MockServer::start().await;
        // Pass the probe and the first batch. Stop at the damaged second batch.
        Mock::given(method("POST"))
            .and(path("/api/embed"))
            .respond_with(EmbedResponder)
            .with_priority(1)
            .up_to_n_times(2)
            .expect(2)
            .mount(&server)
            .await;
        reply_once(&server, response).await;

        let mut c = sct();
        c.args(["embed", "--batch-size", "2", "--input"])
            .arg(&ndjson)
            .arg("--ollama-url")
            .arg(server.uri())
            .arg("--output")
            .arg(&arrow);
        run(c)
            .await
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains("embedding concepts 3 to 4"))
            .stderr(predicate::str::contains(expected));
        baseline.assert_unchanged(expected);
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

#[test]
fn embed_rejects_zero_before_io_for_rust_callers() {
    use sct_rs::commands::embed;

    let error = embed::run(embed::Args {
        input: PathBuf::new(),
        model: "nomic-embed-text".into(),
        ollama_url: String::new(),
        output: None,
        batch_size: 0,
    })
    .unwrap_err();
    assert!(error.to_string().contains("--batch-size"), "{error}");
}

/// Write a small, pre-profile file independently of the current builder. A
/// valid first row must never escape as a partial result if the second is bad.
fn write_legacy_embeddings(path: &Path, last_component: Option<f32>) {
    use arrow::array::{ArrayRef, FixedSizeListArray, StringArray};
    use arrow::datatypes::Float32Type;
    use arrow::ipc::writer::FileWriter;
    use arrow::record_batch::RecordBatch;
    use std::sync::Arc;

    let first = embed_text("heart attack").into_iter().map(Some).collect();
    let mut second = vec![Some(0.0); DIM];
    second[DIM - 1] = last_component;
    let vectors = [Some(first), Some(second)];
    let values = FixedSizeListArray::from_iter_primitive::<Float32Type, _, _>(vectors, DIM as i32);
    let ids = StringArray::from(vec!["22298006", "46635009"]);
    let terms = StringArray::from(vec!["Myocardial infarction", "Type 1 diabetes mellitus"]);
    let batch = RecordBatch::try_from_iter([
        ("id", Arc::new(ids) as ArrayRef),
        ("preferred_term", Arc::new(terms) as ArrayRef),
        ("embedding", Arc::new(values) as ArrayRef),
    ])
    .unwrap();
    let file = std::fs::File::create(path).unwrap();
    let mut writer = FileWriter::try_new(file, &batch.schema()).unwrap();
    writer.write(&batch).unwrap();
    writer.finish().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn semantic_refuses_damaged_query_batches_before_output() {
    let tmp = tempfile::tempdir().unwrap();
    let arrow = tmp.path().join("syn.arrow");
    write_legacy_embeddings(&arrow, Some(1.0));
    for (response, expected) in damaged_batches() {
        let server = MockServer::start().await;
        reply_once(&server, response).await;
        let mut c = sct();
        c.args(["semantic", "--embeddings"])
            .arg(&arrow)
            .arg("--ollama-url")
            .arg(server.uri())
            .args(["--format", "json", "-"])
            .write_stdin("heart attack\ndiabetes\n");
        run(c)
            .await
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains(expected));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn semantic_refuses_unusable_stored_vectors_before_output() {
    let tmp = tempfile::tempdir().unwrap();
    let arrow = tmp.path().join("syn.arrow");
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/embed"))
        .respond_with(EmbedResponder)
        .mount(&server)
        .await;
    let query = || {
        let mut c = sct();
        c.args(["semantic", "--embeddings"])
            .arg(&arrow)
            .arg("--ollama-url")
            .arg(server.uri())
            .args(["--ids", "--limit", "1", "heart attack"]);
        run(c)
    };
    write_legacy_embeddings(&arrow, Some(1.0));
    query().await.success().stdout("22298006\n");
    for value in [0.0, f32::INFINITY, 1e30] {
        write_legacy_embeddings(&arrow, Some(value));
        query()
            .await
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains("invalid embedding in Arrow row 2"));
    }
    write_legacy_embeddings(&arrow, None);
    query()
        .await
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("null embedding or component"));
}

#[test]
fn unreachable_ollama_fails_with_empty_stdout() {
    let (_socket, url) = unavailable_ollama();
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = tmp.path().join("syn.ndjson");
    let arrow = tmp.path().join("existing.arrow");
    let report = tmp.path().join("report.json");
    std::fs::write(&ndjson, "").unwrap();
    write_legacy_embeddings(&arrow, Some(1.0));
    std::fs::write(&report, b"previous report").unwrap();
    let baseline = Snapshot::capture(tmp.path());

    let mut embed = sct();
    embed
        .args(["embed", "--input"])
        .arg(&ndjson)
        .arg("--output")
        .arg(&arrow);
    let mut semantic = sct();
    semantic
        .args(["semantic", "heart attack", "--embeddings"])
        .arg(&arrow);
    let mut search = sct();
    search
        .args(["search", "semantic", "heart attack", "--embeddings"])
        .arg(&arrow);
    let mut bench = sct();
    bench
        .args(["bench", "semantic", "--output"])
        .arg(&report)
        .arg("--embeddings")
        .arg(&arrow);
    for mut command in [embed, semantic, search, bench] {
        command
            .args(["--ollama-url", &url])
            .assert()
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains(format!(
                "Could not reach Ollama at {url}"
            )));
        baseline.assert_unchanged("unreachable Ollama");
    }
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
