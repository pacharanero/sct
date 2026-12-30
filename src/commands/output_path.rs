// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Refuse accidental input overwrites before opening a command's output.
//! This assumes that other processes leave the paths alone during the command.

use crate::format::single_line;
use crate::sqlite_paths::{is_memory, journal_paths};
use anyhow::{ensure, Context, Result};
use std::path::{Path, PathBuf};

#[cfg(unix)]
type FileId = (u64, u64);
#[cfg(windows)]
type FileId = same_file::Handle;
#[cfg(not(any(unix, windows)))]
type FileId = std::path::PathBuf;

#[cfg(unix)]
fn unix_id(metadata: &std::fs::Metadata) -> FileId {
    use std::os::unix::fs::MetadataExt;
    (metadata.dev(), metadata.ino())
}

/// Follow symlinks, but never open a pipe or device to compare it. A missing
/// file is normal for an output or optional companion. Propagate other errors.
fn file_id(path: &Path) -> Result<Option<FileId>> {
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(e)
                .with_context(|| format!("inspecting {}", single_line(&path.to_string_lossy())))
        }
    };
    if !metadata.is_file() {
        return Ok(None);
    }
    // Unix stat requires no read access to the output. Windows needs both
    // handles open at the same time to compare their volume and file IDs.
    #[cfg(unix)]
    let id = unix_id(&metadata);
    #[cfg(windows)]
    let id = same_file::Handle::from_path(path)
        .with_context(|| format!("identifying {}", single_line(&path.to_string_lossy())))?;
    #[cfg(not(any(unix, windows)))]
    let id = path.canonicalize()?;
    Ok(Some(id))
}

pub(super) fn check(output: &Path, kind: &str, input: &Path) -> Result<()> {
    if let Some(id) = file_id(output)? {
        ensure!(
            Some(id) != file_id(input)?,
            "output {} would overwrite the {kind} {}; choose a different output path",
            single_line(&output.to_string_lossy()),
            single_line(&input.to_string_lossy())
        );
    }
    Ok(())
}

/// Configuration is an implicit input, even with explicit database flags.
/// Only `trud auth` deliberately edits it.
pub(super) fn check_config(output: &Path) -> Result<()> {
    check(output, "configuration file", &crate::paths::config_path())
}

/// Two planned outputs can collide before either file exists, including
/// through a dangling symlink. Call after creating their parent directories.
pub(super) fn check_planned(output: &Path, kind: &str, input: &Path) -> Result<()> {
    // Two names for an existing file must both exist. Use identity in that
    // case, without trying to canonicalise pipes such as /dev/stdout.
    if output.try_exists()? || input.try_exists()? {
        return check(output, kind, input);
    }
    ensure!(
        !same_name(&destination(output)?, &destination(input)?),
        "output {} would overwrite the {kind} {}; choose a different output path",
        single_line(&output.to_string_lossy()),
        single_line(&input.to_string_lossy())
    );
    Ok(())
}

/// Capture before starting a concurrent reader. On Windows, querying a
/// synchronous pipe's file information can wait for a pending read to finish.
#[derive(Debug)]
pub(super) struct StdinFile(Option<FileId>);

impl StdinFile {
    pub(super) fn capture() -> Result<Self> {
        #[cfg(unix)]
        let id = {
            use std::os::fd::AsFd;
            let file = std::fs::File::from(std::io::stdin().as_fd().try_clone_to_owned()?);
            let metadata = file.metadata()?;
            metadata.is_file().then(|| unix_id(&metadata))
        };
        // same-file borrows the open handle and caches the volume and file
        // index. Handles without file information never match a disk file.
        #[cfg(windows)]
        let id = Some(same_file::Handle::stdin()?);
        #[cfg(not(any(unix, windows)))]
        let id = None;
        Ok(Self(id))
    }

    pub(super) fn check(&self, output: &Path) -> Result<()> {
        if let Some(id) = &self.0 {
            ensure!(
                file_id(output)?.as_ref() != Some(id),
                "output {} would overwrite the stdin file; choose a different output path",
                single_line(&output.to_string_lossy())
            );
        }
        Ok(())
    }

    pub(super) fn check_database(&self, db: &Path) -> Result<()> {
        if !is_memory(db) {
            for path in journal_paths(&destination(db)?) {
                self.check(&path)?;
            }
        }
        Ok(())
    }
}

