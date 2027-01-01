// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `sct scg` - format or inspect one expression without a terminology database.

use crate::{output::OutputFormat, scg};
use anyhow::{ensure, Context, Result};
use clap::Parser;
use std::io::Read;

#[derive(Parser, Debug)]
pub struct Args {
    /// One SCG expression, or - to read up to 64 KiB from stdin.
    /// Checks syntax and concept identifiers only. Terms and clinical meaning
    /// are unverified.
    expression: String,

    /// Print SCG on one line, keeping annotations and group boundaries (text only).
    #[arg(long)]
    compact: bool,

    /// Indented SCG (text) or the parsed expression tree (JSON or YAML).
    #[arg(long, short = 'f', value_enum, default_value_t = OutputFormat::Text)]
    format: OutputFormat,
}

pub fn run(args: Args) -> Result<()> {
    ensure!(
        !args.compact || !args.format.is_structured(),
        "--compact requires text output"
    );
    let expression = if args.expression == "-" {
        parse_stdin()?
    } else {
        scg::parse(&args.expression)?
    };
    if !args.format.print(&expression)? {
        let text = if args.compact {
            expression.compact()
        } else {
            expression.pretty()
        };
        println!("{text}");
    }
    Ok(())
}

fn parse_stdin() -> Result<scg::Expression> {
    let mut input = Vec::new();
    std::io::stdin()
        .take((scg::MAX_BYTES + 1) as u64)
        .read_to_end(&mut input)
        .context("reading SCG expression from stdin")?;
    // The extra byte can be part of a multibyte character.
    scg::check_input_size(input.len())?;
    let text = std::str::from_utf8(&input).map_err(|error| scg::ParseError {
        offset: error.valid_up_to(),
        message: "expected UTF-8",
    })?;
    // Size limits and diagnostics refer to the original bytes, including the BOM.
    let (bom, expression) = crate::text::split_bom(text);
    scg::parse(expression).map_err(|mut error| {
        error.offset += bom.len();
        error.into()
    })
}
