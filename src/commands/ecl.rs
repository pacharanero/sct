// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `sct ecl expand` - evaluate a SNOMED CT ECL expression against the database
//! and emit the matching concept SCTIDs.
//!
//! Composable by design (see `spec/spec.md` - "Composability"): stdout is
//! newline-delimited SCTIDs, so it pipes straight into `sct codelist add <file> -`,
//! `sct lookup`, `jq`, or anything else. `--json` emits a JSON array instead.
//! The human-readable match count goes to stderr, keeping stdout clean for pipes.

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;

use crate::humanize::plural_count;
use crate::output::OutputFormat;

#[derive(Parser, Debug)]
pub struct Args {
    #[command(subcommand)]
    command: EclCommand,
}

#[derive(Subcommand, Debug)]
enum EclCommand {
    /// Evaluate an ECL expression and print the matching concept SCTIDs.
    Expand(ExpandArgs),

    /// Refactor a set of SCTIDs into a compact ECL expression (inverse of expand).
    Compress(CompressArgs),
}

#[derive(Parser, Debug)]
struct ExpandArgs {
    /// ECL expression, e.g. `"<<73211009"`. Append a history supplement -
    /// `"<<73211009 {{ + HISTORY-MOD }}"` - to include the inactive concepts
    /// historically associated with the result. Pass `-` to read it from stdin.
    expr: String,

    /// SNOMED CT SQLite database. See `docs/path-resolution.md` for the
    /// discovery order when this flag is omitted.
    #[arg(long, value_parser = crate::paths::tilde_pathbuf)]
    db: Option<PathBuf>,

    /// Output format.
    #[arg(long, short = 'f', value_enum, default_value_t = OutputFormat::Text)]
    format: OutputFormat,

    /// Deprecated alias for `--format json`.
    #[arg(long, hide = true)]
    json: bool,
}

#[derive(Parser, Debug)]
struct CompressArgs {
    /// SCTIDs to compress. Pass `-` (or no ids) to read newline/whitespace-
    /// delimited ids from stdin. Mutually exclusive with `--codelist`.
    /// Each id may have a complete `|term|` annotation, ignored for membership.
    ids: Vec<String>,

    /// Compress the effective members of a `.codelist` file instead of ids.
    #[arg(long, conflicts_with = "ids", value_parser = crate::paths::tilde_pathbuf)]
    codelist: Option<PathBuf>,

    /// Registry directory for bare `includes:` ids when using `--codelist`
    /// (default `./codelists`, or `$SCT_CODELISTS` / `[codelists] dir`).
    #[arg(long, value_parser = crate::paths::tilde_pathbuf)]
    codelists: Option<PathBuf>,

    /// Emit only subsumption/exclusion clauses; do not paper over gaps with
    /// literal `OR`/`MINUS` residuals. Exits non-zero if the result is not exact.
    #[arg(long)]
    intensional_only: bool,

    /// Maximum number of `MINUS <<x` exclusion clauses before the remainder is
    /// handed to literal residuals.
    #[arg(long, default_value_t = 32)]
    max_exclusions: usize,

    /// Break the expression across indented lines.
    #[arg(long)]
    pretty: bool,

    /// Skip the re-expansion check that verifies exactness (verification is on
    /// by default and cheap).
    #[arg(long)]
    no_verify: bool,

    /// Print a compression report (clause counts, coverage) to stderr.
    #[arg(long)]
    stats: bool,

    /// Output format. `text` prints the ECL expression; `json`/`yaml` emit a
    /// structured object (expression plus include/exclude/residual breakdown).
    #[arg(long, short = 'f', value_enum, default_value_t = OutputFormat::Text)]
    format: OutputFormat,

    /// SNOMED CT SQLite database. See `docs/path-resolution.md` for discovery.
    #[arg(long, value_parser = crate::paths::tilde_pathbuf)]
    db: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    dispatch(args).run()
}

