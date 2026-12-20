// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

use sct_rs::scg;
use sct_rs::sdk::{FrontMatter, SignoffValue, Snomed, Terminology};
use std::path::Path;

// Consumers can name and construct sign-off values without depending on a YAML crate.
fn add_signoff(metadata: &mut FrontMatter, reviewer: String) {
    metadata
        .signoffs
        .get_or_insert_with(Vec::new)
        .push(SignoffValue::String(reviewer));
}

fn exercise_sdk(db: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let code = scg::parse("404684003:363698007=74281007")?;
    assert_eq!(code.body().focus[0].id, "404684003");
    assert_eq!(scg::parse(&code.pretty())?, code);
    let snomed = Snomed::open(db)?;
    let _concept = snomed.concept("22298006")?;
    let _hits = snomed.search("heart attack", 20)?;
    let _expanded = snomed.expand("<<73211009")?;
    let _children = snomed.children("73211009", 20)?;
    let _relationship = snomed.subsumes("73211009", "46635009")?;
    let _mappings = snomed.map(Terminology::Snomed, "22298006", Terminology::Icd10)?;
    Ok(())
}

fn main() {
    let _ = exercise_sdk;
    let _ = add_signoff;
}
