// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `sct ndjson` - Convert an RF2 Snapshot directory to a canonical NDJSON artefact.

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};
use std::io::{BufRead, BufReader, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

use super::output_path;
use crate::format::single_line;
use crate::provenance::{self, Provenance};
use crate::rf2::{discover_rf2_files_checked, Rf2Dataset};

/// Which reference sets to load from RF2.
#[derive(ValueEnum, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RefsetMode {
    /// Skip all generic refset membership (language and simple-map refsets still load).
    None,
    /// Load concept-level simple refsets (default).
    #[default]
    Simple,
    /// Load all supported families, including map payloads, AttributeValue,
    /// Association history and OWL expressions. Larger and slower.
    All,
}

#[derive(Parser, Debug)]
pub struct Args {
    /// Path to an RF2 Snapshot directory, or a .zip archive of an RF2 release.
    /// May be specified multiple times to layer a base release with one or more
    /// extensions (e.g. UK clinical + drug extension).
    #[arg(long = "rf2", required = true, num_args = 1.., value_parser = crate::paths::tilde_pathbuf)]
    pub rf2_dirs: Vec<PathBuf>,

    /// BCP-47 locale for preferred term selection (e.g. en-GB, en-US).
    #[arg(long, default_value = "en-GB")]
    pub locale: String,

    /// Output file path (NDJSON). Defaults to a slugified version of the first
    /// RF2 directory name. Use `-o -` to write to stdout.
    #[arg(long, short, value_parser = crate::paths::tilde_pathbuf)]
    pub output: Option<PathBuf>,

    /// Include inactive concepts in output (omitted by default).
    #[arg(long, default_value_t = false)]
    pub include_inactive: bool,

    /// Which reference sets to include. `simple` (default) loads concept-level
    /// Simple refsets such as SCR exclusion; `none` skips them; `all` additionally
    /// loads ComplexMap, ExtendedMap, AttributeValue, Association and OWLExpression
    /// refsets. Use `all` for `sct lookup --owl`.
    #[arg(long, value_enum, default_value_t = RefsetMode::default())]
    pub refsets: RefsetMode,
}

/// Placeholder with the exact shape and length of a real content fingerprint
/// (`sha256:` + 64 hex chars). The provenance header is written first with this
/// placeholder so records can stream straight to the file; once the true
/// fingerprint is known the placeholder is overwritten in place.
const FINGERPRINT_PLACEHOLDER: &str =
    "sha256:0000000000000000000000000000000000000000000000000000000000000000";
const FINGERPRINT_FIELD_PREFIX: &str = "\"content_fingerprint\":\"";

fn fingerprint_offset(provenance_line: &str) -> Result<u64> {
    let offset = provenance_line
        .find(FINGERPRINT_FIELD_PREFIX)
        .context("locating content fingerprint in provenance header")?
        + FINGERPRINT_FIELD_PREFIX.len();
    anyhow::ensure!(
        provenance_line[offset..].starts_with(FINGERPRINT_PLACEHOLDER),
        "provenance header does not contain the fingerprint placeholder"
    );
    Ok(offset as u64)
}

/// Stream every concept record to `writer`. Each record is serialised exactly
/// once: the same bytes feed the content fingerprint and the output, halving
/// the serialisation work of the previous collect-then-write implementation.
fn stream_records_to(dataset: &Rf2Dataset, args: &Args, writer: &mut impl Write) -> Result<String> {
    let mut fingerprint = provenance::ContentFingerprint::new();
    crate::builder::stream_records(dataset, &args.locale, args.include_inactive, |record| {
        let encoded = serde_json::to_vec(&record).context("serialising record")?;
        fingerprint.update(&encoded);
        writer.write_all(&encoded)?;
        writer.write_all(b"\n")?;
        Ok(())
    })?;
    Ok(fingerprint.finish())
}

