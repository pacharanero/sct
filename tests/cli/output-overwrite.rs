// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R99: `--output` must not replace a file the same command reads.
//!
//! Opening an output truncates it, so without a check these commands exit 0
//! having destroyed the canonical NDJSON, the database or a curated codelist.

use super::{bench, build_db, build_fst, build_ndjson, sct};
use predicates::prelude::*;
use std::path::{Path, PathBuf};

const REFUSAL: &str = "would overwrite the";

/// Every way to name `file`: directly, through `.`, and through links.
fn names_for(file: &Path) -> Vec<PathBuf> {
    let dir = file.parent().unwrap();
    let mut names = vec![
        file.to_path_buf(),
        dir.join(".").join(file.file_name().unwrap()),
    ];
    #[cfg(unix)]
    {
        let (soft, hard) = (dir.join("soft-link"), dir.join("hard-link"));
        for link in [&soft, &hard] {
            let _ = std::fs::remove_file(link);
        }
        std::os::unix::fs::symlink(file, &soft).unwrap();
        std::fs::hard_link(file, &hard).unwrap();
        names.extend([soft, hard]);
    }
    names
}

/// Run `args --output <name>` for every name of `protected`. Each run must
/// fail with empty stdout, name the input and leave the file unchanged.
fn refuses_to_replace(protected: &Path, kind: &str, args: &[&str]) {
    let before = std::fs::read(protected).unwrap();
    assert!(!before.is_empty());
    for output in names_for(protected) {
        sct()
            .args(args)
            .arg("--output")
            .arg(&output)
            .assert()
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains(format!("{REFUSAL} {kind}")));
        assert!(
            std::fs::read(protected).unwrap() == before,
            "{args:?} --output {} changed its input",
            output.display()
        );
    }
}

fn codelist(dir: &Path, id: &str, includes: &[&str], body: &str) -> PathBuf {
    let includes = if includes.is_empty() {
        String::new()
    } else {
        format!("includes: [{}]\n", includes.join(", "))
    };
    let path = dir.join(format!("{id}.codelist"));
    std::fs::write(
        &path,
        format!(
            "---\nid: {id}\ntitle: {id}\ndescription: Test\nterminology: SNOMED CT\n\
             created: '2026-01-01'\nupdated: '2026-01-01'\nversion: 1\nstatus: draft\n\
             licence: CC-BY-4.0\ncopyright: Test\nappropriate_use: Testing\nmisuse: None\n\
             {includes}---\n\n{body}\n"
        ),
    )
    .unwrap();
    path
}

#[test]
fn ndjson_builders_refuse_to_replace_their_input() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let input = ndjson.to_str().unwrap();
    for command in [
        &["sqlite"][..],
        &["parquet"],
        &["markdown"],
        &["fst", "build"],
        // Refused before the first request, so no Ollama server is needed.
        &["embed"],
    ] {
        let args = [command, &["--ndjson", input]].concat();
        refuses_to_replace(&ndjson, "NDJSON input", &args);
    }
}

#[test]
fn derived_output_names_are_checked_too() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let misnamed = tmp.path().join("release.fst");
    std::fs::rename(&ndjson, &misnamed).unwrap();
    let before = std::fs::read(&misnamed).unwrap();
    sct()
        .current_dir(tmp.path())
        .args(["fst", "build", "--ndjson", "release.fst"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(REFUSAL));
    assert!(std::fs::read(&misnamed).unwrap() == before);
}

