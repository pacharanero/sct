// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `sct size` - Estimate NDJSON and SQLite file sizes for a concept subtree.
//!
//! Acts as a data-planning tool ("how big will `sct filter` output be?"):
//!
//! - Counts all concepts in the subtree (using the TCT when available).
//! - Samples N rows and approximates each row's NDJSON byte length from its
//!   stored text columns, then averages, to estimate the export size. This is a
//!   deliberate lower bound: it excludes `refsets`, `relationships`, and
//!   `crossmaps` (which live in other tables), so a real `sct ndjson` line is
//!   somewhat larger.
//! - Uses SQLite's `PRAGMA page_size` and `PRAGMA page_count` to estimate the
//!   proportional SQLite database size.
//! - Optionally prints a `du`-style tree of descendant counts with `--tree`.
//!
//! Because the subtree count is unusably slow without a transitive closure
//! table (it falls back to a whole-hierarchy recursive CTE), `sct size` offers
//! to build one interactively when it is missing; `--build-tct` skips the
//! prompt for scripts and non-interactive shells.
//!
//! The core estimation logic is exposed as [`estimate_sizes`] so the GUI and TUI
//! can reuse it without duplicating code.

use anyhow::{Context, Result};
use clap::Parser;
use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use super::dispatch::DatabaseAccess;
use crate::humanize::{fmt_count, plural_count};
use crate::output::OutputFormat;

/// Default number of rows sampled to estimate the average NDJSON row size.
/// Shared by the CLI default and the TUI/GUI callers so all three agree.
pub(crate) const DEFAULT_SAMPLE: usize = 200;

// ─── Public shared types ──────────────────────────────────────────────────────

/// File-size estimates for a concept subtree.
///
/// Produced by [`estimate_sizes`] and consumed by the CLI, TUI, and GUI.
#[derive(Debug, Clone)]
pub struct SizeEstimate {
    /// Number of concepts in the subtree (including the root concept itself).
    pub subtree_count: u64,
    /// Total number of concepts in the database.
    pub total_count: u64,
    /// Average NDJSON row size in bytes (from sampling).
    pub avg_ndjson_bytes: u64,
    /// Estimated total NDJSON export size in bytes.
    pub ndjson_total: u64,
    /// Total SQLite database size in bytes (page_size × page_count).
    pub total_db_bytes: u64,
    /// Estimated proportional SQLite size for this subtree in bytes.
    pub sqlite_total: u64,
}

impl SizeEstimate {
    /// Percentage of the full database represented by this subtree.
    pub fn pct(&self) -> f64 {
        if self.total_count > 0 {
            self.subtree_count as f64 / self.total_count as f64 * 100.0
        } else {
            0.0
        }
    }
}

/// Compute [`SizeEstimate`] for the subtree rooted at `root_id`.
///
/// `sample` controls how many rows are randomly sampled to derive the average
/// NDJSON row byte length. A value of 50–200 gives a good balance between speed
/// and accuracy. Requires an open `Connection`; does **not** open its own.
pub fn estimate_sizes(conn: &Connection, root_id: &str, sample: usize) -> Result<SizeEstimate> {
    let _snapshot = crate::ecl::eval::ReadSnapshot::begin(conn)?;
    let has_tct = crate::ecl::eval::has_tct(conn)?;
    estimate_sizes_with_tct(conn, root_id, sample, has_tct)
}

fn estimate_sizes_with_tct(
    conn: &Connection,
    root_id: &str,
    sample: usize,
    has_tct: bool,
) -> Result<SizeEstimate> {
    let subtree_count = crate::commands::get_subtree_size_with_tct(conn, root_id, has_tct)?;
    let total_count: u64 = conn
        .query_row("SELECT COUNT(*) FROM concepts", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0) as u64;

    let avg_ndjson_bytes = sample_avg_row_bytes(conn, root_id, has_tct, sample)?;
    let ndjson_total = avg_ndjson_bytes * subtree_count;

    let page_size: u64 = conn
        .query_row("PRAGMA page_size", [], |r| r.get::<_, i64>(0))
        .unwrap_or(4096) as u64;
    let page_count: u64 = conn
        .query_row("PRAGMA page_count", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0) as u64;
    let total_db_bytes = page_size * page_count;
    let sqlite_total = if total_count > 0 {
        (total_db_bytes as f64 * subtree_count as f64 / total_count as f64) as u64
    } else {
        0
    };

    Ok(SizeEstimate {
        subtree_count,
        total_count,
        avg_ndjson_bytes,
        ndjson_total,
        total_db_bytes,
        sqlite_total,
    })
}

