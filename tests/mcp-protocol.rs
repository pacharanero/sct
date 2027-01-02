// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

mod child;

use rmcp::model::{
    object as arguments, CacheScope, CallToolRequestParams, CallToolResult, ClientCapabilities,
    Implementation, InitializeRequestParams, ProtocolVersion,
};
use rmcp::service::RunningService;
use rmcp::{ClientHandler, ClientLifecycleMode, ClientServiceExt, RoleClient, ServiceExt};
use sct_rs::commands::ndjson::{self, RefsetMode};
use sct_rs::commands::{sqlite, tct};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

mod database;
use database::Snapshot;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z")
}

fn build_db() -> (tempfile::TempDir, PathBuf) {
    build_db_with_tct(true)
}

fn build_db_with_tct(transitive_closure: bool) -> (tempfile::TempDir, PathBuf) {
    build_db_with(transitive_closure, RefsetMode::Simple)
}

fn build_db_with(transitive_closure: bool, refsets: RefsetMode) -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let ndjson_path = directory.path().join("synthetic.ndjson");
    let db = directory.path().join("synthetic.db");
    ndjson::run(ndjson::Args {
        rf2_dirs: vec![fixture_dir()],
        locale: "en-GB".to_string(),
        output: Some(ndjson_path.clone()),
        include_inactive: false,
        refsets,
    })
    .unwrap();
    sqlite::run(sqlite::Args {
        input: ndjson_path,
        output: Some(db.clone()),
        transitive_closure,
        include_self: false,
    })
    .unwrap();
    (directory, db)
}

fn tokio_mcp_command(db: &Path, codelist_root: &Path) -> tokio::process::Command {
    let mut command = tokio::process::Command::from(child::sct_std());
    command
        .arg("mcp")
        .arg("--db")
        .arg(db)
        .arg("--codelist-root")
        .arg(codelist_root);
    command
}

fn spawn_tokio_mcp(
    db: &Path,
    codelist_root: &Path,
) -> (
    tokio::process::Child,
    tokio::process::ChildStdout,
    tokio::process::ChildStdin,
) {
    let mut command = tokio_mcp_command(db, codelist_root);
    let mut child = command
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let stdin = child.stdin.take().unwrap();
    (child, stdout, stdin)
}

