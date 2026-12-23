// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Read stated OWL axioms independently of the inferred relationship tables.

use super::{query_concept, Concept, SctError, Snomed};
use crate::owl::{self, Axiom};
use crate::provenance::{self, COMPANION_OWL};
use crate::schema::{OwlExpressionMember, OWL_SIDECAR_SCHEMA_VERSION};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// All active axiom members for a concept, in member ID order. An empty
/// list means no active members were found in the loaded Snapshot.
#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OwlDefinition {
    pub axioms: Vec<StatedAxiom>,
    /// Preferred terms for named concepts found in the same database.
    pub terms: BTreeMap<String, String>,
}

/// One RF2 member together with the result of interpreting its expression.
#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StatedAxiom {
    #[serde(flatten)]
    pub member: OwlExpressionMember,
    #[serde(flatten)]
    pub parsed: ParsedAxiom,
}

/// An unsupported expression stays visible alongside the other axioms.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ParsedAxiom {
    Parsed { axiom: Axiom },
    Unparsed { parse_error: String },
}

impl Snomed {
    /// Fetch one concept and its stated axioms in a single read snapshot.
    /// Returns `None` for an unknown concept and [`SctError::OwlUnavailable`]
    /// if the builder did not load the OWL companion.
    pub fn concept_with_owl(&self, id: &str) -> Result<Option<(Concept, OwlDefinition)>, SctError> {
        let tx = self.conn.unchecked_transaction().map_err(SctError::query)?;
        let Some(concept) = query_concept(&tx, id)? else {
            return Ok(None);
        };
        let source = provenance::read_sqlite(&tx).map_err(|source| SctError::Query {
            source: source.into_boxed_dyn_error(),
        })?;
        if source != self.provenance {
            return Err(SctError::query(std::io::Error::other(
                "database changed since open; reopen it before reading OWL axioms",
            )));
        }
        let definition = OwlDefinition::read(&tx, id, source.as_ref())?;
        tx.commit().map_err(SctError::query)?;
        Ok(Some((concept, definition)))
    }
}

impl OwlDefinition {
    /// The caller reads the concept and its provenance in this transaction.
    /// Interactive views can still show inferred relationships if OWL is absent.
    pub(crate) fn read(
        tx: &Transaction<'_>,
        id: &str,
        source: Option<&provenance::Provenance>,
    ) -> Result<Self, SctError> {
        let manifest = source
            .and_then(|p| p.companion(COMPANION_OWL))
            .filter(|m| m.schema_version == OWL_SIDECAR_SCHEMA_VERSION)
            .ok_or(SctError::OwlUnavailable)?;
        // A builder that only copied the header cannot attest to an import.
        let imported: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM metadata
                               WHERE key = 'owl_fingerprint' AND value = ?1)",
                [&manifest.content_fingerprint],
                |row| row.get(0),
            )
            .map_err(SctError::query)?;
        if !imported {
            return Err(SctError::OwlUnavailable);
        }
        definition(tx, id).map_err(SctError::query)
    }
}

fn definition(conn: &Connection, id: &str) -> rusqlite::Result<OwlDefinition> {
    let mut query = conn.prepare(
        "SELECT id, effective_time, module_id, owl_expression
         FROM owl_expression_members
         WHERE referenced_component_id = ?1 AND refset_id = ?2 AND active = 1
         ORDER BY id",
    )?;
    let mut axioms = Vec::new();
    let mut rows = query.query(params![id, owl::AXIOM_REFSET])?;
    while let Some(row) = rows.next()? {
        let member = OwlExpressionMember {
            id: row.get(0)?,
            effective_time: row.get(1)?,
            active: true,
            module_id: row.get(2)?,
            refset_id: owl::AXIOM_REFSET.into(),
            referenced_component_id: id.to_owned(),
            owl_expression: row.get(3)?,
        };
        let parsed = match member.parse_axiom() {
            Ok(axiom) => ParsedAxiom::Parsed { axiom },
            Err(error) => ParsedAxiom::Unparsed {
                parse_error: error.to_string(),
            },
        };
        axioms.push(StatedAxiom { member, parsed });
    }

    let mut ids = BTreeSet::new();
    for entry in &axioms {
        if let ParsedAxiom::Parsed { axiom } = &entry.parsed {
            ids.extend(axiom.concept_ids());
        }
    }
    let mut terms = BTreeMap::new();
    let mut term = conn.prepare("SELECT preferred_term FROM concepts WHERE id = ?1")?;
    for id in ids {
        if let Some(label) = term.query_row([id], |row| row.get(0)).optional()? {
            terms.insert(id.to_owned(), label);
        }
    }
    Ok(OwlDefinition { axioms, terms })
}
