// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! SNOMED CT Compositional Grammar (SCG) syntax, independent of a release.
//!
//! [`parse`] checks structure and concept identifiers. Terms are supplied by
//! the caller and may be wrong. A parsed expression carries no assurance of
//! membership, clinical meaning or compliance with the concept model.
//!
//! ```
//! use sct_rs::scg;
//!
//! let code = scg::parse("182201002 |Hip joint| : 272741003 = 24028007 |Right|")?;
//! assert_eq!(code.body().focus[0].id, "182201002");
//! assert_eq!(code.compact(), "182201002|Hip joint|:272741003=24028007|Right|");
//! assert_eq!(scg::parse(&code.pretty())?, code);
//! # Ok::<(), scg::ParseError>(())
//! ```

mod format;
mod parse;
#[cfg(test)]
mod tests;

pub use parse::{parse, ParseError};
use serde::Serialize;

/// Maximum UTF-8 input size, including whitespace.
pub const MAX_BYTES: usize = 64 * 1024;
/// Maximum number of nested parenthesised attribute values.
pub const MAX_DEPTH: usize = 16;

pub(crate) fn check_input_size(bytes: usize) -> Result<(), ParseError> {
    if bytes > MAX_BYTES {
        return Err(ParseError {
            offset: MAX_BYTES,
            message: "expression exceeds 65536 bytes",
        });
    }
    Ok(())
}

fn unsafe_char(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Also applied to database terms before building a verified FHIR display.
pub(crate) fn is_term(term: &str) -> bool {
    !term.trim().is_empty() && !term.contains('|') && !term.chars().any(unsafe_char)
}

/// A parsed expression. Only the parser can construct a printable expression:
/// callers cannot insert unchecked identifiers or term delimiters into it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Expression {
    definition_status: Option<DefinitionStatus>,
    #[serde(flatten)]
    body: SubExpression,
}

impl Expression {
    /// The explicit prefix, retaining the distinction between omission and `===`.
    pub fn definition_status(&self) -> Option<DefinitionStatus> {
        self.definition_status
    }

    /// Focus concepts and their refinements, in source order.
    pub fn body(&self) -> &SubExpression {
        &self.body
    }
}

/// The optional status prefix on the outermost expression.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DefinitionStatus {
    /// `===`
    EquivalentTo,
    /// `<<<`
    SubtypeOf,
}

/// An expression body. Explicit groups stay separate, even for one attribute.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SubExpression {
    pub focus: Vec<ConceptRef>,
    pub ungrouped: Vec<Attribute>,
    pub groups: Vec<Vec<Attribute>>,
}

/// A check-digit-valid concept SCTID with an optional, unverified annotation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ConceptRef {
    pub id: String,
    pub term: Option<String>,
}

/// A relationship type and its supplied value.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Attribute {
    pub name: ConceptRef,
    #[serde(flatten)]
    pub value: Value,
}

/// Concrete numbers retain their spelling without the `#` prefix. Strings
/// contain decoded quotes and backslashes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Value {
    Concept(ConceptRef),
    Nested(Box<SubExpression>),
    Number(String),
    String(String),
    Boolean(bool),
}
