// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R99: CLI outputs must not replace files the same command reads.
//!
//! Opening an output truncates it, so without a check these commands exit 0
//! having destroyed the canonical NDJSON, the database or a curated codelist.

use super::{bench, build_db, build_db_from, build_fst_from, build_ndjson, build_ndjson_with, sct};
use predicates::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};

const REFUSAL: &str = "would overwrite the";

/// Keep links out of the input directory so discovery still picks the original.
fn names_for(file: &Path, links: &Path) -> Vec<PathBuf> {
    let dir = file.parent().unwrap();
    let mut names = vec![
        file.to_path_buf(),
        dir.join(".").join(file.file_name().unwrap()),
    ];
    // Windows hard links need no special privileges. Symlinks can require them.
    #[cfg(any(unix, windows))]
    {
        let hard = links.join("hard-link");
        fs::hard_link(file, &hard).unwrap();
        names.push(hard);
    }
    #[cfg(unix)]
    {
        let soft = links.join("soft-link");
        std::os::unix::fs::symlink(file, &soft).unwrap();
        names.push(soft);
    }
    names
}

/// Run `args --output <name>` for every name of `protected`. Each run must
/// fail with empty stdout, name the input and leave the file unchanged.
fn refuses_to_replace(protected: &Path, kind: &str, args: &[&str]) {
    let before = fs::read(protected).unwrap();
    assert!(!before.is_empty());
    let links = tempfile::tempdir_in(protected.parent().unwrap()).unwrap();
    for output in names_for(protected, links.path()) {
        sct()
            .args(args)
            .arg("--output")
            .arg(&output)
            .assert()
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains(format!("{REFUSAL} {kind}")));
        for path in [protected, output.as_path()] {
            assert!(
                fs::read(path).unwrap() == before,
                "{args:?} --output {} changed {}",
                output.display(),
                path.display()
            );
        }
    }
}

fn codelist(dir: &Path, id: &str, includes: &[&str], body: &str) -> PathBuf {
    let includes = if includes.is_empty() {
        String::new()
    } else {
        format!("includes: [{}]\n", includes.join(", "))
    };
    let path = dir.join(format!("{id}.codelist"));
    fs::write(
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
fn ndjson_builders_and_diff_preserve_the_input_bundle() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson_with(tmp.path(), &["--refsets", "all"]);
    let input = ndjson.to_str().unwrap();
    for name in ["history", "refsets", "owl"] {
        let sidecar = ndjson.with_extension(format!("{name}.ndjson"));
        refuses_to_replace(
            &sidecar,
            "NDJSON companion",
            &["fst", "build", "--ndjson", input],
        );
        refuses_to_replace(
            &sidecar,
            "NDJSON companion",
            &["diff", "--old", input, "--new", input, "-f", "json"],
        );
    }
    build_db_from(&ndjson);
}

#[cfg(any(unix, windows))]
#[test]
fn redirected_stdin_is_protected_when_it_is_a_regular_file() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let db = build_db_from(&ndjson);
    let id = tmp.path().join("concept.txt");
    fs::write(&id, "22298006\n").unwrap();
    for (input, args) in [
        (&ndjson, ["parquet", "--ndjson", "-"].as_slice()),
        (&id, &["diagram", "-", "--db", db.to_str().unwrap()]),
    ] {
        let before = fs::read(input).unwrap();
        let mut cmd = super::child::sct_std();
        cmd.args(args)
            .arg("--output")
            .arg(input)
            .stdin(fs::File::open(input).unwrap());
        let result = cmd.output().unwrap();
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("would overwrite the stdin"));
        assert!(fs::read(input).unwrap() == before);
    }
}

#[test]
fn derived_output_names_are_checked_too() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let misnamed = tmp.path().join("release.fst");
    fs::rename(&ndjson, &misnamed).unwrap();
    let before = fs::read(&misnamed).unwrap();
    sct()
        .current_dir(tmp.path())
        .args(["fst", "build", "--ndjson", "release.fst"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(REFUSAL));
    assert!(fs::read(&misnamed).unwrap() == before);
}

