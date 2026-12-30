// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Release provenance metadata for sct-produced artefacts.
//!
//! Every artefact (`NDJSON`, SQLite DB, Parquet, Markdown export, Arrow embeddings)
//! should be able to answer: **which SNOMED CT release did this come from?** -
//! edition (International / UK Clinical / UK Drug / Monolith / extension),
//! release date, the full release identifier, and the sct version that built it.
//!
//! Storage:
//!   - **NDJSON**: first line is a JSON object tagged `"_type": "sct_provenance"`.
//!     Older v3 artefacts without a header still parse (the line-parse helper
//!     returns `None` and consumers fall through to the ConceptRecord path).
//!   - **SQLite**: a `metadata` key/value table (`key TEXT PRIMARY KEY`).
//!   - Consumers read it and may surface it as a footer on query output.
//!
//! The struct is intentionally a plain bag of strings rather than a tight
//! schema: releases we haven't seen yet (future UK extensions, national
//! editions, custom local extensions) should round-trip through unchanged.

use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

use crate::text::single_line;

/// Discriminator for NDJSON metadata lines. See `try_parse_ndjson_line`.
pub const NDJSON_TYPE_TAG: &str = "sct_provenance";

pub const COMPANION_PAYLOAD_REFSETS: &str = "payload_refsets";
pub const COMPANION_HISTORY: &str = "history";
pub const COMPANION_OWL: &str = "owl_expressions";

/// One companion stream required to reconstruct the complete canonical artefact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionArtifact {
    pub kind: String,
    pub schema_version: u32,
    pub record_count: u64,
    pub content_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// Sentinel used to distinguish provenance records from concept records
    /// when they share an NDJSON file.
    #[serde(rename = "_type", default = "default_type_tag")]
    pub type_tag: String,

    /// Human-readable edition label: "International", "UK Clinical",
    /// "UK Drug", "UK Monolith", or the original directory name if
    /// we can't classify it.
    pub edition_label: String,

    /// YYYY-MM-DD release date, extracted from the release identifier
    /// (the 8-digit run in the directory name) or left empty.
    pub release_date: String,

    /// Full release identifier as supplied by SNOMED International / NHS TRUD,
    /// e.g. `SnomedCT_InternationalRF2_PRODUCTION_20260301T120000Z`.
    pub release_id: String,

    /// SHA-256 fingerprint of the canonical concept records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_fingerprint: Option<String>,

    /// Provenance-bound companion NDJSON streams required by this artefact.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub companions: Vec<CompanionArtifact>,

    /// The original paths the user passed to `sct ndjson --rf2 …`. When more
    /// than one is present, the artefact is a composite (e.g. base +
    /// extension). The first entry is treated as the primary edition.
    pub source_paths: Vec<String>,

    /// sct version that produced the artefact (`CARGO_PKG_VERSION`).
    pub sct_version: String,

    /// RFC-3339 timestamp of when the artefact was produced.
    pub created_at: String,
}

fn default_type_tag() -> String {
    NDJSON_TYPE_TAG.to_string()
}

impl Provenance {
    /// Derive a provenance record from one or more RF2 input paths.
    ///
    /// The first path is treated as primary. Edition classification is best-effort
    /// via directory-name heuristics; unknown layouts fall back to the dir name.
    pub fn from_rf2_paths(paths: &[std::path::PathBuf]) -> Self {
        let primary = paths.first().map(|p| p.as_path());
        let release_id = primary.map(release_id_from_path).unwrap_or_default();
        let edition_label = classify_edition(&release_id);
        let release_date = extract_release_date(&release_id).unwrap_or_default();

        Self {
            type_tag: NDJSON_TYPE_TAG.to_string(),
            edition_label,
            release_date,
            release_id,
            content_fingerprint: None,
            companions: Vec::new(),
            source_paths: paths.iter().map(|p| p.display().to_string()).collect(),
            sct_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: crate::dates::timestamp(),
        }
    }

    /// Render a compact, human-readable one-or-two-line footer for TTY output.
    pub fn human_footer(&self) -> String {
        let mut s = String::new();
        s.push_str("─ Provenance ─\n");
        if !self.edition_label.is_empty() {
            s.push_str(&format!(
                "  Edition:      {}\n",
                single_line(&self.edition_label)
            ));
        }
        if !self.release_date.is_empty() {
            s.push_str(&format!(
                "  Release date: {}\n",
                single_line(&self.release_date)
            ));
        }
        if !self.release_id.is_empty() {
            s.push_str(&format!(
                "  Release id:   {}\n",
                single_line(&self.release_id)
            ));
        }
        if !self.sct_version.is_empty() {
            s.push_str(&format!(
                "  Built by:     sct {}\n",
                single_line(&self.sct_version)
            ));
        }
        s
    }

    pub fn companion(&self, kind: &str) -> Option<&CompanionArtifact> {
        self.companions
            .iter()
            .find(|companion| companion.kind == kind)
    }

    /// JSON shape for embedding inside another JSON response under
    /// a `_provenance` key. Identical to the NDJSON representation
    /// minus the `_type` discriminator.
    pub fn to_json_value(&self) -> serde_json::Value {
        serde_json::json!({
            "edition_label": self.edition_label,
            "release_date": self.release_date,
            "release_id": self.release_id,
            "content_fingerprint": self.content_fingerprint,
            "companions": self.companions,
            "source_paths": self.source_paths,
            "sct_version": self.sct_version,
            "created_at": self.created_at,
        })
    }
}

