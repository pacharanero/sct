// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Recursive-descent parser for the supported ECL subset. See `spec/ecl.md` §5.
//!
//! Precedence, loosest to tightest: `OR`, `AND`, `MINUS`, then a refined focus
//! (`subExpr : refinement`), then a sub-expression with its optional history
//! supplement wrapping the unary focus. This is intentionally a little
//! more permissive than strict ECL (which forbids mixing `AND`/`OR`/`MINUS`
//! without parentheses); parenthesise when mixing to be explicit.

use anyhow::{bail, Result};

use crate::ecl::ast::{BoolOp, Expr, History, Op, Refinement};
use crate::ecl::lex::{lex, Spanned, Tok, UNSUPPORTED_FILTER};

/// Maximum nesting depth for parenthesised sub-expressions and attribute
/// groups. Without a cap, a pathological input (e.g. thousands of nested
/// parens) drives the recursive-descent parser to a stack overflow, which
/// aborts the process - including long-running callers such as `sct serve`.
/// 200 comfortably covers any real ECL expression.
const MAX_DEPTH: usize = 200;

/// Upper bound on operands in one flat boolean/refinement chain. Flat chains
/// are balanced before becoming an AST so evaluation and destruction remain
/// stack-safe; this separate cap bounds the CPU and memory accepted from one
/// expression while still accommodating generated codelists.
const MAX_CHAIN_TERMS: usize = 10_000;

/// Parse an ECL expression into an [`Expr`].
pub fn parse(input: &str) -> Result<Expr> {
    parse_mode(input, false)
}

/// Validate the strict grammar of an inline FHIR constraint before selecting
/// either the indexed or general evaluation path. The CLI also accepts legacy
/// precedence and synthetic identifiers.
#[cfg(feature = "serve")]
pub(crate) fn validate_inline(input: &str) -> Result<()> {
    parse_mode(input, true).map(drop)
}

fn parse_mode(input: &str, strict: bool) -> Result<Expr> {
    let tokens = lex(input)?;
    if tokens.is_empty() {
        bail!("empty ECL expression");
    }
    let mut p = Parser {
        tokens,
        idx: 0,
        depth: 0,
        strict,
    };
    let e = p.parse_or()?;
    if let Some(s) = p.peek() {
        if matches!(s.tok, Tok::Cardinality(..)) {
            bail!(
                "cardinality must precede an attribute or group at position {}",
                s.pos
            );
        }
        bail!(
            "unexpected trailing token after expression at position {}",
            s.pos
        );
    }
    Ok(e)
}

struct Parser {
    strict: bool,
    tokens: Vec<Spanned>,
    idx: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Spanned> {
        self.tokens.get(self.idx)
    }
    fn peek_tok(&self) -> Option<&Tok> {
        self.tokens.get(self.idx).map(|s| &s.tok)
    }
    fn next(&mut self) -> Option<Spanned> {
        let t = self.tokens.get(self.idx).cloned();
        if t.is_some() {
            self.idx += 1;
        }
        t
    }
    fn eat(&mut self, want: &Tok) -> bool {
        if self.peek_tok() == Some(want) {
            self.idx += 1;
            true
        } else {
            false
        }
    }
    fn pos_hint(&self) -> String {
        match self.peek() {
            Some(s) => format!("at position {}", s.pos),
            None => "at end of expression".to_string(),
        }
    }
    /// Enter one level of parenthesis/group nesting, rejecting expressions
    /// that would otherwise recurse deep enough to overflow the stack.
    fn enter(&mut self) -> Result<()> {
        if self.depth >= MAX_DEPTH {
            bail!("ECL expression nested too deeply (max depth {MAX_DEPTH})");
        }
        self.depth += 1;
        Ok(())
    }
    fn exit(&mut self) {
        self.depth -= 1;
    }

