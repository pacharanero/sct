// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! CLI input handling and compatibility exports for cross-terminology mapping.

use anyhow::{Context, Result};
use std::io::BufReader;

use super::batch::read_code_lines;

pub(crate) use crate::mapping::{is_classification, SYSTEMS};
pub use crate::mapping::{transcode_one, Mapped};

/// Read codes from a file or stdin. The leading whitespace-delimited token of
/// each non-blank, non-`#` line is taken as the code (so `sct ecl expand`,
/// `cut`, `grep` output pipes straight in).
pub(crate) fn read_codes(input: Option<&std::path::Path>) -> Result<Vec<String>> {
    match input {
        Some(path) => {
            let file =
                std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
            read_code_lines(BufReader::new(file))
        }
        None => read_code_lines(std::io::stdin().lock()),
    }
    .context("reading input")
}
