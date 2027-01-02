// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `sct gui` - Browser-based UI for SNOMED CT exploration.
//!
//! Starts a local Axum HTTP server bound to 127.0.0.1 only, serves an
//! embedded single-page app, and opens the browser automatically.
//!
//! API routes:
//!   GET /                    → embedded index.html
//!   GET /api/search?q=&limit= → FTS5 search results (JSON)
//!   GET /api/concept/:id      → concept detail and stated OWL axioms (JSON)
//!   GET /api/children/:id     → immediate IS-A children (JSON)
//!   GET /api/parents/:id      → direct parents (JSON)
//!   GET /api/hierarchy        → list of top-level hierarchy names (JSON)
//!   GET /api/graph/:id        → concept with its parents and children (JSON)
//!   GET /api/size/:id         → size estimate for a concept (JSON)
//!
//! Requires the `gui` Cargo feature: `cargo build --features gui`

use anyhow::{Context, Result};
use axum::{
    extract::{Path, Query, State},
    response::{Html, IntoResponse, Json, Response},
    routing::get,
    Router,
};
use clap::Parser;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    net::SocketAddr,
    num::NonZeroUsize,
    path::{Path as DbPath, PathBuf},
    sync::Arc,
};
use tokio::net::TcpListener;

use super::explorer::{concept_detail, open_db};

static INDEX_HTML: &str = include_str!("../../assets/index.html");

#[derive(Parser, Debug)]
pub struct Args {
    /// Path to the SNOMED CT SQLite database produced by `sct sqlite`.
    /// See `docs/path-resolution.md` for the discovery order when omitted.
    #[arg(long, value_parser = crate::paths::tilde_pathbuf)]
    pub db: Option<PathBuf>,

    /// TCP port to listen on (0 lets the OS choose a free port).
    #[arg(long, default_value_t = 8420)]
    pub port: u16,

    /// Do not open a browser window automatically.
    #[arg(long)]
    pub no_open: bool,

    /// Serve the UI from this HTML file instead of the embedded version.
    /// Changes are visible on browser refresh without recompiling.
    #[arg(long, value_name = "FILE", value_parser = crate::paths::tilde_pathbuf)]
    pub dev_html: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    let db_path = crate::paths::resolve_db(args.db.as_deref())?.path;
    if let Some(html) = &args.dev_html {
        super::output_path::check_db_input(&db_path, "development HTML", html)?;
    }
    let port = args.port;
    let no_open = args.no_open;

    // Validate we can open the database before starting the server
    {
        let conn = open_db(&db_path)?;
        crate::ecl::warn_if_tct_unusable(&conn, "GUI transitive hierarchy navigation")?;
        drop(conn);
    }

    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(serve(db_path, port, no_open, args.dev_html))
}

// ---------------------------------------------------------------------------
// Server
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct AppState {
    db_path: Arc<PathBuf>,
    dev_html: Option<Arc<PathBuf>>,
}

async fn serve(
    db_path: PathBuf,
    port: u16,
    no_open: bool,
    dev_html: Option<PathBuf>,
) -> Result<()> {
    let state = AppState {
        db_path: Arc::new(db_path),
        dev_html: dev_html.map(Arc::new),
    };

    if let Some(path) = &state.dev_html {
        eprintln!("sct gui: dev mode - serving HTML from {}", path.display());
    }

    let app = Router::new()
        .route("/", get(serve_index))
        .route("/api/search", get(api_search))
        .route("/api/concept/{id}", get(api_concept))
        .route("/api/children/{id}", get(api_children))
        .route("/api/parents/{id}", get(api_parents))
        .route("/api/hierarchy", get(api_hierarchy))
        .route("/api/graph/{id}", get(api_graph))
        .route("/api/size/{id}", get(api_size))
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("binding to 127.0.0.1:{}", port))?;

    let url = format!("http://{}", listener.local_addr()?);
    eprintln!("sct gui: listening on {}  (Ctrl-C to stop)", url);

    if !no_open {
        let url_clone = url.clone();
        tokio::spawn(async move {
            tokio::time::sleep(tokio::time::Duration::from_millis(300)).await;
            if let Err(e) = open::that(&url_clone) {
                eprintln!(
                    "sct gui: could not open browser ({}). Visit {} manually.",
                    e, url_clone
                );
            }
        });
    } else {
        eprintln!("sct gui: open {} in your browser", url);
    }

    axum::serve(listener, app)
        .await
        .context("HTTP server error")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

