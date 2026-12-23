// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Inspect one SNOMED CT axiom in OWL functional syntax, without a release.
//! This checks a subset of syntax, not logical entailment or model validity.
//!
//! ```
//! let axiom = sct_rs::owl::parse("SubClassOf(:404684003 :138875005)")?;
//! assert_eq!(sct_rs::owl::parse(&axiom.pretty())?, axiom);
//! # Ok::<(), sct_rs::owl::ParseError>(())
//! ```

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The axiom reference set. The ontology reference set shares its RF2 file.
pub const AXIOM_REFSET: &str = "733073007";
/// Maximum UTF-8 input size, including whitespace.
pub const MAX_BYTES: usize = 64 * 1024;
/// Maximum number of nested calls, including the axiom itself.
pub const MAX_DEPTH: usize = 16;

/// The byte offset of the offending token, or zero for a member-level error.
/// Diagnostics never echo unchecked expression text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseError {
    pub offset: usize,
    pub message: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OWL error at byte {}: {}", self.offset, self.message)
    }
}

impl std::error::Error for ParseError {}

type Result<T> = std::result::Result<T, ParseError>;

/// A complete, checked tree. Only the parser can construct a printable axiom.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Axiom(Node);

/// Operands retain their original order, including both sides of a general
/// concept inclusion. Literal text includes quotes, escapes and any datatype.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Node {
    Concept {
        id: String,
    },
    Literal {
        literal: String,
    },
    Call {
        operator: String,
        arguments: Vec<Node>,
    },
}

impl Axiom {
    pub fn root(&self) -> &Node {
        &self.0
    }

    /// All referenced concepts, including property identifiers.
    pub fn concept_ids(&self) -> BTreeSet<&str> {
        let mut ids = BTreeSet::new();
        self.0.collect_ids(&mut ids);
        ids
    }

    /// Check the named side of an RF2 axiom. A general concept inclusion
    /// has a complex left side and names the referenced concept on the right.
    fn defines(&self, id: &str) -> bool {
        let Node::Call {
            operator,
            arguments,
        } = self.root()
        else {
            return false;
        };
        let named = |node: &Node| matches!(node, Node::Concept { id: name } if name == id);
        match operator.as_str() {
            "EquivalentClasses" => arguments.iter().any(named),
            "SubClassOf" | "SubObjectPropertyOf" if matches!(arguments[0], Node::Call { .. }) => {
                named(&arguments[1])
            }
            _ => named(&arguments[0]),
        }
    }

    /// Indented functional syntax. The parser's size limit still applies
    /// when reading the expanded text back in.
    pub fn pretty(&self) -> String {
        self.pretty_with_terms(&BTreeMap::new())
    }

    /// Human display only. Pipe-delimited annotations are outside OWL syntax.
    /// Omit a label if it could break its delimiters or introduce a new line.
    pub fn pretty_with_terms(&self, terms: &BTreeMap<String, String>) -> String {
        let mut out = String::new();
        self.0.render(&mut out, terms, 0);
        out
    }
}

impl crate::schema::OwlExpressionMember {
    /// Parse an axiom and check its named side against the RF2 envelope.
    /// Callers select active or inactive members before parsing.
    pub fn parse_axiom(&self) -> Result<Axiom> {
        if self.refset_id != AXIOM_REFSET {
            return Err(ParseError {
                offset: 0,
                message: "expected an OWL axiom member",
            });
        }
        let axiom = parse(&self.owl_expression)?;
        if !axiom.defines(&self.referenced_component_id) {
            return Err(ParseError {
                offset: 0,
                message: "axiom does not name the referenced concept in the expected position",
            });
        }
        Ok(axiom)
    }
}

impl Node {
    fn is_class(&self) -> bool {
        match self {
            Self::Concept { .. } => true,
            Self::Literal { .. } => false,
            Self::Call { operator, .. } => matches!(
                operator.as_str(),
                "ObjectSomeValuesFrom" | "ObjectIntersectionOf" | "DataHasValue"
            ),
        }
    }

