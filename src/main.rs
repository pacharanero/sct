// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

use anyhow::Result;
use clap::{CommandFactory, Parser, Subcommand};
use sct_rs::commands;

/// sct - SNOMED CT local-first toolchain.
///
/// Converts an RF2 Snapshot release into a canonical NDJSON artefact
/// and provides tools to load that artefact into SQLite, Parquet,
/// or per-concept Markdown, and to serve it via a local MCP server.
#[derive(Parser)]
#[command(name = "sct", author, version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert an RF2 Snapshot directory to a canonical NDJSON artefact.
    Ndjson(commands::ndjson::Args),

    /// Load a SNOMED CT NDJSON artefact into a SQLite database with FTS5.
    Sqlite(commands::sqlite::Args),

    /// Export a SNOMED CT NDJSON artefact to a Parquet file.
    Parquet(commands::parquet::Args),

    /// Export a SNOMED CT NDJSON artefact to per-concept Markdown files.
    Markdown(commands::markdown::Args),

    /// Build and query an FST-backed lexical index (exact/prefix/fuzzy/word search).
    Fst(commands::fst::Args),

    /// Search-as-you-type over the FST index: live interactive TUI, or a `--stdio`
    /// line protocol for embedding sct as a search backend.
    Sayt(commands::sayt::Args),

    /// Evaluate an ECL expression and emit matching concept SCTIDs (pipe-friendly).
    Ecl(commands::ecl::Args),

    /// Format or inspect one SNOMED CT Compositional Grammar expression offline.
    Scg(commands::scg::Args),

    /// Draw a concept's definition, ancestors, or descendants (tree/DOT/Mermaid).
    Diagram(commands::diagram::Args),

    /// Start a local MCP server over stdio backed by a SNOMED CT SQLite database.
    Mcp(commands::mcp::Args),

    /// Generate vector embeddings from a SNOMED CT NDJSON artefact (requires Ollama).
    Embed(commands::embed::Args),

    /// Inspect a sct-produced artefact (.ndjson, .db, .arrow) and print a summary.
    Info(commands::info::Args),

    /// Cite a terminology source, local derived artefact, and producing software.
    Cite(commands::cite::Args),

    /// Compare two SNOMED CT NDJSON artefacts and report what changed between releases.
    Diff(commands::diff::Args),

    /// Build, compose, import, validate, and export clinical code lists (alias: valueset).
    #[command(alias = "valueset")]
    Codelist(commands::codelist::Args),

    /// Inspect SNOMED CT simple reference sets loaded into a SQLite database.
    Refset(commands::refset::Args),

    /// Import final Read v2 maps from NHS Data Migration TRUD item 9.
    Read2(commands::read2::Args),

    /// Build a transitive closure table over the IS-A hierarchy in an existing SQLite database.
    Tct(commands::tct::Args),

    /// Map codes between terminologies (SNOMED/Read v2/CTV3/ICD-10/OPCS-4/ICD-O). Aliases: transcode, crosswalk.
    #[command(alias = "transcode", alias = "crosswalk")]
    Map(commands::map::Args),

    /// Download SNOMED CT RF2 releases via the NHS TRUD API.
    Trud(commands::trud::Args),

    /// Show where sct looks for databases, embeddings, and config files.
    Paths(commands::paths::Args),

    /// Benchmark local performance and semantic retrieval quality.
    Bench(commands::bench::Args),

    /// Look up a SNOMED CT concept by SCTID or CTV3 code.
    Lookup(commands::lookup::Args),

    /// Show a concept's current inactive status, reason, and replacement associations.
    History(commands::history::Args),

    /// Compute a concept's proximal primitive supertypes (most specific primitive ancestors).
    ProximalPrimitives(commands::proximal_primitives::Args),

    /// Keyword (FTS5) search over a SNOMED CT SQLite database.
    Lexical(commands::lexical::Args),

    /// Semantic similarity search over a SNOMED CT Arrow IPC embeddings file (requires Ollama).
    Semantic(commands::semantic::Args),

    /// One front door onto every search strategy: lexical, semantic, and fuzzy.
    Search(commands::search::Args),

    /// Print shell completion scripts (bash, zsh, fish, powershell, elvish).
    Completions(commands::completions::Args),

    /// View size of SNOMED CT concepts and their subtree distributions.
    Size(commands::size::Args),

    /// Launch an interactive terminal UI for exploring SNOMED CT.
    #[cfg(feature = "tui")]
    Tui(commands::tui::Args),

    /// Launch a browser-based UI for exploring SNOMED CT (requires --features gui).
    #[cfg(feature = "gui")]
    Gui(commands::gui::Args),

    /// Start a FHIR R4 terminology server over the SQLite database.
    #[cfg(feature = "serve")]
    Serve(commands::serve::Args),

    /// Read NHS Data Migration Workbench .mdb cross-maps (requires --features dmwb).
    #[cfg(feature = "dmwb")]
    Dmwb(commands::dmwb::Args),
}