/// Serialise this provenance into a `HashMap<String,String>` suitable for
/// embedding in an Arrow schema's metadata slot. Round-trips through
/// `from_arrow_metadata` losslessly.
pub fn to_arrow_metadata(p: &Provenance) -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new();
    m.insert("sct.edition_label".into(), p.edition_label.clone());
    m.insert("sct.release_date".into(), p.release_date.clone());
    m.insert("sct.release_id".into(), p.release_id.clone());
    if let Some(fingerprint) = &p.content_fingerprint {
        m.insert("sct.content_fingerprint".into(), fingerprint.clone());
    }
    if let Ok(v) = serde_json::to_string(&p.source_paths) {
        m.insert("sct.source_paths".into(), v);
    }
    if let Ok(v) = serde_json::to_string(&p.companions) {
        m.insert("sct.companions".into(), v);
    }
    m.insert("sct.sct_version".into(), p.sct_version.clone());
    m.insert("sct.created_at".into(), p.created_at.clone());
    m
}

/// Reconstruct a `Provenance` from an Arrow schema metadata map. Returns
/// `None` if the map has no `sct.edition_label` key (i.e. the file was
/// produced before this provenance scheme existed).
pub fn from_arrow_metadata(m: &std::collections::HashMap<String, String>) -> Option<Provenance> {
    let edition_label = m.get("sct.edition_label")?.clone();
    let source_paths: Vec<String> = m
        .get("sct.source_paths")
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let companions: Vec<CompanionArtifact> = m
        .get("sct.companions")
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    Some(Provenance {
        type_tag: NDJSON_TYPE_TAG.to_string(),
        edition_label,
        release_date: m.get("sct.release_date").cloned().unwrap_or_default(),
        release_id: m.get("sct.release_id").cloned().unwrap_or_default(),
        content_fingerprint: m.get("sct.content_fingerprint").cloned(),
        companions,
        source_paths,
        sct_version: m.get("sct.sct_version").cloned().unwrap_or_default(),
        created_at: m.get("sct.created_at").cloned().unwrap_or_default(),
    })
}

/// Incremental SHA-256 over canonical NDJSON concept-record bytes.
///
/// Hashing the emitted bytes rather than deserialising and reserialising keeps
/// fingerprints stable when a newer `ConceptRecord` gains defaulted fields.
pub(crate) struct ContentFingerprint(Sha256);

impl ContentFingerprint {
    pub(crate) fn new() -> Self {
        Self(Sha256::new())
    }

    pub(crate) fn update(&mut self, encoded: &[u8]) {
        self.0.update((encoded.len() as u64).to_le_bytes());
        self.0.update(encoded);
    }

    pub(crate) fn finish(self) -> String {
        let hex: String = self
            .0
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("sha256:{hex}")
    }
}

pub(crate) fn verify_or_set_content_fingerprint(
    provenance: &mut Option<Provenance>,
    actual: String,
) -> Result<()> {
    let Some(provenance) = provenance else {
        return Ok(());
    };
    if let Some(expected) = &provenance.content_fingerprint {
        anyhow::ensure!(
            expected == &actual,
            "NDJSON content fingerprint mismatch: expected {}, calculated {}",
            single_line(expected),
            single_line(&actual)
        );
    }
    provenance.content_fingerprint = Some(actual);
    Ok(())
}

// ---------------------------------------------------------------------------
// Display flags + helpers for query commands
// ---------------------------------------------------------------------------

/// `--provenance` / `--no-provenance` flag pair, flattened into each query
/// command's Args struct so the user can override the per-format default.
#[cfg(feature = "cli")]
#[derive(clap::Args, Debug, Clone, Copy, Default)]
pub struct ProvenanceFlags {
    /// Show release provenance (edition, release date) on this query's output.
    /// Default: on for TTY text output, off for JSON or piped output.
    #[arg(long, conflicts_with = "no_provenance")]
    pub provenance: bool,

    /// Suppress release provenance even in interactive output.
    #[arg(long)]
    pub no_provenance: bool,
}

/// Output mode for a query command - drives the default provenance behaviour
/// when neither `--provenance` nor `--no-provenance` is set.
#[cfg(feature = "cli")]
#[derive(Debug, Clone, Copy)]
pub enum OutputMode {
    /// Plain human-readable text (the default for most query commands).
    HumanText,
    /// Structured JSON (the `--json` mode).
    Json,
}

/// Should this command surface provenance, given the user's flags and the
/// chosen output mode?
///
/// Defaults: text-to-TTY → on; text-to-pipe → off; JSON → off.
/// `--provenance` forces on; `--no-provenance` forces off.
#[cfg(feature = "cli")]
pub fn should_show(flags: ProvenanceFlags, mode: OutputMode) -> bool {
    if flags.no_provenance {
        return false;
    }
    if flags.provenance {
        return true;
    }
    match mode {
        OutputMode::HumanText => {
            use std::io::IsTerminal;
            std::io::stdout().is_terminal()
        }
        OutputMode::Json => false,
    }
}