// ─── CLI ──────────────────────────────────────────────────────────────────────

#[derive(Parser, Debug)]
pub struct Args {
    /// Starting concept ID. Defaults to the SNOMED CT root (138875005), or the
    /// single active root detected in the database for filtered/subset databases.
    #[arg(long, short, value_name = "SCTID")]
    pub concept: Option<String>,

    /// Number of rows to sample when estimating average NDJSON row size.
    #[arg(long, short = 'n', default_value_t = DEFAULT_SAMPLE, value_name = "N")]
    pub sample: usize,

    /// Also print a `du`-style descendant count tree (text output only).
    #[arg(long, short = 't')]
    pub tree: bool,

    /// Maximum depth for the tree view. Only used with --tree.
    #[arg(long, short = 'd', default_value_t = 2, value_name = "N")]
    pub depth: usize,

    /// Output format. `--tree` is honoured for `text` only.
    #[arg(long, short = 'f', value_enum, default_value_t = OutputFormat::Text)]
    pub format: OutputFormat,

    /// Build or repair a transitive closure table (TCT) without asking, if it is
    /// not usable. Equivalent to answering "yes" to the interactive prompt; use
    /// this in scripts or non-interactive shells where no prompt can be shown.
    #[arg(long)]
    pub build_tct: bool,

    /// SQLite database produced by `sct sqlite`. See `docs/path-resolution.md`
    /// for the discovery order when this flag is omitted.
    #[arg(long, value_parser = crate::paths::tilde_pathbuf)]
    pub db: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    dispatch(args).run()
}

#[doc(hidden)]
pub fn dispatch(args: Args) -> super::dispatch::Invocation {
    // Text mode can offer a build. Check the actual terminals at the prompt.
    let access = if args.build_tct {
        DatabaseAccess::Write
    } else if args.format.is_structured() {
        DatabaseAccess::ReadOnly
    } else {
        DatabaseAccess::PromptToWrite
    };
    access.bind(args, move |args| run_size(args, access))
}

