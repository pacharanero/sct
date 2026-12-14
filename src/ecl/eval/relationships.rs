// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Dotted projection and counted refinements over concept-valued relationships.
//! A group number is local to one source. Group zero is never a role group.

use super::{
    eval_expr, require_relationships, EvalLimits, IdSet, UnsupportedConstructError,
    UNSUPPORTED_GROUP_REFINEMENT,
};
use crate::ecl::ast::{Expr, Refinement};
use anyhow::Result;
use rusqlite::Connection;

/// In attribute position `*` ranges over the relationship column, even when
/// an edition lacks some of the corresponding concept descriptions.
pub(super) fn operand(
    conn: &Connection,
    expr: &Expr,
    tct: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<Option<IdSet>> {
    match expr {
        Expr::Wildcard => Ok(None),
        _ => eval_expr(conn, expr, tct, limits).map(Some),
    }
}

fn accepts(ids: &Option<IdSet>, id: u64) -> bool {
    ids.as_ref().is_none_or(|set| set.contains(&id))
}

pub(super) fn project(
    conn: &Connection,
    source: &Expr,
    path: &[Expr],
    tct: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<IdSet> {
    require_relationships(conn)?;
    let mut current = eval_expr(conn, source, tct, limits)?;
    // Return only known destinations: an RF2 edge can outlive a partial
    // import's concept rows. Deduplicate and enforce the bound at every hop.
    let mut stmt = conn.prepare_cached(
        "SELECT CAST(r.type_id AS INTEGER), CAST(c.id AS INTEGER)
        FROM concept_relationships r JOIN concepts c ON c.id=r.destination_id WHERE r.source_id=?1",
    )?;
    for step in path {
        let types = operand(conn, step, tct, limits)?;
        let mut next = IdSet::new();
        for id in current {
            limits.check(next.len())?;
            let mut rows = stmt.query([id.to_string()])?;
            while let Some(row) = rows.next()? {
                if accepts(&types, row.get::<_, i64>(0)?.try_into()?) {
                    next.insert(row.get::<_, i64>(1)?.try_into()?);
                }
                limits.check(next.len())?;
            }
        }
        current = next;
    }
    Ok(current)
}

pub(super) fn needs_counts(r: &Refinement) -> bool {
    match r {
        Refinement::And(a, b) | Refinement::Or(a, b) => needs_counts(a) || needs_counts(b),
        Refinement::Attr { .. } => false,
        Refinement::Group(_) | Refinement::Cardinality { .. } => true,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    min: usize,
    max: Option<usize>,
}

impl Bounds {
    fn accepts(self, n: usize) -> bool {
        self.min <= n && self.max.is_none_or(|max| n <= max)
    }
}

pub(super) struct Edge {
    pub(super) attribute: u64,
    pub(super) destination: u64,
    pub(super) group: u64,
}

/// Resolve operands once, before visiting any candidate. A rule never issues
/// SQL in the per-group loop or retains data from the previous candidate.
pub(super) enum Rule {
    Attribute(Bounds, Option<IdSet>, bool, Option<IdSet>),
    Group(Bounds, Box<Rule>),
    And(Box<Rule>, Box<Rule>),
    Or(Box<Rule>, Box<Rule>),
}

impl Rule {
    pub(super) fn compile(
        conn: &Connection,
        r: &Refinement,
        tct: &mut Option<bool>,
        limits: &EvalLimits,
    ) -> Result<Self> {
        let mut retained = 0usize;
        let mut resolve = |expr: &Expr| {
            let ids = operand(conn, expr, tct, limits)?;
            retained = retained.saturating_add(ids.as_ref().map_or(0, IdSet::len));
            limits.check(retained)?;
            Ok(ids)
        };
        Self::build(r, false, &mut resolve)
    }

    fn build(
        r: &Refinement,
        in_group: bool,
        resolve: &mut impl FnMut(&Expr) -> Result<Option<IdSet>>,
    ) -> Result<Self> {
        let (bounds, inner) = match r {
            Refinement::Cardinality { min, max, inner } => (
                Bounds {
                    min: *min,
                    max: *max,
                },
                inner.as_ref(),
            ),
            _ => (Bounds { min: 1, max: None }, r),
        };
        Ok(match inner {
            Refinement::Attr {
                attr,
                negate,
                value,
            } => Self::Attribute(bounds, resolve(attr)?, *negate, resolve(value)?),
            Refinement::Group(child) => {
                if in_group {
                    return Err(UnsupportedConstructError(UNSUPPORTED_GROUP_REFINEMENT).into());
                }
                Self::Group(bounds, Box::new(Self::build(child, true, resolve)?))
            }
            Refinement::And(a, b) | Refinement::Or(a, b)
                if !matches!(r, Refinement::Cardinality { .. }) =>
            {
                let left = Box::new(Self::build(a, in_group, resolve)?);
                let right = Box::new(Self::build(b, in_group, resolve)?);
                if matches!(inner, Refinement::And(..)) {
                    Self::And(left, right)
                } else {
                    Self::Or(left, right)
                }
            }
            _ => anyhow::bail!("cardinality must precede an attribute or group"),
        })
    }

    /// Edges must be contiguous by group number. Empty slices are meaningful:
    /// `[0..0]` can select a concept with no relationships at all.
    pub(super) fn matches(&self, edges: &[Edge], limits: &EvalLimits) -> Result<bool> {
        limits.check(0)?;
        Ok(match self {
            Self::And(a, b) => a.matches(edges, limits)? && b.matches(edges, limits)?,
            Self::Or(a, b) => a.matches(edges, limits)? || b.matches(edges, limits)?,
            Self::Group(bounds, child) => {
                let mut count = 0;
                for group in edges.chunk_by(|a, b| a.group == b.group) {
                    if group[0].group > 0 && child.matches(group, limits)? {
                        count += 1;
                    }
                }
                bounds.accepts(count)
            }
            Self::Attribute(bounds, types, negate, values) => {
                let mut count = 0;
                for edge in edges {
                    limits.check(0)?;
                    if accepts(types, edge.attribute)
                        && accepts(values, edge.destination) != *negate
                    {
                        count += 1;
                    }
                }
                bounds.accepts(count)
            }
        })
    }
}

pub(super) fn filter(
    conn: &Connection,
    focus: &IdSet,
    r: &Refinement,
    tct: &mut Option<bool>,
    limits: &EvalLimits,
) -> Result<IdSet> {
    require_relationships(conn)?;
    let rule = Rule::compile(conn, r, tct, limits)?;
    let mut matched = IdSet::new();
    let mut stmt = conn.prepare_cached(
        "SELECT CAST(type_id AS INTEGER), CAST(destination_id AS INTEGER), group_num
        FROM concept_relationships WHERE source_id=?1 ORDER BY group_num",
    )?;
    let mut edges = Vec::new();
    for &id in focus {
        limits.check(matched.len())?;
        edges.clear();
        let mut rows = stmt.query([id.to_string()])?;
        while let Some(row) = rows.next()? {
            limits.check(edges.len() + 1)?;
            edges.push(Edge {
                attribute: row.get::<_, i64>(0)?.try_into()?,
                destination: row.get::<_, i64>(1)?.try_into()?,
                group: row.get::<_, i64>(2)?.try_into()?,
            });
        }
        if rule.matches(&edges, limits)? {
            matched.insert(id);
        }
    }
    limits.check(matched.len())?;
    Ok(matched)
}
