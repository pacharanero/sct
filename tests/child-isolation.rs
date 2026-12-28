// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

//! R99: a developer's own `sct` settings and files must not change test results.

mod child;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn assert_paths(output: Output, expected: &[(&str, &str)]) {
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    for &(label, source) in expected {
        let row = stdout.lines().find(|line| line.starts_with(label)).unwrap();
        assert!(row.ends_with(source), "expected {label} {source}\n{stdout}");
    }
}

fn assert_clean_paths(mut command: Command) {
    let output = command.arg("paths").output().unwrap();
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    assert_paths(
        output,
        &[
            ("data home:", "default"),
            ("config home:", "default"),
            ("config file:", "(none)"),
            ("database:", "not found"),
            ("embeddings:", "not found"),
        ],
    );
}

#[test]
fn child_finds_no_ambient_settings() {
    assert_clean_paths(child::sct_std());
}

#[test]
fn commands_cannot_discover_each_others_files() {
    let first = child::sct_std();
    let second = child::sct_std();
    let work = first.get_current_dir().unwrap();
    let home = first
        .get_envs()
        .find_map(|(key, value)| (key == "HOME").then_some(value))
        .flatten()
        .unwrap();
    assert_ne!(Some(work), second.get_current_dir());
    fs::File::create_new(work.join("snomed.db")).unwrap();
    let config = Path::new(home).join(".config/sct");
    fs::create_dir_all(&config).unwrap();
    fs::File::create_new(config.join("config.toml")).unwrap();
    assert_clean_paths(second);
    assert_clean_paths(child::sct_std());
}

/// Run a command among competing settings. `overrides` selects between explicit
/// variables and files found through the home and working directories.
fn run_in_hostile_environment(mut command: Command, root: &Path, overrides: bool) -> Output {
    for key in [
        "SCT_CONFIG",
        "SCT_CONFIG_HOME",
        "SCT_DATA_HOME",
        "SCT_DB",
        "SCT_EMBEDDINGS",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
    ] {
        command.env_remove(key);
    }
    command.current_dir(root).env("HOME", root.join("home"));
    if overrides {
        // Windows treats environment variable names as case-insensitive.
        let db_key = if cfg!(windows) { "sct_db" } else { "SCT_DB" };
        command
            .env("XDG_DATA_HOME", root.join("xdg-data"))
            .env("XDG_CONFIG_HOME", root.join("xdg-config"))
            .env("SCT_CONFIG", root.join("sct.toml"))
            .env(db_key, root.join("snomed.db"))
            .env("SCT_EMBEDDINGS", root.join("snomed-embeddings.arrow"))
            .env("SCT_DATA_HOME", root.join("data"))
            .env("SCT_CONFIG_HOME", root.join("config"));
    }
    command.output().unwrap()
}

/// Re-run the test above in a process whose environment is hostile. Changing
/// this process's environment would race with tests on other threads.
#[test]
fn child_isolation_survives_a_hostile_runner() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for file in [
        "sct.toml",
        "snomed.db",
        "snomed-embeddings.arrow",
        "home/.config/sct/config.toml",
        "home/.local/share/sct/data/snomed.db",
    ] {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }

    for overrides in [true, false] {
        // Control: the same surroundings do reach an unprotected child.
        let mut direct = Command::new(env!("CARGO_BIN_EXE_sct"));
        direct.arg("paths");
        let (db, embeddings) = if overrides {
            ("$SCT_DB", "$SCT_EMBEDDINGS")
        } else {
            ("cwd", "cwd")
        };
        assert_paths(
            run_in_hostile_environment(direct, root, overrides),
            &[
                ("config file:", "exists"),
                ("database:", db),
                ("embeddings:", embeddings),
            ],
        );

        let mut probe = Command::new(std::env::current_exe().unwrap());
        probe.args(["--exact", "child_finds_no_ambient_settings"]);
        let probe = run_in_hostile_environment(probe, root, overrides);
        let stdout = String::from_utf8_lossy(&probe.stdout);
        assert!(probe.status.success(), "{stdout}");
        assert!(stdout.contains("1 passed"), "{stdout}");
    }
}

/// Check nested helpers too. Only the launcher and its control need the binary.
#[test]
fn suites_start_sct_through_the_isolated_helper() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut bypasses = Vec::new();
    for entry in walkdir::WalkDir::new(&tests)
        .into_iter()
        .filter_entry(|entry| entry.file_name() != "target")
    {
        let entry = entry.unwrap();
        let path = entry.path().strip_prefix(&tests).unwrap();
        if !entry.file_type().is_file()
            || path.extension().is_none_or(|ext| ext != "rs")
            || path == Path::new("child-isolation.rs")
            || path == Path::new("child/mod.rs")
        {
            continue;
        }
        let source = fs::read_to_string(entry.path()).unwrap();
        if source.contains("CARGO_BIN_EXE_sct") || source.contains("cargo_bin") {
            bypasses.push(path.to_path_buf());
        }
    }
    assert!(bypasses.is_empty(), "use tests/child in {bypasses:?}");
}
