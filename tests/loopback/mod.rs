// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Keep requests to local mocks out of any proxy inherited by the test runner.

use assert_cmd::cargo::CommandCargoExt;

pub fn sct_std() -> std::process::Command {
    let mut cmd = std::process::Command::cargo_bin("sct").expect("sct binary builds");
    cmd.env("NO_PROXY", "127.0.0.1,localhost,::1");
    cmd
}

pub fn sct() -> assert_cmd::Command {
    sct_std().into()
}