    fn parse_or(&mut self) -> Result<Expr> {
        if self.strict {
            let mut terms = vec![self.parse_refined()?];
            let op = match self.peek_tok() {
                Some(Tok::And) => BoolOp::And,
                Some(Tok::Or) => BoolOp::Or,
                Some(Tok::Minus) => BoolOp::Minus,
                _ => return Ok(terms.pop().unwrap()),
            };
            while matches!(self.peek_tok(), Some(Tok::And | Tok::Or | Tok::Minus)) {
                if !matches!(
                    (op, self.peek_tok()),
                    (BoolOp::And, Some(Tok::And))
                        | (BoolOp::Or, Some(Tok::Or))
                        | (BoolOp::Minus, Some(Tok::Minus))
                ) || (op == BoolOp::Minus && terms.len() > 1)
                {
                    bail!(
                        "parenthesise mixed boolean operators or repeated MINUS {}",
                        self.pos_hint()
                    );
                }
                self.idx += 1;
                ensure_chain_capacity(terms.len())?;
                terms.push(self.parse_refined()?);
            }
            return Ok(balance_expr(op, terms));
        }
        let mut terms = vec![self.parse_and()?];
        while self.eat(&Tok::Or) {
            ensure_chain_capacity(terms.len())?;
            terms.push(self.parse_and()?);
        }
        Ok(balance_expr(BoolOp::Or, terms))
    }
    fn parse_and(&mut self) -> Result<Expr> {
        let mut terms = vec![self.parse_minus()?];
        while self.eat(&Tok::And) {
            ensure_chain_capacity(terms.len())?;
            terms.push(self.parse_minus()?);
        }
        Ok(balance_expr(BoolOp::And, terms))
    }
    fn parse_minus(&mut self) -> Result<Expr> {
        let mut left = self.parse_refined()?;
        let mut terms = 1usize;
        while self.eat(&Tok::Minus) {
            if terms >= MAX_DEPTH {
                bail!("ECL expression has too many MINUS terms (max {MAX_DEPTH})");
            }
            let right = self.parse_refined()?;
            left = Expr::Bool(BoolOp::Minus, Box::new(left), Box::new(right));
            terms += 1;
        }
        Ok(left)
    }
    fn parse_refined(&mut self) -> Result<Expr> {
        let focus = self.parse_sub()?;
        if self.peek_tok() == Some(&Tok::Dot) {
            let mut path = vec![];
            while self.eat(&Tok::Dot) {
                if path.len() >= MAX_DEPTH {
                    bail!("too many dotted attribute steps");
                }
                path.push(self.parse_sub()?);
            }
            return Ok(Expr::Dotted(Box::new(focus), path));
        }
        Ok(if self.eat(&Tok::Colon) {
            let refinement = self.parse_refinement()?;
            Expr::Refined(Box::new(focus), refinement)
        } else {
            focus
        })
    }

    /// Consume the optional history supplement trailing a sub-expression. Only history
    /// supplements are implemented; every other filter is refused by name so
    /// the caller learns which construct is missing rather than reading a
    /// character-level parse error. A supplement covers the complete sub-expression
    /// including its unary operator, never a following refinement.
    fn parse_filters(&mut self, mut expr: Expr) -> Result<Expr> {
        if self.eat(&Tok::LFilter) {
            let supplement = self.parse_history_supplement()?;
            if !self.eat(&Tok::RFilter) {
                bail!(
                    "expected '}}}}' to close the history supplement {}",
                    self.pos_hint()
                );
            }
            expr = Expr::History(Box::new(expr), supplement);
        }
        Ok(expr)
    }

