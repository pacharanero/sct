// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `sct info` - Inspect a `sct`-produced artefact and print a summary.
//!
//! Supports:
//!   .ndjson          - concept count, schema_version, hierarchy breakdown, source date
//!   .refsets.ndjson  - payload-refset counts, schema version, and source binding
//!   .owl.ndjson      - expression count, active axiom count and fingerprint
//!   .db              - concept count, schema_version, FTS row count, file size
//!   .arrow           - embedding count, embedding dimension, file size

use anyhow::{Context, Result};
use clap::Parser;
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::format::single_line;
use crate::humanize::{fmt_count, human_bytes};
use crate::output::OutputFormat;
use crate::provenance;
use crate::schema::{
    ConceptRecord, RefsetMemberRecord, RefsetSidecarProvenance, REFSET_SIDECAR_SCHEMA_VERSION,
    REFSET_SIDECAR_TYPE_TAG,
};

#[derive(Parser, Debug)]
pub struct Args {
    /// Path to a `.ndjson`, `.db`, or `.arrow` file produced by `sct`.
    #[arg(value_parser = crate::paths::tilde_pathbuf)]
    pub file: PathBuf,

    /// Output format.
    #[arg(long, short = 'f', value_enum, default_value_t = OutputFormat::Text)]
    pub format: OutputFormat,
}

pub fn run(args: Args) -> Result<()> {
    dispatch(args).run()
}

#[doc(hidden)]
pub fn dispatch(args: Args) -> super::dispatch::Invocation {
    use super::dispatch::DatabaseAccess::{NoDatabase, ReadOnly};
    type Inspect = fn(&Path, OutputFormat) -> Result<()>;
    let (access, inspect): (_, Inspect) = match args.file.extension().and_then(|e| e.to_str()) {
        Some("ndjson") => (NoDatabase, info_ndjson),
        Some("db") => (ReadOnly, info_db),
        Some("arrow") => (NoDatabase, info_arrow),
        _ => (NoDatabase, |path, _| {
            anyhow::bail!(
                "unrecognised file extension {:?}; expected .ndjson, .db, or .arrow",
                path.extension().and_then(|e| e.to_str())
            )
        }),
    };
    access.bind(args, move |args| {
        anyhow::ensure!(
            args.file.exists(),
            "file not found: {}",
            single_line(&args.file.to_string_lossy())
        );
        inspect(&args.file, args.format)
    })
}

// ---------------------------------------------------------------------------
// NDJSON
// ---------------------------------------------------------------------------

