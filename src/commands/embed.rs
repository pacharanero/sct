// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `sct embed` - Generate vector embeddings from a SNOMED CT NDJSON artefact
//! and write an Apache Arrow IPC file for vector search.
//!
//! Ollama runs locally by default. The default model is `nomic-embed-text`
//! (768 dimensions).
//!
//! Output format: Arrow IPC (`.arrow`) with columns:
//!   id            - SCTID (UTF-8)
//!   preferred_term - preferred term (UTF-8)
//!   hierarchy     - top-level hierarchy name (UTF-8)
//!   active        - false for a concept SNOMED International has retired
//!                   (only present when the source NDJSON was built with
//!                   `sct ndjson --include-inactive`; otherwise every row is
//!                   true)
//!   embedding     - FixedSizeList<Float32>(dim)
//!
//! The Arrow IPC file can be queried directly in DuckDB:
//!   SELECT id, preferred_term,
//!          array_cosine_similarity(embedding, $query_vec::FLOAT[768]) AS score
//!   FROM read_ipc_auto('snomed-embeddings.arrow')
//!   ORDER BY score DESC LIMIT 10;
//!
//! It can also be imported into LanceDB or any Arrow-compatible vector store.

use anyhow::{Context, Result};
use arrow::array::{BooleanArray, FixedSizeListArray, Float32Array, StringArray};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::ipc::writer::FileWriter;
use arrow::record_batch::RecordBatch;
use clap::Parser;
use std::io::{BufRead, BufReader};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::commands::embedding_profile::{self, EmbeddingProfile};
use crate::commands::ollama;
use crate::provenance::{self, Provenance};
use crate::schema::ConceptRecord;

#[derive(Parser, Debug)]
pub struct Args {
    /// NDJSON artefact produced by `sct ndjson`. Use `-` for stdin.
    #[arg(
        long = "ndjson",
        alias = "input",
        short = 'i',
        value_hint = clap::ValueHint::FilePath,
        value_name = "NDJSON",
        value_parser = crate::paths::tilde_pathbuf
    )]
    pub input: PathBuf,

    /// Supported Ollama embedding model: nomic-embed-text,
    /// nomic-embed-text:v1.5, nomic-embed-text-v2-moe,
    /// qwen3-embedding:0.6b, or embeddinggemma.
    #[arg(long, default_value = "nomic-embed-text")]
    pub model: String,

    /// Ollama API base URL. A remote host receives the concept text.
    #[arg(long, default_value = "http://localhost:11434")]
    pub ollama_url: String,

    /// Output Arrow IPC file.
    ///
    /// Defaults to the input's name with an `-embeddings.arrow` suffix
    /// (`uk-monolith-42.ndjson` → `uk-monolith-42-embeddings.arrow`), written
    /// to the working directory. Reading from stdin gives
    /// `snomed-embeddings.arrow`.
    #[arg(long, short, value_parser = crate::paths::tilde_pathbuf)]
    pub output: Option<PathBuf>,

    /// Number of concepts to embed per Ollama API call (at least 1).
    #[arg(long, default_value = "64", value_parser = parse_batch_size)]
    pub batch_size: usize,
}

/// Reject zero while parsing arguments: a batch must hold at least one concept.
fn parse_batch_size(value: &str) -> Result<usize, std::num::ParseIntError> {
    value.parse::<NonZeroUsize>().map(NonZeroUsize::get)
}

// ---------------------------------------------------------------------------
// Main entry point
// ---------------------------------------------------------------------------

