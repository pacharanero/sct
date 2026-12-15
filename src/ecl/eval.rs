// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Evaluate an ECL [`Expr`] against a SNOMED CT SQLite database, returning the
//! set of matching concept SCTIDs. See `spec/ecl.md` §6.
//!
//! Set algebra runs in Rust over `BTreeSet<u64>`; hierarchy and refset
//! membership are pulled from SQLite, using indexed transitive closure where
//! available and recursive CTEs otherwise. Whole-AST SQL compilation for very
//! large result sets is a documented future optimisation.

use anyhow::{Context, Result};
use rusqlite::Connection;
use std::collections::{BTreeSet, HashSet};
use std::time::Instant;

use crate::ecl::ast::{BoolOp, Expr, History, Op, Refinement, ASSOC_HISTORICAL_ROOT};
#[cfg(feature = "serve")]
pub(crate) mod expression;
mod relationships;

/// A set of concept SCTIDs.
///
/// SCTIDs are 6-18 digit numbers, so the whole valid range fits in `u64` with
/// an order of magnitude to spare. Keeping the set algebra over integers
/// instead of `String`s roughly halves large-expansion cost (profiled on a
/// 136k-concept `<<404684003`: ~46% of instructions were the numeric-aware
/// string sort, ~11% string `BTreeSet` inserts) and makes the natural
/// iteration order *numeric*, so results need no post-sort. IDs are parsed
/// once at the SQL/AST boundary and formatted once at the output boundary.
pub type IdSet = BTreeSet<u64>;

/// Hold a stable SQLite read snapshot across a capability probe and the query
/// selected from it. Nested callers reuse an existing transaction.
pub(crate) struct ReadSnapshot<'a> {
    conn: &'a Connection,
    started: bool,
}

impl<'a> ReadSnapshot<'a> {
    pub(crate) fn begin(conn: &'a Connection) -> Result<Self> {
        let started = conn.is_autocommit();
        if started {
            conn.execute_batch("BEGIN DEFERRED TRANSACTION")
                .context("starting a stable database read snapshot")?;
        }
        Ok(Self { conn, started })
    }
}

impl Drop for ReadSnapshot<'_> {
    fn drop(&mut self) {
        if self.started {
            let _ = self.conn.execute_batch("ROLLBACK");
        }
    }
}

/// Parse a concept literal into an SCTID. SCTIDs are 6-18 digit numbers;
/// anything unparseable as `u64` cannot be a valid SCTID.
pub(crate) fn parse_sctid(id: &str) -> Result<u64> {
    id.parse::<u64>()
        .with_context(|| format!("invalid SCTID {id:?} (SCTIDs are 6-18 digit numbers)"))
}

/// Bounds on a single ECL evaluation, checked cooperatively at each AST node
/// boundary (see [`eval_expr`]) and inside the row-streaming loops that pull
/// results from SQLite:
///
/// - `max_results` caps how many ids any one AST node's result (and
///   therefore every intermediate and the final result) may hold, aborting
///   with [`EclBoundError::TooManyResults`] - the "cap ... compound ECL"
///   half of roadmap `R53`.
/// - `deadline` aborts evaluation once wall-clock time runs out, with
///   [`EclBoundError::DeadlineExceeded`]. This is a *cooperative*,
///   Rust-level check (independent of the `sqlite3_progress_handler` a
///   caller may additionally install around the connection - see
///   `commands::serve::ops::DeadlineGuard`): a single SQL statement's
///   instruction count can stay well under the progress handler's interval
///   while a compound expression that issues *many* small statements (one
///   per id in a wide `base` set, one per attribute-refinement probe) still
///   overruns the wall clock in aggregate. Checking `Instant::now()` here
///   catches that case too.
///
/// `None` in either field means unbounded - the default used by
/// [`evaluate`] and [`evaluate_with_tct`], so every CLI/SDK/MCP caller is
/// unaffected: there is no request deadline to protect there, and
/// codelist-sized expressions are the norm. Only `sct serve` constructs a
/// bounded `EvalLimits`, via [`evaluate_bounded`], because it is the only
/// caller exposed to an untrusted remote client that could otherwise force a
/// compound expression to run indefinitely or materialise an unbounded
/// result set in memory.
#[derive(Clone, Copy, Default)]
pub(crate) struct EvalLimits {
    pub(crate) max_results: Option<usize>,
    pub(crate) deadline: Option<Instant>,
    /// Use the SNOMED hierarchy substrate for FHIR ECL wildcards. When
    /// false, preserve the local SDK's all-active-records convention.
    pub(crate) rooted_wildcard: bool,
}

impl EvalLimits {
    fn check(&self, len: usize) -> Result<()> {
        if let Some(deadline) = self.deadline {
            if Instant::now() >= deadline {
                return Err(EclBoundError::DeadlineExceeded.into());
            }
        }
        if let Some(max) = self.max_results {
            if len > max {
                return Err(EclBoundError::TooManyResults(max).into());
            }
        }
        Ok(())
    }
}

/// A cooperative evaluation-bound violation, distinguished from an ordinary
/// evaluation error so a caller like the FHIR server can report a specific,
/// actionable status (`403 too-costly` or `408 timeout`) instead of a
/// generic `500`.
#[derive(Debug)]
pub(crate) enum EclBoundError {
    /// The expression (or a subexpression of it) matched more concepts than
    /// the caller's `max_results` bound allows.
    TooManyResults(usize),
    /// Evaluation was still running when the caller's `deadline` passed.
    DeadlineExceeded,
}

impl std::fmt::Display for EclBoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyResults(max) => write!(
                f,
                "expression matches more than {max} concepts in a single compound sub-expression; \
                 narrow the ECL (a bare hierarchy or refset query, e.g. `<<73211009`, has no such limit)"
            ),
            Self::DeadlineExceeded => {
                write!(f, "ECL evaluation exceeded the request time budget")
            }
        }
    }
}

impl std::error::Error for EclBoundError {}

/// A group may contain attributes but not a nested group.
pub const UNSUPPORTED_GROUP_REFINEMENT: &str = "unsupported ECL construct: nested attribute groups";