fn info_ndjson(path: &Path, format: OutputFormat) -> Result<()> {
    if path.to_string_lossy().ends_with(".refsets.ndjson") {
        return info_refset_ndjson(path, format);
    }
    let file = std::fs::File::open(path)
        .with_context(|| format!("opening {}", single_line(&path.to_string_lossy())))?;
    let file_size = file.metadata()?.len();
    let mut lines = BufReader::new(file).lines().peekable();
    if path.to_string_lossy().ends_with(".owl.ndjson") {
        // Earlier versions allowed this suffix for a concept artefact.
        let main = matches!(lines.peek(), Some(Ok(line)) if
            provenance::try_parse_ndjson_line(line).is_some() ||
            serde_json::from_str::<ConceptRecord>(line).is_ok());
        if !main {
            return info_owl_ndjson(path, format, lines);
        }
    }

    let mut count: u64 = 0;
    let mut inactive_count: u64 = 0;
    let mut schema_version: Option<u32> = None;
    let mut hierarchy_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut prov: Option<provenance::Provenance> = None;

    for line in lines {
        let line = line.context("reading line")?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(p) = provenance::try_parse_ndjson_line(&line) {
            prov = Some(p);
            continue;
        }
        let record: ConceptRecord = serde_json::from_str(&line).context("parsing NDJSON record")?;

        count += 1;
        if !record.active {
            inactive_count += 1;
        }
        if schema_version.is_none() {
            schema_version = Some(record.schema_version);
        }
        *hierarchy_counts
            .entry(record.hierarchy.clone())
            .or_insert(0) += 1;
    }

    // Sort by count descending, reused for both text and structured output.
    let mut sorted: Vec<(&String, &u64)> = hierarchy_counts.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1));

    if format.is_structured() {
        let value = json!({
            "file": path.display().to_string(),
            "size_bytes": file_size,
            "size_human": human_bytes(file_size),
            "format": "ndjson",
            "schema_version": schema_version,
            "edition": prov.as_ref().map(|p| &p.edition_label).filter(|s| !s.is_empty()),
            "release_date": prov.as_ref().map(|p| &p.release_date).filter(|s| !s.is_empty()),
            "release_id": prov.as_ref().map(|p| &p.release_id).filter(|s| !s.is_empty()),
            "built_by": prov.as_ref().map(|p| &p.sct_version).filter(|s| !s.is_empty()),
            "release_date_inferred_from_filename": prov.is_none().then(|| extract_date_from_filename(path)).flatten(),
            "concept_count": count,
            "inactive_count": inactive_count,
            "hierarchies": sorted.iter().map(|(h, n)| json!({"hierarchy": h, "count": n})).collect::<Vec<_>>(),
        });
        if let Some(s) = format.render(&value)? {
            println!("{s}");
        }
        return Ok(());
    }

    println!("File:           {}", single_line(&path.to_string_lossy()));
    println!("Size:           {}", human_bytes(file_size));
    println!("Format:         NDJSON");
    println!(
        "Schema version: {}",
        schema_version
            .map(|v| v.to_string())
            .unwrap_or_else(|| "unknown".into())
    );
    if let Some(ref p) = prov {
        if !p.edition_label.is_empty() {
            println!("Edition:        {}", single_line(&p.edition_label));
        }
        if !p.release_date.is_empty() {
            println!("Release date:   {}", single_line(&p.release_date));
        }
        if !p.release_id.is_empty() {
            println!("Release id:     {}", single_line(&p.release_id));
        }
        if !p.sct_version.is_empty() {
            println!("Built by:       sct {}", single_line(&p.sct_version));
        }
    } else if let Some(date) = extract_date_from_filename(path) {
        // Older v3 NDJSONs without a header - fall back to filename heuristic.
        println!("Release date:   {} (inferred from filename)", date);
    }
    println!("Concepts:       {}", fmt_count(count));
    if inactive_count > 0 {
        println!("  (inactive):   {}", fmt_count(inactive_count));
    }
    println!();
    println!(
        "Hierarchy breakdown ({} top-level):",
        hierarchy_counts.len()
    );

    for (hierarchy, n) in sorted {
        println!("  {:<45} {:>7}", single_line(hierarchy), fmt_count(*n));
    }

    Ok(())
}

fn info_owl_ndjson(
    path: &Path,
    format: OutputFormat,
    lines: impl Iterator<Item = std::io::Result<String>>,
) -> Result<()> {
    let mut active_axioms = 0u64;
    let mut unparsed = 0u64;
    let summary = super::ndjson::read_owl_sidecar(lines, |row| {
        if row.active && row.refset_id == crate::owl::AXIOM_REFSET {
            active_axioms += 1;
            if row.parse_axiom().is_err() {
                unparsed += 1;
            }
        }
        Ok(())
    })?;
    if !format.print(&json!({
        "file": path.display().to_string(),
        "format": "owl_ndjson",
        "record_count": summary.record_count,
        "active_axiom_count": active_axioms,
        "unparsed_active_axiom_count": unparsed,
        "content_fingerprint": summary.content_fingerprint,
    }))? {
        println!("File:             {}", single_line(&path.to_string_lossy()));
        println!("OWL expressions:  {}", fmt_count(summary.record_count));
        println!("Active axioms:    {}", fmt_count(active_axioms));
        println!("  Unparsed:       {}", fmt_count(unparsed));
        println!("Fingerprint:      {}", summary.content_fingerprint);
    }
    Ok(())
}