pub fn run(args: Args) -> Result<()> {
    let output_path = match &args.output {
        Some(p) if p.as_os_str() == "-" => None,
        Some(p) => Some(p.clone()),
        None => {
            let first = args.rf2_dirs.first().context("missing RF2 input")?;
            let slug = slugify_path(first);
            let filename = format!("{}.ndjson", slug);
            eprintln!("Output: {}", filename);
            Some(PathBuf::from(filename))
        }
    };
    // Publication also removes stale companions. Check every destination
    // against each layer, including families skipped by this import mode.
    let destinations: Vec<_> = output_path
        .iter()
        .flat_map(|main| std::iter::once(main.clone()).chain(companion_paths(main)))
        .collect();
    for dest in &destinations {
        output_path::check_config(dest)?;
    }

    // Scan in layer order and keep extracted files alive until the build finishes.
    let mut temp_dirs = Vec::new();
    let mut all_files = crate::rf2::Rf2Files::default();
    for path in &args.rf2_dirs {
        for dest in &destinations {
            output_path::check(dest, "RF2 archive", path)?;
        }
        let (dir, temp) = maybe_extract_zip(path)?;
        temp_dirs.extend(temp);
        eprintln!("Scanning {}", path.display());
        let found = discover_rf2_files_checked(&dir, |input| {
            for dest in &destinations {
                output_path::check(dest, "RF2 file", input)?;
            }
            Ok(())
        })
        .with_context(|| format!("scanning {}", path.display()))?;
        all_files.concept_files.extend(found.concept_files);
        all_files.description_files.extend(found.description_files);
        all_files
            .relationship_files
            .extend(found.relationship_files);
        all_files.lang_refset_files.extend(found.lang_refset_files);
        all_files.simple_map_files.extend(found.simple_map_files);
        all_files.refset_files.extend(found.refset_files);
        all_files
            .extended_map_files
            .extend(found.extended_map_files);
        all_files.complex_map_files.extend(found.complex_map_files);
        all_files
            .attribute_value_files
            .extend(found.attribute_value_files);
        all_files.association_files.extend(found.association_files);
        all_files
            .owl_expression_files
            .extend(found.owl_expression_files);
    }

    if args.refsets == RefsetMode::None {
        all_files.refset_files.clear();
    }
    if args.refsets != RefsetMode::All {
        all_files.extended_map_files.clear();
        all_files.complex_map_files.clear();
        all_files.attribute_value_files.clear();
        all_files.association_files.clear();
        all_files.owl_expression_files.clear();
    }

    if all_files.concept_files.is_empty() {
        anyhow::bail!(
            "No sct2_Concept_Snapshot_*.txt files found. \
             Check that the supplied path(s) point to an RF2 Snapshot directory."
        );
    }

    eprintln!(
        "Found: {} concept, {} description, {} relationship, {} lang refset, {} simple map, {} simple refset, {} extended map, {} complex map, {} attribute value, {} association, {} OWL expression file(s)",
        all_files.concept_files.len(),
        all_files.description_files.len(),
        all_files.relationship_files.len(),
        all_files.lang_refset_files.len(),
        all_files.simple_map_files.len(),
        all_files.refset_files.len(),
        all_files.extended_map_files.len(),
        all_files.complex_map_files.len(),
        all_files.attribute_value_files.len(),
        all_files.association_files.len(),
        all_files.owl_expression_files.len(),
    );

    if let Some(path) = &output_path {
        check_owl_destination(path)?;
    }
    // Stage OWL first. Only the file and manifest survive into the concept join.
    let mut provenance = Provenance::from_rf2_paths(&args.rf2_dirs);
    let pending_owl = if all_files.owl_expression_files.is_empty() {
        None
    } else {
        let path = output_path.as_deref().context(
            "OWL expressions require companion NDJSON files; use --output <FILE> instead of stdout",
        )?;
        let (file, manifest) =
            write_owl_sidecar(&owl_sidecar_path(path), &all_files.owl_expression_files)?;
        provenance.companions.push(manifest);
        Some(file)
    };

    // --- Load dataset ---
    eprintln!("Loading RF2 data...");
    let dataset =
        Rf2Dataset::load(&all_files, args.include_inactive).context("loading RF2 files")?;

    // --- Build + write output records (single streaming pass) ---
    // Records are built and written one at a time instead of materialising the
    // full record set: on a national edition that set runs to gigabytes and
    // previously dominated peak memory alongside the loaded dataset.
    eprintln!(
        "Building and writing {} concept records (locale={}, include_inactive={})...",
        dataset.concepts.len(),
        args.locale,
        args.include_inactive
    );

    // Discovery, not row count, decides whether history evidence exists: an
    // Association file whose active rows are all filtered out is loaded-but-empty.
    let history_loaded = !all_files.association_files.is_empty() || !dataset.history.is_empty();
    let payload_refset_count = dataset.extended_map_members.len()
        + dataset.complex_map_members.len()
        + dataset.attribute_value_members.len();
    // Likewise for Extended/Complex Map and Attribute Value files: a discovered
    // but empty file is loaded-but-empty, distinct from never having asked.
    let payload_refsets_loaded = !all_files.extended_map_files.is_empty()
        || !all_files.complex_map_files.is_empty()
        || !all_files.attribute_value_files.is_empty()
        || payload_refset_count > 0;
    anyhow::ensure!(
        output_path.is_some() || (!payload_refsets_loaded && !history_loaded),
        "--refsets all found payload/history records that require companion NDJSON files; use --output <FILE> instead of stdout"
    );

    // Provenance header line. Emitted before any concept records so that
    // downstream tools (`sct sqlite`, `sct info`, etc.) can cite the source
    // edition and release date without the user having to remember them.
    //
    // The content fingerprint is only known after every record has been
    // serialised, but records stream to keep memory flat. For file output the
    // header therefore carries a fixed-length placeholder fingerprint that is
    // overwritten in place afterwards; for stdout (not seekable) records are
    // spooled to a temp file and copied out after the real header.
    let payload_refset_fingerprint = if payload_refsets_loaded {
        Some(fingerprint_refset_records(&dataset)?)
    } else {
        None
    };
    let history_fingerprint = if history_loaded {
        Some(fingerprint_history_records(&dataset)?)
    } else {
        None
    };

    if let Some(fingerprint) = &payload_refset_fingerprint {
        provenance.companions.push(provenance::CompanionArtifact {
            kind: provenance::COMPANION_PAYLOAD_REFSETS.to_string(),
            schema_version: crate::schema::REFSET_SIDECAR_SCHEMA_VERSION,
            record_count: payload_refset_count as u64,
            content_fingerprint: fingerprint.clone(),
        });
    }
    if let Some(fingerprint) = &history_fingerprint {
        provenance.companions.push(provenance::CompanionArtifact {
            kind: provenance::COMPANION_HISTORY.to_string(),
            schema_version: crate::schema::HISTORY_SIDECAR_SCHEMA_VERSION,
            record_count: dataset.history.len() as u64,
            content_fingerprint: fingerprint.clone(),
        });
    }
    provenance.content_fingerprint = Some(FINGERPRINT_PLACEHOLDER.to_string());
    let prov_line = serde_json::to_string(&provenance).context("serialising provenance")?;

    let (fingerprint, pending_main) = match &output_path {
        Some(path) => {
            let file = temporary_output(path, "output file")?;
            let mut writer = BufWriter::new(file);
            let fp_offset = fingerprint_offset(&prov_line)?;
            writer.write_all(prov_line.as_bytes())?;
            writer.write_all(b"\n")?;

            let fingerprint = stream_records_to(&dataset, &args, &mut writer)?;

            let mut file = writer
                .into_inner()
                .map_err(|e| anyhow::anyhow!("flushing output: {e}"))?;
            file.as_file_mut().seek(SeekFrom::Start(fp_offset))?;
            file.write_all(fingerprint.as_bytes())?;
            file.as_file()
                .sync_all()
                .with_context(|| format!("syncing output file for {}", path.display()))?;
            (fingerprint, Some(file))
        }
        None => {
            // Stdout is not seekable: spool records to an unnamed temp file
            // while fingerprinting, then emit the real header and copy.
            let mut spool = tempfile::tempfile().context("creating stdout spool file")?;
            let fingerprint = {
                let mut w = BufWriter::new(&mut spool);
                let fp = stream_records_to(&dataset, &args, &mut w)?;
                w.flush()?;
                fp
            };
            provenance.content_fingerprint = Some(fingerprint.clone());
            let prov_line = serde_json::to_string(&provenance).context("serialising provenance")?;
            let stdout = std::io::stdout();
            let mut out = BufWriter::new(stdout.lock());
            out.write_all(prov_line.as_bytes())?;
            out.write_all(b"\n")?;
            spool.seek(SeekFrom::Start(0))?;
            std::io::copy(&mut spool, &mut out).context("copying spooled records to stdout")?;
            out.flush()?;
            (fingerprint, None)
        }
    };
    provenance.content_fingerprint = Some(fingerprint);

    // Prepare every file before replacing any existing bundle member. Companion
    // files publish first and the manifest-bearing main stream publishes last.
    if let Some(path) = &output_path {
        let refset_sidecar = refset_sidecar_path(path);
        let pending_refsets = payload_refset_fingerprint
            .as_deref()
            .map(|expected| write_refset_sidecar(&refset_sidecar, &dataset, &provenance, expected))
            .transpose()?;

        let history_sidecar = history_sidecar_path(path);
        let pending_history = history_fingerprint
            .as_deref()
            .map(|expected| write_history_sidecar(&history_sidecar, &dataset, expected))
            .transpose()?;

        let wrote_refsets = pending_refsets.is_some();
        let wrote_history = pending_history.is_some();
        publish_outputs(vec![
            PendingOutput {
                path: refset_sidecar.clone(),
                temp: pending_refsets,
                label: "payload-refset companion",
            },
            PendingOutput {
                path: history_sidecar.clone(),
                temp: pending_history,
                label: "history companion",
            },
            PendingOutput {
                path: owl_sidecar_path(path),
                temp: pending_owl,
                label: "OWL companion",
            },
            PendingOutput {
                path: path.clone(),
                temp: Some(pending_main.context("missing pending main NDJSON output")?),
                label: "main NDJSON artefact",
            },
        ])?;

        if wrote_refsets {
            eprintln!(
                "Wrote {} payload refset rows to {}",
                payload_refset_count,
                refset_sidecar.display()
            );
        }
        if wrote_history {
            eprintln!(
                "Wrote {} history rows to {}",
                dataset.history.len(),
                history_sidecar.display()
            );
        }
        if let Some(owl) = provenance.companion(provenance::COMPANION_OWL) {
            eprintln!(
                "Wrote {} OWL expression rows to {}",
                owl.record_count,
                single_line(&owl_sidecar_path(path).to_string_lossy())
            );
        }
    }

    crate::progress::debug_mem("ndjson written");
    eprintln!("Done.");
    Ok(())
}