/// Print the provenance footer if `show` is true and the database had
/// provenance recorded. Called at the end of a query command's text output.
#[cfg(feature = "cli")]
pub fn print_human_footer(prov: Option<&Provenance>, show: bool) {
    if !show {
        return;
    }
    let Some(p) = prov else { return };
    println!();
    print!("{}", p.human_footer());
}

/// Inject `_provenance` into a top-level JSON object under that key
/// if `show` is true. No-op if the value is not an object.
#[cfg(feature = "cli")]
pub fn inject_into_json(value: &mut serde_json::Value, prov: Option<&Provenance>, show: bool) {
    if !show {
        return;
    }
    let Some(p) = prov else { return };
    if let Some(obj) = value.as_object_mut() {
        obj.insert("_provenance".to_string(), p.to_json_value());
    }
}

/// If a line is a `sct_provenance` metadata record, parse and return it.
/// Otherwise return `None` - the caller should treat the line as a ConceptRecord.
///
/// Callers that want to tolerate older (v3) NDJSONs without a header line simply
/// iterate as usual: this helper returns `None` for concept records, so the
/// caller's existing `serde_json::from_str::<ConceptRecord>` path still runs.
pub fn try_parse_ndjson_line(line: &str) -> Option<Provenance> {
    // Cheap prefilter: avoid a full serde parse on every concept line. The
    // sentinel "_type":"sct_provenance" is distinctive enough that a
    // substring match is a safe fast path.
    if !line.contains(NDJSON_TYPE_TAG) {
        return None;
    }
    serde_json::from_str::<Provenance>(line).ok()
}

/// Create the `metadata` key/value table if it doesn't exist.
pub fn create_sqlite_table(conn: &Connection) -> Result<()> {
    crate::sqlite_paths::check_connection(conn)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS metadata (
             key   TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );",
    )
    .context("creating metadata table")?;
    Ok(())
}

/// Persist a provenance record into the `metadata` key/value table,
/// replacing any existing values. Caller is responsible for transaction scoping.
pub fn write_sqlite(conn: &Connection, p: &Provenance) -> Result<()> {
    create_sqlite_table(conn)?;
    let mut stmt = conn.prepare("INSERT OR REPLACE INTO metadata (key, value) VALUES (?1, ?2)")?;
    let source_paths_json = serde_json::to_string(&p.source_paths)?;
    let companions_json = serde_json::to_string(&p.companions)?;
    let rows = [
        ("edition_label", p.edition_label.as_str()),
        ("release_date", p.release_date.as_str()),
        ("release_id", p.release_id.as_str()),
        ("source_paths", source_paths_json.as_str()),
        ("companions", companions_json.as_str()),
        ("sct_version", p.sct_version.as_str()),
        ("created_at", p.created_at.as_str()),
    ];
    for (k, v) in rows {
        stmt.execute(params![k, v])?;
    }
    if let Some(fingerprint) = &p.content_fingerprint {
        stmt.execute(params!["content_fingerprint", fingerprint])?;
    }
    Ok(())
}

/// Whether this database was built from an artefact that declares the
/// `history` companion, i.e. Association reference sets were discovered and
/// ingested (`sct ndjson --refsets all`). A declared companion with zero
/// records is loaded-but-empty and counts as available; table existence or row
/// count never does, because `sct sqlite` always creates `concept_history`.
///
/// This reads only the two metadata keys the decision needs. Building a whole
/// `Provenance` costs ten queries and two JSON parses, and `transcode_one`
/// calls this once per mapped code.
pub fn history_evidence_loaded(conn: &Connection) -> bool {
    companion_declared(conn, COMPANION_HISTORY)
}

/// Whether ICD-10/OPCS-4 crossmap evidence was loaded: the database declares the
/// `payload_refsets` companion (Extended/Complex Map or Attribute Value files
/// were discovered, `sct ndjson --refsets all`), or - for databases built before
/// the marker was written - `crossmaps` already holds a classification row.
///
/// Table existence proves nothing: `sct sqlite` always creates `crossmaps` and
/// loads CTV3/Read 2 Simple Maps into it in every `--refsets` mode. The marker is
/// shared with Attribute Value refsets, so an Attribute-Value-only build is
/// reported as having maps that are then simply empty.
pub fn classification_maps_loaded(conn: &Connection) -> bool {
    if companion_declared(conn, COMPANION_PAYLOAD_REFSETS) {
        return true;
    }
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM crossmaps WHERE target_system IN ('icd10', 'opcs4'))",
        [],
        |row| row.get::<_, i64>(0),
    )
    .is_ok_and(|n| n != 0)
}

/// Refuse an ICD-10/OPCS-4 operation when the database carries no classification
/// map evidence, rather than answering "no map" for every code.
pub fn require_classification_maps(conn: &Connection, what: &str) -> Result<()> {
    anyhow::ensure!(
        classification_maps_loaded(conn),
        "{what} needs ICD-10/OPCS-4 maps, which this database did not load (its Extended/Complex \
         Map reference sets were never ingested). Rebuild with \
         `sct ndjson --refsets all` then `sct sqlite`."
    );
    Ok(())
}

