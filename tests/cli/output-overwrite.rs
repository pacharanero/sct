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

#[test]
fn a_stream_named_dot_ndjson_keeps_its_existing_companion_names() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join(".ndjson");
    sct()
        .args(["ndjson", "--rf2"])
        .arg(super::rf2_fixture())
        .args(["--refsets", "all", "-o"])
        .arg(&input)
        .assert()
        .success();
    for name in [".history.ndjson", ".refsets.ndjson", ".ndjson.owl.ndjson"] {
        refuses_to_replace(
            &tmp.path().join(name),
            "NDJSON companion",
            &["fst", "build", "--ndjson", input.to_str().unwrap()],
        );
    }
    build_db_from(&input);
}

#[cfg(unix)]
#[test]
fn a_symlinked_stream_protects_companions_at_both_names() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson_with(tmp.path(), &["--refsets", "all"]);
    let link = tmp.path().join("latest.ndjson");
    std::os::unix::fs::symlink(ndjson.file_name().unwrap(), &link).unwrap();
    let history = ndjson.with_extension("history.ndjson");
    let linked_history = link.with_extension("history.ndjson");
    fs::copy(&history, &linked_history).unwrap();
    for path in [&history, &linked_history] {
        refuses_to_replace(
            path,
            "NDJSON companion",
            &["fst", "build", "--ndjson", link.to_str().unwrap()],
        );
    }
}

#[cfg(unix)]
#[test]
fn companion_writes_and_removals_preserve_non_utf8_directory_names() {
    use std::os::unix::ffi::OsStrExt;
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join(std::ffi::OsStr::from_bytes(b"raw-\xfe"));
    let other = tmp.path().join("raw-\u{fffd}");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&other).unwrap();
    let companions = ["release.history.ndjson", "release.refsets.ndjson"];
    for name in companions {
        fs::write(other.join(name), b"unrelated").unwrap();
    }
    for mode in ["all", "none"] {
        sct()
            .env("HOME", &home)
            .args(["ndjson", "--rf2"])
            .arg(super::rf2_fixture())
            .args(["--refsets", mode, "-o", "~/release.ndjson"])
            .assert()
            .success();
        assert!(home.join("release.ndjson").is_file());
        for name in companions {
            assert_eq!(fs::read(other.join(name)).unwrap(), b"unrelated");
            assert_eq!(home.join(name).is_file(), mode == "all");
        }
    }
}

#[cfg(unix)]
#[test]
fn sqlite_uses_the_native_directory_for_metadata_and_closure_writes() {
    use std::os::unix::ffi::OsStrExt;
    let tmp = tempfile::tempdir().unwrap();
    let input = build_ndjson(tmp.path());
    let work = tmp.path().join(std::ffi::OsStr::from_bytes(b"work-\xff"));
    fs::create_dir(&work).unwrap();
    sct()
        .current_dir(&work)
        .args(["sqlite", "--ndjson"])
        .arg(input)
        .args(["--output", "release.db", "--transitive-closure"])
        .assert()
        .success();
    let db = work.join("release.db");
    let journal = work.join("release.db-shm");
    fs::hard_link(&db, &journal).unwrap();
    let before = fs::read(&db).unwrap();
    let conn = rusqlite::Connection::open(&db).unwrap();
    let error = sct_rs::provenance::create_sqlite_table(&conn).unwrap_err();
    assert!(error.to_string().contains("SQLite sidecar"));
    drop(conn);
    assert!(fs::read(&db).unwrap() == before);
    fs::remove_file(journal).unwrap();

    let reader = sct_rs::sdk::Snomed::open(&db).unwrap();
    assert!(reader.has_transitive_closure());
    assert!(reader.provenance().is_some());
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
fn explicit_and_derived_outputs_preserve_the_active_configuration() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    build_db(dir);
    let config = dir.join("sct.toml");
    let before = b"# local settings\n[paths]\ndb = 'fixture.db'\n";
    fs::write(&config, before).unwrap();
    fs::hard_link(&config, dir.join("linked")).unwrap();
    fs::hard_link(&config, dir.join("_sct")).unwrap();
    fs::hard_link(&config, dir.join("out.history.ndjson")).unwrap();
    let fixture = super::rf2_fixture();
    for args in [
        &["diagram", "22298006", "-o", "./sct.toml"][..],
        &["fst", "build", "-i", "fixture.ndjson", "-o", "linked"],
        &[
            "diff",
            "--old",
            "fixture.ndjson",
            "--new",
            "fixture.ndjson",
            "-f",
            "json",
            "-o",
            "linked",
        ],
        &["completions", "install", "--shell", "zsh", "--dir", "."],
        &[
            "ndjson",
            "--rf2",
            fixture.to_str().unwrap(),
            "-o",
            "out.ndjson",
        ],
        &["bench", "--profiles", "artefact", "-o", "linked"],
    ] {
        sct()
            .current_dir(dir)
            .args(args)
            .assert()
            .code(1)
            .stdout("")
            .stderr(predicate::str::contains(
                "would overwrite the configuration file",
            ));
        for name in ["sct.toml", "linked", "_sct", "out.history.ndjson"] {
            assert_eq!(fs::read(dir.join(name)).unwrap(), before, "{args:?}");
        }
        assert!(!dir.join("out.ndjson").exists());
    }
}