#[test]
fn ndjson_and_bench_preserve_archives_and_loose_rf2_files() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let archive = tmp.path().join("release.zip");
    let fixture = super::rf2_fixture();
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
    for entry in walkdir::WalkDir::new(&fixture) {
        let entry = entry.unwrap();
        if entry.file_type().is_file() {
            let name = entry.path().strip_prefix(&fixture).unwrap();
            zip.start_file(
                name.to_str().unwrap().replace('\\', "/"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            std::io::copy(&mut fs::File::open(entry.path()).unwrap(), &mut zip).unwrap();
        }
    }
    zip.finish().unwrap();
    let loose = tmp.path().join("loose");
    zip::ZipArchive::new(fs::File::open(&archive).unwrap())
        .unwrap()
        .extract(&loose)
        .unwrap();
    let files = sct_rs::rf2::discover_rf2_files(&loose).unwrap();
    for (source, input, kind) in [
        (&archive, &archive, "RF2 archive"),
        (&loose, &files.concept_files[0], "RF2 file"),
        // Discovery must protect optional files even in the default import.
        (&loose, &files.association_files[0], "RF2 file"),
    ] {
        let source = source.to_str().unwrap();
        refuses_to_replace(input, kind, &["ndjson", "--rf2", source]);
        refuses_to_replace(
            input,
            kind,
            &[
                "bench",
                "--db",
                db.to_str().unwrap(),
                "--profiles",
                "artefact",
                "--pipeline",
                source,
            ],
        );
    }

    // Even when history isn't requested, publication would remove the old
    // companion. Check the second layer before publishing anything.
    let main = tmp.path().join("combined.ndjson");
    let history = tmp.path().join("combined.history.ndjson");
    fs::hard_link(&archive, &history).unwrap();
    let before = fs::read(&archive).unwrap();
    sct()
        .args(["ndjson", "--rf2"])
        .arg(&loose)
        .arg(&archive)
        .arg("--output")
        .arg(&main)
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("would overwrite the RF2 archive"));
    assert!(!main.exists());
    assert!(fs::read(&history).unwrap() == before);

    // The archive is a usable release, so only the output path was at fault.
    sct()
        .args(["ndjson", "--rf2"])
        .arg(&archive)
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
    fs::copy(&old, &new).unwrap();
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
    fs::create_dir(tmp.path().join("shared")).unwrap();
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
    for extra in [
        &["--format", "ecl"][..],
        &["--include-maps", "ctv3"],
        &["--format", "csv"],
    ] {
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
    let flat = fs::read_to_string(&parent).unwrap();
    assert!(!flat.contains("includes:"));
    for id in ["46635009", "44054006", "22298006"] {
        assert!(flat.contains(id), "{flat}");
    }
}

#[test]
fn export_ecl_requires_a_database_and_protects_the_one_it_discovers() {
    let tmp = tempfile::tempdir().unwrap();
    let list = codelist(tmp.path(), "test", &[], "22298006 Myocardial infarction");
    let export = || {
        let mut cmd = sct();
        cmd.args(["codelist", "export"])
            .arg(&list)
            .args(["--format", "ecl"]);
        cmd
    };
    export()
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains(
            "--format ecl needs a SNOMED CT database",
        ));

    let db = build_db(tmp.path());
    let before = fs::read(&db).unwrap();
    export()
        .env("SCT_DB", &db)
        .arg("--output")
        .arg(&db)
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("would overwrite the database"));
    assert!(fs::read(db).unwrap() == before);
}

#[test]
fn codelist_outputs_spare_cached_includes_and_their_children() {
    use sha2::{Digest, Sha256};
    let tmp = tempfile::tempdir().unwrap();
    let cache = tmp.path().join("cache/codelists");
    fs::create_dir_all(&cache).unwrap();
    let url = "http://127.0.0.1:1/list.codelist";
    let key: String = Sha256::digest(url.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let parent = codelist(tmp.path(), "parent", &[url], "");
    let cached = codelist(&cache, &key, &["./local.codelist"], "");
    let local = codelist(&cache, "local", &[], "22298006 Myocardial infarction");
    for verb in ["export", "resolve"] {
        for input in [&local, &cached] {
            let before = fs::read(input).unwrap();
            sct()
                .env("SCT_DATA_HOME", tmp.path())
                .args(["codelist", verb])
                .arg(&parent)
                .arg("--output")
                .arg(input)
                .assert()
                .code(1)
                .stdout("")
                .stderr(predicate::str::contains(
                    "would overwrite the included codelist",
                ));
            assert_eq!(fs::read(input).unwrap(), before);
        }
    }
    // Refuse before a refresh can fetch or replace the cache entry.
    sct()
        .env("SCT_DATA_HOME", tmp.path())
        .args(["codelist", "resolve", "--refresh"])
        .arg(&parent)
        .arg("--output")
        .arg(&cached)
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains(
            "would overwrite the included codelist",
        ));
}

#[test]
fn database_readers_refuse_to_replace_the_database_or_index() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let db = build_db_from(&ndjson);
    let index = build_fst_from(&ndjson);
    let embeddings = tmp.path().join("fixture-embeddings.arrow");
    fs::write(&embeddings, b"measured by size").unwrap();
    let db_arg = db.to_str().unwrap();
    refuses_to_replace(&db, "database", &["diagram", "22298006", "--db", db_arg]);
    let args = ["bench", "--profiles", "artefact", "--db", db_arg];
    refuses_to_replace(&db, "database", &args);
    refuses_to_replace(&index, "FST index", &args);
    refuses_to_replace(&embeddings, "embeddings artefact", &args);
}