#[doc(hidden)]
pub fn dispatch(args: Args) -> super::dispatch::Invocation {
    use super::dispatch::DatabaseAccess::ReadOnly;
    match args.command {
        EclCommand::Expand(a) => ReadOnly.bind(a, expand),
        EclCommand::Compress(a) => ReadOnly.bind(a, compress),
    }
}

fn expand(args: ExpandArgs) -> Result<()> {
    let db = super::batch::resolve_db(args.db.as_deref(), &args.expr)?;
    let expr = if args.expr == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .context("reading ECL expression from stdin")?;
        crate::text::strip_bom(&s).trim().to_string()
    } else {
        args.expr
    };

    let conn = crate::commands::open_db_readonly(&db, None)?;
    let parsed = crate::ecl::parse(&expr).with_context(|| format!("parsing ECL {expr:?}"))?;
    let uses_tct = crate::ecl::eval::uses_transitive_hierarchy(&parsed);
    let _snapshot = crate::ecl::eval::ReadSnapshot::begin(&conn)?;
    let tct = if uses_tct {
        crate::ecl::warn_if_tct_unusable(&conn, "transitive ECL hierarchy evaluation")?
    } else {
        false
    };
    let ids: Vec<String> = crate::ecl::eval::evaluate_with_tct(&conn, &parsed, tct)?
        .into_iter()
        .map(|id| id.to_string())
        .collect();

    eprintln!(
        "{} matched {expr:?}",
        plural_count(ids.len() as u64, "concept")
    );

    let format = args.format.or_json_flag(args.json);
    if !format.print(&ids)? {
        // Buffer stdout: the raw lock is a LineWriter, which issues one write
        // syscall per line - 136k syscalls for a big expansion (measured ~99%
        // of the process's syscall count). BufWriter batches them into ~8 KiB
        // writes.
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        for id in &ids {
            writeln!(out, "{id}")?;
        }
        out.flush()?;
    }
    Ok(())
}