    fn parse_history_supplement(&mut self) -> Result<History> {
        if !self.eat(&Tok::Plus) {
            bail!("{UNSUPPORTED_FILTER} ({})", self.pos_hint());
        }
        let profile = match self.next() {
            Some(Spanned {
                tok: Tok::History(profile),
                ..
            }) => profile,
            Some(s) => bail!(
                "expected 'HISTORY' after '+' in a history supplement at position {}",
                s.pos
            ),
            None => bail!("unexpected end of expression; expected 'HISTORY' after '+'"),
        };
        // `HISTORY ( … )` names the association reference sets explicitly;
        // `HISTORY (*)` is the specification's spelling of HISTORY-MAX.
        if profile.is_empty() && self.peek_tok() == Some(&Tok::LParen) {
            self.idx += 1;
            self.enter()?;
            let inner = self.parse_or();
            self.exit();
            let inner = inner?;
            if !self.eat(&Tok::RParen) {
                bail!(
                    "expected ')' to close the history supplement {}",
                    self.pos_hint()
                );
            }
            return Ok(match inner {
                Expr::Wildcard => History::Max,
                other => History::Refsets(Box::new(other)),
            });
        }
        Ok(match profile.as_str() {
            "MIN" => History::Min,
            "MOD" => History::Mod,
            // A bare `HISTORY` is defined as equivalent to `HISTORY-MAX`.
            "MAX" | "" => History::Max,
            other => unreachable!("lexer rejects unknown history profile {other:?}"),
        })
    }
    /// ECL `subExpressionConstraint`: a unary focus followed by an optional supplement.
    fn parse_sub(&mut self) -> Result<Expr> {
        let focus = self.parse_focus()?;
        self.parse_filters(focus)
    }
    /// An optional focus operator applied to an atom or parenthesised expression.
    fn parse_focus(&mut self) -> Result<Expr> {
        let op = match self.peek_tok() {
            Some(Tok::DescOrSelf) => Some(Op::DescendantOrSelfOf),
            Some(Tok::Desc) => Some(Op::DescendantOf),
            Some(Tok::AncOrSelf) => Some(Op::AncestorOrSelfOf),
            Some(Tok::Anc) => Some(Op::AncestorOf),
            Some(Tok::Child) => Some(Op::ChildOf),
            Some(Tok::Parent) => Some(Op::ParentOf),
            Some(Tok::ChildOrSelf) => Some(Op::ChildOrSelfOf),
            Some(Tok::ParentOrSelf) => Some(Op::ParentOrSelfOf),
            Some(Tok::Member) => Some(Op::MemberOf),
            _ => None,
        };
        if op.is_some() {
            self.idx += 1;
        }
        let operand = if self.eat(&Tok::LParen) {
            self.enter()?;
            let expr = self.parse_or();
            self.exit();
            let expr = expr?;
            if !self.eat(&Tok::RParen) {
                bail!("expected ')' {}", self.pos_hint());
            }
            expr
        } else {
            self.parse_atom()?
        };
        match op {
            Some(o) => Ok(Expr::Op(o, Box::new(operand))),
            None => Ok(operand),
        }
    }
    fn parse_atom(&mut self) -> Result<Expr> {
        match self.next() {
            Some(Spanned { tok: Tok::Star, .. }) => Ok(Expr::Wildcard),
            Some(Spanned {
                tok: Tok::Sctid(s, term),
                ..
            }) => {
                if self.strict
                    && (!crate::sctid::is_valid_sctid(&s)
                        || s.starts_with('0')
                        || !matches!(&s[s.len() - 3..s.len() - 1], "00" | "10"))
                {
                    bail!("invalid SNOMED CT concept identifier {s}");
                }
                Ok(Expr::Concept(s, term))
            }
            Some(s) => bail!("expected a concept id or '*' at position {}", s.pos),
            None => bail!("unexpected end of expression; expected a concept id or '*'"),
        }
    }

    fn parse_refinement(&mut self) -> Result<Refinement> {
        let mut terms = vec![self.parse_refine_and()?];
        while self.eat(&Tok::Or) {
            ensure_chain_capacity(terms.len())?;
            terms.push(self.parse_refine_and()?);
        }
        Ok(balance_refinement(false, terms))
    }
    fn parse_refine_and(&mut self) -> Result<Refinement> {
        let mut terms = vec![self.parse_refine_atom()?];
        while self.eat(&Tok::Comma) || self.eat(&Tok::And) {
            ensure_chain_capacity(terms.len())?;
            terms.push(self.parse_refine_atom()?);
        }
        Ok(balance_refinement(true, terms))
    }
    fn parse_refine_atom(&mut self) -> Result<Refinement> {
        if let Some(&Tok::Cardinality(min, max)) = self.peek_tok() {
            self.idx += 1;
            let inner = self.parse_attribute_or_group()?;
            return Ok(Refinement::Cardinality {
                min,
                max,
                inner: Box::new(inner),
            });
        }
        self.parse_attribute_or_group()
    }

