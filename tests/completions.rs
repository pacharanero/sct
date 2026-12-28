// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg(feature = "cli")]

mod child;

#[test]
fn completions_generate_and_install() {
    let output = child::sct_std()
        .args(["completions", "bash"])
        .output()
        .expect("run sct completions bash");
    assert!(output.status.success());
    let bash = String::from_utf8(output.stdout).expect("bash completions are utf8");
    assert!(bash.contains("complete"));
    assert!(bash.contains("completions"));
    assert!(bash.contains("cite"));
    assert!(bash.contains("scg"));
    assert!(bash.contains("--compact"));

    let out_dir = tempfile::tempdir().unwrap();
    let output = child::sct_std()
        .args(["completions", "install", "--shell", "zsh", "--dir"])
        .arg(out_dir.path())
        .output()
        .expect("run sct completions install");
    assert!(output.status.success());
    assert!(out_dir.path().join("_sct").is_file());
}