async fn discover(
    db: &Path,
    codelist_root: &Path,
) -> (tokio::process::Child, RunningService<RoleClient, ()>) {
    let (child, stdout, stdin) = spawn_tokio_mcp(db, codelist_root);
    let client = ()
        .serve_with_lifecycle(
            (stdout, stdin),
            ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .unwrap();
    (child, client)
}

// Keep stdin open while waiting for each reply. A handler that waits for
// another read from the client must fail the test, including during setup.
async fn call_tool(
    client: &RunningService<RoleClient, ()>,
    name: &'static str,
    input: Value,
) -> CallToolResult {
    let request = CallToolRequestParams::new(name).with_arguments(arguments(input));
    tokio::time::timeout(Duration::from_secs(10), client.call_tool(request))
        .await
        .unwrap_or_else(|_| panic!("no reply to {name}"))
        .unwrap()
}

#[tokio::test]
async fn current_discovery_lists_typed_tools_and_enforces_codelist_root() {
    let (_database_directory, db) = build_db();
    let codelists = tempfile::tempdir().unwrap();
    let (mut child, mut client) = discover(&db, codelists.path()).await;

    let peer_info = client.peer_info().expect("server discovery information");
    assert_eq!(peer_info.protocol_version, ProtocolVersion::V_2026_07_28);

    let listed = client.list_tools(None).await.unwrap();
    assert!(listed.result_type.is_some());
    assert_eq!(listed.ttl_ms, Some(60_000));
    assert_eq!(listed.cache_scope, Some(CacheScope::Public));
    let search = listed
        .tools
        .iter()
        .find(|tool| tool.name == "snomed_search")
        .expect("search tool");
    assert!(search.output_schema.is_some());
    assert_eq!(
        search.output_schema.as_ref().unwrap()["properties"]["data"]["type"],
        "array"
    );
    assert!(
        search.output_schema.as_ref().unwrap()["properties"]["data"]["items"]["required"]
            .as_array()
            .unwrap()
            .contains(&json!("id"))
    );
    assert_eq!(
        search
            .annotations
            .as_ref()
            .and_then(|annotations| annotations.read_only_hint),
        Some(true)
    );

    let search_result = client
        .call_tool(
            CallToolRequestParams::new("snomed_search")
                .with_arguments(arguments(json!({ "query": "heart" }))),
        )
        .await
        .unwrap();
    assert_eq!(search_result.is_error, Some(false));
    assert!(search_result.result_type.is_some());
    assert_eq!(
        search_result.structured_content.as_ref().unwrap()["data"][0]["id"],
        "22298006"
    );

    let ancestors = client
        .call_tool(
            CallToolRequestParams::new("snomed_ancestors")
                .with_arguments(arguments(json!({ "id": "22298006" }))),
        )
        .await
        .unwrap();
    assert!(ancestors.meta.is_none());

    let invalid_arguments = client
        .call_tool(
            CallToolRequestParams::new("snomed_search")
                .with_arguments(arguments(json!({ "query": 42 }))),
        )
        .await
        .unwrap();
    assert_eq!(invalid_arguments.is_error, Some(true));
    assert!(
        invalid_arguments.structured_content.as_ref().unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("invalid arguments")
    );

    let outside = codelists.path().parent().unwrap().join("outside.codelist");
    let escaped = call_tool(
        &client,
        "codelist_new",
        json!({ "file": "../outside.codelist", "title": "Outside" }),
    )
    .await;
    assert_eq!(escaped.is_error, Some(true));
    assert!(!outside.exists());

    let created = call_tool(
        &client,
        "codelist_new",
        json!({ "file": "nested/diabetes.codelist", "title": "Diabetes" }),
    )
    .await;
    assert_eq!(created.is_error, Some(false));
    assert!(codelists.path().join("nested/diabetes.codelist").is_file());

    let added = call_tool(
        &client,
        "codelist_add",
        json!({ "file": "nested/diabetes.codelist", "sctids": ["46635009", "46635009"] }),
    )
    .await;
    assert_eq!(
        added.structured_content.as_ref().unwrap()["data"]["added"],
        1
    );

    assert!(client
        .call_tool(CallToolRequestParams::new("no_such_tool"))
        .await
        .is_err());
    client.close().await.unwrap();
    assert!(child.wait().await.unwrap().success());
}

#[cfg(any(unix, windows))]
#[tokio::test]
async fn codelist_edits_refuse_a_hard_link_to_redirected_mcp_input() {
    let (_database_directory, db) = build_db();
    let root = tempfile::tempdir().unwrap();
    let input = root.path().join("requests.jsonl");
    let target = root.path().join("alias.codelist");
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" }
            },
            "name": "codelist_add",
            "arguments": { "file": "alias.codelist", "sctids": ["22298006"] }
        }
    });
    let before = format!("{request}\n");
    std::fs::write(&input, &before).unwrap();
    std::fs::hard_link(&input, &target).unwrap();

    let mut command = tokio_mcp_command(&db, root.path());
    command
        .kill_on_drop(true)
        .stdin(std::fs::File::open(&input).unwrap());
    let output = tokio::time::timeout(Duration::from_secs(10), command.output())
        .await
        .expect("no reply to redirected codelist_add")
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    let result = &reply["result"];
    assert_eq!(result["isError"], true, "{reply}");
    assert!(result["structuredContent"]["error"]
        .as_str()
        .unwrap()
        .contains("would overwrite the stdin file"));
    assert_eq!(std::fs::read_to_string(input).unwrap(), before);
    assert_eq!(std::fs::read_to_string(target).unwrap(), before);
}

fn assert_has_id(rows: &Value, id: &str) {
    assert!(
        rows.as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["id"] == id)),
        "missing {id} in {rows}"
    );
}

