//! `string-literals`: the static string values in the given TS/JS files.

use super::diagnostics::QueryDiagnostics;
use super::render::{to_compact_json, to_json, Report};
use crate::cli::CompactJsonFormat;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_source::facts::{
    collect_ts_facts_with_session_and_context, TsFactContext, TsFactPlan,
};
use anyhow::Result;
use serde::Serialize;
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

    /// Output format: json, compact-json, yml, md, paths, human.
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<CompactJsonFormat>,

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

impl AsRef<QueryDiagnostics> for StringLiteralsReport {
    fn as_ref(&self) -> &QueryDiagnostics {
        &self.diagnostics
    }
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
        super::file_facts::write_paths(w, self.literals.iter().map(|row| &row.file))
    }
}

fn compute(args: &StringLiteralsArgs) -> Result<StringLiteralsReport> {
    let cwd = std::env::current_dir()?;
    let prepared = PreparedStringLiterals::new(args, &cwd)?;
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    session.prepare_source_config(prepared.root(), None)?;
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
    super::file_facts::print_compact(&compute(&args)?, args.json, args.format)
}

pub fn run_json(args: StringLiteralsArgs) -> Result<String> {
    to_json(&compute(&args)?)
}

pub fn run_compact_json(args: StringLiteralsArgs) -> Result<String> {
    to_compact_json(&compute(&args)?)
}

/// The `analyzeProject` form, over facts the request has already collected.
pub fn json_with_facts(
    prepared: &PreparedStringLiterals,
    facts: &dyn TsFactLookup,
) -> Result<String> {
    to_json(&prepared.report(facts))
}

/// The `analyzeProject` compact JSON v1 form, over facts the request has already collected.
pub fn compact_json_with_facts(
    prepared: &PreparedStringLiterals,
    facts: &dyn TsFactLookup,
) -> Result<String> {
    to_compact_json(&prepared.report(facts))
}