fn compress(args: CompressArgs) -> Result<()> {
    let db = crate::paths::resolve_db(args.db.as_deref())?.path;

    // Gather the requested ids from --codelist, positional args, or stdin.
    let requested: Vec<String> = if let Some(path) = &args.codelist {
        let cl = crate::commands::codelist::read_codelist(path)?;
        let registry = crate::paths::codelist_registry(args.codelists.as_deref());
        super::codelist::members_for_output(&cl, path, &registry, false, None, Some(&db))?
            .into_iter()
            .map(|m| m.id)
            .collect()
    } else {
        let mut requested = Vec::new();
        for raw in args.ids.iter().filter(|s| *s != "-") {
            let ids = parse_sctids(raw)?;
            anyhow::ensure!(
                ids.len() == 1,
                "expected one SCTID per positional argument: {raw:?}"
            );
            requested.extend(ids);
        }
        if args.ids.iter().any(|s| s == "-") || args.ids.is_empty() {
            super::output_path::check_db_stdin(&db)?;
            requested.extend(read_stdin_ids()?);
        }
        requested
    };

    anyhow::ensure!(
        !requested.is_empty(),
        "no SCTIDs to compress (pass ids as arguments, on stdin, or via --codelist)"
    );

    let conn = crate::commands::open_db_readonly(&db, None)?;
    let _snapshot = crate::ecl::eval::ReadSnapshot::begin(&conn)?;
    let tct = crate::ecl::warn_if_tct_unusable(&conn, "transitive ECL hierarchy compression")?;

    // Keep only ids that exist and are active; report the rest. An id that
    // does not parse as u64 cannot be a valid SCTID, so it drops with the
    // unknowns rather than erroring the whole run.
    let mut target = crate::ecl::eval::IdSet::new();
    let mut dropped = Vec::new();
    {
        let mut stmt =
            conn.prepare_cached("SELECT 1 FROM concepts WHERE id = ?1 AND active = 1")?;
        for id in &requested {
            match id.parse::<u64>() {
                Ok(v) if stmt.query_row([id], |_| Ok(())).is_ok() => {
                    target.insert(v);
                }
                _ => dropped.push(id.clone()),
            }
        }
    }
    if !dropped.is_empty() {
        eprintln!(
            "note: dropped {} id(s) that are unknown or inactive: {}",
            dropped.len(),
            preview(&dropped)
        );
    }
    anyhow::ensure!(
        !target.is_empty(),
        "none of the requested ids are active concepts in this database"
    );

    let result = crate::ecl::compress::compress_with_tct(
        &conn,
        &target,
        args.max_exclusions,
        !args.intensional_only,
        !args.no_verify,
        tct,
    )?;

    if args.stats {
        let residuals = result.missing.len() + result.extra.len();
        eprint!(
            "— input {} id(s) → {} include + {} exclude clause(s)",
            target.len(),
            result.includes.len(),
            result.excludes.len(),
        );
        if residuals > 0 {
            eprint!(" (+{residuals} literal residual(s))");
        }
        if result.dropped_exclusions > 0 {
            eprint!(
                "; {} clean exclusion(s) dropped at --max-exclusions",
                result.dropped_exclusions
            );
        }
        eprintln!("; intensional coverage {:.1}%", result.coverage);
    }

    if args.format.is_structured() {
        let structured = serde_json::json!({
            "ecl": result.expr,
            "includes": result.includes,
            "include_operator": result.include_operator,
            "excludes": result.excludes,
            "missing": result.missing,
            "extra": result.extra,
            "coverage": result.coverage,
            "exact": result.exact,
        });
        args.format.print(&structured)?;
    } else {
        let out_expr = if args.pretty {
            crate::ecl::compress::prettify(&result.expr)
        } else {
            result.expr.clone()
        };
        println!("{out_expr}");
    }

    // In intensional-only mode a non-exact result is a hard failure: the emitted
    // expression does not reproduce the input, and the user asked us not to fix it.
    if args.intensional_only && !result.exact {
        eprintln!(
            "warning: intensional form is not exact — missing {} id(s){}, extra {} id(s){}",
            result.missing.len(),
            suffix(&result.missing),
            result.extra.len(),
            suffix(&result.extra),
        );
        std::process::exit(1);
    }
    Ok(())
}

/// Joined lists can start each line with a BOM. Keep the line breaks and
/// parse once, since a `|term|` annotation can span several lines.
fn read_stdin_ids() -> Result<Vec<String>> {
    let mut stdin = std::io::stdin().lock();
    let mut input = String::new();
    let mut line = String::new();
    while stdin
        .read_line(&mut line)
        .context("reading SCTIDs from stdin")?
        != 0
    {
        input.push_str(crate::text::strip_bom(&line));
        line.clear();
    }
    parse_sctids(&input)
}

/// Parse whitespace-separated identifiers without promoting annotation text to ids.
fn parse_sctids(mut input: &str) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    input = input.trim_start();
    while !input.is_empty() {
        let end = input
            .find(|c: char| c.is_whitespace() || c == '|')
            .unwrap_or(input.len());
        let id = &input[..end];
        crate::sctid::validate_syntax(id).context("invalid SCTID in compression input")?;
        input = &input[end..];
        if let Some(term) = input.trim_start().strip_prefix('|') {
            let end = term
                .find('|')
                .context("unterminated |term| annotation in compression input")?;
            input = &term[end + 1..];
            anyhow::ensure!(
                input.is_empty() || input.starts_with(char::is_whitespace),
                "expected whitespace after |term| annotation"
            );
        }
        ids.push(id.to_string());
        input = input.trim_start();
    }
    Ok(ids)
}

/// First few ids of a list, with an ellipsis when there are more.
fn preview(ids: &[String]) -> String {
    const N: usize = 8;
    if ids.len() <= N {
        ids.join(", ")
    } else {
        format!("{}, … ({} more)", ids[..N].join(", "), ids.len() - N)
    }
}

fn suffix(ids: &[String]) -> String {
    if ids.is_empty() {
        String::new()
    } else {
        format!(" [{}]", preview(ids))
    }
}