/// R99: call every tool in the live catalogue and check the terminology
/// directory after each one. Tools that advertise `readOnlyHint` must also
/// leave the codelists alone. This is a final-state check in DELETE journal
/// mode, so it cannot detect transient writes. `snomed_semantic_search` needs
/// an embeddings file and is checked in `embed_semantic.rs`.
#[tokio::test]
async fn every_tool_leaves_a_delete_mode_database_unchanged() {
    // Without a closure, `snomed_ancestors` must fall back, not build one.
    let (_database_directory, db) = build_db_with(false, RefsetMode::All);
    let baseline = Snapshot::delete_mode(&db);
    let codelists = tempfile::tempdir().unwrap();
    let file = "diabetes.codelist";

    let (mut child, mut client) = discover(&db, codelists.path()).await;
    let mut unchecked = BTreeMap::new();
    for tool in client.list_all_tools().await.unwrap() {
        let name = tool.name.to_string();
        let hint = tool.annotations.and_then(|hints| hints.read_only_hint);
        let read_only = !matches!(
            name.as_str(),
            "codelist_new" | "codelist_add" | "codelist_remove"
        );
        assert_eq!(hint, Some(read_only), "{name}: wrong readOnlyHint");
        assert!(
            unchecked.insert(name, read_only).is_none(),
            "duplicate tool"
        );
    }

    // Removing each name makes missing, repeated and untested tools fail.
    let mut call = async |tool: &'static str, input: Value| {
        let read_only = unchecked
            .remove(tool)
            .unwrap_or_else(|| panic!("missing or repeated tool: {tool}"));
        let codelists_before = Snapshot::capture(codelists.path());
        let result = call_tool(&client, tool, input).await;
        assert_eq!(result.is_error, Some(false), "{tool}: {result:?}");
        baseline.assert_unchanged(tool);
        if read_only {
            codelists_before.assert_unchanged(tool);
        } else {
            let after = Snapshot::capture(codelists.path());
            assert_eq!(after.files.len(), 1, "{tool}: unexpected codelist files");
            let name = std::ffi::OsStr::new(file);
            let bytes = after
                .files
                .get(name)
                .unwrap_or_else(|| panic!("{tool} must create {file}"));
            assert!(
                Some(bytes) != codelists_before.files.get(name),
                "{tool} must change {file}"
            );
        }
        result.structured_content.expect("structured tool result")
    };

    let search = call("snomed_search", json!({ "query": "myocardial" })).await;
    assert_eq!(search["data"][0]["id"], "22298006");
    let concept = call("snomed_concept", json!({ "id": "22298006" })).await;
    assert_eq!(concept["data"]["preferred_term"], "Myocardial infarction");
    assert_eq!(
        concept["data"]["attributes"]["finding_site"][0]["id"],
        "74281007"
    );
    let children = call("snomed_children", json!({ "id": "73211009" })).await;
    assert_has_id(&children["data"], "46635009");
    let ancestors = call("snomed_ancestors", json!({ "id": "46635009" })).await;
    assert_has_id(&ancestors["data"], "73211009");
    let hierarchy = call(
        "snomed_hierarchy",
        json!({ "hierarchy": "Clinical finding" }),
    )
    .await;
    assert_has_id(&hierarchy["data"], "22298006");
    let mapping = call(
        "snomed_map",
        json!({ "code": "46635009", "terminology": "snomed", "to": "icd10" }),
    )
    .await;
    assert_eq!(mapping["data"]["mapped"][0]["target"], "E109");

    let refset_id = "991381000000107";
    let refsets = call("snomed_refsets", json!({})).await;
    assert_has_id(&refsets["data"], refset_id);
    let members = call("snomed_refset_members", json!({ "refset_id": refset_id })).await;
    assert_has_id(&members["data"], "46635009");
    let comparison = call(
        "snomed_refset_compare",
        json!({ "refset_id_a": "900000000000526001", "refset_id_b": refset_id }),
    )
    .await;
    assert_has_id(&comparison["data"]["only_in_b"]["members"], "46635009");
    let profile = call("snomed_refset_profile", json!({ "refset_id": refset_id })).await;
    assert_eq!(profile["data"][0]["hierarchy"], "Clinical finding");

    let created = call("codelist_new", json!({ "file": file, "title": "Diabetes" })).await;
    assert_eq!(created["message"], format!("Created {file}"));
    let added = call(
        "codelist_add",
        json!({ "file": file, "sctids": ["73211009", "46635009"] }),
    )
    .await;
    assert_eq!(added["data"]["added"], 2);
    let removed = call(
        "codelist_remove",
        json!({ "file": file, "sctid": "73211009" }),
    )
    .await;
    assert_eq!(
        removed["message"],
        format!("Moved 73211009 to excluded in {file}")
    );
    let listed = call("codelist_list", json!({})).await;
    assert_eq!(listed["data"][0]["file"], file);
    let read = call("codelist_read", json!({ "file": file })).await;
    assert_has_id(&read["data"]["active_concepts"], "46635009");
    assert_has_id(&read["data"]["excluded_concepts"], "73211009");
    let validation = call("codelist_validate", json!({ "file": file })).await;
    assert_eq!(validation["data"]["valid"], true);
    let stats = call("codelist_stats", json!({ "file": file })).await;
    assert_eq!(
        stats["data"]["by_hierarchy"][0]["hierarchy"],
        "Clinical finding"
    );
    let export = call("codelist_export", json!({ "file": file, "format": "csv" })).await;
    assert_eq!(
        export["message"],
        "sctid,preferred_term\n46635009,Type 1 diabetes mellitus\n"
    );
    assert!(unchecked.is_empty(), "untested tools: {unchecked:?}");

    client.close().await.unwrap();
    assert!(child.wait().await.unwrap().success());
    baseline.assert_unchanged("sct mcp");

    // The control must change the database file itself.
    tct::run(tct::Args {
        db: db.clone(),
        include_self: false,
    })
    .unwrap();
    assert!(
        std::fs::read(&db).unwrap() != baseline.files[db.file_name().unwrap()],
        "`sct tct` must change the database, or this test cannot detect writes"
    );
}