fn companion_declared(conn: &Connection, kind: &str) -> bool {
    // A missing `metadata` table makes the query fail, which is the same answer
    // as an absent record: no evidence.
    let Ok((edition_label, companions)) = conn.query_row(
        "SELECT (SELECT value FROM metadata WHERE key = 'edition_label'), \
                (SELECT value FROM metadata WHERE key = 'companions')",
        [],
        |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
            ))
        },
    ) else {
        return false;
    };
    // A present but unpopulated table is treated as absent, as `read_sqlite` does.
    if edition_label.unwrap_or_default().is_empty() {
        return false;
    }
    companions
        .and_then(|json| serde_json::from_str::<Vec<CompanionArtifact>>(&json).ok())
        .is_some_and(|companions| companions.iter().any(|companion| companion.kind == kind))
}

/// Refuse an operation that explicitly requests history when the database
/// carries no Association evidence. `what` names the operation for the message.
pub fn require_history_evidence(conn: &Connection, what: &str) -> Result<()> {
    anyhow::ensure!(
        history_evidence_loaded(conn),
        "{what} needs historical association data, which this database did not load \
         (its Association reference sets were never ingested). Rebuild with \
         `sct ndjson --refsets all` then `sct sqlite`."
    );
    Ok(())
}

/// Load a provenance record from the `metadata` table, or `None` if either
/// the table is absent (older DB) or it contains no semantically present
/// provenance values.
pub fn read_sqlite(conn: &Connection) -> Result<Option<Provenance>> {
    let has_table: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='metadata')",
            [],
            |row| row.get(0),
        )
        .context("checking for the SQLite metadata table")?;
    if !has_table {
        return Ok(None);
    }

    let (
        edition_label,
        release_date,
        release_id,
        content_fingerprint,
        companions_json,
        source_paths_json,
        sct_version,
        created_at,
    ) = conn
        .query_row(
            "SELECT
                 MAX(CASE WHEN key = 'edition_label' THEN value END),
                 MAX(CASE WHEN key = 'release_date' THEN value END),
                 MAX(CASE WHEN key = 'release_id' THEN value END),
                 MAX(CASE WHEN key = 'content_fingerprint' THEN value END),
                 MAX(CASE WHEN key = 'companions' THEN value END),
                 MAX(CASE WHEN key = 'source_paths' THEN value END),
                 MAX(CASE WHEN key = 'sct_version' THEN value END),
                 MAX(CASE WHEN key = 'created_at' THEN value END)
             FROM metadata",
            [],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                ))
            },
        )
        .context("reading SQLite provenance metadata")?;

    let source_paths: Vec<String> = match source_paths_json {
        Some(value) => serde_json::from_str(&value)
            .context("parsing SQLite provenance metadata key `source_paths`")?,
        None => Vec::new(),
    };
    let companions: Vec<CompanionArtifact> = match companions_json {
        Some(value) => serde_json::from_str(&value)
            .context("parsing SQLite provenance metadata key `companions`")?,
        None => Vec::new(),
    };

    let scalar_present = [
        edition_label.as_deref(),
        release_date.as_deref(),
        release_id.as_deref(),
        sct_version.as_deref(),
        created_at.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| !value.trim().is_empty());
    let source_path_present = source_paths.iter().any(|path| !path.trim().is_empty());
    if !scalar_present
        && content_fingerprint.is_none()
        && companions.is_empty()
        && !source_path_present
    {
        return Ok(None);
    }

    Ok(Some(Provenance {
        type_tag: NDJSON_TYPE_TAG.to_string(),
        edition_label: edition_label.unwrap_or_default(),
        release_date: release_date.unwrap_or_default(),
        release_id: release_id.unwrap_or_default(),
        content_fingerprint,
        companions,
        source_paths,
        sct_version: sct_version.unwrap_or_default(),
        created_at: created_at.unwrap_or_default(),
    }))
}

// ---------------------------------------------------------------------------
// Helpers - edition classification and date extraction
// ---------------------------------------------------------------------------

/// Extract the release identifier from an input path - the final path
/// component with any `.zip` extension stripped.
fn release_id_from_path(p: &Path) -> String {
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let name = name.strip_suffix(".zip").unwrap_or(&name);
    let name = name.strip_suffix(".ZIP").unwrap_or(name);
    name.to_string()
}

/// Classify an edition from its release identifier. Recognises the common
/// SNOMED International and NHS TRUD naming conventions; falls back to the
/// raw id for anything unrecognised.
///
/// ```
/// use sct_rs::provenance::classify_edition;
/// assert_eq!(classify_edition("SnomedCT_MonolithRF2_PRODUCTION_20260701"), "UK Monolith");
/// assert_eq!(classify_edition("SnomedCT_InternationalRF2_PRODUCTION_20240101"), "International");
/// assert_eq!(classify_edition(""), "unknown");
/// ```
pub fn classify_edition(release_id: &str) -> String {
    let lower = release_id.to_lowercase();
    // Order matters: MonolithRF2 must be matched before "uk" since the
    // Monolith is UK-specific but has its own name.
    if lower.contains("monolithrf2") || lower.contains("monolith_rf2") {
        "UK Monolith".to_string()
    } else if lower.contains("ukclinical") {
        "UK Clinical".to_string()
    } else if lower.contains("ukdrug") {
        "UK Drug".to_string()
    } else if lower.contains("ukeditionrf2") || lower.contains("ukedition") {
        "UK Edition".to_string()
    } else if lower.contains("internationalrf2") || lower.contains("international_rf2") {
        "International".to_string()
    } else if release_id.is_empty() {
        "unknown".to_string()
    } else {
        release_id.to_string()
    }
}