pub(super) fn companion_paths(main: &Path) -> [PathBuf; 3] {
    [
        refset_sidecar_path(main),
        history_sidecar_path(main),
        owl_sidecar_path(main),
    ]
}

// Preserve the native path bytes. Lossy UTF-8 conversion can redirect a
// companion write or stale-file removal into a different directory.
fn companion_path(ndjson: &Path, suffix: &str) -> PathBuf {
    // Existing bundles named exactly `.ndjson` have an empty stem for history
    // and refsets. OWL has always used Path::extension, giving `.ndjson.owl.ndjson`.
    if suffix != ".owl.ndjson" && ndjson.file_name().is_some_and(|name| name == ".ndjson") {
        return ndjson.with_file_name(suffix);
    }
    let mut path = ndjson.to_path_buf();
    if path.extension().is_some_and(|ext| ext == "ndjson") {
        path.set_extension("");
    }
    path.as_mut_os_string().push(suffix);
    path
}

/// Derive the OWL expression companion path: `foo.ndjson` → `foo.owl.ndjson`.
pub fn owl_sidecar_path(ndjson: &Path) -> PathBuf {
    companion_path(ndjson, ".owl.ndjson")
}

/// Derive the history sidecar path: `foo.ndjson` → `foo.history.ndjson`.
pub fn history_sidecar_path(ndjson: &Path) -> PathBuf {
    companion_path(ndjson, ".history.ndjson")
}