#[tokio::test]
async fn tct_fallback_diagnostic_tracks_live_database_status() {
    let (_database_directory, db) = build_db_with_tct(false);
    let codelists = tempfile::tempdir().unwrap();
    let (mut child, mut client) = discover(&db, codelists.path()).await;

    let ancestors = client
        .call_tool(
            CallToolRequestParams::new("snomed_ancestors")
                .with_arguments(arguments(json!({ "id": "22298006" }))),
        )
        .await
        .unwrap();
    assert_eq!(ancestors.is_error, Some(false));
    let diagnostics = &ancestors.meta.as_ref().unwrap().0["org.sct/diagnostics"];
    assert_eq!(diagnostics[0]["code"], "unusable-transitive-closure");
    assert!(diagnostics[0]["message"]
        .as_str()
        .unwrap()
        .contains("sct tct --db <db>"));

    tct::run(tct::Args {
        db: db.clone(),
        include_self: false,
    })
    .unwrap();
    let indexed = client
        .call_tool(
            CallToolRequestParams::new("snomed_ancestors")
                .with_arguments(arguments(json!({ "id": "22298006" }))),
        )
        .await
        .unwrap();
    assert!(indexed.meta.is_none());

    rusqlite::Connection::open(&db)
        .unwrap()
        .execute("DELETE FROM concept_ancestors_meta", [])
        .unwrap();
    let invalidated = client
        .call_tool(
            CallToolRequestParams::new("snomed_ancestors")
                .with_arguments(arguments(json!({ "id": "22298006" }))),
        )
        .await
        .unwrap();
    assert_eq!(
        invalidated.meta.as_ref().unwrap().0["org.sct/diagnostics"][0]["code"],
        "unusable-transitive-closure"
    );

    let children = client
        .call_tool(
            CallToolRequestParams::new("snomed_children")
                .with_arguments(arguments(json!({ "id": "73211009" }))),
        )
        .await
        .unwrap();
    assert!(children.meta.is_none());

    client.close().await.unwrap();
    assert!(child.wait().await.unwrap().success());
}

#[derive(Clone, Copy)]
struct LegacyClient;

