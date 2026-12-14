// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Membership of a supplied post-coordinated coding in an ECL constraint.
//! This is a small structural profile, not a classifier. Never add a node to
//! the edition or use the focus concept as a substitute for the whole code.

use super::relationships::{Edge, Rule};
use super::{eval_op, require_relationships, EvalLimits, IdSet, UnsupportedConstructError};
use crate::ecl::ast::{BoolOp, Expr, Op};
use crate::ecl::lex::{lex, Tok};
use anyhow::{ensure, Result};
use rusqlite::Connection;

const SYNTAX: &str = "Expected one SNOMED CT focus and one refinement or a single attribute group";
const SCOPE: &str = "Unsupported SNOMED CT expression domain, attribute or value range";
const MODEL_ATTRIBUTE: u64 = 410662002;
const FINDING: u64 = 404684003;
const BODY_STRUCTURE: u64 = 123037004;
const SITE: u64 = 363698007;
const MORPHOLOGY: u64 = 116676008;
const LATERALITY: u64 = 272741003;

struct Component {
    id: u64,
    display: String,
    lineage: IdSet,
}

struct Context<'a> {
    conn: &'a Connection,
    limits: &'a EvalLimits,
    tct: Option<bool>,
}

impl Context<'_> {
    fn component(&mut self, token: &Tok) -> Result<Component> {
        self.limits.check(0)?;
        let Tok::Sctid(id, label) = token else {
            return Err(UnsupportedConstructError(SYNTAX).into());
        };
        ensure!(
            crate::sctid::is_concept_id(id),
            UnsupportedConstructError("Invalid SNOMED CT expression identifier")
        );
        let concept = crate::sdk::query_concept_designations(self.conn, id)?
            .filter(|c| c.active)
            .ok_or(UnsupportedConstructError(
                "Unknown or inactive SNOMED CT expression component",
            ))?;
        ensure!(
            label
                .as_deref()
                .is_none_or(|s| !s.is_empty() && concept.matches(s)),
            UnsupportedConstructError(
                "Expression annotation does not match a designation of the referenced concept"
            )
        );
        let term = concept.preferred_term;
        ensure!(
            !term.trim().is_empty() && !term.contains('|') && !term.chars().any(char::is_control),
            UnsupportedConstructError("No usable preferred term for expression component")
        );
        let id = id.parse()?;
        let lineage = eval_op(
            self.conn,
            Op::AncestorOrSelfOf,
            &IdSet::from([id]),
            &mut self.tct,
            self.limits,
        )?;
        self.limits.check(lineage.len())?;
        ensure!(
            lineage.contains(&138875005),
            UnsupportedConstructError("Expression component is outside the loaded hierarchy")
        );
        Ok(Component {
            id,
            display: format!("{id}|{term}|"),
            lineage,
        })
    }
}

struct Coding {
    focus: Component,
    edges: Vec<Edge>,
    display: String,
}