fn info_refset_ndjson(path: &Path, format: OutputFormat) -> Result<()> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("opening {}", single_line(&path.to_string_lossy())))?;
    let file_size = file.metadata()?.len();
    let mut lines = BufReader::new(file).lines();
    let header_line = loop {
        let line = lines
            .next()
            .context("refset companion is missing its provenance header")??;
        if !line.trim().is_empty() {
            break line;
        }
    };
    let header: RefsetSidecarProvenance =
        serde_json::from_str(&header_line).context("parsing refset companion provenance")?;
    anyhow::ensure!(
        header.type_tag == REFSET_SIDECAR_TYPE_TAG
            && header.schema_version == REFSET_SIDECAR_SCHEMA_VERSION,
        "unsupported refset companion header"
    );

    let mut complex_maps = 0u64;
    let mut extended_maps = 0u64;
    let mut attribute_values = 0u64;
    let mut fingerprint = provenance::ContentFingerprint::new();
    for line in lines {
        let line = line.context("reading refset companion")?;
        if line.trim().is_empty() {
            continue;
        }
        fingerprint.update(line.as_bytes());
        match serde_json::from_str::<RefsetMemberRecord>(&line)
            .context("parsing refset companion record")?
        {
            RefsetMemberRecord::ComplexMap(_) => complex_maps += 1,
            RefsetMemberRecord::ExtendedMap(_) => extended_maps += 1,
            RefsetMemberRecord::AttributeValue(_) => attribute_values += 1,
        }
    }
    let actual_fingerprint = fingerprint.finish();
    anyhow::ensure!(
        actual_fingerprint == header.refset_fingerprint,
        "refset companion fingerprint mismatch: expected {}, calculated {}",
        single_line(&header.refset_fingerprint),
        actual_fingerprint
    );
    let count = complex_maps + extended_maps + attribute_values;

    if format.is_structured() {
        let value = json!({
            "file": path.display().to_string(),
            "size_bytes": file_size,
            "size_human": human_bytes(file_size),
            "format": "refset_ndjson",
            "schema_version": header.schema_version,
            "edition": header.source.edition_label,
            "release_date": header.source.release_date,
            "release_id": header.source.release_id,
            "record_count": count,
            "complex_map_count": complex_maps,
            "extended_map_count": extended_maps,
            "attribute_value_count": attribute_values,
            "content_fingerprint": header.refset_fingerprint,
            "source_content_fingerprint": header.source.content_fingerprint,
        });
        if let Some(rendered) = format.render(&value)? {
            println!("{rendered}");
        }
        return Ok(());
    }

    println!("File:             {}", single_line(&path.to_string_lossy()));
    println!("Size:             {}", human_bytes(file_size));
    println!("Format:           Payload refset NDJSON");
    println!("Schema version:   {}", header.schema_version);
    println!(
        "Edition:          {}",
        single_line(&header.source.edition_label)
    );
    println!(
        "Release date:     {}",
        single_line(&header.source.release_date)
    );
    if let Some(source_fingerprint) = &header.source.content_fingerprint {
        println!("Source fingerprint: {}", single_line(source_fingerprint));
    }
    println!("Records:          {}", fmt_count(count));
    println!("  Complex Map:    {}", fmt_count(complex_maps));
    println!("  Extended Map:   {}", fmt_count(extended_maps));
    println!("  AttributeValue: {}", fmt_count(attribute_values));
    Ok(())
}

// ---------------------------------------------------------------------------
// SQLite
// ---------------------------------------------------------------------------