async fn serve_index(State(state): State<AppState>) -> Response {
    if let Some(path) = &state.dev_html {
        match std::fs::read_to_string(path.as_ref()) {
            Ok(content) => Html(content).into_response(),
            Err(e) => (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("dev_html: failed to read {}: {}", path.display(), e),
            )
                .into_response(),
        }
    } else {
        Html(INDEX_HTML).into_response()
    }
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    limit: Option<NonZeroUsize>,
}

async fn api_search(
    State(state): State<AppState>,
    Query(params): Query<SearchQuery>,
) -> Json<Value> {
    let query = params.q.unwrap_or_default();
    let limit = params.limit.map_or(20, NonZeroUsize::get).min(100);
    match inner_search(&state.db_path, &query, limit) {
        Ok(v) => Json(v),
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}

fn inner_search(db_path: &DbPath, query: &str, limit: usize) -> Result<Value> {
    let safe = sanitise_fts(query.trim());
    if safe.is_empty() {
        return Ok(json!({"query": query, "total": 0, "results": []}));
    }
    let conn = open_db(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT f.id, f.preferred_term, f.fsn, c.hierarchy \
         FROM concepts_fts f \
         JOIN concepts c ON c.id = f.id \
         WHERE concepts_fts MATCH ?1 ORDER BY rank LIMIT ?2",
    )?;
    let rows: Vec<Value> = stmt
        .query_map(params![safe, limit as i64], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "preferred_term": row.get::<_, String>(1)?,
                "fsn": row.get::<_, String>(2)?,
                "hierarchy": row.get::<_, Option<String>>(3)?
            }))
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(json!({"query": query, "total": rows.len(), "results": rows}))
}

