//! `static-call-properties`: the static property values passed to named
//! constructors and functions in the given TS/JS files.

use super::diagnostics::QueryDiagnostics;
use super::render::{to_json, Report};
use crate::cli::Format;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_source::facts::{
    collect_ts_facts_with_session_and_context, TsFactContext, TsFactPlan,
};
use anyhow::Result;
use serde::Serialize;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

mod matching;
mod prepared;

pub use prepared::PreparedStaticCallProperties;

#[derive(clap::Parser, Debug)]
pub struct StaticCallPropertiesArgs {
    /// TS/JS files to read (relative to --root or absolute).
    #[arg(value_name = "FILE", required = true, num_args = 1..)]
    pub files: Vec<PathBuf>,

    /// Function or constructor to match, as NAME or NAME=MODULE. Repeatable.
    #[arg(long = "callee", value_name = "NAME[=MODULE]", required = true)]
    pub callees: Vec<String>,

    /// Zero-based position of the object argument.
    #[arg(long, value_name = "INDEX", default_value_t = 0)]
    pub argument: usize,

    /// Property of the object argument to report. Repeatable.
    #[arg(long = "property", value_name = "NAME", required = true)]
    pub properties: Vec<String>,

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
struct CallPropertyRow {
    file: String,
    line: u32,
    callee: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    property: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

#[derive(Serialize)]
pub struct StaticCallPropertiesReport {
    calls: Vec<CallPropertyRow>,
    #[serde(flatten)]
    diagnostics: QueryDiagnostics,
}

impl AsRef<QueryDiagnostics> for StaticCallPropertiesReport {
    fn as_ref(&self) -> &QueryDiagnostics {
        &self.diagnostics
    }
}

impl Report for StaticCallPropertiesReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        self.diagnostics.write_human(w)?;
        for row in &self.calls {
            write!(
                w,
                "{}:{} {} {}",
                row.file, row.line, row.callee, row.property
            )?;
            match (&row.value, row.reason) {
                // Debug quoting keeps a value with a newline on its own row.
                (Some(value), _) => writeln!(w, " {value:?}")?,
                (None, reason) => writeln!(w, " [{}]", reason.unwrap_or_default())?,
            }
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        super::file_facts::write_paths(w, self.calls.iter().map(|row| &row.file))
    }
}

fn compute(args: &StaticCallPropertiesArgs) -> Result<StaticCallPropertiesReport> {
    let cwd = std::env::current_dir()?;
    let prepared = PreparedStaticCallProperties::new(args, &cwd)?;
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    session.prepare_source_config(prepared.root(), None)?;
    let plan = TsFactPlan {
        static_calls: true,
        ..TsFactPlan::default()
    };
    let mut context = TsFactContext::new(prepared.root());
    context.static_call_files = Arc::new(prepared.files().iter().cloned().collect());
    let facts =
        collect_ts_facts_with_session_and_context(&session, prepared.files(), plan, &context);
    crate::invocation::check_timeout()?;
    Ok(prepared.report(&facts))
}

pub fn run(args: StaticCallPropertiesArgs) -> Result<ExitCode> {
    super::file_facts::print(&compute(&args)?, args.json, args.format)
}

pub fn run_json(args: StaticCallPropertiesArgs) -> Result<String> {
    to_json(&compute(&args)?)
}

/// The `analyzeProject` form, over facts the request has already collected.
pub fn json_with_facts(
    prepared: &PreparedStaticCallProperties,
    facts: &dyn TsFactLookup,
) -> Result<String> {
    to_json(&prepared.report(facts))
}