fn run_size(args: Args, access: DatabaseAccess) -> Result<()> {
    let db_path = crate::paths::resolve_db(args.db.as_deref())?.path;
    let mut conn = crate::commands::open_db_readonly(&db_path, None)?;

    let has_tct = crate::ecl::eval::has_tct(&conn)?;

    let start_concept = resolve_root(&conn, args.concept)?;

    let (preferred_term, _active): (String, i32) = conn
        .query_row(
            "SELECT preferred_term, active FROM concepts WHERE id = ?1",
            rusqlite::params![start_concept],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .with_context(|| format!("concept {} not found in database", start_concept))?;

    // Without a TCT the estimate below falls back to a whole-hierarchy recursive
    // CTE, which is punishingly slow rooted at (or near) the SNOMED CT root.
    // Offer to build the TCT first - once, interactively - so the command is
    // actually usable. Machine output (`--format json`/`yaml`) never prompts.
    if !has_tct && maybe_build_tct(&db_path, &conn, access)? {
        drop(conn);
        conn = crate::commands::open_db_readonly(&db_path, None)?;
    }

    let _snapshot = crate::ecl::eval::ReadSnapshot::begin(&conn)?;
    let has_tct = crate::ecl::eval::has_tct(&conn)?;
    if !has_tct {
        crate::ecl::warn_tct_fallback("the subtree-size estimate");
    }

    let est = estimate_sizes_with_tct(&conn, &start_concept, args.sample, has_tct)?;

    // Structured output (`--format json`/`yaml`): emit the estimate and stop.
    // `--tree` is a text-only visualisation, so it is not rendered here.
    if args.format.is_structured() {
        let value = json!({
            "id": start_concept,
            "preferred_term": preferred_term,
            "has_tct": has_tct,
            "subtree_count": est.subtree_count,
            "total_count": est.total_count,
            "pct": est.pct(),
            "avg_ndjson_bytes": est.avg_ndjson_bytes,
            "ndjson_total_bytes": est.ndjson_total,
            "ndjson_human": fmt_bytes(est.ndjson_total),
            "total_db_bytes": est.total_db_bytes,
            "sqlite_total_bytes": est.sqlite_total,
            "sqlite_human": fmt_bytes(est.sqlite_total),
        });
        if let Some(s) = args.format.render(&value)? {
            println!("{s}");
        }
        return Ok(());
    }

    // --- Output ---
    println!();
    println!("Subtree: {} ({})", preferred_term, start_concept);
    println!(
        "Concepts: {}  ({:.1}% of {} total in database)",
        fmt_count(est.subtree_count),
        est.pct(),
        fmt_count(est.total_count)
    );
    println!();
    println!("{:<18} {:<16} Method", "Format", "Estimated size");
    println!("{}", "─".repeat(72));
    println!(
        "{:<18} {:<16} sampled avg {} B/row × {}",
        "NDJSON",
        fmt_bytes(est.ndjson_total),
        fmt_count(est.avg_ndjson_bytes),
        plural_count(est.subtree_count, "row")
    );
    println!(
        "{:<18} {:<16} proportional to full DB ({}) by concept count",
        "SQLite DB",
        fmt_bytes(est.sqlite_total),
        fmt_bytes(est.total_db_bytes)
    );
    println!();

    // --- Optional descendant count tree ---
    if args.tree {
        println!("Descendant Count Tree");
        println!("=====================");
        let context = TreeContext {
            conn: &conn,
            tct: has_tct,
            max_depth: args.depth,
        };
        print_tree(&context, &start_concept, &preferred_term, 0, "", true)?;
        println!();
    }

    Ok(())
}

// ─── Private helpers ──────────────────────────────────────────────────────────

/// Resolve the starting concept: use the user's value, fall back to `138875005`,
/// then fall back to any active concept with no parents (for filtered databases).
fn resolve_root(conn: &Connection, concept: Option<String>) -> Result<String> {
    if let Some(id) = concept {
        return Ok(id);
    }
    let root_exists: bool = conn
        .query_row("SELECT 1 FROM concepts WHERE id = '138875005'", [], |_| {
            Ok(true)
        })
        .unwrap_or(false);
    if root_exists {
        return Ok("138875005".to_string());
    }
    let detected: Option<String> = conn
        .query_row(
            "SELECT id FROM concepts WHERE active = 1 AND (parents = '[]' OR parents IS NULL) LIMIT 1",
            [],
            |row| row.get(0),
        )
        .ok();
    Ok(detected.unwrap_or_else(|| "138875005".to_string()))
}

/// Sample up to `limit` concepts from the subtree, approximate each row's NDJSON
/// byte length from its stored text columns, and return the average. This is a
/// lower bound: it omits `refsets` / `relationships` / `crossmaps` (separate
/// tables), so a real `sct ndjson` line is somewhat larger.
fn sample_avg_row_bytes(
    conn: &Connection,
    root_id: &str,
    has_tct: bool,
    limit: usize,
) -> Result<u64> {
    // `root_id` is user-controlled (`--concept`, and the GUI's `/api/size/:id`
    // path), so it is bound as a parameter, never interpolated. `?1` is reused
    // for both references in the TCT branch.
    let sql = if has_tct {
        "SELECT id, fsn, preferred_term, synonyms, hierarchy, hierarchy_path,
                parents, children_count, attributes, active, module, effective_time,
                ctv3_codes, read2_codes
         FROM concepts
         WHERE id IN (
             SELECT descendant_id FROM concept_ancestors WHERE ancestor_id = ?1
             UNION SELECT ?1
         )
         ORDER BY RANDOM()
         LIMIT ?2"
    } else {
        "WITH RECURSIVE descendants(id) AS (
             SELECT ?1
             UNION
             SELECT child_id FROM concept_isa JOIN descendants ON parent_id = id
         )
         SELECT c.id, c.fsn, c.preferred_term, c.synonyms, c.hierarchy, c.hierarchy_path,
                c.parents, c.children_count, c.attributes, c.active, c.module, c.effective_time,
                c.ctv3_codes, c.read2_codes
         FROM concepts c
         JOIN descendants d ON c.id = d.id
         ORDER BY RANDOM()
         LIMIT ?2"
    };

    let mut stmt = conn.prepare(sql)?;

    let col_names = [
        "id",
        "fsn",
        "preferred_term",
        "synonyms",
        "hierarchy",
        "hierarchy_path",
        "parents",
        "children_count",
        "attributes",
        "active",
        "module",
        "effective_time",
        "ctv3_codes",
        "read2_codes",
    ];

    let mut total_bytes: u64 = 0;
    let mut sampled: u64 = 0;

    stmt.query_map(rusqlite::params![root_id, limit as i64], |row| {
        let mut row_bytes: usize = 2; // outer braces {}
        for (i, name) in col_names.iter().enumerate() {
            row_bytes += name.len() + 4; // "key":  (quotes + colon + space)
            if let Ok(Some(val)) = row.get_ref(i).map(|v| v.as_str().ok()) {
                row_bytes += val.len() + 2; // value + surrounding quotes
            } else {
                row_bytes += 4; // null
            }
            if i + 1 < col_names.len() {
                row_bytes += 1; // comma
            }
        }
        row_bytes += 1; // newline at end of NDJSON line
        Ok(row_bytes as u64)
    })?
    .filter_map(|r| r.ok())
    .for_each(|bytes| {
        total_bytes += bytes;
        sampled += 1;
    });

    if sampled == 0 {
        return Ok(0);
    }
    Ok(total_bytes / sampled)
}

