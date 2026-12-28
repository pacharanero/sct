// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Bind a parsed CLI invocation to its SQLite access policy. Keeping the
//! handler deferred lets tests inspect real dispatch without starting a server,
//! contacting TRUD or writing files. The openers enforce the connection mode.

use anyhow::Result;

/// Maximum access to the terminology database for the selected mode.
/// Writing other files, such as a codelist, is independent of this policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DatabaseAccess {
    /// No terminology SQLite connection, even if other artefacts are used.
    NoDatabase,
    /// May query an existing database.
    ReadOnly,
    /// The user can authorise a write at an interactive prompt.
    PromptToWrite,
    /// The invocation itself authorises a direct build, repair or import.
    Write,
    /// Invoke approved builders for a derived database.
    Pipeline,
}

#[must_use]
pub struct Invocation {
    pub database: DatabaseAccess,
    action: Box<dyn FnOnce() -> Result<()>>,
}

impl DatabaseAccess {
    pub fn bind<A: 'static>(
        self,
        args: A,
        run: impl FnOnce(A) -> Result<()> + 'static,
    ) -> Invocation {
        Invocation {
            database: self,
            action: Box::new(move || run(args)),
        }
    }
}

impl Invocation {
    pub fn run(self) -> Result<()> {
        (self.action)()
    }
}