impl Coding {
    fn parse(cx: &mut Context<'_>, code: &str) -> Result<Self> {
        ensure!(
            code.len() <= 4096,
            UnsupportedConstructError("SNOMED CT expression exceeds 4096 bytes")
        );
        let tokens: Vec<_> = lex(code)
            .map_err(|_| UnsupportedConstructError(SYNTAX))?
            .into_iter()
            .map(|s| s.tok)
            .collect();
        let [focus, Tok::Colon, tail @ ..] = tokens.as_slice() else {
            return Err(UnsupportedConstructError(SYNTAX).into());
        };
        let focus = cx.component(focus)?;
        let (grouped, attributes) = match tail {
            [Tok::LBrace, inner @ .., Tok::RBrace] => (true, inner),
            [_, Tok::Eq, _] => (false, tail),
            _ => return Err(UnsupportedConstructError(SYNTAX).into()),
        };
        // Two distinct clinical finding attributes, or a single laterality.
        ensure!(attributes.len() <= 7, UnsupportedConstructError(SYNTAX));
        require_relationships(cx.conn)?;
        let mut existing = cx.conn.prepare_cached(
            "SELECT CAST(destination_id AS INTEGER) FROM concept_relationships
             WHERE source_id=?1 AND type_id=?2",
        )?;
        let mut edges = Vec::<Edge>::new();
        let mut display = format!("{}:", focus.display);
        if grouped {
            display.push('{');
        }
        for pair in attributes.split(|token| *token == Tok::Comma) {
            let [attribute, Tok::Eq, value] = pair else {
                return Err(UnsupportedConstructError(SYNTAX).into());
            };
            let attribute = cx.component(attribute)?;
            let value = cx.component(value)?;
            ensure!(
                !edges.iter().any(|e| e.attribute == attribute.id),
                UnsupportedConstructError("Repeated attribute in SNOMED CT expression")
            );
            // Explicit boundaries for the supported subset. An arbitrary pair
            // of active SCTIDs is not evidence of a valid attribute and range.
            let (domain, range) = match attribute.id {
                SITE => (FINDING, 442083009), // Anatomical or acquired body structure
                MORPHOLOGY => (FINDING, 49755003), // Morphologically abnormal structure
                LATERALITY if !grouped => (BODY_STRUCTURE, 182353008), // Side
                _ => return Err(UnsupportedConstructError(SCOPE).into()),
            };
            ensure!(
                attribute.lineage.contains(&MODEL_ATTRIBUTE)
                    && focus.lineage.contains(&domain)
                    && value.lineage.contains(&range)
                    && value.id != range,
                UnsupportedConstructError(SCOPE)
            );
            let mut rows = existing.query([focus.id.to_string(), attribute.id.to_string()])?;
            while let Some(row) = rows.next()? {
                cx.limits.check(0)?;
                // A narrower side can specialise a broad side. Other merges
                // require normalisation and possibly regrouping of the focus.
                let prior = row.get::<_, i64>(0)?.try_into()?;
                ensure!(
                    attribute.id == LATERALITY
                        && prior != value.id
                        && value.lineage.contains(&prior),
                    UnsupportedConstructError(
                        "Cannot reconcile expression with an existing focus attribute"
                    )
                );
            }
            if !edges.is_empty() {
                display.push(',');
            }
            display.push_str(&attribute.display);
            display.push('=');
            display.push_str(&value.display);
            edges.push(Edge {
                attribute: attribute.id,
                destination: value.id,
                group: u64::from(grouped),
            });
        }
        if grouped {
            display.push('}');
        }
        Ok(Self {
            focus,
            edges,
            display,
        })
    }

    fn member(&self, cx: &mut Context<'_>, expr: &Expr) -> Result<bool> {
        cx.limits.check(0)?;
        Ok(match expr {
            Expr::Wildcard => true,
            // A refinement specialises its focus. It is not itself a stored
            // concept, a direct RF2 neighbour, an ancestor or a refset member.
            Expr::Concept(..) => false,
            Expr::Op(op, base) => {
                let Expr::Concept(id, _) = base.as_ref() else {
                    return Err(UnsupportedConstructError("Post-coordinated validation requires a single concept as hierarchy or reference set operand").into());
                };
                matches!(op, Op::DescendantOf | Op::DescendantOrSelfOf)
                    && self.focus.lineage.contains(&id.parse::<u64>()?)
            }
            Expr::Bool(op, left, right) => {
                // Check both operands: unsupported exclusions must not turn
                // into successful membership via boolean short-circuiting.
                let a = self.member(cx, left)?;
                let b = self.member(cx, right)?;
                match op {
                    BoolOp::And => a && b,
                    BoolOp::Or => a || b,
                    BoolOp::Minus => a && !b,
                }
            }
            Expr::Refined(base, refinement) => {
                let focus_matches = self.member(cx, base)?;
                let rule = Rule::compile(cx.conn, refinement, &mut cx.tct, cx.limits)?;
                ensure!(
                    !cx.conn
                        .prepare_cached("SELECT 1 FROM concept_relationships WHERE source_id=?1")?
                        .exists([self.focus.id.to_string()])?,
                    UnsupportedConstructError(
                        "Refinement of an already modelled focus requires classification"
                    )
                );
                focus_matches && rule.matches(&self.edges, cx.limits)?
            }
            _ => {
                return Err(UnsupportedConstructError(
                    "Unsupported ECL constraint for post-coordinated validation",
                )
                .into())
            }
        })
    }
}

/// Caller holds the same read snapshot and interruption guard as ordinary
/// concept validation. The submitted code and verified display stay separate.
pub(crate) fn validate(
    conn: &Connection,
    code: &str,
    expr: &Expr,
    limits: &EvalLimits,
) -> Result<(bool, String)> {
    let mut cx = Context {
        conn,
        limits,
        tct: None,
    };
    let coding = Coding::parse(&mut cx, code)?;
    let present = coding.member(&mut cx, expr)?;
    Ok((present, coding.display))
}