#[test]
fn ndjson_refuses_to_replace_the_release_archive() {
    let tmp = tempfile::tempdir().unwrap();
    let archive = tmp.path().join("release.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
    for entry in walkdir::WalkDir::new(super::rf2_fixture()) {
        let entry = entry.unwrap();
        if entry.file_type().is_file() {
            let name = entry.path().strip_prefix(super::rf2_fixture()).unwrap();
            zip.start_file(
                name.to_str().unwrap().replace('\\', "/"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            std::io::copy(&mut std::fs::File::open(entry.path()).unwrap(), &mut zip).unwrap();
        }
    }
    zip.finish().unwrap();

    let args = ["ndjson", "--rf2", archive.to_str().unwrap()];
    refuses_to_replace(&archive, "RF2 archive", &args);
    // The archive is a usable release, so only the output path was at fault.
    sct()
        .args(args)
        .arg("--output")
        .arg(tmp.path().join("built.ndjson"))
        .assert()
        .success();
}

#[test]
fn diff_refuses_to_replace_either_artefact() {
    let tmp = tempfile::tempdir().unwrap();
    let old = build_ndjson(tmp.path());
    let new = tmp.path().join("new.ndjson");
    std::fs::copy(&old, &new).unwrap();
    let base = [
        "diff",
        "--old",
        old.to_str().unwrap(),
        "--new",
        new.to_str().unwrap(),
        "--format",
    ];
    for format in ["ndjson", "json", "yaml"] {
        let args = [&base[..], &[format]].concat();
        refuses_to_replace(&old, "--old artefact", &args);
        refuses_to_replace(&new, "--new artefact", &args);
    }
}

#[test]
fn codelist_commands_refuse_to_replace_their_sources() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    std::fs::create_dir(tmp.path().join("shared")).unwrap();
    // Two levels, each relative to its own file.
    let grandchild = codelist(
        &tmp.path().join("shared"),
        "grandchild",
        &[],
        "46635009 Type 1 diabetes mellitus",
    );
    let child = codelist(
        &tmp.path().join("shared"),
        "child",
        &["./grandchild.codelist"],
        "44054006 Type 2 diabetes mellitus",
    );
    let parent = codelist(
        tmp.path(),
        "parent",
        &["./shared/child.codelist"],
        "22298006 Myocardial infarction",
    );
    let (list, db_arg) = (parent.to_str().unwrap(), db.to_str().unwrap());

    for format in ["csv", "opencodelists-csv", "markdown", "fhir-json", "ecl"] {
        let args = [
            "codelist", "export", list, "--format", format, "--db", db_arg,
        ];
        refuses_to_replace(&parent, "codelist", &args);
        refuses_to_replace(&child, "included codelist", &args);
        refuses_to_replace(&grandchild, "included codelist", &args);
    }
    for extra in [&["--format", "ecl"][..], &["--include-maps", "ctv3"]] {
        let args = [&["codelist", "export", list, "--db", db_arg], extra].concat();
        refuses_to_replace(&db, "database", &args);
    }

    let resolve = ["codelist", "resolve", list];
    refuses_to_replace(&child, "included codelist", &resolve);
    refuses_to_replace(&grandchild, "included codelist", &resolve);

    // Flattening a list in place still works and keeps every member.
    sct()
        .args(resolve)
        .arg("--output")
        .arg(&parent)
        .assert()
        .success();
    let flat = std::fs::read_to_string(&parent).unwrap();
    assert!(!flat.contains("includes:"));
    for id in ["46635009", "44054006", "22298006"] {
        assert!(flat.contains(id), "{flat}");
    }
}

#[test]
fn database_readers_refuse_to_replace_the_database_or_index() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let index = build_fst(tmp.path());
    let db_arg = db.to_str().unwrap();
    refuses_to_replace(&db, "database", &["diagram", "22298006", "--db", db_arg]);
    let args = ["bench", "--profiles", "artefact", "--db", db_arg];
    refuses_to_replace(&db, "database", &args);
    // Links to the index would themselves be discovered as an index, so only
    // the plain name is checked here.
    let before = std::fs::read(&index).unwrap();
    sct()
        .args(args)
        .arg("--output")
        .arg(&index)
        .assert()
        .code(1)
        .stderr(predicate::str::contains(format!("{REFUSAL} FST index")));
    assert!(std::fs::read(&index).unwrap() == before);
}

#[test]
fn unrelated_and_rolling_outputs_are_still_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let db = build_db(tmp.path());
    let input = ndjson.to_str().unwrap();

    // Identical bytes in a different file are not the same file.
    let copy = tmp.path().join("copy.ndjson");
    std::fs::copy(&ndjson, &copy).unwrap();
    sct()
        .args(["diff", "--old", input, "--new", input, "--format", "json"])
        .arg("--output")
        .arg(&copy)
        .assert()
        .success();
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[]");

    // The text report ignores `--output`, so it has nothing to overwrite.
    sct()
        .args(["diff", "--old", input, "--new", input, "--output", input])
        .assert()
        .success()
        .stdout(predicate::str::contains("No differences found"));

    // A benchmark result may replace the baseline it was compared with.
    let baseline = tmp.path().join("baseline.json");
    let run = || {
        let mut cmd = bench(&db);
        cmd.args(["--profiles", "sdk", "--format", "json", "--output"])
            .arg(&baseline);
        cmd
    };
    run().assert().success();
    run().arg("--baseline").arg(&baseline).assert().success();
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&baseline).unwrap()).unwrap();
    assert!(!report["baseline"].as_array().unwrap().is_empty());

    // `-` reads stdin, so an existing file called `-` is not the input.
    std::fs::write(tmp.path().join("-"), "stale").unwrap();
    sct()
        .current_dir(tmp.path())
        .args(["fst", "build", "--ndjson", "-", "--output", "-"])
        .write_stdin(std::fs::read(&ndjson).unwrap())
        .assert()
        .success();
    assert_ne!(std::fs::read(tmp.path().join("-")).unwrap(), b"stale");
}

/// Devices are not files that can be lost, even when both paths name one.
#[cfg(unix)]
#[test]
fn devices_are_not_mistaken_for_inputs() {
    sct()
        .args(["parquet", "--ndjson", "/dev/null", "--output", "/dev/null"])
        .assert()
        .success();
}