#[test]
fn sqlite_cannot_use_secondary_inputs_as_shared_memory() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let db = build_db(dir);
    let original = fs::read(&db).unwrap();
    let shm = dir.join("fixture.db-shm");
    let list = codelist(dir, "included", &[], "22298006 Myocardial infarction");
    fs::rename(list, &shm).unwrap();
    // A real SHM region is this size. The checks must identify the input
    // independently of whether SQLite could mistake it for shared memory.
    let mut contents = fs::read(&shm).unwrap();
    contents.resize(32768, b' ');
    fs::write(&shm, &contents).unwrap();
    let parent = codelist(dir, "parent", &["./fixture.db-shm"], "");
    for (kind, args) in [
        (
            "map input",
            &["map", "--from", "snomed", "--input", "fixture.db-shm"][..],
        ),
        (
            "benchmark baseline",
            &[
                "bench",
                "--profiles",
                "artefact",
                "--baseline",
                "fixture.db-shm",
            ],
        ),
        (
            "comments TSV",
            &[
                "codelist",
                "add",
                "parent.codelist",
                "--comments-tsv",
                "fixture.db-shm",
            ],
        ),
        (
            "included codelist",
            &["codelist", "validate", "parent.codelist"],
        ),
        (
            "included codelist",
            &["codelist", "stats", "parent.codelist"],
        ),
        (
            "included codelist",
            &["codelist", "export", "parent.codelist", "--format", "ecl"],
        ),
        (
            "included codelist",
            &["ecl", "compress", "--codelist", "parent.codelist"],
        ),
        (
            "embeddings artefact",
            &["mcp", "--embeddings", "fixture.db-shm"],
        ),
        (
            "FST index",
            &[
                "search",
                "hybrid",
                "heart",
                "--embeddings",
                "fixture.ndjson",
                "--index",
                "fixture.db-shm",
            ],
        ),
        (
            "corpus",
            &[
                "bench",
                "semantic",
                "--corpus",
                "fixture.db-shm",
                "--embeddings",
                "fixture.ndjson",
                "--index",
                "unused.fst",
            ],
        ),
        #[cfg(feature = "gui")]
        (
            "development HTML",
            &[
                "gui",
                "--no-open",
                "--port",
                "0",
                "--dev-html",
                "fixture.db-shm",
            ],
        ),
        #[cfg(feature = "serve")]
        (
            "included codelist",
            &["serve", "--port", "0", "--codelists", "."],
        ),
        #[cfg(feature = "serve")]
        (
            "FST index",
            &["serve", "--port", "0", "--fst", "fixture.db-shm"],
        ),
    ] {
        sct()
            .current_dir(dir)
            .args(args)
            .arg("--db")
            .arg(&db)
            .timeout(std::time::Duration::from_secs(10))
            .assert()
            .code(1)
            .stderr(predicate::str::contains(format!("{REFUSAL} {kind}")));
        assert!(fs::read(&shm).unwrap() == contents, "{args:?}");
        assert!(fs::read(&db).unwrap() == original);
    }
    assert!(fs::read_to_string(parent)
        .unwrap()
        .contains("./fixture.db-shm"));
    let settings = b"# preserve these settings\n";
    fs::write(&shm, settings).unwrap();
    for args in [
        &["lookup", "22298006", "--db"][..],
        &["tct", "--db"],
        &["info"],
    ] {
        sct()
            .env("SCT_CONFIG", &shm)
            .args(args)
            .arg(&db)
            .assert()
            .code(1)
            .stderr(predicate::str::contains(
                "would overwrite the configuration file",
            ));
        assert_eq!(fs::read(&shm).unwrap(), settings);
    }
}

