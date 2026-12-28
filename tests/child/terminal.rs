// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Drive a real interactive command through a private pseudo-terminal.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};

fn terminal() -> (File, File) {
    let mut master = -1;
    let mut slave = -1;
    let mut size = libc::winsize {
        ws_row: 48,
        ws_col: 160,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: openpty writes two fresh descriptors on success. No name or
    // termios buffer is requested. Each descriptor is owned by one File.
    let (master, slave) = unsafe {
        // macOS takes mutable pointers to the last two arguments.
        let rc = libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut size,
        );
        assert_eq!(rc, 0, "openpty: {}", io::Error::last_os_error());
        (File::from_raw_fd(master), File::from_raw_fd(slave))
    };
    // SAFETY: both descriptors are live. Keep the terminal out of other
    // execs, and bound reads even if the command never reaches its prompt.
    unsafe {
        for file in [&master, &slave] {
            assert_eq!(
                libc::fcntl(file.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC),
                0
            );
        }
        assert_eq!(
            libc::fcntl(master.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK),
            0
        );
    }
    (master, slave)
}

/// Wait for the prompt before typing: the TUI switches to raw mode at startup.
pub fn interact(mut command: Command, prompt: &str, keys: &[u8]) -> String {
    let (mut master, slave) = terminal();
    command
        .env("TERM", "xterm-256color")
        .stdin(slave.try_clone().unwrap())
        .stdout(slave.try_clone().unwrap())
        .stderr(slave);
    // SAFETY: the child uses only session/terminal syscalls between fork
    // and exec. /dev/tty must be the test terminal, never the user's.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = crate::child::Process(command.spawn().unwrap());
    drop(command);
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut output = Vec::new();
    let mut sent = false;
    let mut exit: Option<std::process::ExitStatus> = None;
    let mut buffer = [0; 8192];
    loop {
        assert!(
            Instant::now() < deadline && output.len() < 1_000_000,
            "terminal did not finish: {}",
            String::from_utf8_lossy(&output)
        );
        match master.read(&mut buffer) {
            Ok(0) => {}
            Ok(n) => {
                output.extend_from_slice(&buffer[..n]);
                if !sent && String::from_utf8_lossy(&output).contains(prompt) {
                    master.write_all(keys).unwrap();
                    sent = true;
                }
                continue;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            // Linux returns EIO after the last slave descriptor closes.
            Err(e) if e.raw_os_error() == Some(libc::EIO) => {}
            Err(e) => panic!("reading terminal: {e}"),
        }
        // Drain once more after observing exit: the child could have written
        // its final message between a WouldBlock and try_wait.
        if let Some(status) = exit {
            let output = String::from_utf8(output).unwrap();
            assert!(status.success() && sent, "{status}: {output}");
            return output;
        }
        exit = child.0.try_wait().unwrap();
        if exit.is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