#[test]
fn report_files_cannot_take_sqlite_journal_names() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let before = fs::read(&db).unwrap();
    for suffix in ["-wal", "-shm", "-journal"] {
        let journal = tmp.path().join(format!("fixture.db{suffix}"));
        assert!(!journal.exists());
        let reject = |path: &Path| {
            sct()
                .current_dir(tmp.path())
                .args(["diagram", "22298006", "--db", "fixture.db", "--output"])
                .arg(path)
                .assert()
                .code(1)
                .stdout("")
                .stderr(predicate::str::contains(
                    "would overwrite the SQLite sidecar",
                ));
        };
        reject(&journal);
        #[cfg(unix)]
        {
            let link = tmp.path().join(format!("diagram{suffix}"));
            std::os::unix::fs::symlink(journal.file_name().unwrap(), &link).unwrap();
            reject(&link);
        }
        assert!(!journal.exists());
        fs::write(&journal, "existing journal").unwrap();
        refuses_to_replace(
            &journal,
            "SQLite sidecar",
            &[
                "bench",
                "--profiles",
                "artefact",
                "--db",
                db.to_str().unwrap(),
            ],
        );
        fs::remove_file(journal).unwrap();
    }
    assert!(fs::read(db).unwrap() == before);
}

#[test]
fn sqlite_and_read2_preserve_inputs_at_journal_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let db = build_db_from(&ndjson);
    let before = fs::read(&db).unwrap();
    let stream = fs::read(&ndjson).unwrap();
    #[cfg(unix)]
    let paths = {
        let link = tmp.path().join("linked.db");
        std::os::unix::fs::symlink(&db, &link).unwrap();
        [db.clone(), link]
    };
    #[cfg(not(unix))]
    let paths = [db.clone()];
    for suffix in ["-wal", "-shm", "-journal"] {
        let input = tmp.path().join(format!("fixture.db{suffix}"));
        fs::write(&input, &stream).unwrap();
        for path in &paths {
            for (args, flag, kind) in [
                (&["sqlite", "--ndjson"][..], "--output", "NDJSON input"),
                (&["read2", "import", "--archive"], "--db", "Read v2 archive"),
            ] {
                sct()
                    .args(args)
                    .arg(&input)
                    .arg(flag)
                    .arg(path)
                    .assert()
                    .code(1)
                    .stdout("")
                    .stderr(predicate::str::contains(format!("{REFUSAL} {kind}")));
                assert!(fs::read(&input).unwrap() == stream);
                assert!(fs::read(&db).unwrap() == before);
            }
        }
        fs::remove_file(input).unwrap();
    }
    let missing = tmp.path().join("missing.db");
    sct()
        .args(["read2", "import", "--archive"])
        .arg(&ndjson)
        .arg("--db")
        .arg(&missing)
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("opening database"));
    assert!(!missing.exists());
}

#[cfg(unix)]
#[test]
fn sqlite_opens_the_literal_path_it_reserved() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let input = tmp.path().join("other.db-wal");
    fs::copy(&ndjson, &input).unwrap();
    let output = "file:other.db";
    sct()
        .current_dir(tmp.path())
        .args(["sqlite", "--ndjson", "other.db-wal", "--output", output])
        .assert()
        .success();
    assert!(!tmp.path().join("other.db").exists());
    assert!(fs::read(&input).unwrap() == fs::read(ndjson).unwrap());
    sct()
        .current_dir(tmp.path())
        .args(["lookup", "22298006", "--db", output])
        .assert()
        .success()
        .stdout(predicate::str::contains("Myocardial infarction"));
}

#[test]
fn unrelated_and_rolling_outputs_are_still_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let db = build_db_from(&ndjson);
    let input = ndjson.to_str().unwrap();

    // Identical bytes in a different file are not the same file.
    let copy = tmp.path().join("copy.ndjson");
    fs::copy(&ndjson, &copy).unwrap();
    sct()
        .args(["diff", "--old", input, "--new", input, "--format", "json"])
        .arg("--output")
        .arg(&copy)
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&copy).unwrap(), "[]");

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
    let report: serde_json::Value = serde_json::from_slice(&fs::read(&baseline).unwrap()).unwrap();
    assert!(!report["baseline"].as_array().unwrap().is_empty());

    // `-` reads stdin, so an existing file called `-` is not the input.
    fs::write(tmp.path().join("-"), "stale").unwrap();
    sct()
        .current_dir(tmp.path())
        .args(["fst", "build", "--ndjson", "-", "--output", "-"])
        .write_stdin(fs::read(&ndjson).unwrap())
        .assert()
        .success();
    assert_ne!(fs::read(tmp.path().join("-")).unwrap(), b"stale");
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