/// Derive the payload-refset sidecar path: `foo.ndjson` → `foo.refsets.ndjson`.
pub fn refset_sidecar_path(ndjson: &Path) -> PathBuf {
    companion_path(ndjson, ".refsets.ndjson")
}

// Older versions never reserved this filename. Don't replace or remove an
// unrelated file when upgrading an existing bundle.
pub(super) fn check_owl_destination(main: &Path) -> Result<()> {
    let sidecar = owl_sidecar_path(main);
    if !sidecar.is_symlink() && !sidecar.try_exists()? {
        return Ok(());
    }
    let declared = if main.is_file() {
        let file = std::fs::File::open(main)?;
        BufReader::new(file)
            .lines()
            .next()
            .transpose()?
            .and_then(|line| provenance::try_parse_ndjson_line(&line))
            .is_some_and(|header| header.companion(provenance::COMPANION_OWL).is_some())
    } else {
        false
    };
    anyhow::ensure!(
        declared,
        "refusing to replace undeclared OWL companion {}",
        single_line(&sidecar.to_string_lossy())
    );
    Ok(())
}

fn write_owl_sidecar(
    path: &Path,
    sources: &[PathBuf],
) -> Result<(NamedTempFile, provenance::CompanionArtifact)> {
    let members = crate::rf2::owl_members(sources)?;
    let record_count = members.len() as u64;
    let mut file = temporary_output(path, "OWL companion")?;
    let mut fingerprint = provenance::ContentFingerprint::new();
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        let mut line = Vec::new();
        for member in members {
            line.clear();
            serde_json::to_writer(&mut line, &member)?;
            fingerprint.update(&line);
            writer.write_all(&line)?;
            writer.write_all(b"\n")?;
        }
        writer.flush()?;
    }
    file.as_file().sync_all().context("syncing OWL companion")?;
    Ok((
        file,
        provenance::CompanionArtifact {
            kind: provenance::COMPANION_OWL.into(),
            schema_version: crate::schema::OWL_SIDECAR_SCHEMA_VERSION,
            record_count,
            content_fingerprint: fingerprint.finish(),
        },
    ))
}

