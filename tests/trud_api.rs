// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

//! Network-layer tests (R19) for `sct trud` against a mocked TRUD API served by
//! `wiremock`. The `sct` binary is driven via `assert_cmd` and pointed at the
//! mock through per-subprocess env overrides (`SCT_TRUD_API_BASE`,
//! `SCT_TRUD_HEALTH_URL`), so no real network or TRUD key is involved and there
//! is no global-env contention between tests. Covers the paths the in-crate unit
//! tests never exercised: `fetch_releases` (list), the `check` exit-2 signal,
//! and download with SHA-256 verification (match and mismatch).

mod archives;
mod child;

use assert_cmd::Command;
use predicates::prelude::*;
use sha2::{Digest, Sha256};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "test-key";
const ITEM: &str = "1799";

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One-release TRUD list payload (camelCase, matching the real API fields).
fn releases_json(name: &str, url: &str, sha: &str) -> serde_json::Value {
    serde_json::json!({
        "releases": [{
            "archiveFileUrl": url,
            "archiveFileName": name,
            "archiveFileSizeBytes": 1024,
            "archiveFileSha256": sha,
            "releaseDate": "2026-01-01"
        }]
    })
}

async fn mount_health(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/health"))
        .respond_with(ResponseTemplate::new(200))
        .mount(server)
        .await;
}

async fn mount_releases(server: &MockServer, body: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path(format!("/keys/{KEY}/items/{ITEM}/releases")))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

/// An `sct` command wired to the mock TRUD API via per-process env overrides.
fn sct_trud(base: &str, health: &str) -> Command {
    let mut c = child::sct();
    c.env("SCT_TRUD_API_BASE", base)
        .env("SCT_TRUD_HEALTH_URL", health)
        .env("TRUD_API_KEY", KEY);
    c
}