/// Offer to build or repair a transitive closure table when none is usable.
///
/// Returns `Ok(true)` if a TCT was made usable, so the caller should reopen the
/// database and re-run the estimate against it. This writes to the
/// database only with `--build-tct` or consent at an interactive prompt.
/// Otherwise the caller uses the recursive CTE.
fn maybe_build_tct(db_path: &Path, conn: &Connection, access: DatabaseAccess) -> Result<bool> {
    use std::io::{IsTerminal, Write};

    if access == DatabaseAccess::PromptToWrite {
        if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
            return Ok(false);
        }
        eprintln!(
            "`sct size` needs a usable transitive closure table (TCT) to perform adequately."
        );
        if tct_has_rows(conn)? {
            eprint!("Rebuild or repair the existing TCT now? [Y/n] ");
        } else {
            let est = estimate_tct_bytes(conn).unwrap_or(0);
            eprint!(
                "Build a TCT now (increases the database on disk by approx. {})? [Y/n] ",
                fmt_bytes(est)
            );
        }
        std::io::stderr().flush().ok();

        let mut answer = String::new();
        let bytes = std::io::stdin()
            .read_line(&mut answer)
            .context("reading confirmation from stdin")?;
        let answer = answer.trim().to_ascii_lowercase();
        // Enter accepts the displayed default; EOF (Ctrl-D) gives no consent.
        if bytes == 0 || !matches!(answer.as_str(), "" | "y" | "yes") {
            eprintln!("Continuing without a usable TCT - this may be slow.");
            return Ok(false);
        }
    } else if access != DatabaseAccess::Write {
        return Ok(false);
    }

    // A TCT is a write; the read-only connection can't build it. Open a
    // dedicated writable handle with the same build-time pragmas `sct tct` uses.
    eprintln!("Building or repairing transitive closure table...");
    let mut wconn = Connection::open_with_flags(
        super::output_path::writable_database(db_path)?,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .with_context(|| format!("opening {} for writing", db_path.display()))?;
    wconn
        .execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = -65536;
             PRAGMA temp_store = MEMORY;",
        )
        .context("setting TCT build pragmas")?;
    crate::commands::tct::build(&mut wconn, false)?;
    Ok(true)
}

fn tct_has_rows(conn: &Connection) -> Result<bool> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(
             SELECT 1 FROM sqlite_master
             WHERE type = 'table' AND name = 'concept_ancestors'
         )",
        [],
        |row| row.get(0),
    )?;
    if !exists {
        return Ok(false);
    }
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM concept_ancestors)",
        [],
        |row| row.get(0),
    )
    .map_err(Into::into)
}