#[cfg(any(unix, windows))]
#[test]
fn redirected_batches_and_codelist_edits_preserve_their_source() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let shm = tmp.path().join("fixture.db-shm");
    fs::write(&shm, "22298006\n").unwrap();
    let list = codelist(tmp.path(), "test", &[], "22298006 Myocardial infarction");
    let name = list.to_str().unwrap();
    for (input, args) in [
        (&shm, &["lookup", "-"][..]),
        (&shm, &["search", "lexical", "-"]),
        (&shm, &["refset", "info", "-"]),
        (&shm, &["map", "--from", "snomed"]),
        (&shm, &["ecl", "compress", "-"]),
        (&shm, &["ecl", "expand", "-"]),
        (&shm, &["mcp"]),
        (&list, &["codelist", "add", name, "-"]),
    ] {
        let before = fs::read(input).unwrap();
        let result = super::child::sct_std()
            .args(args)
            .arg("--db")
            .arg(&db)
            .stdin(fs::File::open(input).unwrap())
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1), "{args:?}: {result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("would overwrite the stdin"),
            "{args:?}: {result:?}"
        );
        assert_eq!(fs::read(input).unwrap(), before);
    }
}

#[test]
fn codelist_mutations_protect_other_names_of_the_list() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let list = codelist(tmp.path(), "test", &[], "22298006 Myocardial infarction");
    let before = fs::read(&list).unwrap();
    let alias = tmp.path().join("other.codelist");
    fs::hard_link(&list, &alias).unwrap();
    sct()
        .args(["codelist", "add"])
        .arg(&list)
        .arg("--comments-tsv")
        .arg(&alias)
        .arg("--db")
        .arg(db)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("would overwrite the comments TSV"));
    sct()
        .args(["codelist", "include"])
        .arg(&list)
        .arg("./other.codelist")
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "would overwrite the included codelist",
        ));
    sct()
        .env("SCT_CONFIG", &alias)
        .args(["codelist", "remove"])
        .arg(&list)
        .arg("22298006")
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "would overwrite the configuration file",
        ));
    assert_eq!(fs::read(list).unwrap(), before);
    assert_eq!(fs::read(alias).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn create_only_commands_leave_dangling_links_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let link = tmp.path().join("new.codelist");
    std::os::unix::fs::symlink("missing", &link).unwrap();
    for args in [
        &["new", "new.codelist", "--no-edit"][..],
        &["import", "new.codelist", "--from", "csv", "-"],
    ] {
        sct()
            .current_dir(tmp.path())
            .arg("codelist")
            .args(args)
            .write_stdin("sctid,preferred_term\n22298006,Myocardial infarction\n")
            .assert()
            .code(1)
            .stderr(predicate::str::contains("atomically creating"));
        assert_eq!(link.read_link().unwrap(), Path::new("missing"));
        assert!(!tmp.path().join("missing").exists());
    }
}