/// Pull a YYYY-MM-DD date out of a release identifier by finding the first
/// 8-digit run that reads as a plausible date. Returns `None` if none found.
///
/// ```
/// use sct_rs::provenance::extract_release_date;
/// assert_eq!(
///     extract_release_date("SnomedCT_InternationalRF2_PRODUCTION_20240101T120000Z"),
///     Some("2024-01-01".to_string())
/// );
/// assert_eq!(extract_release_date("no date in here"), None);
/// ```
pub fn extract_release_date(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    for i in 0..bytes.len().saturating_sub(7) {
        if bytes[i..i + 8].iter().all(|b| b.is_ascii_digit()) {
            let year: u32 = s[i..i + 4].parse().ok()?;
            let month: u32 = s[i + 4..i + 6].parse().ok()?;
            let day: u32 = s[i + 6..i + 8].parse().ok()?;
            if (1990..=2100).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day)
            {
                return Some(format!(
                    "{}-{}-{}",
                    &s[i..i + 4],
                    &s[i + 4..i + 6],
                    &s[i + 6..i + 8]
                ));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_metadata_round_trips_companions() {
        let mut p = Provenance::from_rf2_paths(&[]);
        p.companions.push(CompanionArtifact {
            kind: COMPANION_HISTORY.into(),
            schema_version: 1,
            record_count: 7,
            content_fingerprint: "sha256:abc".into(),
        });
        let back = from_arrow_metadata(&to_arrow_metadata(&p)).unwrap();
        assert_eq!(back.companions, p.companions);
    }

    #[test]
    fn arrow_metadata_without_companions_key_reads_empty() {
        let p = Provenance::from_rf2_paths(&[]);
        let mut m = to_arrow_metadata(&p);
        m.remove("sct.companions");
        assert_eq!(from_arrow_metadata(&m).unwrap().companions, vec![]);
    }

    #[test]
    fn arrow_metadata_with_malformed_companions_reads_empty() {
        let p = Provenance::from_rf2_paths(&[]);
        let mut m = to_arrow_metadata(&p);
        m.insert("sct.companions".into(), "not-json".into());
        assert_eq!(from_arrow_metadata(&m).unwrap().companions, vec![]);
    }

    fn sqlite_with_metadata(entries: &[(&str, &str)]) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        create_sqlite_table(&conn).unwrap();
        for (key, value) in entries {
            conn.execute(
                "INSERT INTO metadata (key, value) VALUES (?1, ?2)",
                params![key, value],
            )
            .unwrap();
        }
        conn
    }

    #[test]
    fn sqlite_missing_collection_keys_remain_compatible() {
        let conn = sqlite_with_metadata(&[("edition_label", "International")]);
        let provenance = read_sqlite(&conn).unwrap().unwrap();
        assert!(provenance.source_paths.is_empty());
        assert!(provenance.companions.is_empty());
    }

    #[test]
    fn sqlite_whitespace_only_edition_label_is_absent() {
        let conn = sqlite_with_metadata(&[("edition_label", " \t\n")]);
        assert_eq!(read_sqlite(&conn).unwrap(), None);
    }

    #[test]
    fn sqlite_partial_provenance_without_edition_is_returned() {
        let companions = r#"[{"kind":"history","schema_version":1,"record_count":7,"content_fingerprint":"sha256:recorded"}]"#;
        let conn = sqlite_with_metadata(&[
            ("release_id", "custom-release-20260301"),
            ("content_fingerprint", "sha256:recorded"),
            ("companions", companions),
            ("sct_version", "0.28.0"),
        ]);
        let provenance = read_sqlite(&conn).unwrap().unwrap();
        assert_eq!(provenance.edition_label, "");
        assert_eq!(provenance.release_id, "custom-release-20260301");
        assert_eq!(
            provenance.content_fingerprint.as_deref(),
            Some("sha256:recorded")
        );
        assert_eq!(provenance.companions.len(), 1);
        assert_eq!(provenance.sct_version, "0.28.0");
    }

    #[test]
    fn sqlite_present_empty_fingerprint_is_not_treated_as_absent() {
        let conn = sqlite_with_metadata(&[("content_fingerprint", "")]);
        let provenance = read_sqlite(&conn).unwrap().unwrap();
        assert_eq!(provenance.content_fingerprint.as_deref(), Some(""));
    }

    #[test]
    fn sqlite_whitespace_scalars_and_blank_collections_are_absent() {
        let conn = sqlite_with_metadata(&[
            ("edition_label", " \t"),
            ("release_date", "\n"),
            ("release_id", " "),
            ("source_paths", r#"["", "  "]"#),
            ("companions", "[]"),
            ("sct_version", "\r\n"),
            ("created_at", " "),
        ]);
        assert_eq!(read_sqlite(&conn).unwrap(), None);
    }

    #[test]
    fn sqlite_wal_reads_release_identity_from_one_statement_snapshot() {
        use std::sync::{Arc, Barrier};
        use std::thread;
        use std::time::Duration;

        const RELEASES: [(&str, &str); 2] = [
            ("release-a-20260101", "2026-01-01"),
            ("release-b-20260701", "2026-07-01"),
        ];

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("provenance.db");
        let setup = Connection::open(&path).unwrap();
        let journal_mode: String = setup
            .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
            .unwrap();
        assert_eq!(journal_mode, "wal");
        create_sqlite_table(&setup).unwrap();
        setup
            .execute(
                "INSERT INTO metadata (key, value) VALUES ('release_id', ?1)",
                params![RELEASES[0].0],
            )
            .unwrap();
        setup
            .execute(
                "INSERT INTO metadata (key, value) VALUES ('release_date', ?1)",
                params![RELEASES[0].1],
            )
            .unwrap();
        drop(setup);

        let barrier = Arc::new(Barrier::new(2));
        let writer_barrier = Arc::clone(&barrier);
        let writer_path = path.clone();
        let writer = thread::spawn(move || {
            let mut conn = Connection::open(writer_path).unwrap();
            conn.busy_timeout(Duration::from_secs(5)).unwrap();
            writer_barrier.wait();
            for index in 0..500 {
                let release = RELEASES[index % RELEASES.len()];
                let tx = conn.transaction().unwrap();
                tx.execute(
                    "UPDATE metadata SET value = ?1 WHERE key = 'release_id'",
                    params![release.0],
                )
                .unwrap();
                tx.execute(
                    "UPDATE metadata SET value = ?1 WHERE key = 'release_date'",
                    params![release.1],
                )
                .unwrap();
                tx.commit().unwrap();
                thread::yield_now();
            }
        });

        let reader = Connection::open(&path).unwrap();
        reader.busy_timeout(Duration::from_secs(5)).unwrap();
        barrier.wait();
        for _ in 0..2_000 {
            let provenance = read_sqlite(&reader).unwrap().unwrap();
            assert!(
                RELEASES.contains(&(
                    provenance.release_id.as_str(),
                    provenance.release_date.as_str()
                )),
                "observed torn release identity: {:?} / {:?}",
                provenance.release_id,
                provenance.release_date
            );
        }
        writer.join().unwrap();
    }

    #[test]
    fn sqlite_rejects_malformed_source_paths() {
        for value in ["not-json", "{}", "[1]"] {
            let conn = sqlite_with_metadata(&[
                ("edition_label", "International"),
                ("source_paths", value),
            ]);
            let error = read_sqlite(&conn).unwrap_err();
            assert!(
                format!("{error:#}").contains("metadata key `source_paths`"),
                "unexpected error for {value:?}: {error:#}"
            );
        }
    }

    #[test]
    fn sqlite_rejects_malformed_companions() {
        for value in ["not-json", "{}", r#"[{"kind":"history"}]"#] {
            let conn =
                sqlite_with_metadata(&[("edition_label", "International"), ("companions", value)]);
            let error = read_sqlite(&conn).unwrap_err();
            assert!(
                format!("{error:#}").contains("metadata key `companions`"),
                "unexpected error for {value:?}: {error:#}"
            );
        }
    }

    /// A `crossmaps` table with no `metadata` table at all - what every
    /// database built before the `payload_refsets` companion existed looks
    /// like. `classification_maps_loaded` must still recognise it correctly
    /// from `crossmaps` row content; this is the only test that exercises
    /// that fallback, since a database built by the current pipeline always
    /// declares the companion.
    fn legacy_db_with_crossmap_rows(rows: &[(&str, &str, &str)]) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE crossmaps (
                source_system TEXT NOT NULL,
                source_code   TEXT NOT NULL,
                target_system TEXT NOT NULL,
                target_code   TEXT NOT NULL
            );",
        )
        .unwrap();
        for (source_system, source_code, target_system) in rows {
            conn.execute(
                "INSERT INTO crossmaps (source_system, source_code, target_system, target_code)
                 VALUES (?1, ?2, ?3, 'x')",
                params![source_system, source_code, target_system],
            )
            .unwrap();
        }
        conn
    }

    #[test]
    fn classification_maps_loaded_falls_back_to_crossmap_rows_on_a_pre_marker_database() {
        let conn = legacy_db_with_crossmap_rows(&[("snomed", "22298006", "icd10")]);
        assert!(classification_maps_loaded(&conn));
    }

    #[test]
    fn classification_maps_loaded_fallback_is_not_fooled_by_ctv3_read2_rows() {
        // CTV3/Read 2 Simple Maps load in every `--refsets` mode and use
        // target_system = 'snomed' (the reverse direction), so their presence
        // must not be read as evidence that classification maps were loaded.
        let conn = legacy_db_with_crossmap_rows(&[("ctv3", "X200E", "snomed")]);
        assert!(!classification_maps_loaded(&conn));
    }

    #[test]
    fn classification_maps_loaded_is_false_with_no_metadata_or_crossmaps_table_at_all() {
        let conn = Connection::open_in_memory().unwrap();
        assert!(!classification_maps_loaded(&conn));
    }

    #[test]
    fn classification_maps_loaded_trusts_a_declared_companion_over_empty_crossmaps() {
        // The companion marker means "Extended/Complex Map files were
        // discovered", which is valid evidence even when zero of their rows
        // happened to be ICD-10/OPCS-4 (loaded-but-empty, not unavailable).
        let conn = Connection::open_in_memory().unwrap();
        create_sqlite_table(&conn).unwrap();
        conn.execute_batch(
            "CREATE TABLE crossmaps (
                source_system TEXT NOT NULL,
                source_code   TEXT NOT NULL,
                target_system TEXT NOT NULL,
                target_code   TEXT NOT NULL
            );",
        )
        .unwrap();
        let mut p = Provenance::from_rf2_paths(&[]);
        p.companions.push(CompanionArtifact {
            kind: COMPANION_PAYLOAD_REFSETS.into(),
            schema_version: 1,
            record_count: 0,
            content_fingerprint: "sha256:empty".into(),
        });
        write_sqlite(&conn, &p).unwrap();
        assert!(classification_maps_loaded(&conn));
    }

    #[test]
    fn human_footer_neutralises_controls_without_changing_json() {
        let mut p = Provenance::from_rf2_paths(&[]);
        let value = "value\nFORGED\r\t\u{1b}[0m\u{2028}";
        p.edition_label = value.into();
        p.release_date = value.into();
        p.release_id = value.into();
        p.sct_version = value.into();
        let footer = p.human_footer();
        assert_eq!(footer.lines().count(), 5);
        assert!(!footer.contains(['\r', '\t', '\u{1b}', '\u{2028}']));
        assert_eq!(p.to_json_value()["edition_label"], value);
        assert_eq!(p.to_json_value()["release_id"], value);
    }

    #[test]
    fn classify_known_editions() {
        assert_eq!(
            classify_edition("SnomedCT_InternationalRF2_PRODUCTION_20260301T120000Z"),
            "International"
        );
        assert_eq!(
            classify_edition("SnomedCT_UKClinicalRF2_PRODUCTION_20250401T000001Z"),
            "UK Clinical"
        );
        assert_eq!(
            classify_edition("SnomedCT_UKDrugRF2_PRODUCTION_20250401T000001Z"),
            "UK Drug"
        );
        assert_eq!(
            classify_edition("SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z"),
            "UK Monolith"
        );
        assert_eq!(classify_edition(""), "unknown");
    }

    #[test]
    fn classify_unknown_falls_back_to_raw() {
        assert_eq!(
            classify_edition("some-custom-local-extension-v1"),
            "some-custom-local-extension-v1"
        );
    }

    #[test]
    fn extract_date_finds_yyyymmdd() {
        assert_eq!(
            extract_release_date("SnomedCT_InternationalRF2_PRODUCTION_20260301T120000Z"),
            Some("2026-03-01".into())
        );
    }

    #[test]
    fn extract_date_rejects_garbage() {
        assert_eq!(extract_release_date("release-99999999"), None);
        assert_eq!(extract_release_date("short"), None);
    }

    /// A `Provenance` with every current field populated, both companion
    /// descriptors, a composite source list and string values that exercise
    /// JSON escaping (quotes, backslashes, embedded newlines/tabs, Unicode).
    fn fully_populated_provenance() -> Provenance {
        Provenance {
            type_tag: NDJSON_TYPE_TAG.to_string(),
            edition_label: "UK \"Clinical\" \\ édition\nline two ✓".into(),
            release_date: "2026-03-11".into(),
            release_id: "SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z\t\"q\"\\".into(),
            content_fingerprint: Some(format!("sha256:{}", "ab".repeat(32))),
            companions: vec![
                CompanionArtifact {
                    kind: COMPANION_PAYLOAD_REFSETS.into(),
                    schema_version: 1,
                    record_count: 2,
                    content_fingerprint: format!("sha256:{}", "cd".repeat(32)),
                },
                CompanionArtifact {
                    kind: COMPANION_HISTORY.into(),
                    schema_version: 3,
                    record_count: u64::MAX,
                    content_fingerprint: format!("sha256:{}", "ef".repeat(32)),
                },
            ],
            source_paths: vec![
                "/data/International \"base\"/release".into(),
                "C:\\Users\\clinician\\UK extension\\".into(),
                "/data/ünïcødé/日本語\nwith-newline".into(),
            ],
            sct_version: "0.30.0".into(),
            created_at: "2026-04-14T10:00:00+01:00".into(),
        }
    }

    #[test]
    fn ndjson_line_roundtrip() {
        let p = fully_populated_provenance();
        let line = serde_json::to_string(&p).unwrap();
        // The header must stay a single NDJSON line despite embedded newlines.
        assert!(!line.contains('\n') && !line.contains('\r'), "{line}");
        let parsed = try_parse_ndjson_line(&line).expect("should parse");
        assert_eq!(
            parsed, p,
            "every provenance field must round-trip losslessly"
        );
        assert_eq!(
            parsed.companion(COMPANION_PAYLOAD_REFSETS),
            Some(&p.companions[0])
        );
        assert_eq!(parsed.companion(COMPANION_HISTORY), Some(&p.companions[1]));
    }

    #[test]
    fn ndjson_legacy_header_without_fingerprint_or_companions_uses_defaults() {
        let legacy = r#"{"_type":"sct_provenance","edition_label":"UK Monolith","release_date":"2026-03-11","release_id":"SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z","source_paths":["/tmp/release"],"sct_version":"0.3.10","created_at":"2026-04-14T10:00:00Z"}"#;
        let parsed = try_parse_ndjson_line(legacy).expect("legacy header should parse");
        assert_eq!(
            parsed,
            Provenance {
                type_tag: NDJSON_TYPE_TAG.to_string(),
                edition_label: "UK Monolith".into(),
                release_date: "2026-03-11".into(),
                release_id: "SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z".into(),
                content_fingerprint: None,
                companions: vec![],
                source_paths: vec!["/tmp/release".into()],
                sct_version: "0.3.10".into(),
                created_at: "2026-04-14T10:00:00Z".into(),
            }
        );
        // Absent optional fields are also omitted again on re-serialisation.
        let reserialised = serde_json::to_string(&parsed).unwrap();
        assert!(!reserialised.contains("content_fingerprint"));
        assert!(!reserialised.contains("companions"));
    }

    /// Arrow metadata written by a pre-`R97` build: no fingerprint and no
    /// companion keys.
    fn legacy_arrow_metadata() -> std::collections::HashMap<String, String> {
        [
            ("sct.edition_label", "UK Monolith"),
            ("sct.release_date", "2026-03-11"),
            (
                "sct.release_id",
                "SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z",
            ),
            ("sct.source_paths", r#"["/tmp/release"]"#),
            ("sct.sct_version", "0.3.10"),
            ("sct.created_at", "2026-04-14T10:00:00Z"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
    }

    fn legacy_arrow_provenance() -> Provenance {
        Provenance {
            type_tag: NDJSON_TYPE_TAG.to_string(),
            edition_label: "UK Monolith".into(),
            release_date: "2026-03-11".into(),
            release_id: "SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z".into(),
            content_fingerprint: None,
            companions: vec![],
            source_paths: vec!["/tmp/release".into()],
            sct_version: "0.3.10".into(),
            created_at: "2026-04-14T10:00:00Z".into(),
        }
    }

    #[test]
    fn arrow_metadata_round_trips_fully_populated_provenance() {
        let p = fully_populated_provenance();
        let m = to_arrow_metadata(&p);
        assert!(
            !m.contains_key("_type") && !m.contains_key("sct._type"),
            "the discriminator is reconstructed, not stored: {m:?}"
        );
        let back = from_arrow_metadata(&m).expect("edition label is present");
        assert_eq!(back, p, "every provenance field must round-trip losslessly");
        assert_eq!(back.type_tag, NDJSON_TYPE_TAG);
    }

    #[test]
    fn arrow_legacy_metadata_without_fingerprint_or_companions_uses_defaults() {
        let m = legacy_arrow_metadata();
        assert_eq!(from_arrow_metadata(&m), Some(legacy_arrow_provenance()));
        // Re-serialising keeps the fingerprint absent rather than inventing one.
        let rewritten = to_arrow_metadata(&legacy_arrow_provenance());
        assert!(!rewritten.contains_key("sct.content_fingerprint"));
        assert_eq!(
            rewritten.get("sct.companions").map(String::as_str),
            Some("[]")
        );
    }

    /// Write a one-column Arrow IPC file with `metadata` on its schema, then
    /// reopen it with `FileReader` and return the schema metadata it reads.
    #[cfg(feature = "cli")]
    fn arrow_ipc_metadata_round_trip(
        metadata: std::collections::HashMap<String, String>,
    ) -> std::collections::HashMap<String, String> {
        use arrow::array::{ArrayRef, StringArray};
        use arrow::datatypes::{DataType, Field, Schema};
        use arrow::ipc::reader::FileReader;
        use arrow::ipc::writer::FileWriter;
        use arrow::record_batch::RecordBatch;
        use std::sync::Arc;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("provenance.arrow");
        let schema = Arc::new(
            Schema::new(vec![Field::new("id", DataType::Utf8, false)]).with_metadata(metadata),
        );
        let column: ArrayRef = Arc::new(StringArray::from(vec!["22298006"]));
        let batch = RecordBatch::try_new(schema.clone(), vec![column]).unwrap();
        let mut writer =
            FileWriter::try_new(std::fs::File::create(&path).unwrap(), &schema).unwrap();
        writer.write(&batch).unwrap();
        writer.finish().unwrap();
        drop(writer);

        let reader = FileReader::try_new(std::fs::File::open(&path).unwrap(), None).unwrap();
        reader.schema().metadata().into()
    }

    #[cfg(feature = "cli")]
    #[test]
    fn arrow_ipc_file_round_trips_fully_populated_provenance() {
        let p = fully_populated_provenance();
        let read = arrow_ipc_metadata_round_trip(to_arrow_metadata(&p));
        let back = from_arrow_metadata(&read).expect("edition label is present");
        assert_eq!(back, p, "every provenance field must survive an IPC file");
        assert_eq!(
            back.companion(COMPANION_PAYLOAD_REFSETS),
            Some(&p.companions[0])
        );
        assert_eq!(back.companion(COMPANION_HISTORY), Some(&p.companions[1]));
    }

    #[cfg(feature = "cli")]
    #[test]
    fn arrow_ipc_legacy_file_without_fingerprint_or_companions_uses_defaults() {
        let read = arrow_ipc_metadata_round_trip(legacy_arrow_metadata());
        assert!(!read.contains_key("sct.content_fingerprint"));
        assert!(!read.contains_key("sct.companions"));
        assert_eq!(from_arrow_metadata(&read), Some(legacy_arrow_provenance()));
    }

    #[test]
    fn ndjson_line_rejects_concept_record() {
        let concept = r#"{"id":"123","fsn":"foo","preferred_term":"foo"}"#;
        assert!(try_parse_ndjson_line(concept).is_none());
    }
}
