// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Render the parsed structure without reordering or regrouping attributes.

use super::{Attribute, ConceptRef, DefinitionStatus, Expression, SubExpression, Value};

impl Expression {
    /// Indent groups and nested expressions by two spaces per level.
    pub fn pretty(&self) -> String {
        Printer::render(self, true)
    }

    /// Remove optional whitespace and commas before groups. Keep annotations,
    /// explicit status, grouping and the exact spelling of concrete numbers.
    pub fn compact(&self) -> String {
        Printer::render(self, false)
    }
}

struct Printer {
    out: String,
    pretty: bool,
}

impl Printer {
    fn render(expression: &Expression, pretty: bool) -> String {
        let mut printer = Self {
            out: String::new(),
            pretty,
        };
        if let Some(status) = expression.definition_status {
            printer.out.push_str(match status {
                DefinitionStatus::EquivalentTo => "===",
                DefinitionStatus::SubtypeOf => "<<<",
            });
            if pretty {
                printer.out.push(' ');
            }
        }
        printer.body(&expression.body, 0);
        printer.out
    }

    fn line(&mut self, indent: usize) {
        if self.pretty {
            self.out.push('\n');
            self.out.extend(std::iter::repeat_n(' ', indent * 2));
        }
    }

    fn concept(&mut self, concept: &ConceptRef) {
        self.out.push_str(&concept.id);
        if let Some(term) = &concept.term {
            self.out.push_str(if self.pretty { " |" } else { "|" });
            self.out.push_str(term);
            self.out.push('|');
        }
    }

    fn body(&mut self, body: &SubExpression, indent: usize) {
        for (i, focus) in body.focus.iter().enumerate() {
            if i > 0 {
                self.out.push_str(if self.pretty { " + " } else { "+" });
            }
            self.concept(focus);
        }
        if body.ungrouped.is_empty() && body.groups.is_empty() {
            return;
        }
        self.out.push_str(if self.pretty { " :" } else { ":" });
        self.attributes(&body.ungrouped, indent + 1);
        for (i, group) in body.groups.iter().enumerate() {
            if self.pretty && (i > 0 || !body.ungrouped.is_empty()) {
                self.out.push(',');
            }
            self.line(indent + 1);
            self.out.push('{');
            self.attributes(group, indent + 2);
            self.line(indent + 1);
            self.out.push('}');
        }
    }

    fn attributes(&mut self, attributes: &[Attribute], indent: usize) {
        for (i, attribute) in attributes.iter().enumerate() {
            if i > 0 {
                self.out.push(',');
            }
            self.line(indent);
            self.concept(&attribute.name);
            self.out.push_str(if self.pretty { " = " } else { "=" });
            match &attribute.value {
                Value::Concept(concept) => self.concept(concept),
                Value::Nested(body) => {
                    self.out.push('(');
                    self.line(indent + 1);
                    self.body(body, indent + 1);
                    self.line(indent);
                    self.out.push(')');
                }
                Value::Number(number) => {
                    self.out.push('#');
                    self.out.push_str(number);
                }
                Value::String(text) => {
                    self.out.push('"');
                    for c in text.chars() {
                        if matches!(c, '"' | '\\') {
                            self.out.push('\\');
                        }
                        self.out.push(c);
                    }
                    self.out.push('"');
                }
                Value::Boolean(value) => self.out.push_str(if *value { "TRUE" } else { "FALSE" }),
            }
        }
    }
}