fn info_db(path: &Path, format: OutputFormat) -> Result<()> {
    let file_size = std::fs::metadata(path)
        .with_context(|| format!("stat {}", single_line(&path.to_string_lossy())))?
        .len();

    let conn = crate::commands::open_db_readonly(path, None)?;

    let concept_count: u64 = conn
        .query_row("SELECT COUNT(*) FROM concepts", [], |r| r.get::<_, i64>(0))
        .map(|n| n as u64)?;

    // One row suffices - schema_version is uniform across concepts - and avoids
    // a full-table MAX() scan on an unindexed column (see mcp.rs / issue #32).
    let schema_version: Option<u32> = conn
        .query_row("SELECT schema_version FROM concepts LIMIT 1", [], |r| {
            r.get(0)
        })
        .unwrap_or(None);

    // `concepts_fts` is an external-content FTS5 table (`content='concepts'`),
    // so an unqualified `COUNT(*)` against it doesn't consult the index at
    // all - it enumerates rows via the content table's rowids, so it stays
    // nonzero even when the index itself is empty (R67). `concepts_fts_docsize`
    // is one of FTS5's four documented shadow tables and carries exactly one
    // row per successfully indexed document, so it is the real row count here.
    let fts_count: u64 = conn
        .query_row("SELECT COUNT(*) FROM concepts_fts_docsize", [], |r| {
            r.get::<_, i64>(0)
        })
        .map(|n| n as u64)
        .unwrap_or(0);

    let isa_count: u64 = conn
        .query_row("SELECT COUNT(*) FROM concept_isa", [], |r| {
            r.get::<_, i64>(0)
        })
        .map(|n| n as u64)
        .unwrap_or(0);
    let complex_map_count = table_row_count(&conn, "complex_map_refset_members");
    let extended_map_count = table_row_count(&conn, "extended_map_refset_members");
    let attribute_value_count = table_row_count(&conn, "attribute_value_refset_members");

    let _tct_snapshot = crate::ecl::eval::ReadSnapshot::begin(&conn)?;
    let tct_count: Option<u64> = {
        let exists = conn.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM sqlite_master
                 WHERE type = 'table' AND name = 'concept_ancestors'
             )",
            [],
            |row| row.get(0),
        )?;
        if exists {
            Some(
                conn.query_row("SELECT COUNT(*) FROM concept_ancestors", [], |row| {
                    row.get::<_, i64>(0)
                })? as u64,
            )
        } else {
            None
        }
    };
    let tct_usable = crate::ecl::eval::has_tct(&conn)?;
    if !tct_usable {
        crate::ecl::warn_tct_fallback("transitive hierarchy evaluation");
    }

    // Hierarchy breakdown
    let mut stmt = conn.prepare(
        "SELECT hierarchy, COUNT(*) as n FROM concepts GROUP BY hierarchy ORDER BY n DESC",
    )?;
    let rows: Vec<(String, u64)> = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1).map(|n| n as u64)?,
            ))
        })?
        .flatten()
        .collect();

    let prov = provenance::read_sqlite(&conn).unwrap_or(None);
    let crossmap_sets = crossmap_sets(&conn);
    let code_maps = code_map_counts(&conn);

    if format.is_structured() {
        let value = json!({
            "crossmaps": crossmap_sets.iter().map(|s| json!({
                "source_system": s.source_system,
                "target_system": s.target_system,
                "map_source": s.map_source,
                "map_refset": s.map_refset,
                "active_rows": s.active_rows,
                "inactive_rows": s.inactive_rows,
            })).collect::<Vec<_>>(),
            "concept_maps": code_maps.iter().map(|(terminology, n)| json!({
                "terminology": terminology,
                "count": n,
            })).collect::<Vec<_>>(),
            "file": path.display().to_string(),
            "size_bytes": file_size,
            "size_human": human_bytes(file_size),
            "format": "sqlite",
            "schema_version": schema_version,
            "edition": prov.as_ref().map(|p| &p.edition_label).filter(|s| !s.is_empty()),
            "release_date": prov.as_ref().map(|p| &p.release_date).filter(|s| !s.is_empty()),
            "release_id": prov.as_ref().map(|p| &p.release_id).filter(|s| !s.is_empty()),
            "built_by": prov.as_ref().map(|p| &p.sct_version).filter(|s| !s.is_empty()),
            "concept_count": concept_count,
            "fts_row_count": fts_count,
            "isa_edge_count": isa_count,
            "complex_map_refset_count": complex_map_count,
            "extended_map_refset_count": extended_map_count,
            "attribute_value_refset_count": attribute_value_count,
            "tct_row_count": tct_count,
            "tct_usable": tct_usable,
            "hierarchies": rows.iter().map(|(h, n)| json!({"hierarchy": h, "count": n})).collect::<Vec<_>>(),
        });
        if let Some(s) = format.render(&value)? {
            println!("{s}");
        }
        return Ok(());
    }

    println!(
        "File:              {}",
        single_line(&path.to_string_lossy())
    );
    println!("Size:              {}", human_bytes(file_size));
    println!("Format:            SQLite (sct sqlite)");
    println!(
        "Schema version:    {}",
        schema_version
            .map(|v| v.to_string())
            .unwrap_or_else(|| "unknown".into())
    );
    if let Some(ref p) = prov {
        if !p.edition_label.is_empty() {
            println!("Edition:           {}", single_line(&p.edition_label));
        }
        if !p.release_date.is_empty() {
            println!("Release date:      {}", single_line(&p.release_date));
        }
        if !p.release_id.is_empty() {
            println!("Release id:        {}", single_line(&p.release_id));
        }
        if !p.sct_version.is_empty() {
            println!("Built by:          sct {}", single_line(&p.sct_version));
        }
    }
    println!("Concepts:          {}", fmt_count(concept_count));
    println!("FTS5 rows:         {}", fmt_count(fts_count));
    println!("IS-A edges:        {}", fmt_count(isa_count));
    if complex_map_count + extended_map_count + attribute_value_count > 0 {
        println!("Complex Maps:      {}", fmt_count(complex_map_count));
        println!("Extended Maps:     {}", fmt_count(extended_map_count));
        println!("Attribute Values:  {}", fmt_count(attribute_value_count));
    }
    match (tct_count, tct_usable) {
        (Some(n), true) => println!("TCT rows:          {}", fmt_count(n)),
        (Some(n), false) => println!("TCT:               not usable ({} rows)", fmt_count(n)),
        (None, _) => println!("TCT:               not present"),
    }
    println!();
    println!("Crossmaps (use `sct map`):");
    if crossmap_sets.is_empty() {
        println!("  none");
    } else {
        for s in &crossmap_sets {
            let inactive = if s.inactive_rows > 0 {
                format!(" (+{} inactive)", fmt_count(s.inactive_rows))
            } else {
                String::new()
            };
            println!(
                "  {:<8} -> {:<8} {:>9} rows  refset {}  [{}]{}",
                single_line(&s.source_system),
                single_line(&s.target_system),
                fmt_count(s.active_rows),
                single_line(&s.map_refset),
                single_line(&s.map_source),
                inactive,
            );
        }
    }
    if !code_maps.is_empty() {
        println!("Code lookups (concept_maps):");
        for (terminology, n) in &code_maps {
            println!(
                "  {:<8} {:>9} codes",
                single_line(terminology),
                fmt_count(*n)
            );
        }
    }
    println!();
    println!("Hierarchy breakdown ({} top-level):", rows.len());
    for (hierarchy, n) in &rows {
        println!("  {:<45} {:>7}", single_line(hierarchy), fmt_count(*n));
    }

    Ok(())
}

