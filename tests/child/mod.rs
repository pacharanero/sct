// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Start `sct` without the settings and files of the person running the tests.
//!
//! A child sees no `SCT_*` or XDG setting, TRUD key or editor from the test
//! runner, and starts in an empty working directory with an empty home. Tests
//! add back what they need. Requests to local mocks avoid any inherited proxy.

use assert_cmd::cargo::CommandCargoExt;
use std::cell::RefCell;
use tempfile::TempDir;

thread_local! {
    // Command owns paths, not TempDir guards. Keep each pair alive until the
    // test thread exits, including while a blocking task runs the command.
    static DIRS: RefCell<Vec<TempDir>> = const { RefCell::new(Vec::new()) };
}

pub fn sct_std() -> std::process::Command {
    let mut cmd = std::process::Command::cargo_bin("sct").expect("sct binary builds");
    for (key, _) in std::env::vars_os() {
        #[cfg(windows)]
        let key = key.to_ascii_uppercase();
        let name = key.to_string_lossy();
        if name.starts_with("SCT_")
            || name.starts_with("XDG_")
            || matches!(&*name, "TRUD_API_KEY" | "EDITOR" | "VISUAL")
        {
            cmd.env_remove(&key);
        }
    }
    let work = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    cmd.current_dir(work.path())
        .env("HOME", home.path())
        .env("NO_PROXY", "127.0.0.1,localhost,::1");
    #[cfg(windows)]
    cmd.env("USERPROFILE", home.path());
    DIRS.with_borrow_mut(|dirs| dirs.extend([work, home]));
    cmd
}

#[allow(dead_code)] // Some suites need only the standard library command.
pub fn sct() -> assert_cmd::Command {
    sct_std().into()
}

/// Reap a long-lived test process even when an assertion unwinds.
#[allow(dead_code)]
pub struct Process(pub std::process::Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
