//! `sql-relations`: the relations named by the SQL templates of TS/JS files,
//! whether or not those files execute them.

use super::render::{render, resolve_format, to_json, Report};
use crate::cli::Format;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::TsFactLookup;
use anyhow::Result;
use is_terminal::IsTerminal;
use serde::Serialize;
use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

mod identifiers;
mod prepared;
mod read;

pub use prepared::PreparedSqlRelations;

#[derive(clap::Parser, Debug)]
pub struct SqlRelationsArgs {
    /// TS/JS files to read (relative to --root or absolute).
    #[arg(value_name = "FILE", required = true, num_args = 1..)]
    pub files: Vec<PathBuf>,

    /// Trust this tag: a named import from a module or its subpaths, or its
    /// default import as MODULE#default. Repeatable.
    #[arg(long = "sql-tag", value_name = "MODULE#NAME")]
    pub sql_tags: Vec<String>,

    /// Preserve the zero-based argument of this exact identifier helper import. Repeatable.
    #[arg(long = "sql-identifier-helper", value_name = "MODULE#NAME:INDEX", value_parser=identifiers::parse)]
    pub sql_identifier_helpers: Vec<crate::config::v2::schema::SqlIdentifierHelper>,

    /// Read a literal const exported by this exact input file. Repeatable.
    #[arg(long = "sql-constant", value_name = "FILE#NAME")]
    pub sql_constants: Vec<String>,

    /// Module whose named imports provide configured SQL executors.
    #[arg(long = "import-specifier", value_name = "MODULE")]
    pub import_specifier: Option<String>,

    /// Replace default executor names (`query`, `read`, `write`). Repeatable.
    #[arg(long = "executor-name", value_name = "NAME")]
    pub executor_names: Option<Vec<String>>,

    /// Add executor names alongside defaults (`query`, `read`, `write`). Repeatable.
    #[arg(long = "extra-executor-name", value_name = "NAME")]
    pub extra_executor_names: Option<Vec<String>>,

    /// Exclude executor names after selection. Repeatable.
    #[arg(long = "exclude-executor-name", value_name = "NAME")]
    pub exclude_executor_names: Option<Vec<String>>,

    /// Named imports whose call result is an executor. Repeatable.
    #[arg(long = "executor-factory-name", value_name = "NAME")]
    pub executor_factory_names: Option<Vec<String>>,

    /// Imported type names whose annotated parameters are executors. Repeatable.
    #[arg(long = "executor-type-name", value_name = "NAME")]
    pub executor_type_names: Option<Vec<String>>,

    /// Keep only this relation. `items` matches any schema; `public.items`
    /// matches `public.items` and unqualified `items`. Repeatable.
    #[arg(long = "relation", value_name = "[SCHEMA.]NAME")]
    pub relations: Vec<String>,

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

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct RelationRow {
    file: String,
    line: u32,
    relation: String,
    access: no_mistakes_postgres_sql::SqlAccess,
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct DynamicRelationRow {
    file: String,
    line: u32,
    #[serde(rename = "memberPath")]
    member_path: String,
    access: no_mistakes_postgres_sql::SqlAccess,
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct QualifierRow {
    file: String,
    line: u32,
    qualifier: String,
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct UnresolvedRow {
    file: String,
    line: u32,
    reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

#[derive(Serialize, Default)]
pub struct SqlRelationsReport {
    relations: Vec<RelationRow>,
    #[serde(rename = "dynamicRelations", skip_serializing_if = "Vec::is_empty")]
    dynamic_relations: Vec<DynamicRelationRow>,
    qualifiers: Vec<QualifierRow>,
    unresolved: Vec<UnresolvedRow>,
}

impl Report for SqlRelationsReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        for row in &self.unresolved {
            writeln!(w, "{}:{} unresolved: {}", row.file, row.line, row.reason)?;
        }
        for row in &self.relations {
            let access = format!("{:?}", row.access).to_ascii_lowercase();
            writeln!(w, "{}:{} {access} {}", row.file, row.line, row.relation)?;
        }
        for row in &self.qualifiers {
            writeln!(w, "{}:{} qualifier {}", row.file, row.line, row.qualifier)?;
        }
        Ok(())
    }

    /// Every file with a row, so an unresolved file is never left out.
    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        let files: BTreeSet<&String> = (self.relations.iter().map(|row| &row.file))
            .chain(self.qualifiers.iter().map(|row| &row.file))
            .chain(self.unresolved.iter().map(|row| &row.file))
            .collect();
        for file in files {
            writeln!(w, "{file}")?;
        }
        Ok(())
    }
}

fn compute(args: &SqlRelationsArgs, missing_source: &str) -> Result<SqlRelationsReport> {
    let cwd = std::env::current_dir()?;
    let mut prepared = PreparedSqlRelations::with_source_error(args, &cwd, missing_source)?;
    let session = AnalysisSession::new(crate::diagnostics::current());
    session.prepare_source_config(&prepared.root, None)?;
    prepared.configure_identifiers(&session, None)?;
    prepared.report(&session, None)
}

pub fn run(args: SqlRelationsArgs) -> Result<ExitCode> {
    let report = compute(
        &args,
        "sql-relations: pass --sql-tag, --sql-constant or --import-specifier",
    )?;
    for row in &report.unresolved {
        if let Some(message) = &row.message {
            if row.reason == "config-error"
                || crate::codebase::ts_source::SourceStore::automatic_skip_reason(message)
            {
                crate::diagnostics::print_stderr(format_args!("warning: {}: {message}", row.file));
            }
        }
    }
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    render(&report, format, &mut io::stdout().lock())?;
    Ok(ExitCode::SUCCESS)
}

pub fn run_json(args: SqlRelationsArgs) -> Result<String> {
    to_json(&compute(&args, prepared::MISSING_SOURCE)?)
}

/// The `analyzeProject` form, over the facts and sources the request already
/// holds.
pub fn json_with_facts(
    prepared: &PreparedSqlRelations,
    session: &AnalysisSession,
    facts: &dyn TsFactLookup,
) -> Result<String> {
    to_json(&prepared.report(session, Some(facts))?)
}