/// Run a blocking `assert_cmd` command off the async reactor so the wiremock
/// server keeps its worker threads free to answer the subprocess.
async fn run(cmd: Command) -> assert_cmd::assert::Assert {
    let mut cmd = cmd;
    tokio::task::spawn_blocking(move || cmd.assert())
        .await
        .expect("assert task joins")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn list_shows_available_release() {
    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json(
            "uk_release_20260101.zip",
            &format!("{}/download/uk_release_20260101.zip", server.uri()),
            "deadbeef",
        ),
    )
    .await;

    let health = format!("{}/health", server.uri());
    let mut cmd = sct_trud(&server.uri(), &health);
    cmd.args(["trud", "list", "--item", ITEM]);
    run(cmd)
        .await
        .success()
        .stdout(predicate::str::contains("uk_release_20260101.zip"))
        .stdout(predicate::str::contains("1.0 KB"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn command_line_api_key_emits_security_warning() {
    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json(
            "uk_release_20260101.zip",
            &format!("{}/download/uk_release_20260101.zip", server.uri()),
            "deadbeef",
        ),
    )
    .await;

    let health = format!("{}/health", server.uri());
    let mut cmd = sct_trud(&server.uri(), &health);
    cmd.args(["trud", "list", "--item", ITEM, "--api-key", KEY]);
    run(cmd)
        .await
        .success()
        .stderr(predicate::str::contains(
            "warning: --api-key exposes the key in process listings and shell history",
        ))
        .stderr(predicate::str::contains(KEY).not());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn check_reports_new_release_with_exit_2() {
    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json(
            "rel.zip",
            &format!("{}/download/rel.zip", server.uri()),
            "deadbeef",
        ),
    )
    .await;

    // Empty data home => the release is "not present locally" => exit 2.
    let data_home = tempfile::tempdir().unwrap();
    let health = format!("{}/health", server.uri());
    let mut cmd = sct_trud(&server.uri(), &health);
    cmd.env("SCT_DATA_HOME", data_home.path())
        .args(["trud", "check", "--item", ITEM]);
    run(cmd)
        .await
        .failure()
        .code(2)
        .stdout(predicate::str::contains("New release available"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn download_verifies_sha256() {
    let body = b"synthetic snomed release archive";
    let sha = sha256_hex(body);

    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json(
            "rel.zip",
            &format!("{}/download/rel.zip", server.uri()),
            &sha,
        ),
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/download/rel.zip"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body.to_vec()))
        .mount(&server)
        .await;

    let out = tempfile::tempdir().unwrap();
    let health = format!("{}/health", server.uri());
    let mut cmd = sct_trud(&server.uri(), &health);
    cmd.env("SCT_DATA_HOME", out.path())
        .args(["trud", "download", "--item", ITEM, "--output-dir"])
        .arg(out.path());
    run(cmd).await.success();

    assert!(
        out.path().join("rel.zip").exists(),
        "verified archive should be saved to the output dir"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn multi_terminology_pipeline_imports_both_releases_and_reuses_verified_files() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z");
    let server = MockServer::start().await;
    mount_health(&server).await;
    let releases = [
        (ITEM, "rel.zip", archives::rf2(&fixture)),
        ("9", "maps.zip", archives::item9()),
    ];
    for (item, filename, bytes) in &releases {
        let url = format!("{}/{filename}", server.uri());
        let body = releases_json(filename, &url, &sha256_hex(bytes));
        Mock::given(path(format!("/keys/{KEY}/items/{item}/releases")))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        Mock::given(path(format!("/{filename}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.clone()))
            .expect(1)
            .mount(&server)
            .await;
    }

    let dir = tempfile::tempdir().unwrap();
    for _ in 0..2 {
        let mut cmd = sct_trud(&server.uri(), &format!("{}/health", server.uri()));
        cmd.env("SCT_DATA_HOME", dir.path()).args([
            "trud",
            "download",
            "--item",
            ITEM,
            "--multi-terminology",
            "--skip-if-current",
        ]);
        run(cmd)
            .await
            .success()
            .stdout(predicate::str::contains("Read v2 imported"));
        for (_, filename, bytes) in &releases {
            assert_eq!(
                &std::fs::read(dir.path().join("releases").join(filename)).unwrap(),
                bytes
            );
        }
        child::sct()
            .args([
                "map", "--from", "read2", "--to", "snomed", "0111.00", "--db",
            ])
            .arg(dir.path().join("data/rel.db"))
            .assert()
            .success()
            .stdout(predicate::str::contains("22298006"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pipeline_preserves_a_verified_release_linked_to_a_database_journal() {
    let body = b"synthetic release";
    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json(
            "rel.zip",
            &format!("{}/rel.zip", server.uri()),
            &sha256_hex(body),
        ),
    )
    .await;
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("rel.zip");
    let journal = dir.path().join("rel.db-wal");
    std::fs::write(&archive, body).unwrap();
    std::fs::hard_link(&archive, &journal).unwrap();
    let mut cmd = sct_trud(&server.uri(), &format!("{}/health", server.uri()));
    cmd.args([
        "trud",
        "download",
        "--item",
        ITEM,
        "--pipeline",
        "--output-dir",
    ])
    .arg(dir.path())
    .arg("--data-dir")
    .arg(dir.path());
    run(cmd)
        .await
        .code(1)
        .stderr(predicate::str::contains("would overwrite the RF2 archive"));
    assert_eq!(std::fs::read(archive).unwrap(), body);
    assert_eq!(std::fs::read(journal).unwrap(), body);
    assert!(!dir.path().join("rel.ndjson").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn download_checks_credentials_and_all_pipeline_inputs_before_fetching_bytes() {
    let server = MockServer::start().await;
    mount_health(&server).await;
    let url = format!("{}/archive", server.uri());
    mount_releases(
        &server,
        releases_json("rel.zip", &url, &sha256_hex(b"release")),
    )
    .await;
    Mock::given(path(format!("/keys/{KEY}/items/9/releases")))
        .respond_with(ResponseTemplate::new(200).set_body_json(releases_json(
            "maps.zip",
            &url,
            &sha256_hex(b"maps"),
        )))
        .mount(&server)
        .await;
    Mock::given(path("/archive"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;

    for (input, output, kind) in [
        ("key", "rel.zip", "API key file"),
        ("key", "rel.history.ndjson", "API key file"),
        ("key", "rel.db-shm", "API key file"),
        ("config", "maps.zip", "configuration file"),
        ("maps.zip", "rel.ndjson", "Read v2 archive"),
        ("maps.zip", "rel.db-wal", "Read v2 archive"),
        ("rel.zip", "rel-embeddings.arrow", "RF2 archive"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        std::fs::write(file("key"), KEY).unwrap();
        std::fs::write(file("config"), "# settings\n").unwrap();
        if !file(input).exists() {
            std::fs::write(file(input), "previous release").unwrap();
        }
        let before = std::fs::read(file(input)).unwrap();
        std::fs::hard_link(file(input), file(output)).unwrap();
        let mut cmd = sct_trud(&server.uri(), &format!("{}/health", server.uri()));
        cmd.env("SCT_CONFIG", file("config"))
            .args([
                "trud",
                "download",
                "--item",
                ITEM,
                "--pipeline-full",
                "--with-read2",
                "--api-key-file",
            ])
            .arg(file("key"))
            .arg("--output-dir")
            .arg(dir.path())
            .arg("--data-dir")
            .arg(dir.path());
        run(cmd)
            .await
            .code(1)
            .stderr(predicate::str::contains(format!(
                "would overwrite the {kind}"
            )));
        assert_eq!(std::fs::read(file(input)).unwrap(), before);
        assert_eq!(std::fs::read(file(output)).unwrap(), before);
        assert!(!file("rel.db").exists());
    }

    // The database is missing, so no sidecar belongs to this pipeline.
    let dir = tempfile::tempdir().unwrap();
    let journal = dir.path().join("rel.db-journal");
    std::fs::write(&journal, "other data").unwrap();
    let mut cmd = sct_trud(&server.uri(), &format!("{}/health", server.uri()));
    cmd.args([
        "trud",
        "download",
        "--item",
        ITEM,
        "--pipeline",
        "--output-dir",
    ])
    .arg(dir.path())
    .arg("--data-dir")
    .arg(dir.path());
    run(cmd)
        .await
        .code(1)
        .stderr(predicate::str::contains("pre-existing SQLite sidecar"));
    assert_eq!(std::fs::read(&journal).unwrap(), b"other data");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn planned_release_names_cannot_collide_before_either_exists() {
    let server = MockServer::start().await;
    mount_health(&server).await;
    let url = format!("{}/archive", server.uri());
    let body = releases_json("same.zip", &url, &sha256_hex(b"release"));
    mount_releases(&server, body.clone()).await;
    Mock::given(path(format!("/keys/{KEY}/items/9/releases")))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = sct_trud(&server.uri(), &format!("{}/health", server.uri()));
    cmd.args([
        "trud",
        "download",
        "--item",
        ITEM,
        "--multi-terminology",
        "--output-dir",
    ])
    .arg(dir.path());
    run(cmd)
        .await
        .code(1)
        .stderr(predicate::str::contains("would overwrite the RF2 archive"));
    assert!(!dir.path().join("same.zip").exists());
}

#[cfg(any(unix, windows))]
#[test]
fn auth_cannot_replace_its_api_key_file_or_redirected_input() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("key");
    // Also valid TOML: the config parser alone cannot protect this key.
    let before = b"#synthetic\n";
    std::fs::write(&key, before).unwrap();
    for (stdin, config) in [
        (false, key.clone()),
        (true, key.clone()),
        (false, dir.path().join("new/../key")),
        (true, dir.path().join("other/../key")),
    ] {
        let mut cmd = child::sct_std();
        cmd.args(["trud", "auth", "--no-verify", "--config"])
            .arg(config);
        if stdin {
            cmd.stdin(std::fs::File::open(&key).unwrap());
        } else {
            cmd.arg("--api-key-file").arg(&key);
        }
        let result = cmd.output().unwrap();
        assert_eq!(result.status.code(), Some(1));
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains("would overwrite the"), "{error}");
        assert!(!error.contains("#synthetic"));
        assert_eq!(std::fs::read(&key).unwrap(), before);
    }
    child::sct()
        .current_dir(dir.path())
        .args([
            "trud",
            "auth",
            "--no-verify",
            "--config",
            "config",
            "--api-key-file",
            "key",
        ])
        .assert()
        .success();
    assert_eq!(std::fs::read(key).unwrap(), before);
    assert!(dir.path().join("config").is_file());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn download_rejects_sha256_mismatch() {
    let body = b"synthetic snomed release archive";
    let wrong_sha = "0".repeat(64);

    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json(
            "rel.zip",
            &format!("{}/download/rel.zip", server.uri()),
            &wrong_sha,
        ),
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/download/rel.zip"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body.to_vec()))
        .mount(&server)
        .await;

    let out = tempfile::tempdir().unwrap();
    let data_home = tempfile::tempdir().unwrap();
    let health = format!("{}/health", server.uri());
    let mut cmd = sct_trud(&server.uri(), &health);
    cmd.env("SCT_DATA_HOME", data_home.path())
        .args(["trud", "download", "--item", ITEM, "--output-dir"])
        .arg(out.path());
    run(cmd)
        .await
        .failure()
        .stderr(predicate::str::contains("checksum mismatch"));

    assert!(
        !out.path().join("rel.zip").exists(),
        "a corrupt download must not be committed to the final path"
    );
    assert!(
        std::fs::read_dir(out.path()).unwrap().next().is_none(),
        "a failed download must not leave a temporary file behind"
    );
}

/// Lead #1 from the roadmap's bug-audit backlog: "is a stale partial ever
/// picked up as complete?" Simulate the worst case - a truncated/corrupt file
/// already sitting at the final destination path, as a crash mid-download
/// might leave behind - and confirm a subsequent `sct trud download` verifies
/// it against the real checksum rather than trusting mere presence-on-disk,
/// and replaces it with the genuine, fully-verified content.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn download_replaces_a_stale_local_file_that_fails_checksum() {
    let body = b"synthetic snomed release archive - full and correct";
    let sha = sha256_hex(body);

    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json(
            "rel.zip",
            &format!("{}/download/rel.zip", server.uri()),
            &sha,
        ),
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/download/rel.zip"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body.to_vec()))
        .mount(&server)
        .await;

    let out = tempfile::tempdir().unwrap();
    // Pre-seed the destination with a short, truncated stand-in for a file a
    // crashed prior download might have left behind - it must never be
    // mistaken for the real, complete release.
    std::fs::write(out.path().join("rel.zip"), b"truncated leftover").unwrap();

    let health = format!("{}/health", server.uri());
    let mut cmd = sct_trud(&server.uri(), &health);
    cmd.env("SCT_DATA_HOME", out.path())
        .args(["trud", "download", "--item", ITEM, "--output-dir"])
        .arg(out.path());
    run(cmd)
        .await
        .success()
        .stderr(predicate::str::contains("unexpected SHA-256"));

    let saved = std::fs::read(out.path().join("rel.zip")).unwrap();
    assert_eq!(
        saved,
        body.to_vec(),
        "the stale/truncated file must be replaced by the fully verified download, \
         never left in place or trusted by presence alone"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn download_rejects_traversal_in_archive_filename() {
    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json(
            "../../escape.zip",
            &format!("{}/download/escape.zip", server.uri()),
            "deadbeef",
        ),
    )
    .await;

    let parent = tempfile::tempdir().unwrap();
    let out = parent.path().join("releases");
    let health = format!("{}/health", server.uri());
    let mut cmd = sct_trud(&server.uri(), &health);
    cmd.env("SCT_DATA_HOME", parent.path())
        .args(["trud", "download", "--item", ITEM, "--output-dir"])
        .arg(&out);
    run(cmd)
        .await
        .failure()
        .stderr(predicate::str::contains("unsafe TRUD archiveFileName"));

    assert!(!parent.path().join("escape.zip").exists());
}

// ---------------------------------------------------------------------------
// sct trud auth
// ---------------------------------------------------------------------------

/// An `sct trud auth` command with a private config home and no ambient key.
fn sct_auth(base: &str, config_home: &std::path::Path) -> Command {
    let mut c = child::sct();
    c.env("SCT_TRUD_API_BASE", base)
        .env("SCT_CONFIG_HOME", config_home);
    c
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auth_verifies_key_then_writes_config() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/keys/{KEY}/items/{ITEM}/releases")))
        .respond_with(ResponseTemplate::new(200).set_body_json(releases_json(
            "rel.zip",
            "https://example.test/rel.zip",
            "ab",
        )))
        .mount(&server)
        .await;

    let config_home = tempfile::tempdir().unwrap();
    let mut cmd = sct_auth(&server.uri(), config_home.path());
    cmd.args(["trud", "auth", KEY]);
    run(cmd)
        .await
        .success()
        .stderr(predicate::str::contains("key verified against TRUD"))
        // Only the last four characters may ever be echoed.
        .stderr(predicate::str::contains("****-key"))
        .stderr(predicate::str::contains(KEY).not());

    let written = std::fs::read_to_string(config_home.path().join("config.toml")).unwrap();
    assert!(
        written.contains(&format!("api_key = \"{KEY}\"")),
        "key must be stored, got:\n{written}"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(config_home.path().join("config.toml"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "a file holding a credential must be 0600");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auth_refuses_to_store_a_key_trud_rejects() {
    let server = MockServer::start().await;
    // TRUD answers HTTP 400 for a key it does not recognise.
    Mock::given(method("GET"))
        .and(path(format!("/keys/bogus-key/items/{ITEM}/releases")))
        .respond_with(ResponseTemplate::new(400))
        .mount(&server)
        .await;

    let config_home = tempfile::tempdir().unwrap();
    let mut cmd = sct_auth(&server.uri(), config_home.path());
    cmd.args(["trud", "auth", "bogus-key"]);
    run(cmd)
        .await
        .failure()
        .stderr(predicate::str::contains("TRUD API key invalid"));

    assert!(
        !config_home.path().join("config.toml").exists(),
        "a rejected key must not be written to the config"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auth_stores_key_offline_with_no_verify() {
    // No mock server mounted: --no-verify must not make any request at all.
    let config_home = tempfile::tempdir().unwrap();
    let mut cmd = sct_auth("http://127.0.0.1:1/unreachable", config_home.path());
    cmd.args(["trud", "auth", "OFFLINEKEY", "--no-verify"]);
    run(cmd).await.success();

    let written = std::fs::read_to_string(config_home.path().join("config.toml")).unwrap();
    assert!(written.contains("api_key = \"OFFLINEKEY\""));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auth_reads_a_marked_key_from_stdin_and_preserves_the_config_prefix() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join("config.toml");
    std::fs::write(&path, "\u{feff}[trud]\napi_key = \"OLD\"\n").unwrap();
    let mut cmd = sct_auth("http://127.0.0.1:1/unreachable", home.path());
    cmd.args(["trud", "auth", "-", "--no-verify"])
        .write_stdin("\u{feff}OFFLINEKEY\r\nignored\n");
    run(cmd).await.success();
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        "\u{feff}[trud]\napi_key = \"OFFLINEKEY\"\n"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auth_dry_run_writes_nothing() {
    let config_home = tempfile::tempdir().unwrap();
    let mut cmd = sct_auth("http://127.0.0.1:1/unreachable", config_home.path());
    cmd.args(["trud", "auth", "SOMEKEY", "--no-verify", "--dry-run"]);
    run(cmd)
        .await
        .success()
        .stdout(predicate::str::contains("api_key = \"SOMEKEY\""));

    assert!(
        !config_home.path().join("config.toml").exists(),
        "--dry-run must not create the config file"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auth_then_list_uses_the_stored_key() {
    // End to end: the key auth writes is the key the next command resolves.
    let server = MockServer::start().await;
    mount_health(&server).await;
    mount_releases(
        &server,
        releases_json("stored.zip", "https://example.test/stored.zip", "ab"),
    )
    .await;

    let config_home = tempfile::tempdir().unwrap();
    let mut auth = sct_auth(&server.uri(), config_home.path());
    auth.args(["trud", "auth", KEY, "--no-verify"]);
    run(auth).await.success();

    let health = format!("{}/health", server.uri());
    let mut list = sct_auth(&server.uri(), config_home.path());
    list.env("SCT_TRUD_HEALTH_URL", &health)
        .args(["trud", "list", "--item", ITEM]);
    run(list)
        .await
        .success()
        .stdout(predicate::str::contains("stored.zip"));
}