struct CrossmapSet {
    source_system: String,
    target_system: String,
    map_source: String,
    map_refset: String,
    active_rows: u64,
    inactive_rows: u64,
}

/// Map sets present in the `crossmaps` table. Databases built before the
/// table or its provenance columns existed report no sets rather than failing.
fn crossmap_sets(conn: &rusqlite::Connection) -> Vec<CrossmapSet> {
    let query = || -> rusqlite::Result<Vec<CrossmapSet>> {
        let mut stmt = conn.prepare(
            "SELECT source_system, target_system, map_source, map_refset,
                    COALESCE(SUM(active = 1), 0), COALESCE(SUM(active = 0), 0)
             FROM crossmaps
             GROUP BY source_system, target_system, map_source, map_refset
             ORDER BY source_system, target_system, map_refset",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CrossmapSet {
                source_system: r.get(0)?,
                target_system: r.get(1)?,
                map_source: r.get(2)?,
                map_refset: r.get(3)?,
                active_rows: r.get::<_, i64>(4)? as u64,
                inactive_rows: r.get::<_, i64>(5)? as u64,
            })
        })?;
        rows.collect()
    };
    query().unwrap_or_default()
}

/// Code counts per terminology in the legacy `concept_maps` lookup table.
fn code_map_counts(conn: &rusqlite::Connection) -> Vec<(String, u64)> {
    let query = || -> rusqlite::Result<Vec<(String, u64)>> {
        let mut stmt = conn.prepare(
            "SELECT terminology, COUNT(*) FROM concept_maps GROUP BY terminology ORDER BY terminology",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64)))?;
        rows.collect()
    };
    query().unwrap_or_default()
}

fn table_row_count(conn: &rusqlite::Connection, table: &str) -> u64 {
    // Callers pass only the compile-time table names above.
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
        row.get::<_, i64>(0)
    })
    .map(|count| count as u64)
    .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Arrow IPC
// ---------------------------------------------------------------------------

