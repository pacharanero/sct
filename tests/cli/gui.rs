// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{build_history_db, child, server::Server, Snapshot};
use serde_json::json;

#[test]
fn gui_api_leaves_the_database_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let db = build_history_db(dir.path());
    let baseline = Snapshot::delete_mode(&db);
    let server = Server::start(child::sct_std().args(["gui", "--no-open", "--db"]).arg(&db));
    let get = |path: &str| {
        let data = server.json(path, None);
        assert!(data.get("error").is_none(), "GET {path}: {data}");
        baseline.assert_unchanged(path);
        data
    };

    let hits = get("/api/search?q=myocardial");
    assert_eq!(hits["total"], 1);
    assert_eq!(hits["results"][0]["id"], "22298006");
    assert_eq!(get("/api/search?q=myocardial&limit=1"), hits);
    let rejected = server
        .agent
        .get(format!("{}/api/search?q=myocardial&limit=0", server.base))
        .call()
        .unwrap();
    assert_eq!(rejected.status(), 400);
    baseline.assert_unchanged("GUI search with zero limit");

    let detail = get("/api/concept/22298006");
    assert_eq!(detail["preferred_term"], "Myocardial infarction");
    assert_eq!(detail["owl"]["terms"]["363698007"], "Finding site");
    let hierarchies = get("/api/hierarchy");
    assert!(hierarchies["hierarchies"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["name"] == "Clinical finding"));
    let children = get("/api/children/73211009");
    assert!(children["children"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["id"] == "46635009" && row["preferred_term"] == "Type 1 diabetes mellitus"));
    assert_eq!(get("/api/parents/46635009")["parents"][0]["id"], "73211009");
    let graph = get("/api/graph/73211009");
    assert!(graph["edges"]
        .as_array()
        .unwrap()
        .contains(&json!({"source": "73211009", "target": "46635009"})));
    assert_eq!(get("/api/size/73211009")["subtree_count"], 3);
    server.stop();
    baseline.assert_unchanged("gui shutdown");
}
