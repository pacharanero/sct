// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! SQLite can rewrite shared memory even for a read-only query. Check the
//! sidecars before opening a database or using a caller's connection to write.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) fn journal_paths(db: &Path) -> [PathBuf; 3] {
    ["-wal", "-shm", "-journal"].map(|suffix| {
        let mut path = db.as_os_str().to_os_string();
        path.push(suffix);
        PathBuf::from(path)
    })
}

/// Only the literal SQLite name is special. Path equality also matches
/// `:memory:/` and `:memory:/.`, which SQLite treats as filesystem paths.
pub(crate) fn is_memory(path: &Path) -> bool {
    path.as_os_str() == ":memory:"
}

pub(crate) fn checked_filename(path: &Path) -> io::Result<PathBuf> {
    if is_memory(path) {
        return Ok(path.to_owned());
    }
    // Builders reserve their file first. Never pass an unresolved name to
    // SQLite: it can simplify `missing/../real.db` to an unchecked database.
    // An absolute path also keeps a literal `file:` name from becoming a URI.
    let db = path.canonicalize()?;
    check_sidecars(&db)?;
    Ok(db)
}

/// For a caller-supplied connection, use SQLite's own resolved filename.
/// Asking for the name does not execute SQL. Even a schema query can write SHM.
pub(crate) fn check_connection(conn: &rusqlite::Connection) -> io::Result<Option<&Path>> {
    let db = connection_path(conn).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "cannot identify the target database path",
        )
    })?;
    if db.as_os_str().is_empty() {
        return Ok(None); // Temporary or in-memory database.
    }
    check_sidecars(db)?;
    Ok(Some(db))
}

#[cfg(unix)]
fn connection_path(conn: &rusqlite::Connection) -> Option<&Path> {
    use std::ffi::{CStr, OsStr};
    use std::os::unix::ffi::OsStrExt;
    // Connection::path() converts to UTF-8 and loses valid Unix filenames.
    // SAFETY: this is the same read-only call as Connection::path(). SQLite
    // owns the NUL-terminated name until the database is detached or closed.
    // `main` cannot be detached, and the borrow keeps the connection alive.
    let bytes = unsafe {
        let ptr = rusqlite::ffi::sqlite3_db_filename(conn.handle(), rusqlite::MAIN_DB.as_ptr());
        if ptr.is_null() {
            return None;
        }
        CStr::from_ptr(ptr).to_bytes()
    };
    Some(Path::new(OsStr::from_bytes(bytes)))
}

#[cfg(not(unix))]
fn connection_path(conn: &rusqlite::Connection) -> Option<&Path> {
    conn.path().map(Path::new)
}

fn check_sidecars(db: &Path) -> io::Result<()> {
    let [wal, shm, rollback] = journal_paths(db);
    // SQLite's WAL header is 32 bytes, its first SHM region 32 KiB and a
    // rollback journal header 28 bytes. Empty files are normal. Avoid opening
    // live files for content checks: closing another fd can drop POSIX locks.
    for (journal, minimum) in [(wal, 32), (shm, 32768), (rollback, 28)] {
        let metadata = match fs::symlink_metadata(&journal) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if !metadata.is_file() || has_other_links(&journal, &metadata)? {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("refusing linked or non-regular SQLite sidecar {journal:?}"),
            ));
        }
        if (1..minimum).contains(&metadata.len()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("refusing undersized SQLite sidecar {journal:?}"),
            ));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn has_other_links(_: &Path, metadata: &fs::Metadata) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(metadata.nlink() > 1)
}

#[cfg(windows)]
fn has_other_links(path: &Path, _: &fs::Metadata) -> io::Result<bool> {
    use std::os::windows::fs::OpenOptionsExt;
    // Request metadata only, without reading a live SQLite file.
    let file = fs::OpenOptions::new()
        .read(true)
        .access_mode(0)
        .open(path)?;
    Ok(winapi_util::file::information(&file)?.number_of_links() > 1)
}

#[cfg(not(any(unix, windows)))]
fn has_other_links(_: &Path, _: &fs::Metadata) -> io::Result<bool> {
    Ok(false)
}
