// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

mod batch;
pub mod bench;
pub mod cite;
pub mod codelist;
pub mod completions;
pub mod crosswalk;
pub mod diagram;
pub mod diff;
#[doc(hidden)]
pub mod dispatch;
#[cfg(feature = "dmwb")]
pub mod dmwb;
pub mod ecl;
pub mod embed;
mod embedding_profile;
#[cfg(any(feature = "tui", feature = "gui"))]
mod explorer;
pub mod fst;
pub mod history;
pub mod hybrid;
pub mod info;
pub mod lexical;
pub mod lookup;
pub mod map;
pub mod markdown;
pub mod mcp;
pub mod ndjson;
mod ollama;
mod output_path;
pub mod parquet;
pub mod paths;
pub mod proximal_primitives;
pub mod read2;
pub mod refset;
pub mod sayt;
pub mod scg;
pub mod search;
pub mod semantic;
pub mod semantic_benchmark;
pub mod sqlite;
pub mod tct;
pub mod transcode;
pub mod trud;

pub mod size;

#[cfg(feature = "tui")]
pub mod tui;

#[cfg(feature = "gui")]
pub mod gui;

#[cfg(feature = "serve")]
pub mod serve;

use anyhow::{Context, Result};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Shared by Clap and Rust callers that construct command arguments directly.
/// A zero limit would make a populated result set appear empty.
fn positive_limit<T: From<u8> + PartialOrd>(limit: T) -> Result<T> {
    anyhow::ensure!(limit >= T::from(1), "--limit must be at least 1");
    Ok(limit)
}

fn parse_limit(value: &str) -> Result<usize> {
    positive_limit(value.parse()?)
}

fn parse_limit_u32(value: &str) -> Result<u32> {
    positive_limit(value.parse()?)
}

/// Settle a build command's output path: the `--output` flag if given, else a
/// name derived from the input (see [`crate::paths::derived_output`]).
///
/// A derived name is announced on stderr, because a filename the user did not
/// type should never be a surprise - and because the next command in the
/// pipeline needs to know what to consume. An explicit `--output` is not
/// announced; they already know where it went.
///
/// Protect the source bundle, including a regular file redirected to stdin.
pub(crate) fn resolve_output(flag: Option<&Path>, input: &Path, suffix: &str) -> Result<PathBuf> {
    let output = match flag {
        Some(path) => path.to_path_buf(),
        None => {
            let derived = crate::paths::derived_output(input, suffix);
            eprintln!("Output: {}", derived.display());
            derived
        }
    };
    output_path::check_config(&output)?;
    output_path::check_ndjson(&output, "NDJSON input", input)?;
    Ok(output)
}

/// CLI sessions have a configuration file to protect. The standalone SDK
/// has no such input and must not consult the CLI's environment.
fn open_snomed(path: &Path) -> Result<crate::sdk::Snomed> {
    output_path::check_db_config(path)?;
    Ok(crate::sdk::Snomed::open(path)?)
}

/// Open a SNOMED CT SQLite database in read-only query mode.
///
/// Sets `PRAGMA query_only = ON` so any accidental write attempt fails fast,
/// and applies an optional cache size hint (KiB; pass `None` for SQLite's
/// default page-based cache). Commands that need a raw connection use this
/// instead of the higher-level session returned by [`open_snomed`].
pub(crate) fn open_db_readonly(path: &Path, cache_size_kib: Option<u32>) -> Result<Connection> {
    output_path::check_db_config(path)?;
    crate::sdk::open_db_readonly(path, cache_size_kib).map_err(Into::into)
}