async fn api_concept(State(state): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    match inner_concept(&state.db_path, &id) {
        Ok(v) => Json(v),
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}

fn inner_concept(db_path: &DbPath, id: &str) -> Result<Value> {
    let conn = open_db(db_path)?;
    let detail = concept_detail(&conn, id)?.with_context(|| format!("concept {id} not found"))?;
    Ok(serde_json::to_value(detail)?)
}

async fn api_children(State(state): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    match inner_children(&state.db_path, &id) {
        Ok(v) => Json(v),
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}

/// GET /api/size/:id — returns NDJSON and SQLite file size estimates for a concept's subtree.
async fn api_size(State(state): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    match inner_size(&state.db_path, &id) {
        Ok(v) => Json(v),
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}

fn inner_size(db_path: &DbPath, id: &str) -> Result<Value> {
    let conn = open_db(db_path)?;
    let est =
        crate::commands::size::estimate_sizes(&conn, id, crate::commands::size::DEFAULT_SAMPLE)?;
    Ok(json!({
        "id":               id,
        "subtree_count":    est.subtree_count,
        "total_count":      est.total_count,
        "pct":              est.pct(),
        "avg_ndjson_bytes": est.avg_ndjson_bytes,
        "ndjson_total":     est.ndjson_total,
        "ndjson_human":     crate::commands::size::fmt_bytes(est.ndjson_total),
        "total_db_bytes":   est.total_db_bytes,
        "sqlite_total":     est.sqlite_total,
        "sqlite_human":     crate::commands::size::fmt_bytes(est.sqlite_total)
    }))
}

fn inner_children(db_path: &DbPath, id: &str) -> Result<Value> {
    let conn = open_db(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT c.id, c.preferred_term, c.fsn \
         FROM concepts c JOIN concept_isa ci ON ci.child_id = c.id \
         WHERE ci.parent_id = ?1 ORDER BY c.preferred_term LIMIT 200",
    )?;
    let rows: Vec<Value> = stmt
        .query_map(params![id], |row| {
            Ok(json!({
                "id":             row.get::<_, String>(0)?,
                "preferred_term": row.get::<_, String>(1)?,
                "fsn":            row.get::<_, String>(2)?
            }))
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(json!({"id": id, "children": rows}))
}

async fn api_parents(State(state): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    match inner_parents(&state.db_path, &id) {
        Ok(v) => Json(v),
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}

fn inner_parents(db_path: &DbPath, id: &str) -> Result<Value> {
    let conn = open_db(db_path)?;
    let result = conn.query_row(
        "SELECT parents FROM concepts WHERE id = ?1",
        params![id],
        |row| row.get::<_, Option<String>>(0),
    );
    match result {
        Ok(Some(s)) => {
            let v: Value = serde_json::from_str(&s).unwrap_or(Value::Array(vec![]));
            Ok(json!({"id": id, "parents": v}))
        }
        _ => Ok(json!({"id": id, "parents": []})),
    }
}

async fn api_hierarchy(State(state): State<AppState>) -> Json<Value> {
    match inner_hierarchy(&state.db_path) {
        Ok(v) => Json(v),
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}

fn inner_hierarchy(db_path: &DbPath) -> Result<Value> {
    let conn = open_db(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT hierarchy, COUNT(*) FROM concepts \
         WHERE hierarchy IS NOT NULL AND hierarchy != '' \
         GROUP BY hierarchy \
         ORDER BY hierarchy",
    )?;
    let rows: Vec<Value> = stmt
        .query_map([], |row| {
            Ok(json!({
                "name": row.get::<_, String>(0)?,
                "count": row.get::<_, i64>(1)?
            }))
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(json!({"hierarchies": rows}))
}

async fn api_graph(State(state): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    match inner_graph(&state.db_path, &id) {
        Ok(v) => Json(v),
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}

fn inner_graph(db_path: &DbPath, id: &str) -> Result<Value> {
    let conn = open_db(db_path)?;

    // Focal concept
    let focal: Value = conn
        .query_row(
            "SELECT id, preferred_term FROM concepts WHERE id = ?1",
            params![id],
            |row| {
                Ok(json!({
                    "id":    row.get::<_, String>(0)?,
                    "label": row.get::<_, String>(1)?,
                    "type":  "focal"
                }))
            },
        )
        .map_err(|_| anyhow::anyhow!("concept {} not found", id))?;

    // Parents - read from JSON column, then look up preferred_term for each
    let parents_raw: Option<String> = conn
        .query_row(
            "SELECT parents FROM concepts WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .ok()
        .flatten();

    let parent_nodes: Vec<Value> = if let Some(s) = parents_raw {
        let v: Value = serde_json::from_str(&s).unwrap_or(Value::Array(vec![]));
        match v {
            Value::Array(arr) => arr
                .into_iter()
                .map(|p| {
                    let pid = p["id"].as_str().unwrap_or("").to_string();
                    let fallback = p["fsn"].as_str().unwrap_or(&pid).to_string();
                    let label = conn
                        .query_row(
                            "SELECT preferred_term FROM concepts WHERE id = ?1",
                            params![pid],
                            |row| row.get::<_, String>(0),
                        )
                        .unwrap_or(fallback);
                    json!({ "id": pid, "label": label, "type": "parent" })
                })
                .collect(),
            _ => vec![],
        }
    } else {
        vec![]
    };

    // Children via concept_isa join table
    let mut stmt = conn.prepare(
        "SELECT c.id, c.preferred_term \
         FROM concepts c \
         JOIN concept_isa ci ON ci.child_id = c.id \
         WHERE ci.parent_id = ?1 \
         ORDER BY c.preferred_term \
         LIMIT 50",
    )?;
    let child_nodes: Vec<Value> = stmt
        .query_map(params![id], |row| {
            Ok(json!({
                "id":    row.get::<_, String>(0)?,
                "label": row.get::<_, String>(1)?,
                "type":  "child"
            }))
        })?
        .filter_map(|r| r.ok())
        .collect();

    let parent_count = parent_nodes.len();
    let child_count = child_nodes.len();

    let mut nodes = vec![focal];
    let mut edges: Vec<Value> = vec![];

    for p in &parent_nodes {
        let pid = p["id"].as_str().unwrap_or("").to_string();
        edges.push(json!({ "source": pid, "target": id }));
        nodes.push(p.clone());
    }
    for ch in &child_nodes {
        let cid = ch["id"].as_str().unwrap_or("").to_string();
        edges.push(json!({ "source": id, "target": cid }));
        nodes.push(ch.clone());
    }

    Ok(json!({
        "focal_id":     id,
        "nodes":        nodes,
        "edges":        edges,
        "parent_count": parent_count,
        "child_count":  child_count
    }))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn sanitise_fts(q: &str) -> String {
    let trimmed = q.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.contains(" OR ")
        || trimmed.contains(" AND ")
        || trimmed.contains('*')
        || trimmed.contains('"')
    {
        return trimmed.to_string();
    }
    if trimmed.contains(' ') {
        format!("\"{}\"", trimmed)
    } else {
        format!("{}*", trimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{explorer::fixture, ndjson::RefsetMode};

    #[test]
    fn gui_concept_includes_owl_without_adding_stated_edges_to_the_graph() {
        let (_dir, db) = fixture(RefsetMode::All);
        let detail = inner_concept(&db, "22298006").unwrap();
        assert_eq!(detail["preferred_term"], "Myocardial infarction");
        assert_eq!(detail["descendants_count"], 0);
        assert_eq!(detail["owl"]["status"], "available");
        let axioms = detail["owl"]["axioms"].as_array().unwrap();
        assert_eq!(axioms.len(), 1);
        assert_eq!(axioms[0]["axiom"]["operator"], "SubClassOf");
        assert_eq!(detail["owl"]["terms"]["363698007"], "Finding site");
        assert_eq!(
            inner_graph(&db, "22298006").unwrap()["edges"],
            json!([{"source": "404684003", "target": "22298006"}])
        );
        let empty = inner_concept(&db, "73211009").unwrap();
        assert_eq!(
            empty["owl"],
            json!({"status": "available", "axioms": [], "terms": {}})
        );
        assert!(inner_concept(&db, "99999999").is_err());

        let writer = rusqlite::Connection::open(&db).unwrap();
        let raw = "Unknown(\n<term> \"&\")";
        writer
            .execute(
                "UPDATE owl_expression_members SET owl_expression = ?1",
                [raw],
            )
            .unwrap();
        let mixed = inner_concept(&db, "22298006").unwrap();
        let entry = &mixed["owl"]["axioms"][0];
        assert_eq!(entry["owl_expression"], raw);
        assert!(entry["parse_error"].is_string());
        assert!(entry.get("axiom").is_none());
        writer
            .execute("DROP TABLE owl_expression_members", [])
            .unwrap();
        let failed = inner_concept(&db, "22298006").unwrap();
        assert_eq!(failed["owl"], json!({"status": "read_error"}));
        assert_eq!(failed["parents"], detail["parents"]);

        let (_dir, db) = fixture(RefsetMode::Simple);
        let legacy = inner_concept(&db, "22298006").unwrap();
        assert_eq!(legacy["owl"], json!({"status": "unavailable"}));
        assert_eq!(legacy["attributes"], detail["attributes"]);
    }
}
