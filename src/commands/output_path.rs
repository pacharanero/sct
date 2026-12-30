// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Refuse accidental input overwrites before opening a command's output.
//! This assumes that other processes leave the paths alone during the command.

use crate::format::single_line;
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

/// `-` names the input stream, not a file called `-` in the working directory.
pub(super) fn check_stdin(output: &Path) -> Result<()> {
    #[cfg(any(unix, windows))]
    if let Some(id) = file_id(output)? {
        #[cfg(unix)]
        let stdin_id = {
            use std::os::fd::AsFd;
            let file = std::fs::File::from(std::io::stdin().as_fd().try_clone_to_owned()?);
            unix_id(&file.metadata()?)
        };
        #[cfg(windows)]
        let stdin_id = same_file::Handle::stdin()?;
        ensure!(
            id != stdin_id,
            "output {} would overwrite the stdin file; choose a different output path",
            single_line(&output.to_string_lossy())
        );
    }
    Ok(())
}

/// The concept stream and its companions form one canonical input, even for
/// builders that only need the concept records.
pub(super) fn check_ndjson(output: &Path, kind: &str, input: &Path) -> Result<()> {
    if input.as_os_str() == "-" {
        return check_stdin(output);
    }
    check(output, kind, input)?;
    for companion in super::ndjson::companion_paths(input) {
        check(output, "NDJSON companion", &companion)?;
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

/// The database and its journals are all potential writes during an import.
pub(super) fn check_archive(db: &Path, kind: &str, archive: &Path) -> Result<()> {
    check(db, kind, archive)?;
    for path in super::sqlite::journal_paths(&destination(db)?) {
        check(&path, kind, archive)?;
    }
    Ok(())
}

/// Even a read-only connection can create WAL and SHM files. Reserve their
/// names before opening SQLite, as well as checking links to existing files.
pub(super) fn check_database(output: &Path, db: &Path) -> Result<()> {
    check(output, "database", db)?;
    if !db.try_exists()? {
        return Ok(());
    }
    let journals = super::sqlite::journal_paths(&db.canonicalize()?);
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
    if cfg!(any(windows, target_os = "macos")) {
        a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
    } else {
        a == b
    }
}
