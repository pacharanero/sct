// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Concept detail shared by the terminal and browser explorers.

use crate::provenance;
use crate::schema::ConceptRef;
use crate::sdk::{OwlDefinition, SctError};
use anyhow::{Context, Result};
use indexmap::IndexMap;
use rusqlite::{Connection, Transaction};
use serde::{de::DeserializeOwned, Serialize};
use std::path::Path;

#[derive(Serialize)]
pub(super) struct ConceptDetail {
    pub id: String,
    pub fsn: String,
    pub preferred_term: String,
    pub synonyms: Vec<String>,
    pub hierarchy: Option<String>,
    pub hierarchy_path: Vec<String>,
    pub parents: Vec<ConceptRef>,
    pub children_count: usize,
    pub attributes: IndexMap<String, Vec<ConceptRef>>,
    pub descendants_count: Option<u64>,
    pub owl: StatedAxioms,
}

/// Only a verified import can yield an empty list of active axioms.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(super) enum StatedAxioms {
    Available(OwlDefinition),
    Unavailable,
    ReadError,
}

impl StatedAxioms {
    fn read(tx: &Transaction<'_>, id: &str) -> Self {
        let Ok(source) = provenance::read_sqlite(tx) else {
            return Self::ReadError;
        };
        match OwlDefinition::read(tx, id, source.as_ref()) {
            Ok(definition) => Self::Available(definition),
            Err(SctError::OwlUnavailable) => Self::Unavailable,
            Err(_) => Self::ReadError,
        }
    }
}

pub(super) fn open_db(path: &Path) -> Result<Connection> {
    super::open_db_readonly(path, Some(32_768))
}

