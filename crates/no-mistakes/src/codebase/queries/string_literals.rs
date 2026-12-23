//! `string-literals`: the static string values in the given TS/JS files.

use super::diagnostics::QueryDiagnostics;
use super::render::{render, resolve_format, to_json, Report};
use crate::cli::Format;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_source::facts::{
    collect_ts_facts_with_session_and_context, TsFactContext, TsFactPlan,
};
use anyhow::Result;
use is_terminal::IsTerminal;
use serde::Serialize;
use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

mod prepared;

pub use prepared::PreparedStringLiterals;

#[derive(clap::Parser, Debug)]
pub struct StringLiteralsArgs {
    /// TS/JS files to read (relative to --root or absolute).
    #[arg(value_name = "FILE", required = true, num_args = 1..)]
    pub files: Vec<PathBuf>,

    /// Keep only values that this Rust regular expression matches whole.
    #[arg(long, value_name = "REGEX")]
    pub pattern: Option<String>,

    /// Keep only values that start with this text. Repeatable; any one matches.
    #[arg(long = "prefix", value_name = "PREFIX")]
    pub prefixes: Vec<String>,

    /// Project root (default: current working directory).
    #[arg(long, value_name = "PATH")]
    pub root: Option<PathBuf>,

    /// Output format: json, yml, md, paths, human.
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<Format>,

    /// Shorthand for `--format json`.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Serialize)]
struct StringLiteralRow {
    file: String,
    line: u32,
    value: String,
}

#[derive(Serialize)]
pub struct StringLiteralsReport {
    literals: Vec<StringLiteralRow>,
    #[serde(flatten)]
    diagnostics: QueryDiagnostics,
}

impl Report for StringLiteralsReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        self.diagnostics.write_human(w)?;
        for row in &self.literals {
            // Debug quoting keeps a value with a newline on its own row.
            writeln!(w, "{}:{} {:?}", row.file, row.line, row.value)?;
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        let unique: BTreeSet<&String> = self.literals.iter().map(|row| &row.file).collect();
        for path in unique {
            writeln!(w, "{path}")?;
        }
        Ok(())
    }
}

fn compute(args: &StringLiteralsArgs) -> Result<StringLiteralsReport> {
    let cwd = std::env::current_dir()?;
    let prepared = PreparedStringLiterals::new(args, &cwd)?;
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    let plan = TsFactPlan {
        string_literals: true,
        ..TsFactPlan::default()
    };
    let facts = collect_ts_facts_with_session_and_context(
        &session,
        prepared.files(),
        plan,
        &TsFactContext::new(prepared.root()),
    );
    crate::invocation::check_timeout()?;
    Ok(prepared.report(&facts))
}

pub fn run(args: StringLiteralsArgs) -> Result<ExitCode> {
    let report = compute(&args)?;
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    render(&report, format, &mut io::stdout().lock())?;
    Ok(ExitCode::SUCCESS)
}

pub fn run_json(args: StringLiteralsArgs) -> Result<String> {
    to_json(&compute(&args)?)
}

/// The `analyzeProject` form, over facts the request has already collected.
pub fn json_with_facts(
    prepared: &PreparedStringLiterals,
    facts: &dyn TsFactLookup,
) -> Result<String> {
    to_json(&prepared.report(facts))
}