pub fn run(args: Args) -> Result<()> {
    // Rust callers can construct Args without going through clap.
    anyhow::ensure!(args.batch_size > 0, "--batch-size must be at least 1");
    let profile = embedding_profile::resolve(&args.model)?;
    let output = crate::commands::resolve_output(
        args.output.as_deref(),
        &args.input,
        crate::paths::suffix::EMBEDDINGS,
    )?;

    // Open input
    let input: Box<dyn std::io::Read> = if args.input.as_os_str() == "-" {
        Box::new(std::io::stdin())
    } else {
        Box::new(
            std::fs::File::open(&args.input)
                .with_context(|| format!("opening {}", args.input.display()))?,
        )
    };

    let pb = crate::progress::spinner("Probing Ollama...");

    // Probe with one document so an unreachable server or wrong model fails
    // before the input is read.
    let probe_text = profile.format_document("SNOMED CT concept");
    ollama::embed(&args.ollama_url, &args.model, profile, &[probe_text])
        .context("probing the Ollama embedding model")?;
    let dim = profile.expected_dimensions;
    let initial_ollama_info = ollama::inspect(&args.ollama_url, &args.model);

    pb.set_message(format!(
        "Ollama ready - model={}, dim={dim}. Reading concepts...",
        args.model
    ));

    // Read all concepts (we must buffer to produce the Arrow batch later)
    let reader = BufReader::new(input);
    let mut concepts: Vec<ConceptRecord> = Vec::new();
    let mut prov: Option<Provenance> = None;
    for line in reader.lines() {
        let line = line.context("reading input")?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(p) = provenance::try_parse_ndjson_line(&line) {
            prov = Some(p);
            continue;
        }
        let record: ConceptRecord = serde_json::from_str(&line).context("parsing NDJSON record")?;
        concepts.push(record);
    }

    pb.finish_and_clear();
    let bar = crate::progress::count_bar(concepts.len() as u64);
    bar.set_message(format!("Embedding (batches of {})", args.batch_size));

    // Append each checked batch directly to the buffer Arrow will own. Only
    // the current batch needs formatted texts and separate response vectors.
    let mut values = Vec::new();
    let value_count = concepts
        .len()
        .checked_mul(dim)
        .context("too many embedding values")?;
    values
        .try_reserve_exact(value_count)
        .context("allocating the embedding buffer")?;
    for (index, chunk) in concepts.chunks(args.batch_size).enumerate() {
        let texts: Vec<_> = chunk
            .iter()
            .map(|record| embed_text(profile, record))
            .collect();
        let vectors =
            ollama::embed(&args.ollama_url, &args.model, profile, &texts).with_context(|| {
                let offset = index * args.batch_size;
                format!(
                    "embedding concepts {} to {}",
                    offset + 1,
                    offset + chunk.len()
                )
            })?;
        for vector in vectors {
            values.extend(vector);
        }
        bar.inc(chunk.len() as u64);
    }

    let final_ollama_info = ollama::inspect(&args.ollama_url, &args.model);
    let model_digest = match (
        initial_ollama_info.model_digest.as_deref(),
        final_ollama_info.model_digest.as_deref(),
    ) {
        (Some(initial), Some(final_digest)) => {
            anyhow::ensure!(
                initial == final_digest,
                "Ollama model {} changed during the embedding build ({initial} -> {final_digest}); discard this build and retry with a stable model tag",
                args.model
            );
            Some(final_digest)
        }
        _ => {
            eprintln!(
                "note: Ollama did not expose a stable model digest, so the artefact cannot record immutable model identity"
            );
            None
        }
    };

    bar.finish_and_clear();
    let pb = crate::progress::spinner("Writing Arrow IPC file...");

    write_arrow(
        &concepts,
        values,
        profile,
        &output,
        prov.as_ref(),
        &args.model,
        model_digest,
    )?;

    pb.finish_with_message(format!(
        "Done. {} embeddings (dim={}) → {}",
        concepts.len(),
        dim,
        output.display()
    ));

    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Version marker for the document-text scheme below, recorded in the Arrow
/// metadata for diagnostics and future compatibility checks. Bump whenever
/// `embed_text` changes shape (v2 = `search_document:` prefix plus
/// PT/FSN/synonyms/hierarchy composition).
pub const EMBED_TEXT_SCHEME: &str = "2";

/// Build the text string that will be embedded for a concept.
///
/// The selected embedding profile applies the model-specific document
/// formatting. `sct semantic` applies the corresponding query formatting.
fn embed_text(profile: EmbeddingProfile, r: &ConceptRecord) -> String {
    let path = r.hierarchy_path.join(" > ");
    let body = if r.synonyms.is_empty() {
        format!("{}. {}. Hierarchy: {}.", r.preferred_term, r.fsn, path)
    } else {
        format!(
            "{}. {}. Synonyms: {}. Hierarchy: {}.",
            r.preferred_term,
            r.fsn,
            r.synonyms.join(", "),
            path
        )
    };
    profile.format_document(&body)
}

/// Write an Arrow IPC file with columns: id, preferred_term, hierarchy, active, embedding.
/// Provenance (if known), the embedding model, and the text scheme are attached
/// to the schema-level metadata so `sct semantic` can cite the source release
/// and refuse to search with a mismatched model (same-dimension model swaps
/// produce silently garbage similarity scores otherwise).
fn write_arrow(
    concepts: &[ConceptRecord],
    values: Vec<f32>,
    profile: EmbeddingProfile,
    path: &Path,
    prov: Option<&Provenance>,
    model: &str,
    model_digest: Option<&str>,
) -> Result<()> {
    let dim = profile.expected_dimensions as i32;
    let item_field = Arc::new(Field::new("item", DataType::Float32, false));
    let schema = Schema::new(vec![
        Field::new("id", DataType::Utf8, false),
        Field::new("preferred_term", DataType::Utf8, false),
        Field::new("hierarchy", DataType::Utf8, false),
        Field::new("active", DataType::Boolean, false),
        Field::new(
            "embedding",
            DataType::FixedSizeList(item_field.clone(), dim),
            false,
        ),
    ]);
    let mut metadata = prov.map(provenance::to_arrow_metadata).unwrap_or_default();
    metadata.insert("sct.embedding_model".into(), model.to_string());
    if let Some(digest) = model_digest {
        metadata.insert("sct.embedding_model_digest".into(), digest.to_string());
    }
    metadata.insert(embedding_profile::METADATA_KEY.into(), profile.id.into());
    metadata.insert("sct.embed_text_scheme".into(), EMBED_TEXT_SCHEME.into());
    let schema = Arc::new(schema.with_metadata(metadata));

    let ids = StringArray::from_iter_values(concepts.iter().map(|c| c.id.as_str()));
    let terms = StringArray::from_iter_values(concepts.iter().map(|c| c.preferred_term.as_str()));
    let hierarchies = StringArray::from_iter_values(concepts.iter().map(|c| c.hierarchy.as_str()));
    let active = BooleanArray::from_iter(concepts.iter().map(|c| Some(c.active)));

    let embedding_array = FixedSizeListArray::try_new_with_length(
        item_field,
        dim,
        Arc::new(Float32Array::from(values)),
        None,
        concepts.len(),
    )
    .context("building the Arrow embedding column")?;

    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(ids),
            Arc::new(terms),
            Arc::new(hierarchies),
            Arc::new(active),
            Arc::new(embedding_array),
        ],
    )
    .context("building Arrow record batch")?;

    let file =
        std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?;
    let mut writer = FileWriter::try_new(file, &schema).context("creating Arrow IPC writer")?;
    writer.write(&batch).context("writing Arrow batch")?;
    writer.finish().context("finalising Arrow IPC file")?;

    Ok(())
}