/// Keep the explorers' original column set so older and subset databases
/// need no mappings, history or OWL tables just to display a concept.
pub(super) fn concept_detail(conn: &Connection, id: &str) -> Result<Option<ConceptDetail>> {
    let tx = conn.unchecked_transaction()?;
    let mut stmt = tx.prepare(
        "SELECT id, fsn, preferred_term, synonyms, hierarchy, hierarchy_path,
                parents, children_count, attributes
         FROM concepts WHERE id = ?1",
    )?;
    let mut rows = stmt.query([id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let detail = ConceptDetail {
        id: row.get("id")?,
        fsn: row.get("fsn")?,
        preferred_term: row.get("preferred_term")?,
        synonyms: json_column(row, "synonyms")?,
        hierarchy: row.get("hierarchy")?,
        hierarchy_path: json_column(row, "hierarchy_path")?,
        parents: json_column(row, "parents")?,
        children_count: usize::try_from(row.get::<_, Option<i64>>("children_count")?.unwrap_or(0))
            .context("reading children_count")?,
        attributes: json_column(row, "attributes")?,
        // Some subsets lack the hierarchy index. Don't present that as a leaf.
        descendants_count: descendants_count(&tx, id).ok(),
        owl: StatedAxioms::read(&tx, id),
    };
    Ok(Some(detail))
}

fn descendants_count(tx: &Transaction<'_>, id: &str) -> Result<u64> {
    let tct = crate::ecl::eval::has_tct(tx)?;
    let subtree = super::get_subtree_size_with_tct(tx, id, tct)?;
    Ok(subtree.saturating_sub(1))
}

fn json_column<T: DeserializeOwned + Default>(row: &rusqlite::Row<'_>, name: &str) -> Result<T> {
    match row.get::<_, Option<String>>(name)? {
        Some(value) => serde_json::from_str(&value).with_context(|| format!("reading {name}")),
        None => Ok(T::default()),
    }
}

#[cfg(test)]
pub(super) fn fixture(
    refsets: super::ndjson::RefsetMode,
) -> (tempfile::TempDir, std::path::PathBuf) {
    use super::{ndjson, sqlite};

    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("synthetic.ndjson");
    let db = dir.path().join("synthetic.db");
    ndjson::run(ndjson::Args {
        rf2_dirs: vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rf2")],
        locale: "en-GB".into(),
        output: Some(input.clone()),
        include_inactive: true,
        refsets,
    })
    .unwrap();
    sqlite::run(sqlite::Args {
        input,
        output: Some(db.clone()),
        transitive_closure: false,
        include_self: false,
    })
    .unwrap();
    (dir, db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::ndjson::RefsetMode;
    use crate::sdk::Snomed;
    use serde_json::json;

    #[test]
    fn explorer_matches_sdk_stated_and_inferred_views() {
        let (_dir, db) = fixture(RefsetMode::All);
        let conn = open_db(&db).unwrap();
        assert!(conn.is_readonly("main").unwrap());
        assert!(conn
            .query_row("PRAGMA query_only", [], |row| row.get::<_, bool>(0))
            .unwrap());
        assert!(concept_detail(&conn, "99999999").unwrap().is_none());

        let sdk = Snomed::open(&db).unwrap();
        for (id, term, descendants) in [
            ("22298006", "Myocardial infarction", 0),
            ("46635009", "Type 1 diabetes mellitus", 0),
            ("73211009", "Diabetes mellitus", 2),
        ] {
            let detail = concept_detail(&conn, id).unwrap().unwrap();
            assert_eq!(detail.preferred_term, term);
            assert_eq!(detail.descendants_count, Some(descendants));
            let (concept, expected) = sdk.concept_with_owl(id).unwrap().unwrap();
            assert_eq!(json!(detail.parents), json!(concept.parents));
            assert_eq!(json!(detail.attributes), json!(concept.attributes));
            let StatedAxioms::Available(actual) = detail.owl else {
                panic!("expected an imported Snapshot");
            };
            assert_eq!(actual, expected);
            assert_eq!(actual.axioms.is_empty(), id == "73211009");
        }
    }

    #[test]
    fn descendant_counts_exclude_the_selection_with_or_without_self_rows() {
        let (_dir, db) = fixture(RefsetMode::All);
        let conn = open_db(&db).unwrap();
        let mut writer = Connection::open(&db).unwrap();
        for include_self in [false, true] {
            crate::commands::tct::build(&mut writer, include_self).unwrap();
            assert!(crate::ecl::eval::has_tct(&conn).unwrap());
            for (id, count) in [("73211009", 2), ("46635009", 0)] {
                let detail = concept_detail(&conn, id).unwrap().unwrap();
                assert_eq!(detail.descendants_count, Some(count));
            }
        }
    }

    #[test]
    fn explorer_reads_a_concept_only_subset_without_owl_or_hierarchy_tables() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE concepts (
                id TEXT PRIMARY KEY, fsn TEXT, preferred_term TEXT, synonyms TEXT,
                hierarchy TEXT, hierarchy_path TEXT, parents TEXT, children_count INTEGER,
                attributes TEXT
             );
             INSERT INTO concepts (id, fsn, preferred_term, parents)
             VALUES ('22298006', 'Myocardial infarction (disorder)', 'Myocardial infarction',
                     '[{\"id\":\"404684003\",\"fsn\":\"Clinical finding (finding)\"}]');
             PRAGMA query_only = ON;",
        )
        .unwrap();

        let detail = concept_detail(&conn, "22298006").unwrap().unwrap();
        assert_eq!(detail.preferred_term, "Myocardial infarction");
        assert_eq!(detail.parents[0].id, "404684003");
        assert!(detail.attributes.is_empty());
        assert_eq!(detail.descendants_count, None);
        assert!(matches!(detail.owl, StatedAxioms::Unavailable));
    }

    #[test]
    fn explorer_distinguishes_a_failed_metadata_check_from_an_absent_table() {
        use rusqlite::hooks::{AuthAction, AuthContext, Authorization};

        let (_dir, db) = fixture(RefsetMode::All);
        let mut conn = open_db(&db).unwrap();
        conn.authorizer(Some(|ctx: AuthContext<'_>| match ctx.action {
            AuthAction::Read {
                table_name: "sqlite_master",
                ..
            } => Authorization::Deny,
            _ => Authorization::Allow,
        }))
        .unwrap();

        let detail = concept_detail(&conn, "22298006").unwrap().unwrap();
        assert_eq!(detail.preferred_term, "Myocardial infarction");
        assert!(matches!(detail.owl, StatedAxioms::ReadError));
    }

    #[test]
    fn explorer_rechecks_owl_evidence_and_preserves_inferred_data_on_error() {
        let (_dir, db) = fixture(RefsetMode::All);
        let conn = open_db(&db).unwrap();
        let read = || concept_detail(&conn, "22298006").unwrap().unwrap();
        let initial = read();
        assert!(matches!(initial.owl, StatedAxioms::Available(_)));
        let writer = Connection::open(&db).unwrap();
        writer
            .execute("DROP TABLE owl_expression_members", [])
            .unwrap();
        let broken = read();
        assert!(matches!(broken.owl, StatedAxioms::ReadError));
        assert_eq!(json!(broken.attributes), json!(initial.attributes));
        writer
            .execute("DELETE FROM metadata WHERE key = 'owl_fingerprint'", [])
            .unwrap();
        assert!(matches!(read().owl, StatedAxioms::Unavailable));
        writer
            .execute(
                "UPDATE metadata SET value = 'bad' WHERE key = 'companions'",
                [],
            )
            .unwrap();
        assert!(matches!(read().owl, StatedAxioms::ReadError));
        writer.execute("DROP TABLE metadata", []).unwrap();
        assert!(matches!(read().owl, StatedAxioms::Unavailable));
    }
}