#[cfg(unix)]
#[test]
fn sqlite_reserves_the_target_of_a_dangling_database_link() {
    let tmp = tempfile::tempdir().unwrap();
    let ndjson = build_ndjson(tmp.path());
    let link = tmp.path().join("alias.db");
    let target = tmp.path().join("new.db");
    let journal = tmp.path().join("new.db-shm");
    std::os::unix::fs::symlink("new.db", &link).unwrap();
    fs::write(&journal, "other application").unwrap();
    sct()
        .args(["sqlite", "-i"])
        .arg(&ndjson)
        .arg("-o")
        .arg(&link)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("pre-existing SQLite sidecar"));
    assert_eq!(fs::read(&journal).unwrap(), b"other application");
    assert!(!target.exists());
    fs::remove_file(journal).unwrap();
    sct()
        .args(["sqlite", "-i"])
        .arg(&ndjson)
        .arg("-o")
        .arg(&link)
        .assert()
        .success();
    assert!(link.is_symlink());
    sct()
        .args(["lookup", "22298006", "--db"])
        .arg(target)
        .assert()
        .success()
        .stdout(predicate::str::contains("Myocardial infarction"));
}

#[cfg(unix)]
#[test]
fn ndjson_publication_preserves_directory_links_used_to_reach_rf2() {
    let tmp = tempfile::tempdir().unwrap();
    let release = tmp.path().join("release");
    zip::ZipArchive::new(std::io::Cursor::new(super::archives::rf2(
        &super::rf2_fixture(),
    )))
    .unwrap()
    .extract(&release)
    .unwrap();
    for name in ["out.ndjson", "out.history.ndjson"] {
        let link = tmp.path().join(name);
        std::os::unix::fs::symlink(&release, &link).unwrap();
        sct()
            .current_dir(tmp.path())
            .args(["ndjson", "--rf2", name, "-o", "out.ndjson"])
            .assert()
            .code(1)
            .stderr(predicate::str::contains("cannot replace"));
        assert_eq!(link.read_link().unwrap(), release);
        fs::remove_file(link).unwrap();
        assert!(!tmp.path().join("out.ndjson").exists());
    }
}