/// A refused-but-well-formed ECL construct, distinguished from a generic
/// evaluation error so a caller like `sct serve` can report a client-facing
/// 4xx `OperationOutcome` naming the construct instead of a generic 500.
#[derive(Debug)]
pub struct UnsupportedConstructError(&'static str);

impl std::fmt::Display for UnsupportedConstructError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for UnsupportedConstructError {}

/// Evaluate an ECL expression against `conn`.
pub fn evaluate(conn: &Connection, expr: &Expr) -> Result<IdSet> {
    let _snapshot = ReadSnapshot::begin(conn)?;
    let mut tct = None;
    eval_expr(conn, expr, &mut tct, &EvalLimits::default())
}

/// Evaluate an ECL expression against `conn` with explicit [`EvalLimits`].
/// See [`EvalLimits`] for why only `sct serve` uses this instead of
/// [`evaluate`]. `serve`-only: it has no caller without that feature, so it
/// is gated the same way `evaluate_with_tct` is gated on `cli` just below.
#[cfg(feature = "serve")]
pub(crate) fn evaluate_bounded(
    conn: &Connection,
    expr: &Expr,
    limits: EvalLimits,
) -> Result<IdSet> {
    let _snapshot = ReadSnapshot::begin(conn)?;
    let mut tct = None;
    eval_expr(conn, expr, &mut tct, &limits)
}

#[cfg(feature = "cli")]
pub(crate) fn evaluate_with_tct(conn: &Connection, expr: &Expr, tct: bool) -> Result<IdSet> {
    let mut status = Some(tct);
    eval_expr(conn, expr, &mut status, &EvalLimits::default())
}

#[cfg(feature = "cli")]
pub(crate) fn uses_transitive_hierarchy(expr: &Expr) -> bool {
    match expr {
        Expr::Wildcard | Expr::Concept(_, _) => false,
        Expr::Dotted(inner, path) => {
            uses_transitive_hierarchy(inner) || path.iter().any(uses_transitive_hierarchy)
        }
        Expr::Op(op, inner) => {
            matches!(
                op,
                Op::DescendantOf | Op::DescendantOrSelfOf | Op::AncestorOf | Op::AncestorOrSelfOf
            ) || uses_transitive_hierarchy(inner)
        }
        Expr::Bool(_, left, right) => {
            uses_transitive_hierarchy(left) || uses_transitive_hierarchy(right)
        }
        Expr::Refined(focus, refinement) => {
            uses_transitive_hierarchy(focus) || refinement_uses_transitive_hierarchy(refinement)
        }
        // A `HISTORY-MAX` supplement reads the historical-association
        // hierarchy to pick up reference sets newer than the built-in list.
        Expr::History(inner, supplement) => {
            uses_transitive_hierarchy(inner)
                || matches!(supplement, History::Max)
                || matches!(supplement, History::Refsets(refsets) if uses_transitive_hierarchy(refsets))
        }
    }
}

#[cfg(feature = "cli")]
fn refinement_uses_transitive_hierarchy(refinement: &Refinement) -> bool {
    match refinement {
        Refinement::And(left, right) | Refinement::Or(left, right) => {
            refinement_uses_transitive_hierarchy(left)
                || refinement_uses_transitive_hierarchy(right)
        }
        Refinement::Group(inner) | Refinement::Cardinality { inner, .. } => {
            refinement_uses_transitive_hierarchy(inner)
        }
        Refinement::Attr { attr, value, .. } => {
            uses_transitive_hierarchy(attr) || uses_transitive_hierarchy(value)
        }
    }
}

fn eval_expr(
    conn: &Connection,
    expr: &Expr,
    tct: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<IdSet> {
    let result = match expr {
        Expr::Wildcard => all_concepts(conn, tct, limits),
        Expr::Dotted(source, path) => relationships::project(conn, source, path, tct, limits),
        Expr::Concept(id, term) => {
            let sctid = parse_sctid(id)?;
            if let Some(term) = term {
                crate::ecl::terms::check_term_annotation(conn, id, term);
            }
            Ok(retain_known(conn, std::iter::once(sctid))?
                .into_iter()
                .collect())
        }
        Expr::Op(op, inner) => {
            let base = if *op == Op::MemberOf {
                eval_refset_expr(conn, inner, tct, limits, true)?
            } else {
                eval_expr(conn, inner, tct, limits)?
            };
            eval_op(conn, *op, &base, tct, limits)
        }
        Expr::Bool(op, a, b) => {
            let sa = eval_expr(conn, a, tct, limits)?;
            let sb = eval_expr(conn, b, tct, limits)?;
            Ok(match op {
                BoolOp::And => sa.intersection(&sb).copied().collect(),
                BoolOp::Or => sa.union(&sb).copied().collect(),
                BoolOp::Minus => sa.difference(&sb).copied().collect(),
            })
        }
        Expr::Refined(focus, refinement) => {
            let f = eval_expr(conn, focus, tct, limits)?;
            if relationships::needs_counts(refinement) {
                relationships::filter(conn, &f, refinement, tct, limits)
            } else {
                eval_refinement(conn, &f, refinement, tct, limits)
            }
        }
        Expr::History(inner, supplement) => {
            let base = eval_expr(conn, inner, tct, limits)?;
            eval_history(conn, base, supplement, tct, limits)
        }
    }?;
    // Checked on the way back up so every AST node's contribution - not just
    // the final result - is bounded; a node that already overflows aborts
    // before its parent gets a chance to combine it into something bigger.
    limits.check(result.len())?;
    Ok(result)
}

/// Build an [`IdSet`] from an unordered, possibly-duplicated collection of
/// ids. Sorting + deduplicating first lets `BTreeSet::from_iter` take its
/// bulk-build path (one pass over sorted input) instead of a b-tree descent
/// per element - measurably cheaper for the 100k+ row collections the
/// collectors below produce.
fn set_from(mut v: Vec<u64>) -> IdSet {
    v.sort_unstable();
    v.dedup();
    v.into_iter().collect()
}

fn all_concepts(conn: &Connection, tct: &mut Option<bool>, limits: &EvalLimits) -> Result<IdSet> {
    // The id column is TEXT; CAST lets SQLite hand back an integer directly,
    // so no per-row String crosses the FFI boundary.
    // The whole-system expansion counts loaded records. A wildcard ECL
    // focus ranges over the active root and its reachable descendants.
    // Standalone partial databases may not have the SNOMED root at all.
    let rooted = limits.rooted_wildcard
        && conn
            .prepare_cached("SELECT 1 FROM concepts WHERE id='138875005'")?
            .exists([])?;
    let sql = if !rooted {
        "SELECT CAST(id AS INTEGER) FROM concepts WHERE active = 1"
    } else if tct_status_or_probe(conn, tct)? {
        "SELECT CAST(id AS INTEGER) FROM concepts WHERE active=1 AND (id='138875005' OR id IN (SELECT descendant_id FROM concept_ancestors WHERE ancestor_id='138875005'))"
    } else {
        "WITH RECURSIVE tree(id) AS (SELECT '138875005' UNION SELECT child_id FROM concept_isa JOIN tree ON parent_id=tree.id)
         SELECT CAST(c.id AS INTEGER) FROM concepts c JOIN tree ON tree.id=c.id WHERE c.active=1"
    };
    let mut stmt = conn
        .prepare_cached(sql)
        .context("preparing wildcard query")?;
    let rows = stmt.query_map([], |r| r.get::<_, i64>(0))?;
    let mut out = Vec::new();
    for (i, r) in rows.enumerate() {
        out.push(r? as u64);
        if i.is_multiple_of(ROW_CHECK_STRIDE) {
            limits.check(out.len())?;
        }
    }
    Ok(set_from(out))
}

/// How often (in rows streamed from SQLite) a bound-checking loop re-checks
/// [`EvalLimits`], so an in-progress scan aborts promptly once it overflows
/// rather than only once the whole result is built.
const ROW_CHECK_STRIDE: usize = 50_000;

fn eval_op(
    conn: &Connection,
    op: Op,
    base: &IdSet,
    tct_status: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<IdSet> {
    let mut out = Vec::new();
    match op {
        Op::DescendantOf | Op::DescendantOrSelfOf => {
            let tct = tct_status_or_probe(conn, tct_status)?;
            // Per-id check (not just once at the end): `base` can itself be
            // large, and each id's subtree is pulled by one SQL query, so a
            // wide `base` combined with wide subtrees is exactly the
            // combinatorial blow-up this bound exists to catch early.
            for &id in base {
                collect_transitive(conn, id, true, tct, &mut out)?;
                limits.check(out.len())?;
            }
            if op == Op::DescendantOrSelfOf {
                out.extend(retain_known(conn, base.iter().copied())?);
            }
        }
        Op::AncestorOf | Op::AncestorOrSelfOf => {
            let tct = tct_status_or_probe(conn, tct_status)?;
            for &id in base {
                collect_transitive(conn, id, false, tct, &mut out)?;
                limits.check(out.len())?;
            }
            if op == Op::AncestorOrSelfOf {
                out.extend(retain_known(conn, base.iter().copied())?);
            }
        }
        // Checked per id, like the transitive cases above: `base` is only
        // bounded by `max_results`, so a wide base issuing one small query per
        // id can both overshoot the cap and overrun the deadline in aggregate
        // long before the loop ends - and each individual statement is far too
        // cheap for a SQLite progress handler to catch.
        Op::ChildOf | Op::ParentOf | Op::ChildOrSelfOf | Op::ParentOrSelfOf => {
            let children = matches!(op, Op::ChildOf | Op::ChildOrSelfOf);
            for &id in base {
                collect_one_hop(conn, id, children, &mut out)?;
                limits.check(out.len())?;
            }
            if matches!(op, Op::ChildOrSelfOf | Op::ParentOrSelfOf) {
                out.extend(retain_known(conn, base.iter().copied())?);
            }
        }
        Op::MemberOf => {
            for &id in base {
                collect_members(conn, id, &mut out)?;
                limits.check(out.len())?;
            }
        }
    }
    Ok(set_from(out))
}

/// Structural evidence for one pooled connection. SQLite changes the schema
/// cookie on DDL, but ordinary writes can invalidate the closure without
/// touching the schema. Always read its completion marker in the same
/// snapshot as the hierarchy query, even on a cache hit.
#[cfg(feature = "serve")]
#[derive(Default)]
pub(crate) struct TctSchema {
    verified_version: Option<i64>,
}

#[cfg(feature = "serve")]
impl TctSchema {
    pub(crate) fn usable(&mut self, snapshot: &ReadSnapshot<'_>) -> Result<bool> {
        let conn = snapshot.conn;
        let version = conn
            .prepare_cached("PRAGMA main.schema_version")?
            .query_row([], |row| row.get::<_, i64>(0))?;
        if self.verified_version == Some(version) {
            return tct_marker_complete(conn);
        }
        self.verified_version = None;
        let usable = has_tct(conn)?;
        if usable {
            self.verified_version = Some(version);
        }
        Ok(usable)
    }
}

/// Point membership for a single focus. Caller holds a ReadSnapshot. Return
/// None when the bounded evaluator should handle the expression instead.
#[cfg(feature = "serve")]
pub(crate) fn indexed_membership(
    snapshot: &ReadSnapshot<'_>,
    schema: &mut TctSchema,
    expr: &Expr,
    code: &str,
) -> Result<Option<bool>> {
    let conn = snapshot.conn;
    let (op, inner) = match expr {
        Expr::Op(op, inner) => (Some(*op), inner.as_ref()),
        _ => (None, expr),
    };
    let Expr::Concept(id, term) = inner else {
        return Ok(None);
    };
    let focus = parse_sctid(id)?;
    let transitive = matches!(
        op,
        Some(Op::DescendantOf | Op::DescendantOrSelfOf | Op::AncestorOf | Op::AncestorOrSelfOf)
    );
    if transitive && !schema.usable(snapshot)? {
        return Ok(None);
    }
    if let Some(term) = term {
        crate::ecl::terms::check_term_annotation(conn, id, term);
    }
    // The evaluator emits canonical decimal strings. SQLite INTEGER affinity
    // would otherwise accept aliases such as 046635009 or 46635009.0.
    if !code.parse::<u64>().is_ok_and(|n| n.to_string() == code) {
        return Ok(Some(false));
    }
    if op != Some(Op::MemberOf) && retain_known(conn, [focus])?.is_empty() {
        return Ok(Some(false));
    }
    let focus = focus.to_string();
    if op.is_none() || (op != Some(Op::MemberOf) && focus == code) {
        return Ok(Some(
            focus == code
                && matches!(
                    op,
                    None | Some(
                        Op::DescendantOrSelfOf
                            | Op::AncestorOrSelfOf
                            | Op::ChildOrSelfOf
                            | Op::ParentOrSelfOf
                    )
                ),
        ));
    }
    let sql = match op {
        Some(Op::DescendantOf | Op::DescendantOrSelfOf) => "SELECT EXISTS(SELECT 1 FROM concept_ancestors WHERE ancestor_id=?1 AND descendant_id=?2)",
        Some(Op::AncestorOf | Op::AncestorOrSelfOf) => "SELECT EXISTS(SELECT 1 FROM concept_ancestors WHERE descendant_id=?1 AND ancestor_id=?2)",
        Some(Op::ChildOf|Op::ChildOrSelfOf) => "SELECT EXISTS(SELECT 1 FROM concept_isa WHERE parent_id=?1 AND child_id=?2)",
        Some(Op::ParentOf|Op::ParentOrSelfOf) => "SELECT EXISTS(SELECT 1 FROM concept_isa WHERE child_id=?1 AND parent_id=?2)",
        Some(Op::MemberOf) => "SELECT EXISTS(SELECT 1 FROM refset_members WHERE refset_id=?1 AND referenced_component_id=?2)",
        None => unreachable!(),
    };
    Ok(Some(
        conn.prepare_cached(sql)?
            .query_row([focus.as_str(), code], |r| r.get(0))?,
    ))
}

/// Keep only the ids present in the loaded `concepts` table, so that a
/// self-inclusive result never names a concept absent from the database
/// (unknown, or excluded by an active-only build).
fn retain_known(conn: &Connection, ids: impl IntoIterator<Item = u64>) -> Result<Vec<u64>> {
    let mut stmt = conn.prepare_cached("SELECT 1 FROM concepts WHERE id = ?1")?;
    let mut known = Vec::new();
    for id in ids {
        if stmt.exists([id.to_string()])? {
            known.push(id);
        }
    }
    Ok(known)
}

fn tct_status_or_probe(conn: &Connection, status: &mut Option<bool>) -> Result<bool> {
    if let Some(usable) = *status {
        return Ok(usable);
    }
    let usable = has_tct(conn)?;
    *status = Some(usable);
    Ok(usable)
}

pub(crate) const TCT_SCHEMA_VERSION: i64 = 1;
#[cfg(any(feature = "cli", test))]
pub(crate) const TCT_INVALIDATION_TRIGGERS_SQL: &str = "CREATE TRIGGER tct_invalidate_isa_insert
         AFTER INSERT ON concept_isa
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;
     CREATE TRIGGER tct_invalidate_isa_update
         AFTER UPDATE ON concept_isa
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;
     CREATE TRIGGER tct_invalidate_isa_delete
         AFTER DELETE ON concept_isa
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;
     CREATE TRIGGER tct_invalidate_concepts_insert
         AFTER INSERT ON concepts
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;
     CREATE TRIGGER tct_invalidate_concepts_update
         AFTER UPDATE OF id ON concepts
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;
     CREATE TRIGGER tct_invalidate_concepts_delete
         AFTER DELETE ON concepts
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;
     CREATE TRIGGER tct_invalidate_ca_insert
         AFTER INSERT ON concept_ancestors
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;
     CREATE TRIGGER tct_invalidate_ca_update
         AFTER UPDATE ON concept_ancestors
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;
     CREATE TRIGGER tct_invalidate_ca_delete
         AFTER DELETE ON concept_ancestors
         BEGIN UPDATE concept_ancestors_meta SET schema_version = 0; END;";

/// Whether a usable precomputed transitive-closure table (`concept_ancestors`,
/// built by `sct sqlite --transitive-closure` / `sct tct`) is present. The
/// completion marker is published in the same transaction as the table, rows,
/// indexes, and invalidation triggers, so partial or subsequently modified
/// builds fail closed instead of returning incomplete hierarchy results. When
/// usable, `<<`/`>>` are indexed lookups instead of recursive CTEs. See
/// [`warn_if_no_tct`](crate::ecl::warn_if_no_tct).
/// Reuse compiled validation statements on warm connections, never their
/// results: a writer can invalidate the closure between read snapshots.
pub(crate) fn has_tct(conn: &Connection) -> Result<bool> {
    Ok(has_tct_completion_marker(conn)? && has_tct_indexes(conn)?)
}

pub(crate) fn has_tct_completion_marker(conn: &Connection) -> Result<bool> {
    if !has_tct_table_schema(conn)?
        || !has_tct_meta_schema(conn)?
        || !has_tct_invalidation_triggers(conn)?
    {
        return Ok(false);
    }

    tct_marker_complete(conn)
}

fn tct_marker_complete(conn: &Connection) -> Result<bool> {
    conn.prepare_cached(
        "SELECT COUNT(*) = 1
             AND MIN(schema_version) = ?1
             AND MIN(include_self) IN (0, 1)
         FROM concept_ancestors_meta",
    )
    .context("preparing the transitive-closure completion check")?
    .query_row([TCT_SCHEMA_VERSION], |row| row.get(0))
    .context("checking the transitive-closure completion marker")
}

fn has_tct_invalidation_triggers(conn: &Connection) -> Result<bool> {
    const EXPECTED: [(&str, &str, &str); 9] = [
        ("tct_invalidate_isa_insert", "concept_isa", "insert"),
        ("tct_invalidate_isa_update", "concept_isa", "update"),
        ("tct_invalidate_isa_delete", "concept_isa", "delete"),
        ("tct_invalidate_concepts_insert", "concepts", "insert"),
        ("tct_invalidate_concepts_update", "concepts", "update of id"),
        ("tct_invalidate_concepts_delete", "concepts", "delete"),
        ("tct_invalidate_ca_insert", "concept_ancestors", "insert"),
        ("tct_invalidate_ca_update", "concept_ancestors", "update"),
        ("tct_invalidate_ca_delete", "concept_ancestors", "delete"),
    ];

    let mut stmt = conn
        .prepare_cached(
            "SELECT name, tbl_name, sql
             FROM sqlite_master
             WHERE type = 'trigger'
               AND name IN (
                   'tct_invalidate_isa_insert',
                   'tct_invalidate_isa_update',
                   'tct_invalidate_isa_delete',
                   'tct_invalidate_concepts_insert',
                   'tct_invalidate_concepts_update',
                   'tct_invalidate_concepts_delete',
                   'tct_invalidate_ca_insert',
                   'tct_invalidate_ca_update',
                   'tct_invalidate_ca_delete'
               )",
        )
        .context("inspecting transitive-closure invalidation triggers")?;
    let triggers = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if triggers.len() != EXPECTED.len() {
        return Ok(false);
    }

    Ok(EXPECTED.iter().all(|(name, table, event)| {
        let expected = format!(
            "create trigger {name} after {event} on {table} begin update concept_ancestors_meta set schema_version = 0; end"
        );
        triggers.iter().any(|(actual_name, actual_table, sql)| {
            actual_name == name
                && actual_table == table
                && normalise_schema_sql(sql) == expected
        })
    }))
}

fn normalise_schema_sql(sql: &str) -> String {
    sql.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

#[cfg(feature = "cli")]
pub(crate) fn tct_includes_self(conn: &Connection) -> Result<bool> {
    conn.query_row(
        "SELECT include_self != 0 FROM concept_ancestors_meta",
        [],
        |row| row.get(0),
    )
    .context("reading the transitive-closure completion marker")
}

#[cfg(feature = "cli")]
pub(crate) fn tct_marker_includes_self(conn: &Connection) -> Result<bool> {
    if !has_tct_meta_schema(conn)? {
        return Ok(false);
    }
    conn.query_row(
        "SELECT COUNT(*) = 1 AND MAX(include_self) != 0
         FROM concept_ancestors_meta",
        [],
        |row| row.get(0),
    )
    .context("reading the transitive-closure build mode")
}

fn has_tct_table_schema(conn: &Connection) -> Result<bool> {
    if !schema_object_is_table(conn, "concept_ancestors")? {
        return Ok(false);
    }
    let mut stmt = conn
        .prepare_cached(
            "SELECT name, type, \"notnull\"
             FROM pragma_table_info('concept_ancestors')
             ORDER BY cid",
        )
        .context("inspecting the transitive-closure table")?;
    let columns = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(columns
        == [
            ("ancestor_id".to_string(), "INTEGER".to_string(), true),
            ("descendant_id".to_string(), "INTEGER".to_string(), true),
            ("depth".to_string(), "INTEGER".to_string(), true),
        ])
}

fn has_tct_meta_schema(conn: &Connection) -> Result<bool> {
    if !schema_object_is_table(conn, "concept_ancestors_meta")? {
        return Ok(false);
    }
    let mut stmt = conn
        .prepare_cached(
            "SELECT name, type, \"notnull\"
             FROM pragma_table_info('concept_ancestors_meta')
             ORDER BY cid",
        )
        .context("inspecting the transitive-closure marker table")?;
    let columns = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(columns
        == [
            ("schema_version".to_string(), "INTEGER".to_string(), true),
            ("include_self".to_string(), "INTEGER".to_string(), true),
        ])
}

fn schema_object_is_table(conn: &Connection, name: &str) -> Result<bool> {
    conn.prepare_cached(
        "SELECT EXISTS(
             SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1
         )",
    )
    .context("preparing the SQLite table check")?
    .query_row([name], |row| row.get(0))
    .with_context(|| format!("checking the SQLite object type for {name}"))
}

pub(crate) fn has_tct_indexes(conn: &Connection) -> Result<bool> {
    conn.prepare_cached(
        "SELECT
             EXISTS(
                 SELECT 1 FROM pragma_index_list('concept_ancestors')
                 WHERE name = 'idx_ca_ancestor' AND \"unique\" = 0
                   AND origin = 'c' AND partial = 0
             )
             AND (SELECT COUNT(*) FROM pragma_index_xinfo('idx_ca_ancestor') WHERE key = 1) = 1
             AND EXISTS(
                 SELECT 1 FROM pragma_index_xinfo('idx_ca_ancestor')
                 WHERE key = 1 AND seqno = 0 AND name = 'ancestor_id' AND \"desc\" = 0
             )
             AND EXISTS(
                 SELECT 1 FROM pragma_index_list('concept_ancestors')
                 WHERE name = 'idx_ca_descendant' AND \"unique\" = 0
                   AND origin = 'c' AND partial = 0
             )
             AND (SELECT COUNT(*) FROM pragma_index_xinfo('idx_ca_descendant') WHERE key = 1) = 1
             AND EXISTS(
                 SELECT 1 FROM pragma_index_xinfo('idx_ca_descendant')
                 WHERE key = 1 AND seqno = 0 AND name = 'descendant_id' AND \"desc\" = 0
             )
             AND EXISTS(
                 SELECT 1 FROM pragma_index_list('concept_ancestors')
                 WHERE name = 'idx_ca_pair' AND \"unique\" = 1
                   AND origin = 'c' AND partial = 0
             )
             AND (SELECT COUNT(*) FROM pragma_index_xinfo('idx_ca_pair') WHERE key = 1) = 2
             AND EXISTS(
                 SELECT 1 FROM pragma_index_xinfo('idx_ca_pair')
                 WHERE key = 1 AND seqno = 0 AND name = 'ancestor_id' AND \"desc\" = 0
             )
             AND EXISTS(
                 SELECT 1 FROM pragma_index_xinfo('idx_ca_pair')
                 WHERE key = 1 AND seqno = 1 AND name = 'descendant_id' AND \"desc\" = 0
             )",
    )
    .context("preparing the transitive-closure index check")?
    .query_row([], |row| row.get(0))
    .context("checking transitive-closure indexes")
}

/// Descendants of `id` **including `id` itself** (`<<id`). Shared by
/// `sct diagram` and `sct ecl compress`; reuses the same traversal the ECL
/// evaluator uses so subsumption has one definition across the codebase.
#[cfg(feature = "cli")]
pub(crate) fn descendants_or_self_with_tct(conn: &Connection, id: u64, tct: bool) -> Result<IdSet> {
    let mut out = Vec::new();
    collect_transitive(conn, id, true, tct, &mut out)?;
    out.push(id);
    Ok(set_from(out))
}

pub(crate) fn ancestors_with_tct(conn: &Connection, id: u64, tct: bool) -> Result<IdSet> {
    let mut out = Vec::new();
    collect_transitive(conn, id, false, tct, &mut out)?;
    Ok(set_from(out))
}

/// Direct IS-A parents of `id` (one hop up), deduplicated and sorted numerically.
#[cfg(feature = "cli")]
pub(crate) fn parents(conn: &Connection, id: &str) -> Result<Vec<String>> {
    let mut v = Vec::new();
    collect_one_hop(conn, parse_sctid(id)?, false, &mut v)?;
    Ok(sorted_numeric(v))
}

/// Direct IS-A children of `id` (one hop down), deduplicated and sorted numerically.
#[cfg(feature = "cli")]
pub(crate) fn children(conn: &Connection, id: &str) -> Result<Vec<String>> {
    let mut v = Vec::new();
    collect_one_hop(conn, parse_sctid(id)?, true, &mut v)?;
    Ok(sorted_numeric(v))
}

/// Defining attribute relationships of `id`: `(type_id, destination_id, group)`,
/// deduplicated (RF2 carries repeated rows) and stably ordered by group then type.
/// Returns an empty vec when the `concept_relationships` table is absent.
#[cfg(feature = "cli")]
pub(crate) fn relationships(conn: &Connection, id: &str) -> Result<Vec<(String, String, i64)>> {
    if !has_relationships_table(conn) {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare_cached(
        "SELECT DISTINCT type_id, destination_id, group_num
         FROM concept_relationships WHERE source_id = ?1
         ORDER BY group_num, type_id, destination_id",
    )?;
    let rows = stmt.query_map([id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Deduplicate, sort numerically, and render as strings.
#[cfg(feature = "cli")]
fn sorted_numeric(mut v: Vec<u64>) -> Vec<String> {
    v.sort_unstable();
    v.dedup();
    v.into_iter().map(|id| id.to_string()).collect()
}

/// Proper descendants (`down = true`) or ancestors (`down = false`) of `id`.
/// Uses the indexed transitive-closure table when `tct` is set, otherwise a
/// recursive CTE over `concept_isa`. Both exclude `id` itself (the `<<`/`>>`
/// caller adds it back), so the `concept_ancestors` query filters self out in
/// case the table was built with `--include-self`.
pub(crate) fn collect_transitive(
    conn: &Connection,
    id: u64,
    down: bool,
    tct: bool,
    out: &mut Vec<u64>,
) -> Result<()> {
    // The id columns are TEXT: bind the parameter as text (one small format per
    // call, preserving index use) and CAST the result column so each row comes
    // back as an integer rather than an allocated String.
    let sql = match (tct, down) {
        (true, true) => {
            "SELECT CAST(descendant_id AS INTEGER) FROM concept_ancestors
             WHERE ancestor_id = ?1 AND descendant_id != ?1"
        }
        (true, false) => {
            "SELECT CAST(ancestor_id AS INTEGER) FROM concept_ancestors
             WHERE descendant_id = ?1 AND ancestor_id != ?1"
        }
        (false, true) => {
            "WITH RECURSIVE d(id) AS (
                SELECT child_id FROM concept_isa WHERE parent_id = ?1
                UNION
                SELECT ci.child_id FROM concept_isa ci JOIN d ON ci.parent_id = d.id
             ) SELECT CAST(id AS INTEGER) FROM d"
        }
        (false, false) => {
            "WITH RECURSIVE a(id) AS (
                SELECT parent_id FROM concept_isa WHERE child_id = ?1
                UNION
                SELECT ci.parent_id FROM concept_isa ci JOIN a ON ci.child_id = a.id
             ) SELECT CAST(id AS INTEGER) FROM a"
        }
    };
    let mut stmt = conn.prepare_cached(sql)?;
    let rows = stmt.query_map([id.to_string()], |r| r.get::<_, i64>(0))?;
    for r in rows {
        out.push(r? as u64);
    }
    Ok(())
}

pub(crate) fn collect_one_hop(
    conn: &Connection,
    id: u64,
    down: bool,
    out: &mut Vec<u64>,
) -> Result<()> {
    let sql = if down {
        "SELECT CAST(child_id AS INTEGER) FROM concept_isa WHERE parent_id = ?1"
    } else {
        "SELECT CAST(parent_id AS INTEGER) FROM concept_isa WHERE child_id = ?1"
    };
    let mut stmt = conn.prepare_cached(sql)?;
    let rows = stmt.query_map([id.to_string()], |r| r.get::<_, i64>(0))?;
    for r in rows {
        out.push(r? as u64);
    }
    Ok(())
}

fn collect_members(conn: &Connection, refset_id: u64, out: &mut Vec<u64>) -> Result<()> {
    let mut stmt = conn.prepare_cached(
        "SELECT CAST(referenced_component_id AS INTEGER) FROM refset_members WHERE refset_id = ?1",
    )?;
    let rows = stmt.query_map([refset_id.to_string()], |r| r.get::<_, i64>(0))?;
    for r in rows {
        out.push(r? as u64);
    }
    Ok(())
}

/// Supplement `base` with the inactive concepts historically associated with
/// its members - the `{{ + HISTORY }}` operator of ECL 2.0 (`spec/ecl.md` §5).
///
/// A concept that has been inactivated keeps none of its parents or attributes,
/// so it belongs to no `<<X` set and an ordinary expression returns silence
/// rather than an error. The supplement adds back every concept that points
/// *at* a member of `base` through one of the profile's historical association
/// reference sets - the direction stored in `concept_history` as
/// `source_id → target_id`.
fn eval_history(
    conn: &Connection,
    mut base: IdSet,
    supplement: &History,
    tct: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<IdSet> {
    crate::provenance::require_history_evidence(conn, "ECL history supplement")?;
    let accepted = accepted_associations(conn, supplement, tct, limits)?;
    let mut stmt = conn.prepare_cached(
        "SELECT CAST(source_id AS INTEGER), association
         FROM concept_history WHERE target_id = ?1",
    )?;
    // Collected before extending `base` so the iteration is not invalidated;
    // each target has a handful of associations at most, so filtering the
    // reference set in Rust avoids building the `IN (…)` list in SQL.
    let mut found = Vec::new();
    for &id in &base {
        let rows = stmt.query_map([id.to_string()], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (source, association) = row?;
            if accepted.contains(&association) {
                found.push(source as u64);
            }
        }
        // Per id, like the hierarchy operators: `base` is only bounded by
        // `max_results`, and one small query per id can overrun the deadline
        // in aggregate long before the loop ends.
        limits.check(base.len() + found.len())?;
    }
    base.extend(found);
    Ok(base)
}

/// The `concept_history.association` values a supplement accepts. Both the
/// humanised name and the raw SCTID are accepted for each reference set, so a
/// database built by an older `sct` - which wrote the SCTID verbatim for
/// reference sets it did not yet know by name - still matches.
fn accepted_associations(
    conn: &Connection,
    supplement: &History,
    tct: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<HashSet<String>> {
    let mut ids: Vec<String> = match (supplement.refsets(), supplement) {
        (Some(profile), _) => profile.iter().map(|id| (*id).to_string()).collect(),
        (None, History::Refsets(refsets)) => eval_refset_expr(conn, refsets, tct, limits, false)?
            .iter()
            .map(u64::to_string)
            .collect(),
        (None, other) => unreachable!("profile {other:?} has no reference sets"),
    };
    if matches!(supplement, History::Max) {
        // HISTORY-MAX is defined as *all* historical association reference
        // sets. Reading the live hierarchy as well as the built-in list means
        // a reference set added by a future release is picked up rather than
        // silently omitted.
        ids.extend(historical_association_refsets(conn, tct)?);
    }
    let mut accepted = HashSet::with_capacity(ids.len() * 2);
    for id in ids {
        accepted.insert(crate::schema::association_name(&id).to_string());
        accepted.insert(id);
    }
    Ok(accepted)
}

/// Evaluate a memberOf operand or the expression inside `HISTORY (...)`.
/// Membership/association evidence is keyed on the reference set's id, not on its `concepts` row, so a bare
/// concept operand names its reference set whether or not the concept is
/// loaded (e.g. inactive in an active-only build). The same rule applies at
/// every depth of `AND`/`OR`/`MINUS`, so equivalent expressions agree.
/// Hierarchy operators and other forms still read the loaded build. For
/// memberOf, a wildcard selects every loaded membership reference set, even
/// if its metadata concept was excluded from an active-only build.
fn eval_refset_expr(
    conn: &Connection,
    expr: &Expr,
    tct: &mut Option<bool>,
    limits: &EvalLimits,
    member_of: bool,
) -> Result<IdSet> {
    let result = match expr {
        Expr::Wildcard if member_of => {
            let mut stmt = conn.prepare_cached("SELECT DISTINCT refset_id FROM refset_members")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            let mut ids = IdSet::new();
            for row in rows {
                ids.insert(parse_sctid(&row?)?);
                limits.check(ids.len())?;
            }
            Ok(ids)
        }
        Expr::Concept(id, term) => {
            let id_value = parse_sctid(id)?;
            if let Some(term) = term {
                crate::ecl::terms::check_term_annotation(conn, id, term);
            }
            Ok(std::iter::once(id_value).collect())
        }
        Expr::Bool(op, a, b) => {
            let sa = eval_refset_expr(conn, a, tct, limits, member_of)?;
            let sb = eval_refset_expr(conn, b, tct, limits, member_of)?;
            Ok(match op {
                BoolOp::And => sa.intersection(&sb).copied().collect(),
                BoolOp::Or => sa.union(&sb).copied().collect(),
                BoolOp::Minus => sa.difference(&sb).copied().collect(),
            })
        }
        other => eval_expr(conn, other, tct, limits),
    }?;
    limits.check(result.len())?;
    Ok(result)
}

/// Descendants of `900000000000522004 |Historical association reference set|`
/// as this database records them. Empty when the database carries no metadata
/// hierarchy, in which case the built-in profile list stands alone.
fn historical_association_refsets(
    conn: &Connection,
    tct_status: &mut Option<bool>,
) -> Result<Vec<String>> {
    let tct = tct_status_or_probe(conn, tct_status)?;
    let root = parse_sctid(ASSOC_HISTORICAL_ROOT)?;
    let mut out = Vec::new();
    collect_transitive(conn, root, true, tct, &mut out)?;
    Ok(out.into_iter().map(|id| id.to_string()).collect())
}

fn eval_refinement(
    conn: &Connection,
    focus: &IdSet,
    r: &Refinement,
    tct: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<IdSet> {
    match r {
        Refinement::And(a, b) => {
            let sa = eval_refinement(conn, focus, a, tct, limits)?;
            let sb = eval_refinement(conn, focus, b, tct, limits)?;
            Ok(sa.intersection(&sb).copied().collect())
        }
        Refinement::Or(a, b) => {
            let sa = eval_refinement(conn, focus, a, tct, limits)?;
            let sb = eval_refinement(conn, focus, b, tct, limits)?;
            Ok(sa.union(&sb).copied().collect())
        }
        Refinement::Group(_) | Refinement::Cardinality { .. } => {
            unreachable!("handled by the counting evaluator")
        }
        Refinement::Attr {
            attr,
            negate,
            value,
        } => eval_attr(conn, focus, attr, *negate, value, tct, limits),
    }
}

/// Whether the `concept_relationships` table exists. Databases built before
/// schema v4 lack it, so attribute refinement needs a rebuild.
pub(crate) fn has_relationships_table(conn: &Connection) -> bool {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name='concept_relationships'",
        [],
        |_| Ok(()),
    )
    .is_ok()
}

/// Ceiling on `|types| x |values|` index probes in attribute refinement before
/// falling back to the scan-by-type path. Probes cost a b-tree descent each
/// (~µs warm); the scan costs the type's whole row count. 4096 keeps every
/// realistic clinical value set on the probe path without letting a
/// pathological `= <<404684003`-sized value set turn into 136k probes.
const PROBE_LIMIT: usize = 4096;

fn require_relationships(conn: &Connection) -> Result<()> {
    if !has_relationships_table(conn) {
        anyhow::bail!(
            "ECL attribute refinement needs the 'concept_relationships' table, \
             which this database predates. Rebuild it with a current sct: \
             `sct ndjson` then `sct sqlite`."
        );
    }
    Ok(())
}

fn eval_attr(
    conn: &Connection,
    focus: &IdSet,
    attr: &Expr,
    negate: bool,
    value: &Expr,
    tct: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<IdSet> {
    require_relationships(conn)?;
    let type_filter = relationships::operand(conn, attr, tct, limits)?;
    let value_filter = relationships::operand(conn, value, tct, limits)?;

    let mut matched = Vec::new();
    // Counts rows scanned (not just matches) so the bound-check cadence is
    // steady even when few rows satisfy the value filter - a negated or
    // wide-mismatch scan must still be interruptible before it finishes.
    let mut scanned: usize = 0;
    match &type_filter {
        // `type = <value set>` with a small type × value cross product: probe
        // the (type_id, destination_id) compound index once per pair instead
        // of scanning every row of the type. A common clinical refinement like
        // `<<404684003 : 363698007 = <<39057004` is 1 type × 27 values = 27
        // indexed probes, where the scan walked all 216k finding-site rows
        // (measured ~26x faster end to end). Negation cannot probe ("some
        // relationship whose destination is NOT in the set" needs to see every
        // row), and huge value sets degrade to probe-per-value, so both fall
        // through to the scan.
        Some(types)
            if !negate
                && value_filter
                    .as_ref()
                    .is_some_and(|vals| types.len().saturating_mul(vals.len()) <= PROBE_LIMIT) =>
        {
            let vals = value_filter.as_ref().expect("guard checked is_some");
            let mut stmt = conn.prepare_cached(
                "SELECT CAST(source_id AS INTEGER) FROM concept_relationships
                 WHERE type_id = ?1 AND destination_id = ?2",
            )?;
            for t in types {
                let t_s = t.to_string();
                for v in vals {
                    let rows = stmt.query_map([t_s.as_str(), v.to_string().as_str()], |r| {
                        r.get::<_, i64>(0)
                    })?;
                    for r in rows {
                        matched.push(r? as u64);
                        scanned += 1;
                        if scanned.is_multiple_of(ROW_CHECK_STRIDE) {
                            limits.check(matched.len())?;
                        }
                    }
                }
            }
        }
        Some(types) => {
            let mut stmt = conn.prepare_cached(
                "SELECT CAST(source_id AS INTEGER), CAST(destination_id AS INTEGER)
                 FROM concept_relationships WHERE type_id = ?1",
            )?;
            for t in types {
                let rows = stmt.query_map([t.to_string()], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                })?;
                for row in rows {
                    let (source, dest) = row?;
                    scanned += 1;
                    if scanned.is_multiple_of(ROW_CHECK_STRIDE) {
                        limits.check(matched.len())?;
                    }
                    consider(
                        source as u64,
                        dest as u64,
                        value_filter.as_ref(),
                        negate,
                        &mut matched,
                    );
                }
            }
        }
        None => {
            // Wildcard attribute type - full scan. Acceptable at codelist scale;
            // see spec/ecl.md §6 on the eventual SQL-compilation path.
            let mut stmt = conn.prepare_cached(
                "SELECT CAST(source_id AS INTEGER), CAST(destination_id AS INTEGER)
                 FROM concept_relationships",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
            for row in rows {
                let (source, dest) = row?;
                scanned += 1;
                if scanned.is_multiple_of(ROW_CHECK_STRIDE) {
                    limits.check(matched.len())?;
                }
                consider(
                    source as u64,
                    dest as u64,
                    value_filter.as_ref(),
                    negate,
                    &mut matched,
                );
            }
        }
    }

    let matched = set_from(matched);
    Ok(focus.intersection(&matched).copied().collect())
}

/// Record `source` as a match if its relationship `dest` satisfies the value
/// constraint. `None` value filter means "any destination" (`= *`).
fn consider(
    source: u64,
    dest: u64,
    value_filter: Option<&IdSet>,
    negate: bool,
    matched: &mut Vec<u64>,
) {
    let in_value = match value_filter {
        None => true,
        Some(vs) => vs.contains(&dest),
    };
    // `=` matches when in_value; `!=` matches when not.
    if in_value != negate {
        matched.push(source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotted_intermediates_and_counted_rows_respect_limits() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE concepts(id TEXT); INSERT INTO concepts VALUES('1'),('2'),('3');
            CREATE TABLE concept_relationships(source_id TEXT, type_id TEXT, destination_id TEXT, group_num INTEGER);
            INSERT INTO concept_relationships VALUES ('1','2','2',1), ('1','2','3',1);").unwrap();
        for text in ["1 . * . *", "1 : [0..0] * = *", "1 : { * = * }"] {
            let expr = crate::ecl::parse(text).unwrap();
            let error = evaluate_bounded(
                &c,
                &expr,
                EvalLimits {
                    max_results: Some(1),
                    ..Default::default()
                },
            )
            .unwrap_err();
            assert!(
                matches!(
                    error.downcast_ref::<EclBoundError>(),
                    Some(EclBoundError::TooManyResults(1))
                ),
                "{text}: {error:#}"
            );
        }
    }

    #[test]
    fn refset_boolean_intermediates_respect_result_limits() {
        let conn = Connection::open_in_memory().unwrap();
        let concept = |id: &str| Box::new(Expr::Concept(id.into(), None));
        let expr = Expr::Bool(
            BoolOp::Minus,
            Box::new(Expr::Bool(BoolOp::Or, concept("1"), concept("2"))),
            concept("2"),
        );
        let limits = EvalLimits {
            max_results: Some(1),
            deadline: None,
            rooted_wildcard: false,
        };
        for member_of in [false, true] {
            let error = eval_refset_expr(&conn, &expr, &mut None, &limits, member_of).unwrap_err();
            assert!(matches!(
                error.downcast_ref::<EclBoundError>(),
                Some(EclBoundError::TooManyResults(1))
            ));
        }
    }

    fn add_tct_completion_marker(conn: &Connection, include_self: bool) {
        conn.execute_batch(
            "CREATE TABLE concept_ancestors_meta (
                 schema_version INTEGER NOT NULL,
                 include_self INTEGER NOT NULL CHECK (include_self IN (0, 1))
             );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO concept_ancestors_meta VALUES (?1, ?2)",
            rusqlite::params![TCT_SCHEMA_VERSION, i64::from(include_self)],
        )
        .unwrap();
        conn.execute_batch(TCT_INVALIDATION_TRIGGERS_SQL).unwrap();
    }

    #[test]
    fn transitive_closure_probe_distinguishes_absent_and_present_tables() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE concepts (id TEXT NOT NULL);
             INSERT INTO concepts VALUES ('1'), ('2');
             CREATE TABLE concept_isa (child_id TEXT NOT NULL, parent_id TEXT NOT NULL);
             INSERT INTO concept_isa VALUES ('2', '1');",
        )
        .unwrap();
        assert!(!has_tct(&conn).unwrap());

        conn.execute_batch(
            "CREATE TABLE concept_ancestors (
                 ancestor_id INTEGER NOT NULL,
                 descendant_id INTEGER NOT NULL,
                 depth INTEGER NOT NULL
             );",
        )
        .unwrap();
        assert!(!has_tct(&conn).unwrap());
        let mut fallback = Vec::new();
        collect_transitive(&conn, 1, true, has_tct(&conn).unwrap(), &mut fallback).unwrap();
        assert_eq!(fallback, [2]);

        conn.execute("INSERT INTO concept_ancestors VALUES (1, 2, 1)", [])
            .unwrap();
        assert!(!has_tct(&conn).unwrap());

        conn.execute_batch(
            "CREATE INDEX idx_ca_ancestor ON concept_ancestors(ancestor_id);
             CREATE INDEX idx_ca_descendant ON concept_ancestors(descendant_id);
             CREATE UNIQUE INDEX idx_ca_pair
                 ON concept_ancestors(ancestor_id, descendant_id);",
        )
        .unwrap();
        assert!(!has_tct(&conn).unwrap());
        add_tct_completion_marker(&conn, false);
        assert!(has_tct(&conn).unwrap());
    }

    #[test]
    fn empty_transitive_closure_is_valid_for_an_empty_hierarchy() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE concepts (id TEXT NOT NULL);
             INSERT INTO concepts VALUES ('1');
             CREATE TABLE concept_isa (child_id TEXT NOT NULL, parent_id TEXT NOT NULL);
             CREATE TABLE concept_ancestors (
                 ancestor_id INTEGER NOT NULL,
                 descendant_id INTEGER NOT NULL,
                 depth INTEGER NOT NULL
             );
             CREATE INDEX idx_ca_ancestor ON concept_ancestors(ancestor_id);
             CREATE INDEX idx_ca_descendant ON concept_ancestors(descendant_id);
             CREATE UNIQUE INDEX idx_ca_pair
                  ON concept_ancestors(ancestor_id, descendant_id);",
        )
        .unwrap();
        assert!(!has_tct(&conn).unwrap());
        add_tct_completion_marker(&conn, false);
        assert!(has_tct(&conn).unwrap());
    }
}
