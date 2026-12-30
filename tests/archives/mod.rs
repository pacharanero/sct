// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Synthetic releases for both local imports and mocked TRUD downloads.

use std::io::{Cursor, Write};
use std::path::Path;
use zip::{write::SimpleFileOptions, ZipWriter};

#[allow(dead_code)] // Some suites only need item 9.
pub fn rf2(fixture: &Path) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for entry in walkdir::WalkDir::new(fixture) {
        let entry = entry.unwrap();
        if entry.file_type().is_file() {
            let name = entry.path().strip_prefix(fixture).unwrap();
            zip.start_file_from_path(name, SimpleFileOptions::default())
                .unwrap();
            std::io::copy(&mut std::fs::File::open(entry.path()).unwrap(), &mut zip).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

#[allow(dead_code)] // Some suites only need RF2.
pub fn item9() -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "Mapping Tables/Updated/Clinically Assured/rcsctmap2_uk_20200401000001.txt",
        SimpleFileOptions::default(),
    )
    .unwrap();
    write!(
        zip,
        "MapId\tReadCode\tTermCode\tConceptId\tDescriptionId\tIS_ASSURED\tEffectiveDate\tMapStatus\r\n\
         rm1\t0111.\t00\t22298006\t1001\t1\t20200401\t1\r\n\
         rm2\tH33..\t11\t195967001\t1002\t0\t20200401\t1\r\n"
    )
    .unwrap();
    zip.finish().unwrap().into_inner()
}