/// Restore the default SIGPIPE disposition on Unix so that piping `sct` into
/// `head`, `less`, or `diff <(sct …) …` terminates cleanly instead of
/// panicking from `println!` on a closed stdout. Rust's runtime ignores
/// SIGPIPE by default, which turns every broken-pipe write into a panic -
/// fine for long-lived services, wrong for a CLI tool.
#[cfg(unix)]
fn reset_sigpipe() {
    // SAFETY: single FFI call with well-defined semantics, called once at startup.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
fn reset_sigpipe() {}

fn main() -> Result<()> {
    reset_sigpipe();
    dispatch(Cli::parse().command).run()
}

fn dispatch(command: Command) -> commands::dispatch::Invocation {
    use commands::dispatch::DatabaseAccess::*;
    match command {
        Command::Ndjson(args) => NoDatabase.bind(args, commands::ndjson::run),
        Command::Sqlite(args) => Write.bind(args, commands::sqlite::run),
        Command::Parquet(args) => NoDatabase.bind(args, commands::parquet::run),
        Command::Markdown(args) => NoDatabase.bind(args, commands::markdown::run),
        Command::Fst(args) => commands::fst::dispatch(args),
        Command::Sayt(args) => NoDatabase.bind(args, commands::sayt::run),
        Command::Ecl(args) => commands::ecl::dispatch(args),
        Command::Scg(args) => NoDatabase.bind(args, commands::scg::run),
        Command::Diagram(args) => ReadOnly.bind(args, commands::diagram::run),
        Command::Mcp(args) => ReadOnly.bind(args, commands::mcp::run),
        Command::Embed(args) => NoDatabase.bind(args, commands::embed::run),
        Command::Info(args) => commands::info::dispatch(args),
        Command::Cite(args) => ReadOnly.bind(args, commands::cite::run),
        Command::Diff(args) => NoDatabase.bind(args, commands::diff::run),
        Command::Codelist(args) => commands::codelist::dispatch(args),
        Command::Refset(args) => commands::refset::dispatch(args),
        Command::Read2(args) => commands::read2::dispatch(args),
        Command::Tct(args) => Write.bind(args, commands::tct::run),
        Command::Map(args) => ReadOnly.bind(args, commands::map::run),
        Command::Trud(args) => commands::trud::dispatch(args),
        Command::Paths(args) => NoDatabase.bind(args, commands::paths::run),
        Command::Bench(args) => commands::bench::dispatch(args),
        Command::Lookup(args) => ReadOnly.bind(args, commands::lookup::run),
        Command::History(args) => ReadOnly.bind(args, commands::history::run),
        Command::ProximalPrimitives(args) => {
            ReadOnly.bind(args, commands::proximal_primitives::run)
        }
        Command::Lexical(args) => ReadOnly.bind(args, commands::lexical::run),
        Command::Semantic(args) => NoDatabase.bind(args, commands::semantic::run),
        Command::Search(args) => commands::search::dispatch(args),
        Command::Completions(args) => commands::completions::dispatch(args, Cli::command()),
        Command::Size(args) => commands::size::dispatch(args),
        #[cfg(feature = "tui")]
        Command::Tui(args) => ReadOnly.bind(args, commands::tui::run),
        #[cfg(feature = "gui")]
        Command::Gui(args) => ReadOnly.bind(args, commands::gui::run),
        #[cfg(feature = "serve")]
        Command::Serve(args) => ReadOnly.bind(args, commands::serve::run),
        #[cfg(feature = "dmwb")]
        Command::Dmwb(args) => commands::dmwb::dispatch(args),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use commands::dispatch::DatabaseAccess::{self, *};

    fn check(args: &[&str], expected: DatabaseAccess) {
        let cli = Cli::try_parse_from(std::iter::once("sct").chain(args.iter().copied()))
            .unwrap_or_else(|error| panic!("sct {}: {error}", args.join(" ")));
        assert_eq!(
            dispatch(cli.command).database,
            expected,
            "sct {}",
            args.join(" ")
        );
    }

    /// Walk the compiled feature set. A new leaf with --db is a reader unless
    /// explicitly reviewed here; a new writer must never pass by default.
    #[test]
    fn every_leaf_declares_its_database_access() {
        fn visit<'a>(command: &'a clap::Command, path: &mut Vec<&'a str>) {
            if command.has_subcommands() {
                for child in command.get_subcommands() {
                    path.push(child.get_name());
                    visit(child, path);
                    path.pop();
                }
                return;
            }
            let has_db = command.get_arguments().any(|a| a.get_long() == Some("db"));
            let expected = match path.as_slice() {
                ["sqlite"] | ["tct"] | ["read2", "import"] => Write,
                ["size"] => PromptToWrite,
                ["bench", "semantic"] | ["codelist", "export"] => NoDatabase,
                _ if has_db => ReadOnly,
                _ => NoDatabase,
            };
            let mut args = path.clone();
            let flags: Vec<_> = command
                .get_arguments()
                .filter(|a| a.is_required_set())
                .filter_map(|a| {
                    let value = a.get_possible_values().first().map(|v| v.get_name().into());
                    Some((
                        format!("--{}", a.get_long()?),
                        value.unwrap_or_else(|| "sample".to_string()),
                    ))
                })
                .collect();
            for (flag, value) in &flags {
                args.extend([flag.as_str(), value]);
            }
            for _ in command.get_positionals().filter(|a| a.is_required_set()) {
                args.push(if path == &["info"] {
                    "sample.ndjson"
                } else {
                    "22298006"
                });
            }
            check(&args, expected);
        }
        visit(&Cli::command(), &mut Vec::new());
    }

    /// Walk the compiled feature set, so a new command or option joins this
    /// check without being listed here.
    #[test]
    fn every_leaf_refuses_unadvertised_arguments_and_values() {
        use clap::error::ErrorKind::{self, *};

        fn parse(path: &[&str], extra: &[&str]) -> Option<ErrorKind> {
            let args = ["sct"].iter().chain(path).chain(extra);
            Cli::try_parse_from(args).err().map(|error| {
                if matches!(error.kind(), UnknownArgument | InvalidValue) {
                    assert_eq!(error.exit_code(), 2, "sct {path:?} {extra:?}");
                }
                error.kind()
            })
        }

        fn visit<'a>(command: &'a clap::Command, path: &mut Vec<&'a str>, checked: &mut usize) {
            for child in command.get_subcommands() {
                path.push(child.get_name());
                visit(child, path, checked);
                path.pop();
            }
            // A group that needs a subcommand has no options of its own to test.
            if command.is_subcommand_required_set() {
                return;
            }
            assert_eq!(
                parse(path, &["--not-an-option"]),
                Some(UnknownArgument),
                "sct {path:?}"
            );
            for arg in command.get_arguments() {
                if !arg.get_action().takes_values() {
                    continue;
                }
                let values = arg.get_possible_values();
                let Some(long) = arg.get_long() else {
                    continue;
                };
                // A choice held as free text would escape the checks below.
                assert!(
                    !values.is_empty() || !matches!(long, "format" | "from" | "to"),
                    "sct {path:?} --{long} does not declare its values"
                );
                if values.is_empty() {
                    continue;
                }
                let flag = format!("--{long}");
                assert_eq!(
                    parse(path, &[&flag, "not-a-value"]),
                    Some(InvalidValue),
                    "sct {path:?} {flag}"
                );
                for name in values.iter().flat_map(|v| v.get_name_and_aliases()) {
                    // Another required argument may be missing, but the value is fine.
                    let error = parse(path, &[&flag, name]);
                    assert!(
                        matches!(error, None | Some(MissingRequiredArgument)),
                        "sct {path:?} {flag} {name}: {error:?}"
                    );
                }
                *checked += 1;
            }
        }

        let mut checked = 0;
        visit(&Cli::command(), &mut Vec::new(), &mut checked);
        assert!(checked >= 20, "only {checked} options with fixed values");
    }

    #[test]
    fn database_access_tracks_the_selected_mode() {
        for (args, expected) in [
            ("info sample.db", ReadOnly),
            ("info sample.arrow", NoDatabase),
            ("bench", ReadOnly),
            ("bench --pipeline rf2", Pipeline),
            (
                "bench semantic --db sample.db --index sample.fst --prefer-exact",
                ReadOnly,
            ),
            ("completions bash", NoDatabase),
            ("size --format json", ReadOnly),
            ("size --format yaml", ReadOnly),
            ("size --format json --build-tct", Write),
            ("size --build-tct", Write),
            ("trud download --pipeline", Pipeline),
            ("trud download --pipeline-full", Pipeline),
            ("trud download --multi-terminology", Pipeline),
            ("codelist export list --db sample.db", NoDatabase),
            ("codelist export list --include-maps icd10", ReadOnly),
            ("valueset export list --format ecl", ReadOnly),
            ("search hybrid example --dense-weight 0", ReadOnly),
        ] {
            check(&args.split_whitespace().collect::<Vec<_>>(), expected);
        }
    }
}