/// Both `sqlite` and `info` fingerprint the original records, independently
/// of how the consumer uses or projects the expression text.
pub(super) fn read_owl_sidecar(
    lines: impl Iterator<Item = std::io::Result<String>>,
    mut visit: impl FnMut(crate::schema::OwlExpressionMember) -> Result<()>,
) -> Result<provenance::CompanionArtifact> {
    let mut fingerprint = provenance::ContentFingerprint::new();
    let mut record_count = 0;
    for (index, line) in lines.enumerate() {
        let line = line.context("reading OWL companion")?;
        if line.trim().is_empty() {
            continue;
        }
        fingerprint.update(line.as_bytes());
        let member = serde_json::from_str(&line)
            .with_context(|| format!("parsing OWL expression member on line {}", index + 1))?;
        visit(member)?;
        record_count += 1;
    }
    Ok(provenance::CompanionArtifact {
        kind: provenance::COMPANION_OWL.into(),
        schema_version: crate::schema::OWL_SIDECAR_SCHEMA_VERSION,
        record_count,
        content_fingerprint: fingerprint.finish(),
    })
}

fn for_each_refset_record(
    dataset: &Rf2Dataset,
    mut f: impl FnMut(crate::schema::RefsetMemberRecord) -> Result<()>,
) -> Result<()> {
    use crate::schema::RefsetMemberRecord;

    for member in &dataset.complex_map_members {
        f(RefsetMemberRecord::ComplexMap(member.clone()))?;
    }
    for member in &dataset.extended_map_members {
        f(RefsetMemberRecord::ExtendedMap(member.clone()))?;
    }
    for member in &dataset.attribute_value_members {
        f(RefsetMemberRecord::AttributeValue(member.clone()))?;
    }
    Ok(())
}

