// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Recursive descent over the SCG productions. Only parenthesised values
//! recurse. Delimiters in terms and quoted strings never reach the outer parser.

use super::{
    Attribute, ConceptRef, DefinitionStatus, Expression, SubExpression, Value, MAX_BYTES, MAX_DEPTH,
};
use std::fmt;

/// A zero-based UTF-8 byte offset and a diagnostic safe to print without
/// echoing any part of the submitted expression.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseError {
    pub offset: usize,
    pub message: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SCG error at byte {}: {}", self.offset, self.message)
    }
}

impl std::error::Error for ParseError {}

type Result<T> = std::result::Result<T, ParseError>;

/// Parse one complete expression, up to [`MAX_BYTES`] bytes and [`MAX_DEPTH`]
/// nested values. Terms and concrete strings must be printable on one line.
pub fn parse(input: &str) -> Result<Expression> {
    if input.len() > MAX_BYTES {
        return Err(ParseError {
            offset: MAX_BYTES,
            message: "expression exceeds 65536 bytes",
        });
    }
    let mut parser = Parser {
        len: input.len(),
        rest: input,
    };
    let definition_status = if parser.take("===") {
        Some(DefinitionStatus::EquivalentTo)
    } else if parser.take("<<<") {
        Some(DefinitionStatus::SubtypeOf)
    } else {
        None
    };
    let body = parser.body(0)?;
    parser.skip_space();
    if !parser.rest.is_empty() {
        return Err(parser.error("unexpected input after expression"));
    }
    Ok(Expression {
        definition_status,
        body,
    })
}

const SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

struct Parser<'a> {
    len: usize,
    rest: &'a str,
}

impl<'a> Parser<'a> {
    fn error(&self, message: &'static str) -> ParseError {
        ParseError {
            offset: self.len - self.rest.len(),
            message,
        }
    }

    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start_matches(SPACE);
    }

    // Always advance past inter-token whitespace, even on a failed match.
    // Inside a number, term or string, read from `rest` directly.
    fn take(&mut self, token: &str) -> bool {
        self.skip_space();
        if let Some(rest) = self.rest.strip_prefix(token) {
            self.rest = rest;
            true
        } else {
            false
        }
    }

    fn body(&mut self, depth: usize) -> Result<SubExpression> {
        let mut focus = vec![self.concept()?];
        while self.take("+") {
            focus.push(self.concept()?);
        }
        let mut ungrouped = Vec::new();
        let mut groups = Vec::new();
        if self.take(":") {
            loop {
                if self.take("{") {
                    let mut group = vec![self.attribute(depth)?];
                    while self.take(",") {
                        group.push(self.attribute(depth)?);
                    }
                    if !self.take("}") {
                        return Err(self.error("expected ',' or '}' in attribute group"));
                    }
                    groups.push(group);
                } else if groups.is_empty() {
                    ungrouped.push(self.attribute(depth)?);
                } else {
                    return Err(self.error("expected another attribute group"));
                }
                // A comma before a group is optional; between attributes it is required.
                if !self.take(",") && !self.rest.starts_with('{') {
                    break;
                }
            }
        }
        Ok(SubExpression {
            focus,
            ungrouped,
            groups,
        })
    }

    fn digits(&mut self) -> &'a str {
        let start = self.rest;
        self.rest = start.trim_start_matches(|c: char| c.is_ascii_digit());
        &start[..start.len() - self.rest.len()]
    }

    fn concept(&mut self) -> Result<ConceptRef> {
        self.skip_space();
        let invalid = self.error("expected a valid SNOMED CT concept identifier");
        let id = self.digits();
        if !crate::sctid::is_concept_id(id) {
            return Err(invalid);
        }
        let term = if self.take("|") {
            let Some((term, rest)) = self.rest.split_once('|') else {
                return Err(self.error("unterminated |term| annotation"));
            };
            let term = term.trim_matches(&SPACE[..]);
            if !super::is_term(term) {
                return Err(self.error("expected a non-empty single-line term"));
            }
            self.rest = rest;
            Some(term.to_owned())
        } else {
            None
        };
        Ok(ConceptRef {
            id: id.into(),
            term,
        })
    }

    fn attribute(&mut self, depth: usize) -> Result<Attribute> {
        let name = self.concept()?;
        if !self.take("=") {
            return Err(self.error("expected '=' after attribute name"));
        }
        let value = if self.take("(") {
            if depth >= MAX_DEPTH {
                return Err(self.error("expression exceeds 16 nested values"));
            }
            let body = self.body(depth + 1)?;
            if !self.take(")") {
                return Err(self.error("expected ')' after nested expression"));
            }
            Value::Nested(Box::new(body))
        } else if self.take("#") {
            Value::Number(self.number()?)
        } else if self.take("\"") {
            Value::String(self.string()?)
        } else if self.rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            Value::Boolean(self.boolean()?)
        } else {
            Value::Concept(self.concept()?)
        };
        Ok(Attribute { name, value })
    }

    fn boolean(&mut self) -> Result<bool> {
        let rest = self
            .rest
            .trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let word = &self.rest[..self.rest.len() - rest.len()];
        let value = if word.eq_ignore_ascii_case("true") {
            true
        } else if word.eq_ignore_ascii_case("false") {
            false
        } else {
            return Err(self.error("expected TRUE or FALSE"));
        };
        self.rest = rest;
        Ok(value)
    }

    fn number(&mut self) -> Result<String> {
        let start = self.rest;
        let invalid = self.error("expected an integer or decimal after '#'");
        if let Some(rest) = self.rest.strip_prefix(['-', '+']) {
            self.rest = rest;
        }
        let integer = self.digits();
        if integer.is_empty() || (integer.len() > 1 && integer.starts_with('0')) {
            return Err(invalid);
        }
        if let Some(rest) = self.rest.strip_prefix('.') {
            self.rest = rest;
            if self.digits().is_empty() {
                return Err(invalid);
            }
        }
        Ok(start[..start.len() - self.rest.len()].into())
    }

    fn string(&mut self) -> Result<String> {
        let mut value = String::new();
        while let Some(c) = self.rest.chars().next() {
            self.rest = &self.rest[c.len_utf8()..];
            match c {
                '"' if value.is_empty() => return Err(self.error("empty concrete string")),
                '"' => return Ok(value),
                '\\' => match self.rest.chars().next() {
                    Some(escaped @ ('\\' | '"')) => {
                        value.push(escaped);
                        self.rest = &self.rest[1..];
                    }
                    _ => return Err(self.error("only quotes and backslashes may be escaped")),
                },
                c if super::unsafe_char(c) => {
                    return Err(self.error("expected a single-line string"))
                }
                c => value.push(c),
            }
        }
        Err(self.error("unterminated concrete string"))
    }
}
