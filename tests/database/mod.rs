// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Final-state comparisons for small, flat fixture directories.

use std::{collections::BTreeMap, ffi::OsString, fs, path::Path};

pub struct Snapshot<'a> {
    dir: &'a Path,
    pub files: BTreeMap<OsString, Vec<u8>>,
}

impl<'a> Snapshot<'a> {
    pub fn capture(dir: &'a Path) -> Self {
        let files = fs::read_dir(dir)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let bytes = fs::read(entry.path())
                    .unwrap_or_else(|e| panic!("reading {}: {e}", entry.path().display()));
                (entry.file_name(), bytes)
            })
            .collect();
        Self { dir, files }
    }

    /// Switch only the test copy to DELETE mode. Close the setup connection
    /// before checking for sidecars and recording the baseline.
    pub fn delete_mode(db: &'a Path) -> Self {
        let connection =
            rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
                .unwrap();
        let mode: String = connection
            .pragma_update_and_check(None, "journal_mode", "DELETE", |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "delete");
        drop(connection);

        let baseline = Self::capture(db.parent().unwrap());
        for name in baseline.files.keys() {
            let name = name.to_string_lossy();
            assert!(
                !name.ends_with("-wal") && !name.ends_with("-shm"),
                "setup left a WAL sidecar: {name}"
            );
        }
        baseline
    }

    pub fn assert_unchanged(&self, command: &str) {
        self.assert_matches(command, &Self::capture(self.dir));
    }

    /// Report the offending file without printing the entire database.
    pub fn assert_matches(&self, command: &str, after: &Self) {
        assert_eq!(
            self.files.keys().collect::<Vec<_>>(),
            after.files.keys().collect::<Vec<_>>(),
            "`{command}` changed the set of files in {}",
            self.dir.display()
        );
        for (name, bytes) in &self.files {
            assert!(&after.files[name] == bytes, "`{command}` changed {name:?}");
        }
    }
}