    fn parse_attribute_or_group(&mut self) -> Result<Refinement> {
        if self.eat(&Tok::LBrace) {
            self.enter()?;
            let inner = self.parse_refinement();
            self.exit();
            let inner = inner?;
            if !self.eat(&Tok::RBrace) {
                bail!("expected '}}' to close attribute group {}", self.pos_hint());
            }
            return Ok(Refinement::Group(Box::new(inner)));
        }
        let attr = self.parse_sub()?;
        let negate = match self.peek_tok() {
            Some(Tok::Eq) => {
                self.idx += 1;
                false
            }
            Some(Tok::NotEq) => {
                self.idx += 1;
                true
            }
            _ => bail!(
                "expected '=' or '!=' in attribute constraint {}",
                self.pos_hint()
            ),
        };
        let value = self.parse_sub()?;
        Ok(Refinement::Attr {
            attr: Box::new(attr),
            negate,
            value: Box::new(value),
        })
    }
}

fn ensure_chain_capacity(current_len: usize) -> Result<()> {
    if current_len >= MAX_CHAIN_TERMS {
        bail!("ECL expression has too many terms in one chain (max {MAX_CHAIN_TERMS})");
    }
    Ok(())
}

/// Build a binary AST with logarithmic rather than left-linear depth. `AND`
/// and `OR` are associative set operations, so pairing adjacent operands does
/// not change their meaning or order.
fn balance_expr(op: BoolOp, mut terms: Vec<Expr>) -> Expr {
    debug_assert!(!terms.is_empty());
    while terms.len() > 1 {
        let mut next = Vec::with_capacity(terms.len().div_ceil(2));
        let mut iter = terms.into_iter();
        while let Some(left) = iter.next() {
            if let Some(right) = iter.next() {
                next.push(Expr::Bool(op, Box::new(left), Box::new(right)));
            } else {
                next.push(left);
            }
        }
        terms = next;
    }
    terms.pop().expect("non-empty expression terms")
}