/// `-` names the input stream, not a file called `-` in the working directory.
pub(super) fn check_stdin(output: &Path) -> Result<()> {
    StdinFile::capture()?.check(output)
}

/// The concept stream and its companions form one canonical input, even for
/// builders that only need the concept records.
pub(super) fn check_ndjson(output: &Path, kind: &str, input: &Path) -> Result<()> {
    if input.as_os_str() == "-" {
        return check_stdin(output);
    }
    check(output, kind, input)?;
    let check_companions = |main: &Path| {
        super::ndjson::companion_paths(main)
            .iter()
            .try_for_each(|path| check(output, "NDJSON companion", path))
    };
    check_companions(input)?;
    // SQLite looks for companions beside the supplied name. A link such as
    // latest.ndjson must also protect the original release's bundle.
    if input.is_symlink() && input.is_file() {
        check_companions(&input.canonicalize()?)?;
    }
    Ok(())
}

/// SQLite opens journals beside the real database, even when the caller
/// supplies a symlink. A report can also point at a journal that SQLite has
/// yet to create. In that case only the parent can be canonicalised.
pub(super) fn destination(path: &Path) -> Result<PathBuf> {
    if path.try_exists()? {
        return Ok(path.canonicalize()?);
    }
    // try_exists above has already rejected symlink loops.
    let mut target = path.to_path_buf();
    while target.is_symlink() {
        let link = target.read_link()?;
        target.set_file_name(link);
    }
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = target.file_name().context("output needs a file name")?;
    Ok(parent.canonicalize()?.join(name))
}

/// Inputs beside a database can be overwritten by SQLite itself. Even a
/// query can overwrite an input at the shared-memory path before reading it.
pub(super) fn check_db_input(db: &Path, kind: &str, input: &Path) -> Result<()> {
    if is_memory(db) || !input.try_exists()? {
        return Ok(());
    }
    check(db, kind, input)?;
    for path in journal_paths(&destination(db)?) {
        check(&path, kind, input)?;
    }
    Ok(())
}

pub(super) fn check_db_stdin(db: &Path) -> Result<()> {
    StdinFile::capture()?.check_database(db)
}

pub(super) fn check_db_config(db: &Path) -> Result<()> {
    check_db_input(db, "configuration file", &crate::paths::config_path())
}

pub(super) fn writable_database(db: &Path) -> Result<PathBuf> {
    check_db_config(db)?;
    crate::sqlite_paths::checked_filename(db)
        .with_context(|| format!("opening database {}", single_line(&db.to_string_lossy())))
}

/// Even a read-only connection can create WAL and SHM files. Reserve their
/// names before opening SQLite, as well as checking links to existing files.
pub(super) fn check_database(output: &Path, db: &Path) -> Result<()> {
    check(output, "database", db)?;
    if !db.try_exists()? {
        return Ok(());
    }
    let journals = journal_paths(&db.canonicalize()?);
    if output.try_exists()? {
        for path in journals {
            check(output, "SQLite sidecar", &path)?;
        }
    } else {
        let target = destination(output)?;
        ensure!(
            !journals.iter().any(|path| same_name(path, &target)),
            "output {} would overwrite the SQLite sidecar; choose a different output path",
            single_line(&output.to_string_lossy())
        );
    }
    Ok(())
}

fn same_name(a: &Path, b: &Path) -> bool {
    if !cfg!(any(windows, target_os = "macos")) {
        return a == b;
    }
    // Missing outputs have no identity to compare. Reserve equivalent names
    // on common case-insensitive volumes, including decomposed macOS names.
    match (a.to_str(), b.to_str()) {
        (Some(a), Some(b)) => equivalent_spelling(a, b),
        _ => a.as_os_str().eq_ignore_ascii_case(b.as_os_str()),
    }
}

fn equivalent_spelling(a: &str, b: &str) -> bool {
    use unicode_normalization::UnicodeNormalization;
    a.nfd()
        .flat_map(char::to_uppercase)
        .eq(b.nfd().flat_map(char::to_uppercase))
}

#[cfg(test)]
#[test]
fn planned_names_account_for_case_and_unicode_composition() {
    assert!(equivalent_spelling(
        "édition.db-wal",
        "E\u{301}DITION.DB-WAL"
    ));
    assert!(!equivalent_spelling("édition.db-wal", "edition.db-wal"));
}