fn fingerprint_refset_records(dataset: &Rf2Dataset) -> Result<String> {
    let mut fingerprint = provenance::ContentFingerprint::new();
    for_each_refset_record(dataset, |record| {
        let encoded = serde_json::to_vec(&record).context("serialising refset member")?;
        fingerprint.update(&encoded);
        Ok(())
    })?;
    Ok(fingerprint.finish())
}

fn history_record(source: &str, association: &str, target: &str) -> crate::schema::HistoryRecord {
    crate::schema::HistoryRecord {
        source: source.to_string(),
        association: association.to_string(),
        target: target.to_string(),
    }
}

fn fingerprint_history_records(dataset: &Rf2Dataset) -> Result<String> {
    let mut fingerprint = provenance::ContentFingerprint::new();
    for (source, association, target) in &dataset.history {
        let encoded = serde_json::to_vec(&history_record(source, association, target))
            .context("serialising history record")?;
        fingerprint.update(&encoded);
    }
    Ok(fingerprint.finish())
}

fn write_refset_sidecar(
    path: &Path,
    dataset: &Rf2Dataset,
    source: &Provenance,
    expected_fingerprint: &str,
) -> Result<NamedTempFile> {
    let header = crate::schema::RefsetSidecarProvenance::new(
        source.clone(),
        expected_fingerprint.to_string(),
    );
    let header_line = serde_json::to_string(&header).context("serialising refset provenance")?;

    let mut file = temporary_output(path, "payload-refset companion")?;
    let mut writer = BufWriter::new(file.as_file_mut());
    writer.write_all(header_line.as_bytes())?;
    writer.write_all(b"\n")?;

    let mut fingerprint = provenance::ContentFingerprint::new();
    for_each_refset_record(dataset, |record| {
        let encoded = serde_json::to_vec(&record).context("serialising refset member")?;
        fingerprint.update(&encoded);
        writer.write_all(&encoded)?;
        writer.write_all(b"\n")?;
        Ok(())
    })?;
    let actual_fingerprint = fingerprint.finish();
    anyhow::ensure!(
        actual_fingerprint == expected_fingerprint,
        "refset records changed while writing companion stream"
    );
    writer.flush()?;
    drop(writer);
    file.as_file()
        .sync_all()
        .with_context(|| format!("syncing refset sidecar for {}", path.display()))?;
    Ok(file)
}

fn write_history_sidecar(
    path: &Path,
    dataset: &Rf2Dataset,
    expected_fingerprint: &str,
) -> Result<NamedTempFile> {
    let mut file = temporary_output(path, "history companion")?;
    let mut writer = BufWriter::new(file.as_file_mut());
    let mut fingerprint = provenance::ContentFingerprint::new();
    for (source, association, target) in &dataset.history {
        let encoded = serde_json::to_vec(&history_record(source, association, target))
            .context("serialising history record")?;
        fingerprint.update(&encoded);
        writer.write_all(&encoded)?;
        writer.write_all(b"\n")?;
    }
    let actual_fingerprint = fingerprint.finish();
    anyhow::ensure!(
        actual_fingerprint == expected_fingerprint,
        "history records changed while writing companion stream"
    );
    writer.flush()?;
    drop(writer);
    file.as_file()
        .sync_all()
        .with_context(|| format!("syncing history sidecar for {}", path.display()))?;
    Ok(file)
}