    fn collect_ids<'a>(&'a self, ids: &mut BTreeSet<&'a str>) {
        match self {
            Self::Concept { id } => {
                ids.insert(id);
            }
            Self::Literal { .. } => {}
            Self::Call { arguments, .. } => {
                for arg in arguments {
                    arg.collect_ids(ids);
                }
            }
        }
    }

    fn render(&self, out: &mut String, terms: &BTreeMap<String, String>, depth: usize) {
        match self {
            Self::Concept { id } => {
                out.push(':');
                out.push_str(id);
                if let Some(term) = terms.get(id).filter(|term| crate::scg::is_term(term)) {
                    out.push_str(" |");
                    out.push_str(term);
                    out.push('|');
                }
            }
            Self::Literal { literal } => out.push_str(literal),
            Self::Call {
                operator,
                arguments,
            } => {
                out.push_str(operator);
                out.push('(');
                let multiline = arguments.len() > 2
                    || arguments.iter().any(|arg| matches!(arg, Self::Call { .. }));
                for (i, arg) in arguments.iter().enumerate() {
                    if multiline {
                        out.push('\n');
                        out.push_str(&"  ".repeat(depth + 1));
                    } else if i > 0 {
                        out.push(' ');
                    }
                    arg.render(out, terms, depth + 1);
                }
                if multiline {
                    out.push('\n');
                    out.push_str(&"  ".repeat(depth));
                }
                out.push(')');
            }
        }
    }
}

/// Parse exactly one axiom with `:SCTID` references. Refuse unknown
/// constructors, wrong operand positions, trailing input and excessive nesting.
pub fn parse(input: &str) -> Result<Axiom> {
    if input.len() > MAX_BYTES {
        return Err(ParseError {
            offset: MAX_BYTES,
            message: "axiom exceeds 65536 bytes",
        });
    }
    let mut parser = Parser {
        len: input.len(),
        rest: input,
    };
    parser.space();
    let root = parser.call(0)?;
    parser.space();
    if !parser.rest.is_empty() {
        return Err(parser.error("trailing input after axiom"));
    }
    Ok(Axiom(root))
}

struct Parser<'a> {
    len: usize,
    rest: &'a str,
}

impl Parser<'_> {
    fn error(&self, message: &'static str) -> ParseError {
        ParseError {
            offset: self.len - self.rest.len(),
            message,
        }
    }

    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\n', '\r', '\t']);
    }

    fn call(&mut self, depth: usize) -> Result<Node> {
        if depth >= MAX_DEPTH {
            return Err(self.error("nesting exceeds 16 levels"));
        }
        let offset = self.len - self.rest.len();
        let end = self
            .rest
            .bytes()
            .take_while(u8::is_ascii_alphabetic)
            .count();
        if end == 0 {
            return Err(self.error("expected a constructor"));
        }
        let operator = &self.rest[..end];
        self.rest = &self.rest[end..];
        self.space();
        self.rest = self
            .rest
            .strip_prefix('(')
            .ok_or_else(|| self.error("expected '(' after constructor"))?;
        let mut arguments = Vec::new();
        self.space();
        while !self.rest.starts_with(')') {
            let node = if let Some(rest) = self.rest.strip_prefix(':') {
                let len = rest.bytes().take_while(u8::is_ascii_digit).count();
                let (id, tail) = rest.split_at(len);
                if !crate::sctid::is_concept_id(id) {
                    return Err(self.error("invalid concept identifier"));
                }
                self.rest = tail;
                Node::Concept { id: id.to_owned() }
            } else if self.rest.starts_with('"') {
                self.literal()?
            } else {
                self.call(depth + 1)?
            };
            // A closing parenthesis separates tokens even without whitespace.
            // This occurs between adjacent restrictions in published RF2.
            let closed_call = matches!(node, Node::Call { .. });
            arguments.push(node);
            let before = self.rest.len();
            self.space();
            if !closed_call && !self.rest.starts_with(')') && self.rest.len() == before {
                return Err(self.error("expected space or ')' after operand"));
            }
        }
        self.rest = &self.rest[1..];
        check_call(operator, &arguments, depth == 0, offset)?;
        Ok(Node::Call {
            operator: operator.to_owned(),
            arguments,
        })
    }

    fn literal(&mut self) -> Result<Node> {
        let start = self.rest;
        let mut chars = start[1..].chars();
        loop {
            match chars.next() {
                None => return Err(self.error("unterminated literal")),
                Some('"') => break,
                Some('\\') => {
                    if !matches!(chars.next(), Some('"' | '\\')) {
                        return Err(self.error("invalid escape in literal"));
                    }
                }
                Some(c) if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => {
                    return Err(self.error("invalid character in literal"));
                }
                Some(_) => {}
            }
        }
        self.rest = chars.as_str();
        if let Some(rest) = self.rest.strip_prefix("^^xsd:") {
            let end = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
            if !matches!(&rest[..end], "decimal" | "integer" | "string" | "boolean") {
                return Err(self.error("unsupported datatype"));
            }
            self.rest = &rest[end..];
        }
        Ok(Node::Literal {
            literal: start[..start.len() - self.rest.len()].to_owned(),
        })
    }
}