fn balance_refinement(and: bool, mut terms: Vec<Refinement>) -> Refinement {
    debug_assert!(!terms.is_empty());
    while terms.len() > 1 {
        let mut next = Vec::with_capacity(terms.len().div_ceil(2));
        let mut iter = terms.into_iter();
        while let Some(left) = iter.next() {
            if let Some(right) = iter.next() {
                let combined = if and {
                    Refinement::And(Box::new(left), Box::new(right))
                } else {
                    Refinement::Or(Box::new(left), Box::new(right))
                };
                next.push(combined);
            } else {
                next.push(left);
            }
        }
        terms = next;
    }
    terms.pop().expect("non-empty refinement terms")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expr_depth(expr: &Expr) -> usize {
        match expr {
            Expr::Wildcard | Expr::Concept(_, _) => 1,
            Expr::Op(_, inner) => 1 + expr_depth(inner),
            Expr::Dotted(inner, path) => {
                1 + expr_depth(inner).max(path.iter().map(expr_depth).max().unwrap_or_default())
            }
            Expr::Bool(_, left, right) => 1 + expr_depth(left).max(expr_depth(right)),
            Expr::Refined(focus, refinement) => {
                1 + expr_depth(focus).max(refinement_depth(refinement))
            }
            Expr::History(inner, History::Refsets(refsets)) => {
                1 + expr_depth(inner).max(expr_depth(refsets))
            }
            Expr::History(inner, _) => 1 + expr_depth(inner),
        }
    }

    fn refinement_depth(refinement: &Refinement) -> usize {
        match refinement {
            Refinement::Attr { attr, value, .. } => 1 + expr_depth(attr).max(expr_depth(value)),
            Refinement::And(left, right) | Refinement::Or(left, right) => {
                1 + refinement_depth(left).max(refinement_depth(right))
            }
            Refinement::Group(inner) | Refinement::Cardinality { inner, .. } => {
                1 + refinement_depth(inner)
            }
        }
    }

    #[test]
    fn bare_concept() {
        assert_eq!(
            parse("73211009").unwrap(),
            Expr::Concept("73211009".into(), None)
        );
        // The term annotation is retained, not dropped (R69).
        assert_eq!(
            parse("73211009 |Diabetes|").unwrap(),
            Expr::Concept("73211009".into(), Some("Diabetes".into()))
        );
    }

    #[test]
    fn descendant_or_self() {
        assert_eq!(
            parse("<<73211009").unwrap(),
            Expr::Op(
                Op::DescendantOrSelfOf,
                Box::new(Expr::Concept("73211009".into(), None))
            )
        );
    }

    #[test]
    fn boolean_precedence_and_over_or() {
        // a OR b AND c  =>  a OR (b AND c)
        let e = parse("1 OR 2 AND 3").unwrap();
        assert_eq!(
            e,
            Expr::Bool(
                BoolOp::Or,
                Box::new(Expr::Concept("1".into(), None)),
                Box::new(Expr::Bool(
                    BoolOp::And,
                    Box::new(Expr::Concept("2".into(), None)),
                    Box::new(Expr::Concept("3".into(), None)),
                )),
            )
        );
    }

    #[test]
    fn parens_group() {
        let e = parse("(1 OR 2) MINUS 3").unwrap();
        assert_eq!(
            e,
            Expr::Bool(
                BoolOp::Minus,
                Box::new(Expr::Bool(
                    BoolOp::Or,
                    Box::new(Expr::Concept("1".into(), None)),
                    Box::new(Expr::Concept("2".into(), None)),
                )),
                Box::new(Expr::Concept("3".into(), None)),
            )
        );
    }

    #[test]
    fn refinement_attr() {
        let e = parse("<<404684003 : 363698007 = <<39057004").unwrap();
        match e {
            Expr::Refined(
                focus,
                Refinement::Attr {
                    attr,
                    negate,
                    value,
                },
            ) => {
                assert_eq!(
                    *focus,
                    Expr::Op(
                        Op::DescendantOrSelfOf,
                        Box::new(Expr::Concept("404684003".into(), None))
                    )
                );
                assert_eq!(*attr, Expr::Concept("363698007".into(), None));
                assert!(!negate);
                assert_eq!(
                    *value,
                    Expr::Op(
                        Op::DescendantOrSelfOf,
                        Box::new(Expr::Concept("39057004".into(), None))
                    )
                );
            }
            other => panic!("expected refined attr, got {other:?}"),
        }
    }

    #[test]
    fn refinement_conjunction_and_group() {
        assert!(parse("<<1 : 2 = 3, 4 = 5").is_ok());
        assert!(parse("<<1 : { 2 = 3, 4 = 5 }").is_ok());
        assert!(parse("<<1 : 2 != 3").is_ok());
    }

    #[test]
    fn refinement_binds_to_nearest_focus() {
        // `A OR B : r`  =>  `A OR (B : r)`
        let e = parse("1 OR <<2 : 3 = 4").unwrap();
        match e {
            Expr::Bool(BoolOp::Or, left, right) => {
                assert_eq!(*left, Expr::Concept("1".into(), None));
                assert!(matches!(*right, Expr::Refined(_, _)));
            }
            other => panic!("expected top-level OR, got {other:?}"),
        }
    }

    #[test]
    fn history_supplement_profiles() {
        let history = |s: &str| match parse(s).unwrap() {
            Expr::History(inner, supplement) => {
                assert_eq!(*inner, Expr::Concept("1".into(), None));
                supplement
            }
            other => panic!("expected a history supplement, got {other:?}"),
        };
        assert_eq!(history("1 {{ + HISTORY-MIN }}"), History::Min);
        assert_eq!(history("1 {{ + HISTORY-MOD }}"), History::Mod);
        assert_eq!(history("1 {{ + HISTORY-MAX }}"), History::Max);
        // A bare `HISTORY`, and `HISTORY (*)`, are both defined as HISTORY-MAX.
        assert_eq!(history("1 {{ + HISTORY }}"), History::Max);
        assert_eq!(history("1 {{ + HISTORY (*) }}"), History::Max);
        assert_eq!(
            history("1 {{ + HISTORY (900000000000527005) }}"),
            History::Refsets(Box::new(Expr::Concept("900000000000527005".into(), None)))
        );
    }

    #[test]
    fn history_supplement_binds_to_the_nearest_focus() {
        // Like a refinement: `A OR B {{ … }}` supplements B alone.
        match parse("1 OR 2 {{ + HISTORY }}").unwrap() {
            Expr::Bool(BoolOp::Or, left, right) => {
                assert_eq!(*left, Expr::Concept("1".into(), None));
                assert!(matches!(*right, Expr::History(_, History::Max)));
            }
            other => panic!("expected a top-level OR, got {other:?}"),
        }
        // Parenthesised, it covers the whole expression.
        assert!(matches!(
            parse("(1 OR 2) {{ + HISTORY }}").unwrap(),
            Expr::History(_, History::Max)
        ));
        // A whole refinement must be parenthesised to be supplemented.
        assert!(matches!(
            parse("(<<1 : 2 = 3) {{ + HISTORY-MOD }}").unwrap(),
            Expr::History(_, History::Mod)
        ));
    }

    #[test]
    fn history_supplements_bind_inside_refinements() {
        // Normative ECL subExpressionConstraint includes historySupplement;
        // both eclAttributeName and an attribute value use that production.
        // https://docs.snomed.org/snomed-ct-specifications/snomed-ct-expression-constraint-language/design/5-syntax-specification
        for (expression, explicit) in [
            (
                "<<1 : 2 = 3 {{ + HISTORY-MOD }}",
                "<<1 : 2 = (3 {{ + HISTORY-MOD }})",
            ),
            (
                "<<1 {{ + HISTORY-MOD }} : 2 = 3",
                "(<<1 {{ + HISTORY-MOD }}) : 2 = 3",
            ),
            (
                "<<1 : 2 {{ + HISTORY-MOD }} = 3",
                "<<1 : (2 {{ + HISTORY-MOD }}) = 3",
            ),
            (
                "<<1 : 2 = 3 {{ + HISTORY-MOD }}, 4 = 5",
                "<<1 : 2 = (3 {{ + HISTORY-MOD }}), 4 = 5",
            ),
            (
                "<<1 : { 2 != <<(3 OR 4) {{ + HISTORY-MOD }} }",
                "<<1 : { 2 != ((<<(3 OR 4)) {{ + HISTORY-MOD }}) }",
            ),
        ] {
            assert_eq!(
                parse(expression).unwrap(),
                parse(explicit).unwrap(),
                "{expression}"
            );
        }
        assert_eq!(
            parse("<<1 : 2 = 3 {{ + HISTORY-MOD }}").unwrap(),
            Expr::Refined(
                Box::new(Expr::Op(
                    Op::DescendantOrSelfOf,
                    Box::new(Expr::Concept("1".into(), None))
                )),
                Refinement::Attr {
                    attr: Box::new(Expr::Concept("2".into(), None)),
                    negate: false,
                    value: Box::new(Expr::History(
                        Box::new(Expr::Concept("3".into(), None)),
                        History::Mod
                    )),
                }
            )
        );
    }

    #[test]
    fn history_supplements_wrap_unary_operators_unless_parenthesised_inside() {
        assert_eq!(
            parse("<<(1 OR 2) {{ + HISTORY-MOD }}").unwrap(),
            Expr::History(Box::new(parse("<<(1 OR 2)").unwrap()), History::Mod)
        );
        assert_eq!(
            parse("<<(1 {{ + HISTORY-MOD }})").unwrap(),
            Expr::Op(
                Op::DescendantOrSelfOf,
                Box::new(parse("1 {{ + HISTORY-MOD }}").unwrap())
            )
        );
    }

    #[test]
    fn history_requires_a_subexpression_and_only_one_suffix() {
        for expression in [
            "1 {{ + HISTORY }} {{ + HISTORY }}",
            "<<1 : { 2 = 3 } {{ + HISTORY }}",
            "<<1 : 2 = 3 {{ + HISTORY }} {{ + HISTORY }}",
        ] {
            assert!(parse(expression).is_err(), "{expression}");
        }
        assert!(parse("(1 {{ + HISTORY }}) {{ + HISTORY }}").is_ok());
        // Repeated suffixes must not build an unbounded linear History AST.
        let expression = format!("1{}", " {{ + HISTORY }}".repeat(10_000));
        assert!(parse(&expression).is_err());
    }

    #[test]
    fn unimplemented_filters_name_the_construct() {
        let error = parse("1 {{ 900000000000527005 }}").unwrap_err().to_string();
        assert!(error.contains("unsupported ECL construct"), "{error}");
        assert!(error.contains("history supplements"), "{error}");
    }

    #[test]
    fn errors_are_clear() {
        assert!(parse("").is_err());
        assert!(parse("<<").is_err());
        assert!(parse("1 :").is_err());
        assert!(parse("1 : 2 3").is_err()); // missing '='
        assert!(parse("(1 OR 2").is_err()); // unclosed paren
    }

    #[test]
    fn deeply_nested_parens_are_rejected_not_stack_overflowed() {
        // A pathological input designed to overflow the recursive-descent
        // parser's stack; must return a clean error instead of aborting.
        let expr = format!("{}1{}", "(".repeat(100_000), ")".repeat(100_000));
        let error = parse(&expr).unwrap_err().to_string();
        assert!(error.contains("nested too deeply"), "{error}");
    }

    #[test]
    fn deeply_nested_attribute_groups_are_rejected_not_stack_overflowed() {
        let expr = format!("1 : {}2 = 3{}", "{ ".repeat(100_000), " }".repeat(100_000));
        let error = parse(&expr).unwrap_err().to_string();
        assert!(error.contains("nested too deeply"), "{error}");
    }

    #[test]
    fn nesting_depth_boundary() {
        let expr = format!("{}1{}", "(".repeat(MAX_DEPTH), ")".repeat(MAX_DEPTH));
        assert!(parse(&expr).is_ok());

        let expr = format!(
            "{}1{}",
            "(".repeat(MAX_DEPTH + 1),
            ")".repeat(MAX_DEPTH + 1)
        );
        let error = parse(&expr).unwrap_err().to_string();
        assert!(error.contains("nested too deeply"), "{error}");
    }

    #[test]
    fn long_flat_boolean_chain_is_balanced_and_bounded() {
        let accepted = std::iter::repeat_n("1", MAX_CHAIN_TERMS)
            .collect::<Vec<_>>()
            .join(" OR ");
        let parsed = parse(&accepted).unwrap();
        assert!(expr_depth(&parsed) < 32);

        let rejected = format!("{accepted} OR 1");
        let error = parse(&rejected).unwrap_err().to_string();
        assert!(error.contains("too many terms"), "{error}");
    }

    #[test]
    fn long_flat_refinement_chain_is_balanced_and_bounded() {
        let terms = std::iter::repeat_n("2 = 3", MAX_CHAIN_TERMS)
            .collect::<Vec<_>>()
            .join(", ");
        let parsed = parse(&format!("1 : {terms}")).unwrap();
        assert!(expr_depth(&parsed) < 32);

        let error = parse(&format!("1 : {terms}, 2 = 3"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("too many terms"), "{error}");
    }

    #[test]
    fn repeated_minus_chain_is_bounded() {
        let accepted = std::iter::repeat_n("1", MAX_DEPTH)
            .collect::<Vec<_>>()
            .join(" MINUS ");
        assert!(parse(&accepted).is_ok());

        let error = parse(&format!("{accepted} MINUS 1"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("too many MINUS terms"), "{error}");
    }
}