impl ClientHandler for LegacyClient {
    fn get_info(&self) -> InitializeRequestParams {
        InitializeRequestParams::new(
            ClientCapabilities::default(),
            Implementation::new("sct-legacy-test", "1.0.0"),
        )
        .with_protocol_version(ProtocolVersion::V_2024_11_05)
    }
}

#[tokio::test]
async fn legacy_initialize_lifecycle_remains_supported() {
    let (_database_directory, db) = build_db();
    let codelists = tempfile::tempdir().unwrap();
    let (mut child, stdout, stdin) = spawn_tokio_mcp(&db, codelists.path());
    let mut client = LegacyClient.serve((stdout, stdin)).await.unwrap();

    assert_eq!(
        client.peer_info().unwrap().protocol_version,
        ProtocolVersion::V_2024_11_05
    );
    let listed = client.list_tools(None).await.unwrap();
    assert!(listed.result_type.is_none());
    assert!(listed
        .tools
        .iter()
        .any(|tool| tool.name == "snomed_concept"));

    let result = client
        .call_tool(
            CallToolRequestParams::new("snomed_concept")
                .with_arguments(arguments(json!({ "id": "22298006" }))),
        )
        .await
        .unwrap();
    assert!(result.result_type.is_none());
    assert_eq!(result.is_error, Some(false));
    assert_eq!(
        result.structured_content.as_ref().unwrap()["data"]["preferred_term"],
        "Myocardial infarction"
    );
    client.close().await.unwrap();
    assert!(child.wait().await.unwrap().success());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_codelist_mutations_do_not_lose_updates() {
    // Leave one of the eight slots for the setup reply until it has flushed.
    // The transport tests exercise the exact capacity and overload boundary.
    const SCTIDS: [&str; 7] = [
        "73211009",
        "46635009",
        "44054006",
        "22298006",
        "195967001",
        "74281007",
        "55641003",
    ];

    let (_database_directory, db) = build_db();
    let codelists = tempfile::tempdir().unwrap();
    let (mut child, mut client) = discover(&db, codelists.path()).await;

    let created = call_tool(
        &client,
        "codelist_new",
        json!({ "file": "concurrent.codelist", "title": "Concurrent mutations" }),
    )
    .await;
    assert_eq!(created.is_error, Some(false));
    let added = call_tool(
        &client,
        "codelist_add",
        json!({ "file": "concurrent.codelist", "sctids": SCTIDS }),
    )
    .await;
    assert_eq!(
        added.structured_content.as_ref().unwrap()["data"]["added"],
        SCTIDS.len()
    );

    let peer = client.peer().clone();
    let mut removals = tokio::task::JoinSet::new();
    for sctid in SCTIDS {
        let peer = peer.clone();
        removals.spawn(async move {
            let request =
                CallToolRequestParams::new("codelist_remove").with_arguments(arguments(json!({
                    "file": "concurrent.codelist",
                    "sctid": sctid
                })));
            tokio::time::timeout(Duration::from_secs(10), peer.call_tool(request))
                .await
                .unwrap_or_else(|_| panic!("no reply to codelist_remove for {sctid}"))
        });
    }
    while let Some(result) = removals.join_next().await {
        let result = result.unwrap().unwrap();
        assert_eq!(result.is_error, Some(false));
    }

    let read = call_tool(
        &client,
        "codelist_read",
        json!({ "file": "concurrent.codelist" }),
    )
    .await;
    let data = &read.structured_content.as_ref().unwrap()["data"];
    assert_eq!(data["active_concepts"].as_array().unwrap().len(), 0);
    assert_eq!(
        data["excluded_concepts"].as_array().unwrap().len(),
        SCTIDS.len()
    );
    assert_eq!(data["version"], 2 + SCTIDS.len());

    client.close().await.unwrap();
    assert!(child.wait().await.unwrap().success());
}

struct RawServer {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl RawServer {
    fn spawn(db: &Path, codelist_root: &Path) -> Self {
        let mut child = child::sct_std()
            .arg("mcp")
            .arg("--db")
            .arg(db)
            .arg("--codelist-root")
            .arg(codelist_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn send_raw(&mut self, message: &str) {
        self.stdin.write_all(message.as_bytes()).unwrap();
        self.stdin.write_all(b"\n").unwrap();
        self.stdin.flush().unwrap();
    }

    fn send(&mut self, message: Value) {
        self.send_raw(&serde_json::to_string(&message).unwrap());
    }

    fn receive(&mut self) -> Value {
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        if line.is_empty() {
            let status = self.child.wait().unwrap();
            let mut stderr = String::new();
            self.child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut stderr)
                .unwrap();
            panic!("server closed before returning a response ({status}): {stderr}");
        }
        serde_json::from_str(&line).unwrap()
    }

    fn finish(mut self) -> (std::process::ExitStatus, String) {
        drop(self.stdin);
        drop(self.stdout);
        let status = self.child.wait().unwrap();
        let mut stderr = String::new();
        self.child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut stderr)
            .unwrap();
        (status, stderr)
    }
}

#[test]
fn malformed_envelopes_notifications_and_eof_have_jsonrpc_semantics() {
    let (_database_directory, db) = build_db();
    let codelists = tempfile::tempdir().unwrap();
    let mut server = RawServer::spawn(&db, codelists.path());

    server.send_raw("{not-json}");
    assert_eq!(server.receive()["error"]["code"], -32700);

    server.send(json!({ "jsonrpc": "2.0", "id": 7 }));
    let malformed = server.receive();
    assert_eq!(malformed["id"], 7);
    assert_eq!(malformed["error"]["code"], -32600);

    server.send(json!({ "jsonrpc": "2.0", "id": {}, "method": "ping" }));
    assert_eq!(server.receive()["error"]["code"], -32600);

    server.send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "raw-test", "version": "1.0.0" }
        }
    }));
    assert_eq!(server.receive()["result"]["serverInfo"]["name"], "sct-mcp");

    server.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    server.send(json!({
        "jsonrpc": "2.0",
        "method": "notifications/cancelled",
        "params": { "requestId": "missing", "reason": "test" }
    }));
    server.send(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    let list = server.receive();
    assert_eq!(list["id"], 2);
    assert!(list["result"]["tools"].as_array().unwrap().len() >= 18);

    server.send(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": { "name": "no_such_tool", "arguments": {} }
    }));
    let unknown_tool = server.receive();
    assert_eq!(unknown_tool["id"], 3);
    assert_eq!(unknown_tool["error"]["code"], -32602);

    for (id, method) in [
        (4, "prompts/list"),
        (5, "resources/list"),
        (6, "resources/templates/list"),
    ] {
        server.send(json!({ "jsonrpc": "2.0", "id": id, "method": method }));
        let unsupported = server.receive();
        assert_eq!(unsupported["id"], id);
        assert_eq!(unsupported["error"]["code"], -32601);
    }
    server.send(json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "completion/complete",
        "params": {
            "ref": { "type": "ref/prompt", "name": "unused" },
            "argument": { "name": "unused", "value": "" }
        }
    }));
    let unsupported = server.receive();
    assert_eq!(unsupported["id"], 7);
    assert_eq!(unsupported["error"]["code"], -32601);

    let (status, stderr) = server.finish();
    assert!(status.success());
    assert!(stderr.is_empty(), "unexpected stderr: {stderr}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unread_stdout_applies_end_to_end_backpressure() {
    let (_database_directory, db) = build_db();
    let codelists = tempfile::tempdir().unwrap();
    let (mut child, stdout, mut stdin) = spawn_tokio_mcp(&db, codelists.path());
    let mut stdout = tokio::io::BufReader::new(stdout);

    let initialize = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "backpressure-test", "version": "1.0.0" }
            }
        })
    );
    stdin.write_all(initialize.as_bytes()).await.unwrap();
    stdin.flush().await.unwrap();
    let mut initialized = String::new();
    stdout.read_line(&mut initialized).await.unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&initialized).unwrap()["id"],
        1
    );

    stdin
        .write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n")
        .await
        .unwrap();
    stdin.flush().await.unwrap();

    let mut flood = tokio::spawn(async move {
        for id in 1_000..6_000 {
            let request =
                format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"tools/list\"}}\n");
            stdin.write_all(request.as_bytes()).await?;
        }
        stdin.flush().await
    });

    if let Ok(result) = tokio::time::timeout(Duration::from_secs(1), &mut flood).await {
        let result = result.unwrap();
        child.kill().await.unwrap();
        child.wait().await.unwrap();
        panic!("stdin flood completed without output backpressure: {result:?}");
    }

    flood.abort();
    let _ = flood.await;
    assert!(child.try_wait().unwrap().is_none());
    child.kill().await.unwrap();
    child.wait().await.unwrap();
}