/// Ensure the shared cross-terminology projection can retain every map row.
///
/// Older databases used a composite primary key that omitted map priority and
/// member identity, so valid RF2 alternatives could collide. A surrogate key
/// leaves the source-specific columns available for querying without imposing
/// false uniqueness on them.
pub(crate) fn ensure_crossmaps_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS crossmaps (
            row_id          INTEGER PRIMARY KEY,
            source_system   TEXT NOT NULL,
            source_code     TEXT NOT NULL,
            source_term_code TEXT,
            target_system   TEXT NOT NULL,
            target_code     TEXT NOT NULL,
            target_description_id TEXT,
            map_refset      TEXT NOT NULL,
            map_source      TEXT NOT NULL DEFAULT 'rf2',
            map_id          TEXT,
            effective_date  TEXT,
            active          INTEGER NOT NULL DEFAULT 1,
            map_status      TEXT,
            map_group       INTEGER,
            map_priority    INTEGER,
            map_rule        TEXT,
            map_advice      TEXT,
            correlation     TEXT,
            is_assured      INTEGER,
            metadata_json   TEXT NOT NULL DEFAULT '{}'
        );",
    )?;

    let columns = [
        ("source_term_code", "TEXT"),
        ("target_description_id", "TEXT"),
        ("map_source", "TEXT NOT NULL DEFAULT 'rf2'"),
        ("map_id", "TEXT"),
        ("effective_date", "TEXT"),
        ("active", "INTEGER NOT NULL DEFAULT 1"),
        ("map_status", "TEXT"),
        ("map_group", "INTEGER"),
        ("map_priority", "INTEGER"),
        ("map_rule", "TEXT"),
        ("map_advice", "TEXT"),
        ("correlation", "TEXT"),
        ("is_assured", "INTEGER"),
        ("metadata_json", "TEXT NOT NULL DEFAULT '{}'"),
    ];
    for (name, definition) in columns {
        if !sqlite_column_exists(conn, "crossmaps", name)? {
            conn.execute(
                &format!("ALTER TABLE crossmaps ADD COLUMN {name} {definition}"),
                [],
            )?;
        }
    }

    if !sqlite_column_exists(conn, "crossmaps", "row_id")? {
        conn.execute_batch("SAVEPOINT migrate_crossmaps_key")?;
        let migration = conn.execute_batch(
            "ALTER TABLE crossmaps RENAME TO crossmaps_legacy;
             CREATE TABLE crossmaps (
                row_id          INTEGER PRIMARY KEY,
                source_system   TEXT NOT NULL,
                source_code     TEXT NOT NULL,
                source_term_code TEXT,
                target_system   TEXT NOT NULL,
                target_code     TEXT NOT NULL,
                target_description_id TEXT,
                map_refset      TEXT NOT NULL,
                map_source      TEXT NOT NULL DEFAULT 'rf2',
                map_id          TEXT,
                effective_date  TEXT,
                active          INTEGER NOT NULL DEFAULT 1,
                map_status      TEXT,
                map_group       INTEGER,
                map_priority    INTEGER,
                map_rule        TEXT,
                map_advice      TEXT,
                correlation     TEXT,
                is_assured      INTEGER,
                metadata_json   TEXT NOT NULL DEFAULT '{}'
             );
             INSERT INTO crossmaps (
                source_system, source_code, source_term_code, target_system,
                target_code, target_description_id, map_refset, map_source,
                map_id, effective_date, active, map_status, map_group,
                map_priority, map_rule, map_advice, correlation, is_assured,
                metadata_json
             )
             SELECT source_system, source_code, source_term_code, target_system,
                target_code, target_description_id, map_refset, map_source,
                map_id, effective_date, active, map_status, map_group,
                map_priority, map_rule, map_advice, correlation, is_assured,
                metadata_json
             FROM crossmaps_legacy;
             DROP TABLE crossmaps_legacy;",
        );
        if let Err(error) = migration {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT migrate_crossmaps_key;
                 RELEASE SAVEPOINT migrate_crossmaps_key;",
            );
            return Err(error).context("migrating crossmaps primary key");
        }
        conn.execute_batch("RELEASE SAVEPOINT migrate_crossmaps_key")?;
    }

    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_crossmaps_src ON crossmaps(source_system, source_code);
         CREATE INDEX IF NOT EXISTS idx_crossmaps_tgt ON crossmaps(target_system, target_code);",
    )?;
    Ok(())
}