fn check_call(operator: &str, args: &[Node], root: bool, offset: usize) -> Result<()> {
    use Node::{Call, Concept, Literal};
    let valid = match (root, operator) {
        (true, "SubClassOf") => args.len() == 2 && args.iter().all(Node::is_class),
        (true, "EquivalentClasses") | (false, "ObjectIntersectionOf") => {
            args.len() >= 2 && args.iter().all(Node::is_class)
        }
        (false, "ObjectSomeValuesFrom") => {
            matches!(args, [Concept { .. }, value] if value.is_class())
        }
        (false, "DataHasValue") => matches!(args, [Concept { .. }, Literal { .. }]),
        (false, "ObjectPropertyChain") => {
            args.len() >= 2 && args.iter().all(|arg| matches!(arg, Concept { .. }))
        }
        (true, "SubObjectPropertyOf") => match args {
            [Concept { .. }, Concept { .. }] => true,
            [Call { operator, .. }, Concept { .. }] => operator == "ObjectPropertyChain",
            _ => false,
        },
        (true, "SubDataPropertyOf" | "SubAnnotationPropertyOf") => {
            matches!(args, [Concept { .. }, Concept { .. }])
        }
        (true, "TransitiveObjectProperty" | "ReflexiveObjectProperty") => {
            matches!(args, [Concept { .. }])
        }
        _ => {
            return Err(ParseError {
                offset,
                message: "unsupported or misplaced constructor",
            })
        }
    };
    if !valid {
        return Err(ParseError {
            offset,
            message: "invalid constructor operands",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // SNOMED International, OWL Guide, OWL expression reference set, table 4-3.
    // Check direction as well as round-tripping: a GCI names its subject last.
    #[test]
    fn published_examples_keep_named_sides_and_role_groups() {
        for (source, subject, other) in [
            ("SubClassOf(:404684003 :138875005)", "404684003", "138875005"),
            ("SubObjectPropertyOf(:774081006 :733928003)", "774081006", "733928003"),
            ("EquivalentClasses(:90708001 ObjectIntersectionOf(:64572001 ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:363698007 :64033007))))", "90708001", "64033007"),
            ("SubClassOf(ObjectIntersectionOf(:64859006 ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:255234002 :387713003)) ObjectSomeValuesFrom(:609096000 ObjectSomeValuesFrom(:363698007 :272673000))) :703264005)", "703264005", "64859006"),
        ] {
            let axiom = parse(source).unwrap();
            assert!(axiom.defines(subject));
            assert!(!axiom.defines(other));
            assert!(axiom.concept_ids().contains(other));
            assert_eq!(parse(&axiom.pretty()).unwrap(), axiom);
        }
        let axiom =
            parse("SubClassOf(:22298006 ObjectSomeValuesFrom(:363698007 :74281007))").unwrap();
        assert_eq!(
            axiom.pretty(),
            "SubClassOf(\n  :22298006\n  ObjectSomeValuesFrom(:363698007 :74281007)\n)"
        );
        let labels = BTreeMap::from([
            ("22298006".into(), "Myocardial infarction".into()),
            ("363698007".into(), "Finding site| :73211009 |".into()),
            ("74281007".into(), "One\nTwo".into()),
        ]);
        assert_eq!(
            axiom.pretty_with_terms(&labels),
            axiom
                .pretty()
                .replace(":22298006", ":22298006 |Myocardial infarction|")
        );
        let adjacent = "SubClassOf(:22298006 ObjectIntersectionOf(ObjectSomeValuesFrom(:363698007 :74281007)ObjectSomeValuesFrom(:116676008 :55641003)))";
        assert_eq!(
            parse(adjacent).unwrap(),
            parse(&adjacent.replace(")Object", ") Object")).unwrap()
        );
    }

    #[test]
    fn property_axioms_keep_their_operand_order() {
        for expression in [
            "SubObjectPropertyOf(ObjectPropertyChain(:127489000 :738774007) :127489000)",
            "TransitiveObjectProperty(:774081006)",
            "ReflexiveObjectProperty(:774081006)",
            "SubDataPropertyOf(:363698007 :410662002)",
            "SubAnnotationPropertyOf(:363698007 :410662002)",
        ] {
            let axiom = parse(expression).unwrap();
            assert_eq!(parse(&axiom.pretty()).unwrap(), axiom);
        }
    }

    #[test]
    fn literals_keep_escapes_and_numeric_spelling() {
        for literal in [
            r#""001.230"^^xsd:decimal"#,
            r#""-15"^^xsd:integer"#,
            r#""µg ) :73211009 \"a\" \\"^^xsd:string"#,
        ] {
            let restriction = format!("DataHasValue(:363698007 {literal})");
            let axiom = parse(&format!("SubClassOf(:22298006 {restriction})")).unwrap();
            assert!(axiom.pretty().contains(&restriction));
            assert_eq!(parse(&axiom.pretty()).unwrap(), axiom);
            assert_eq!(
                axiom.concept_ids(),
                BTreeSet::from(["22298006", "363698007"])
            );
        }
    }

    #[test]
    fn rejects_partial_wrongly_nested_and_unsafe_input() {
        for input in [
            "",
            "SubClassOf(:404684003 :138875005",
            "SubClassOf(:404684003 :138875005))",
            "SubClassOf(:404684003 :138875005) SubClassOf(:404684003 :138875005)",
            "SubClassOf(:404684003:138875005)",
            "SubClassOf(:404684003 :138875006)",
            "SubClassOf(:404684003 :١٣٨٨٧٥٠٠٥)",
            "EquivalentClasses(:22298006)",
            "ObjectSomeValuesFrom(:363698007 :74281007)",
            "SubClassOf(:22298006 ObjectIntersectionOf(:404684003))",
            "SubClassOf(:22298006 SubClassOf(:404684003 :138875005))",
            "SubClassOf(:22298006 ObjectPropertyChain(:363698007 :74281007))",
            "SubClassOf(:22298006 Label(:404684003))",
            "SubClassOf(:22298006 DataHasValue(:363698007 :74281007))",
            "SubClassOf(:22298006 DataHasValue(:363698007 \"foo\nbar\"))",
            r#"SubClassOf(:22298006 DataHasValue(:363698007 "x"^^xsd:unknown))"#,
            r#"SubClassOf(:22298006 DataHasValue(:363698007 "\n"))"#,
            r#"SubClassOf(:22298006 DataHasValue(:363698007 "unterminated))"#,
        ] {
            assert!(parse(input).is_err(), "accepted {input:?}");
        }
        let input = "SubClassOf(:22298006 Unknown(:404684003))";
        let error = parse(input).unwrap_err();
        assert_eq!(error.offset, input.find("Unknown").unwrap());
        assert!(!error.to_string().contains("Unknown"));
    }

    #[test]
    fn byte_and_nesting_limits_are_inclusive() {
        let input = "SubClassOf(:404684003 :138875005)";
        let padded = input.to_owned() + &" ".repeat(MAX_BYTES - input.len());
        assert!(parse(&padded).is_ok());
        assert!(parse(&(padded + " ")).is_err());
        let nested = |levels| {
            format!(
                "SubClassOf(:22298006 {}:74281007{})",
                "ObjectSomeValuesFrom(:363698007 ".repeat(levels),
                ")".repeat(levels)
            )
        };
        assert!(parse(&nested(MAX_DEPTH - 1)).is_ok());
        assert!(parse(&nested(MAX_DEPTH)).is_err());
    }
}