#[test]
fn ndjson_and_bench_preserve_archives_and_loose_rf2_files() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let archive = tmp.path().join("release.zip");
    fs::write(&archive, super::archives::rf2(&super::rf2_fixture())).unwrap();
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
    // Refuse before fetching, even if neither output exists yet.
    for existing in [true, false] {
        if !existing {
            fs::remove_file(&cached).unwrap();
        }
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
        assert_eq!(cached.exists(), existing);
    }
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn creating_the_url_cache_cannot_change_which_file_an_output_names() {
    use wiremock::{matchers::path, Mock, MockServer, ResponseTemplate};
    let server = MockServer::start().await;
    let tmp = tempfile::tempdir().unwrap();
    let url = format!("{}/remote", server.uri());
    let remote = codelist(tmp.path(), "remote", &[], "22298006 Myocardial infarction");
    Mock::given(path("/remote"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(fs::read(remote).unwrap()))
        .expect(0)
        .mount(&server)
        .await;
    let child = codelist(
        tmp.path(),
        "child",
        &[],
        "46635009 Type 1 diabetes mellitus",
    );
    let list = codelist(tmp.path(), "list", &["./child.codelist", &url], "");
    for (verb, input) in [("export", list), ("resolve", child)] {
        let before = fs::read(&input).unwrap();
        sct()
            .env("SCT_DATA_HOME", tmp.path())
            .current_dir(tmp.path())
            .args(["codelist", verb, "list.codelist", "--output"])
            .arg(Path::new("cache/..").join(input.file_name().unwrap()))
            .assert()
            .code(1)
            .stderr(predicate::str::contains("resolving codelist output"));
        assert_eq!(fs::read(input).unwrap(), before);
        assert!(!tmp.path().join("cache").exists());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cache_refresh_waits_for_later_includes_and_preserves_the_root() {
    use sha2::{Digest, Sha256};
    use wiremock::{matchers::path, Mock, MockServer, ResponseTemplate};
    let server = MockServer::start().await;
    let url = format!("{}/remote", server.uri());
    let key: String = Sha256::digest(url.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let tmp = tempfile::tempdir().unwrap();
    let cache = tmp.path().join("cache/codelists");
    fs::create_dir_all(&cache).unwrap();
    let cached = codelist(&cache, &key, &[], "46635009 Type 1 diabetes mellitus");
    let old = fs::read(&cached).unwrap();
    let child = codelist(&cache, "child", &[], "22298006 Myocardial infarction");
    let remote = codelist(tmp.path(), "remote", &["./child.codelist"], "");
    let body = fs::read(&remote).unwrap();
    Mock::given(path("/remote"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
        .mount(&server)
        .await;
    let refresh = |input: &Path| {
        sct()
            .env("SCT_DATA_HOME", tmp.path())
            .args(["codelist", "resolve", "--refresh"])
            .arg(input)
            .assert()
    };

    // The URL comes first. Truncating the cache at fetch time would change
    // the list read via the second reference in this very same operation.
    let local = format!("./cache/codelists/{key}.codelist");
    let list = codelist(tmp.path(), "list", &[&url, &local], "");
    refresh(&list).code(1).stderr(predicate::str::contains(
        "would overwrite the local codelist",
    ));
    assert_eq!(fs::read(&cached).unwrap(), old);

    let root = codelist(&cache, &key, &[&url], "");
    let before = fs::read(&root).unwrap();
    refresh(&root).code(1).stderr(predicate::str::contains(
        "would overwrite the local codelist",
    ));
    assert_eq!(fs::read(&root).unwrap(), before);

    // A normal refresh still resolves children relative to the cache directory.
    let list = codelist(tmp.path(), "list", &[&url], "");
    refresh(&list)
        .success()
        .stdout(predicate::str::contains("22298006"));
    assert_eq!(fs::read(&cached).unwrap(), body);
    fs::remove_file(child).unwrap();
    fs::write(&cached, &old).unwrap();
    refresh(&list)
        .code(1)
        .stderr(predicate::str::contains("child.codelist"));
    assert_eq!(fs::read(&cached).unwrap(), old);
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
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
fn sqlite_never_normalises_an_unresolved_name_into_an_unchecked_database() {
    let tmp = tempfile::tempdir().unwrap();
    let db = build_db(tmp.path());
    let original = fs::read(&db).unwrap();
    let unrelated = tmp.path().join("unrelated");
    let before = vec![1; 65536];
    fs::write(&unrelated, &before).unwrap();
    for (name, alias) in [
        ("fixture.db", "missing/../fixture.db"),
        (":memory:", ":memory:/"),
        (":memory:", ":memory:/."),
    ] {
        let file = tmp.path().join(name);
        if file != db {
            fs::copy(&db, &file).unwrap();
        }
        let journal = tmp.path().join(format!("{name}-shm"));
        fs::hard_link(&unrelated, &journal).unwrap();
        for args in [&["lookup", "22298006"][..], &["tct"]] {
            sct()
                .current_dir(tmp.path())
                .args(args)
                .args(["--db", alias])
                .assert()
                .code(1)
                .stdout("");
            assert!(fs::read(&unrelated).unwrap() == before);
            assert!(fs::read(&file).unwrap() == original);
        }
        fs::remove_file(journal).unwrap();
    }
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

#[cfg(target_os = "linux")]
#[test]
fn codelist_exports_accept_a_pipe_without_a_canonical_filename() {
    let tmp = tempfile::tempdir().unwrap();
    let list = codelist(tmp.path(), "list", &[], "22298006 Myocardial infarction");
    sct()
        .args(["codelist", "export"])
        .arg(list)
        .args(["--output", "/dev/stdout"])
        .assert()
        .success()
        .stdout(predicate::str::contains("22298006,Myocardial infarction"));
}