fn sqlite_column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for row in rows {
        if row? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Count the subtree including the focal concept. Probe for a usable TCT
/// in the same read snapshot before calling this.
pub(crate) fn get_subtree_size_with_tct(
    conn: &Connection,
    concept_id: &str,
    tct: bool,
) -> Result<u64> {
    let count: u64 = if tct {
        let cnt: i64 = conn.query_row(
            "SELECT COUNT(*) FROM (
                SELECT descendant_id FROM concept_ancestors WHERE ancestor_id = ?1
                UNION
                SELECT CAST(?1 AS INTEGER)
             )",
            rusqlite::params![concept_id],
            |r| r.get(0),
        )?;
        cnt as u64
    } else {
        let cnt: i64 = conn.query_row(
            "WITH RECURSIVE descendants(id) AS (
                SELECT ?1
                UNION
                SELECT child_id FROM concept_isa JOIN descendants ON parent_id = id
             )
             SELECT COUNT(DISTINCT id) FROM descendants",
            rusqlite::params![concept_id],
            |r| r.get(0),
        )?;
        cnt as u64
    };
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Public command arguments can be constructed or changed without Clap.
    #[test]
    fn zero_result_limits_fail_before_io_for_rust_callers() {
        use clap::Parser;

        let dir = tempfile::tempdir().unwrap();
        let missing = |name| Some(dir.path().join(name));
        let mut lexical = lexical::Args::try_parse_from(["lexical", "heart"]).unwrap();
        lexical.db = missing("missing.db");
        lexical.limit = 0;
        let mut sayt = sayt::Args::try_parse_from(["sayt", "--stdio"]).unwrap();
        sayt.index = missing("missing.fst");
        sayt.limit = 0;
        let mut semantic = semantic::Args::try_parse_from(["semantic", "heart"]).unwrap();
        semantic.embeddings = missing("missing.arrow");
        semantic.limit = 0;
        let mut members =
            refset::MembersArgs::try_parse_from(["members", "991381000000107"]).unwrap();
        members.db = missing("missing.db");
        members.limit = Some(0);
        let search = codelist::SearchArgs {
            file: dir.path().join("missing.codelist"),
            query: "heart".into(),
            db: missing("missing.db"),
            limit: 0,
        };

        for result in [
            lexical::run(lexical),
            sayt::run(sayt),
            semantic::run(semantic),
            refset::run(refset::Args {
                command: refset::Command::Members(members),
            }),
            codelist::run(codelist::Args {
                command: codelist::Verb::Search(search),
            }),
        ] {
            let error = result.unwrap_err();
            assert!(error.to_string().contains("--limit"), "{error}");
        }
    }

    #[test]
    fn readonly_open_does_not_create_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing.db");

        let err = open_db_readonly(&path, None).unwrap_err();

        assert!(!path.exists());
        assert!(err.to_string().contains("read-only"));
    }

    #[test]
    fn readonly_open_rejects_writes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("existing.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute("CREATE TABLE example (id INTEGER)", [])
            .unwrap();
        drop(conn);

        let conn = open_db_readonly(&path, None).unwrap();
        assert!(conn
            .execute("INSERT INTO example (id) VALUES (1)", [])
            .is_err());
    }

    #[test]
    fn crossmaps_schema_migrates_lossy_composite_key() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE crossmaps (
                source_system TEXT NOT NULL,
                source_code TEXT NOT NULL,
                target_system TEXT NOT NULL,
                target_code TEXT NOT NULL,
                map_refset TEXT NOT NULL,
                map_group INTEGER,
                map_priority INTEGER,
                PRIMARY KEY (
                    source_system, source_code, target_system, target_code,
                    map_refset, map_group
                )
             );
             INSERT INTO crossmaps (
                source_system, source_code, target_system, target_code,
                map_refset, map_group, map_priority
             ) VALUES ('snomed', '1', 'icd10', 'A01', 'map', 1, 1);",
        )
        .unwrap();

        ensure_crossmaps_schema(&conn).unwrap();

        assert!(sqlite_column_exists(&conn, "crossmaps", "row_id").unwrap());
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM crossmaps", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        conn.execute(
            "INSERT INTO crossmaps (
                source_system, source_code, target_system, target_code,
                map_refset, map_group, map_priority
             ) VALUES ('snomed', '1', 'icd10', 'A01', 'map', 1, 2)",
            [],
        )
        .unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM crossmaps", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }
}