fn info_arrow(path: &Path, format: OutputFormat) -> Result<()> {
    use arrow::ipc::reader::FileReader;

    let file = std::fs::File::open(path)
        .with_context(|| format!("opening {}", single_line(&path.to_string_lossy())))?;
    let file_size = file.metadata()?.len();
    let reader = FileReader::try_new(file, None).context("reading Arrow IPC file")?;

    let schema = reader.schema();
    let prov = provenance::from_arrow_metadata(&schema.metadata().into());

    // Determine embedding dimension from the FixedSizeList field
    let dim: Option<i32> = schema.fields().iter().find_map(|f| {
        if f.name() == "embedding" {
            if let arrow::datatypes::DataType::FixedSizeList(_, size) = f.data_type() {
                return Some(*size);
            }
        }
        None
    });

    // Count total rows by summing batches
    let row_count: u64 = reader
        .map(|b| b.map(|b| b.num_rows() as u64).unwrap_or(0))
        .sum();

    if format.is_structured() {
        let value = json!({
            "file": path.display().to_string(),
            "size_bytes": file_size,
            "size_human": human_bytes(file_size),
            "format": "arrow",
            "edition": prov.as_ref().map(|p| &p.edition_label).filter(|s| !s.is_empty()),
            "release_date": prov.as_ref().map(|p| &p.release_date).filter(|s| !s.is_empty()),
            "release_id": prov.as_ref().map(|p| &p.release_id).filter(|s| !s.is_empty()),
            "built_by": prov.as_ref().map(|p| &p.sct_version).filter(|s| !s.is_empty()),
            "embedding_count": row_count,
            "dimension": dim,
            "fields": schema.fields().iter().map(|f| json!({
                "name": f.name(),
                "data_type": f.data_type().to_string(),
            })).collect::<Vec<_>>(),
        });
        if let Some(s) = format.render(&value)? {
            println!("{s}");
        }
        return Ok(());
    }

    println!("File:             {}", single_line(&path.to_string_lossy()));
    println!("Size:             {}", human_bytes(file_size));
    println!("Format:           Arrow IPC (sct embed)");
    if let Some(ref p) = prov {
        if !p.edition_label.is_empty() {
            println!("Edition:          {}", single_line(&p.edition_label));
        }
        if !p.release_date.is_empty() {
            println!("Release date:     {}", single_line(&p.release_date));
        }
        if !p.release_id.is_empty() {
            println!("Release id:       {}", single_line(&p.release_id));
        }
        if !p.sct_version.is_empty() {
            println!("Built by:         sct {}", single_line(&p.sct_version));
        }
    }
    println!("Embeddings:       {}", fmt_count(row_count));
    println!(
        "Dimension:        {}",
        dim.map(|d| d.to_string())
            .unwrap_or_else(|| "unknown".into())
    );
    println!();
    println!("Schema:");
    for field in schema.fields() {
        println!(
            "  {:<20} {}",
            single_line(field.name()),
            single_line(&field.data_type().to_string())
        );
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Try to extract a YYYYMMDD date from a filename like
/// `snomedct-monolithrf2-production-20260311t120000z.ndjson`.
fn extract_date_from_filename(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    // Find an 8-digit run that looks like YYYYMMDD
    let bytes = stem.as_bytes();
    for i in 0..bytes.len().saturating_sub(7) {
        if bytes[i..i + 8].iter().all(|b| b.is_ascii_digit()) {
            let s = &stem[i..i + 8];
            // Basic sanity: year 1900–2100, month 01–12, day 01–31
            let year: u32 = s[0..4].parse().ok()?;
            let month: u32 = s[4..6].parse().ok()?;
            let day: u32 = s[6..8].parse().ok()?;
            if (1900..=2100).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day)
            {
                return Some(format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_date_from_monolith_filename() {
        use std::path::PathBuf;
        let p = PathBuf::from("snomedct-monolithrf2-production-20260311t120000z.ndjson");
        assert_eq!(extract_date_from_filename(&p), Some("2026-03-11".into()));
    }

    #[test]
    fn extract_date_none_for_plain_name() {
        use std::path::PathBuf;
        let p = PathBuf::from("snomed.ndjson");
        assert_eq!(extract_date_from_filename(&p), None);
    }
}