fn temporary_output(path: &Path, label: &str) -> Result<NamedTempFile> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let existing_permissions = match std::fs::metadata(path) {
        Ok(metadata) => Some(metadata.permissions()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(error).with_context(|| format!("reading metadata for {}", path.display()))
        }
    };
    let mut builder = tempfile::Builder::new();
    if let Some(permissions) = existing_permissions.clone() {
        builder.permissions(permissions);
    }
    #[cfg(unix)]
    if existing_permissions.is_none() {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o666));
    }
    builder
        .tempfile_in(parent)
        .with_context(|| format!("creating temporary {label} in {}", parent.display()))
}

struct PendingOutput {
    path: PathBuf,
    /// `None` removes a stale companion as part of the same publication unit.
    temp: Option<NamedTempFile>,
    label: &'static str,
}

struct PublishedOutput {
    path: PathBuf,
    backup: Option<tempfile::TempPath>,
}

fn publish_outputs(outputs: Vec<PendingOutput>) -> Result<()> {
    let mut published = Vec::with_capacity(outputs.len());
    for output in outputs {
        let backup = match backup_existing_output(&output.path, output.label) {
            Ok(backup) => backup,
            Err(error) => {
                rollback_outputs(&mut published);
                return Err(error);
            }
        };
        published.push(PublishedOutput {
            path: output.path.clone(),
            backup,
        });

        if let Some(temp) = output.temp {
            if let Err(error) = temp
                .persist(&output.path)
                .map_err(|error| error.error)
                .with_context(|| {
                    format!(
                        "atomically replacing {} {}",
                        output.label,
                        output.path.display()
                    )
                })
            {
                rollback_outputs(&mut published);
                return Err(error);
            }
        }
        if let Err(error) = sync_output_directory(&output.path) {
            rollback_outputs(&mut published);
            return Err(error);
        }
    }
    Ok(())
}

fn backup_existing_output(path: &Path, label: &str) -> Result<Option<tempfile::TempPath>> {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("reading metadata for {}", path.display()))
        }
        // Renaming a directory symlink would remove access to the RF2 input
        // tree, even though none of the individual Snapshot files collide.
        Ok(metadata) if metadata.is_file() || (metadata.is_symlink() && path.is_file()) => {}
        Ok(_) => anyhow::bail!(
            "cannot replace {label} {}: path is not a file",
            path.display()
        ),
    }

    let parent = output_parent(path);
    let backup = NamedTempFile::new_in(parent)
        .with_context(|| format!("creating backup for {}", path.display()))?
        .into_temp_path();
    std::fs::remove_file(&backup)
        .with_context(|| format!("preparing backup path for {}", path.display()))?;
    std::fs::rename(path, &backup).with_context(|| format!("backing up {}", path.display()))?;
    Ok(Some(backup))
}

fn rollback_outputs(published: &mut Vec<PublishedOutput>) {
    for output in published.drain(..).rev() {
        if output.path.is_file() || output.path.is_symlink() {
            let _ = std::fs::remove_file(&output.path);
        }
        if let Some(backup) = output.backup {
            let _ = std::fs::rename(&backup, &output.path);
        }
        let _ = sync_output_directory(&output.path);
    }
}

fn output_parent(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn sync_output_directory(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        let parent = output_parent(path);
        std::fs::File::open(parent)
            .and_then(|directory| directory.sync_all())
            .with_context(|| format!("syncing output directory {}", parent.display()))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Derive a slug from a directory path for use as a default output filename.
///
/// Examples:
///   `SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z`  →  `snomedct-monolithrf2-production-20260311t120000z`
///   `./releases/snomed-ct/`                             →  `snomed-ct`
pub fn slugify_path(path: &std::path::Path) -> String {
    let name = path
        .components()
        .filter_map(|c| {
            if let std::path::Component::Normal(s) = c {
                s.to_str()
            } else {
                None
            }
        })
        .next_back()
        .unwrap_or("snomed");

    // Strip a trailing .zip so the slug reflects the release name, not the archive extension.
    let name = name.strip_suffix(".zip").unwrap_or(name);
    let name = name.strip_suffix(".ZIP").unwrap_or(name);

    let lower = name.to_lowercase();
    let mut slug = String::with_capacity(lower.len());
    let mut prev_hyphen = false;
    for ch in lower.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_hyphen = false;
        } else if !prev_hyphen {
            slug.push('-');
            prev_hyphen = true;
        }
    }
    slug.trim_matches('-').to_string()
}