/// Rough estimate of how many bytes a transitive closure table would add, used
/// only to size the "build a TCT?" prompt. Loads the IS-A edges once and samples
/// concepts, doing an in-memory upward BFS to approximate the average ancestor
/// count per concept, then scales by the concept count and an empirical
/// bytes-per-row figure. Deliberately approximate.
fn estimate_tct_bytes(conn: &Connection) -> Result<u64> {
    // Average on-disk cost of one (ancestor, descendant, depth) row across the
    // table b-tree plus the three indexes `concept_ancestors` carries. Empirical.
    const BYTES_PER_ROW: u64 = 64;
    const SAMPLE: usize = 500;

    let total_concepts: u64 = conn
        .query_row("SELECT COUNT(*) FROM concepts", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0) as u64;
    if total_concepts == 0 {
        return Ok(0);
    }

    // child -> parents, held as integers (SCTIDs are numeric) for cheap hashing.
    let mut parents_of: HashMap<u64, Vec<u64>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT CAST(child_id AS INTEGER), CAST(parent_id AS INTEGER) FROM concept_isa",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64))
        })?;
        for row in rows {
            let (child, parent) = row?;
            parents_of.entry(child).or_default().push(parent);
        }
    }

    // SAMPLE is a compile-time constant, so interpolating it is injection-safe.
    let sample_ids: Vec<u64> = conn
        .prepare(&format!(
            "SELECT CAST(id AS INTEGER) FROM concepts ORDER BY RANDOM() LIMIT {SAMPLE}"
        ))?
        .query_map([], |r| r.get::<_, i64>(0).map(|v| v as u64))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if sample_ids.is_empty() {
        return Ok(0);
    }

    let mut total_ancestors: u64 = 0;
    for &start in &sample_ids {
        let mut visited: HashSet<u64> = HashSet::new();
        visited.insert(start);
        let mut queue: VecDeque<u64> = VecDeque::new();
        queue.push_back(start);
        while let Some(node) = queue.pop_front() {
            if let Some(parents) = parents_of.get(&node) {
                for &parent in parents {
                    if visited.insert(parent) {
                        queue.push_back(parent);
                    }
                }
            }
        }
        total_ancestors += visited.len() as u64 - 1; // exclude self
    }

    let avg_ancestors = total_ancestors as f64 / sample_ids.len() as f64;
    let est_rows = (avg_ancestors * total_concepts as f64) as u64;
    Ok(est_rows * BYTES_PER_ROW)
}

pub(crate) fn fmt_bytes(n: u64) -> String {
    const KB: u64 = 1_024;
    const MB: u64 = 1_024 * KB;
    const GB: u64 = 1_024 * MB;
    if n >= GB {
        format!("~{:.2} GB", n as f64 / GB as f64)
    } else if n >= MB {
        format!("~{:.1} MB", n as f64 / MB as f64)
    } else if n >= KB {
        format!("~{:.1} KB", n as f64 / KB as f64)
    } else {
        format!("~{} B", n)
    }
}

struct TreeContext<'a> {
    conn: &'a Connection,
    tct: bool,
    max_depth: usize,
}

fn print_tree(
    context: &TreeContext<'_>,
    concept_id: &str,
    preferred_term: &str,
    depth: usize,
    prefix: &str,
    is_last: bool,
) -> Result<()> {
    let size = crate::commands::get_subtree_size_with_tct(context.conn, concept_id, context.tct)?;
    let node_str = format!(
        "{} [{}] ({})",
        preferred_term,
        concept_id,
        plural_count(size.saturating_sub(1), "descendant")
    );
    if depth == 0 {
        println!("{node_str}");
    } else {
        let connector = if is_last { "└── " } else { "├── " };
        println!("{prefix}{connector}{node_str}");
    }

    if depth >= context.max_depth {
        return Ok(());
    }

    let mut stmt = context.conn.prepare(
        "SELECT c.id, c.preferred_term
         FROM concept_isa i
         JOIN concepts c ON c.id = i.child_id
         WHERE i.parent_id = ?1 AND c.active = 1",
    )?;
    let children = stmt
        .query_map(rusqlite::params![concept_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut children_sizes: Vec<(String, String, u64)> = Vec::new();
    for (cid, term) in children {
        let sz = crate::commands::get_subtree_size_with_tct(context.conn, &cid, context.tct)?;
        children_sizes.push((cid, term, sz));
    }
    children_sizes.sort_by_key(|b| std::cmp::Reverse(b.2));

    let len = children_sizes.len();
    for (i, (cid, term, _)) in children_sizes.into_iter().enumerate() {
        let child_is_last = i == len - 1;
        let next_prefix = if depth == 0 {
            String::new()
        } else if is_last {
            format!("{prefix}    ")
        } else {
            format!("{prefix}│   ")
        };
        print_tree(context, &cid, &term, depth + 1, &next_prefix, child_is_last)?;
    }
    Ok(())
}
