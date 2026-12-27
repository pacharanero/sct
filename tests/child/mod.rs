// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Start `sct` without the settings and files of the person running the tests.
//!
//! A child sees no `SCT_*` or XDG setting, TRUD key or editor from the test
//! runner, and starts in an empty working directory with an empty home. Tests
//! add back what they need. Requests to local mocks avoid any inherited proxy.

use assert_cmd::cargo::CommandCargoExt;
use std::path::{Path, PathBuf};

/// Create a directory shared by every child. No child may leave files here,
/// because later tests could discover them.
fn empty_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("isolated-child")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let stray = std::fs::read_dir(&dir).unwrap().next();
    assert!(
        stray.is_none(),
        "an earlier child wrote {stray:?}: give that test its own directory, then delete the file"
    );
    dir
}

pub fn sct_std() -> std::process::Command {
    let mut cmd = std::process::Command::cargo_bin("sct").expect("sct binary builds");
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        if name.starts_with("SCT_")
            || name.starts_with("XDG_")
            || matches!(&*name, "TRUD_API_KEY" | "EDITOR" | "VISUAL")
        {
            cmd.env_remove(&key);
        }
    }
    cmd.current_dir(empty_dir("work"))
        .env("HOME", empty_dir("home"))
        .env("NO_PROXY", "127.0.0.1,localhost,::1");
    cmd
}

#[allow(dead_code)] // Some suites need only the standard library command.
pub fn sct() -> assert_cmd::Command {
    sct_std().into()
}