/// Scan from the extraction root: Snapshot files can sit beside a directory.
fn maybe_extract_zip(path: &Path) -> Result<(PathBuf, Option<tempfile::TempDir>)> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        return Ok((path.to_path_buf(), None));
    }

    eprintln!("Extracting {} ...", path.display());
    let tmp = tempfile::tempdir().context("creating temporary extraction directory")?;
    extract_zip(path, tmp.path()).with_context(|| format!("extracting {}", path.display()))?;

    Ok((tmp.path().to_path_buf(), Some(tmp)))
}

/// Extract a ZIP archive to `dest`, guarding against path traversal.
fn extract_zip(zip_path: &Path, dest: &Path) -> Result<()> {
    let file =
        std::fs::File::open(zip_path).with_context(|| format!("opening {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .with_context(|| format!("reading zip archive {}", zip_path.display()))?;

    let total = archive.len();
    for i in 0..total {
        let mut entry = archive.by_index(i)?;

        // enclosed_name() returns None for unsafe paths (e.g. ../escape).
        let entry_path = match entry.enclosed_name() {
            Some(p) => dest.join(p),
            None => {
                eprintln!(
                    "  skipping unsafe zip entry: {}",
                    String::from_utf8_lossy(entry.name_raw())
                );
                continue;
            }
        };

        if entry.is_dir() {
            std::fs::create_dir_all(&entry_path)
                .with_context(|| format!("creating directory {}", entry_path.display()))?;
        } else {
            if let Some(parent) = entry_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create_new(&entry_path)
                .with_context(|| format!("creating {}", entry_path.display()))?;
            std::io::copy(&mut entry, &mut out)?;
        }

        if (i + 1) % 5000 == 0 || i + 1 == total {
            eprint!("\r  {}/{} entries extracted", i + 1, total);
        }
    }
    eprintln!(); // newline after progress
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn slugify_monolith_dir() {
        assert_eq!(
            slugify_path(Path::new(
                "SnomedCT_MonolithRF2_PRODUCTION_20260311T120000Z"
            )),
            "snomedct-monolithrf2-production-20260311t120000z"
        );
    }

    #[test]
    fn slugify_trailing_slash() {
        assert_eq!(
            slugify_path(Path::new("./releases/snomed-ct/")),
            "snomed-ct"
        );
    }

    #[test]
    fn slugify_uk_clinical() {
        assert_eq!(
            slugify_path(Path::new(
                "SnomedCT_UKClinicalRF2_PRODUCTION_20250401T000001Z"
            )),
            "snomedct-ukclinicalrf2-production-20250401t000001z"
        );
    }

    #[test]
    fn fingerprint_offset_targets_content_fingerprint_field() {
        let mut provenance = Provenance::from_rf2_paths(&[PathBuf::from(FINGERPRINT_PLACEHOLDER)]);
        provenance.content_fingerprint = Some(FINGERPRINT_PLACEHOLDER.to_string());
        let mut line = serde_json::to_string(&provenance).unwrap();
        let fingerprint = "sha256:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
        let offset = fingerprint_offset(&line).unwrap() as usize;
        line.replace_range(offset..offset + FINGERPRINT_PLACEHOLDER.len(), fingerprint);

        let parsed: Provenance = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed.release_id, FINGERPRINT_PLACEHOLDER);
        assert_eq!(parsed.source_paths, [FINGERPRINT_PLACEHOLDER]);
        assert_eq!(parsed.content_fingerprint.as_deref(), Some(fingerprint));
    }
}
