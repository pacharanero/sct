// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

//! R99: a developer's own `sct` settings and files must not change test results.

mod child;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// Passes only when a child finds none of the runner's settings or files.
#[test]
fn child_finds_no_ambient_settings() {
    let output = child::sct_std().arg("paths").output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    for (label, expected) in [
        ("data home:", "default"),
        ("config home:", "default"),
        ("config file:", "(none)"),
        ("database:", "not found"),
        ("embeddings:", "not found"),
    ] {
        let row = stdout.lines().find(|line| line.starts_with(label)).unwrap();
        assert!(row.ends_with(expected), "{stdout}");
    }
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
        command
            .env("SCT_CONFIG", root.join("sct.toml"))
            .env("SCT_DB", root.join("snomed.db"))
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
        let direct = run_in_hostile_environment(direct, root, overrides);
        let stdout = String::from_utf8(direct.stdout).unwrap();
        assert!(!stdout.contains("not found"), "{stdout}");
        assert!(!stdout.contains("(none)"), "{stdout}");

        let mut probe = Command::new(std::env::current_exe().unwrap());
        probe.args(["--exact", "child_finds_no_ambient_settings"]);
        let probe = run_in_hostile_environment(probe, root, overrides);
        let stdout = String::from_utf8_lossy(&probe.stdout);
        assert!(probe.status.success(), "{stdout}");
        assert!(stdout.contains("1 passed"), "{stdout}");
    }
}

/// Every suite must start `sct` through `tests/child`. This file is the only
/// exception, for the control above.
#[test]
fn suites_start_sct_through_the_isolated_helper() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut bypasses = Vec::new();
    for entry in fs::read_dir(tests).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "rs") || path.ends_with("child-isolation.rs") {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        if source.contains("CARGO_BIN_EXE_sct") || source.contains("cargo_bin") {
            bypasses.push(path);
        }
    }
    assert!(bypasses.is_empty(), "use tests/child in {bypasses:?}");
}