fn run_rejected_input(db: &Path, codelist_root: &Path, input: &[u8]) -> String {
    let mut child = child::sct_std()
        .arg("mcp")
        .arg("--db")
        .arg(db)
        .arg("--codelist-root")
        .arg(codelist_root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn oversized_and_unterminated_messages_are_rejected_without_unbounded_buffering() {
    let (_database_directory, db) = build_db();
    let codelists = tempfile::tempdir().unwrap();

    let stderr = run_rejected_input(&db, codelists.path(), b"{\"jsonrpc\":\"2.0\"");
    assert!(stderr.contains("newline message delimiter"), "{stderr}");

    let oversized = vec![b'x'; 16 * 1024 * 1024 + 1];
    let stderr = run_rejected_input(&db, codelists.path(), &oversized);
    assert!(stderr.contains("exceeds maximum accepted size"), "{stderr}");
}

/// A zero limit used to tell clients that existing children, members and search
/// results were absent, or that the database needed rebuilding.
#[tokio::test]
async fn zero_limits_are_refused_instead_of_reported_as_no_matches() {
    let (_database_directory, db) = build_db();
    let codelists = tempfile::tempdir().unwrap();
    let (mut child, mut client) = discover(&db, codelists.path()).await;
    let refset = "991381000000107";
    let listed = client.list_tools(None).await.unwrap().tools;
    let cases = [
        ("snomed_search", json!({ "query": "heart" }), "22298006"),
        ("snomed_children", json!({ "id": "73211009" }), "46635009"),
        (
            "snomed_hierarchy",
            json!({ "hierarchy": "Clinical finding" }),
            "195967001", // Asthma is first by preferred term.
        ),
        ("snomed_refsets", json!({}), refset),
        (
            "snomed_refset_members",
            json!({ "refset_id": refset }),
            "46635009",
        ),
    ];
    for (name, input, id) in cases {
        let with_limit = |limit: u32| {
            let mut input = input.clone();
            input["limit"] = json!(limit);
            input
        };
        let schema = &listed
            .iter()
            .find(|tool| tool.name == name)
            .unwrap()
            .input_schema;
        assert_eq!(schema["properties"]["limit"]["minimum"], 1, "{name}");

        let one = call_tool(&client, name, with_limit(1)).await;
        assert_eq!(one.is_error, Some(false), "{name}: {one:?}");
        let rows = &one.structured_content.as_ref().unwrap()["data"];
        assert_eq!(rows.as_array().unwrap().len(), 1, "{name}");
        assert_has_id(rows, id);

        let zero = call_tool(&client, name, with_limit(0)).await;
        assert_eq!(zero.is_error, Some(true), "{name}: {zero:?}");
        let content = zero.structured_content.unwrap();
        let error = content["error"].as_str().unwrap();
        assert!(
            error.contains(&format!("invalid arguments for {name}")),
            "{error}"
        );
        assert!(content.get("data").is_none(), "{name}: {content}");
    }

    // The comparison reports exact counts, so zero still means "count only".
    let input = json!({ "refset_id_a": refset, "refset_id_b": refset, "limit": 0 });
    let counts = call_tool(&client, "snomed_refset_compare", input).await;
    assert_eq!(
        counts.structured_content.unwrap()["data"]["in_both"],
        json!({ "count": 2, "members": [] })
    );

    client.close().await.unwrap();
    assert!(child.wait().await.unwrap().success());
}
