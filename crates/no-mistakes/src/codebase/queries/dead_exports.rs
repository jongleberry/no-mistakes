use super::render::{render, resolve_format, to_json, Report};
use super::reverse::{
    build_reverse_analysis, direct_importer_paths, export_importer_paths, find_export,
};
use super::shared::{rel_str, resolve_target};
use crate::cli::Format;
use crate::codebase::ts_symbols::Export;
use anyhow::Result;
use is_terminal::IsTerminal;
use serde::Serialize;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

mod language;
use language::language_dead_report;
pub use language::language_report_with_prepared;

/// `dead-exports`: check whether other files reference exports (imports and
/// re-exports count conservatively, including TS namespace imports). Exits non-zero if dead.
#[derive(clap::Parser, Debug)]
pub struct DeadExportsArgs {
    /// The source file that defines the exports (relative to --root or absolute).
    #[arg(value_name = "FILE")]
    pub file: PathBuf,

    /// Specific export names to check. Defaults to every export of the file.
    #[arg(value_name = "NAME")]
    pub names: Vec<String>,

    /// Project root (default: current working directory).
    #[arg(long, value_name = "PATH")]
    pub root: Option<PathBuf>,

    /// Path to tsconfig.json for resolving import specifiers.
    #[arg(long, value_name = "FILE")]
    pub tsconfig: Option<PathBuf>,

    /// Output format: json, yml, md, paths, human.
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<Format>,

    /// Shorthand for `--format json`.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeadResult {
    name: String,
    referenced: bool,
    importer_count: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    uncertain: bool,
}

impl DeadResult {
    /// An uncertain export is reported, but it is not a finding.
    fn dead(&self) -> bool {
        !self.referenced && !self.uncertain
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeadExportsReport {
    file: String,
    results: Vec<DeadResult>,
    any_dead: bool,
    #[serde(flatten)]
    diagnostics: super::diagnostics::QueryDiagnostics,
}

impl DeadExportsReport {
    fn exit_code(&self) -> ExitCode {
        if self.any_dead {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }
}

fn compute(args: &DeadExportsArgs) -> Result<DeadExportsReport> {
    if let Some(rows) =
        super::lang_refs::language_dead_rows(&args.file, &args.names, args.root.as_deref(), None)?
    {
        return Ok(language_dead_report(rows));
    }
    let target = resolve_target(&args.file, args.root.as_deref(), args.tsconfig.as_deref())?;
    let analysis = build_reverse_analysis(&target)?;
    let symbols = analysis.symbols(&target)?;
    // Each entry pairs the display name with the matching export (when one
    // exists), so default and `export *` rows are looked up correctly even when
    // names are passed explicitly.
    let entries: Vec<(String, Option<&Export>)> = if args.names.is_empty() {
        symbols
            .exports
            .iter()
            .map(|export| (export.name.clone(), Some(export)))
            .collect()
    } else {
        args.names
            .iter()
            .map(|name| (name.clone(), find_export(&symbols, name)))
            .collect()
    };
    let results: Vec<DeadResult> = entries
        .iter()
        .map(|(name, export)| {
            let importers = match export {
                Some(export) => {
                    export_importer_paths(&analysis.index, &target.abs_file, export, &target.root)
                }
                None => {
                    direct_importer_paths(&analysis.index, &target.abs_file, name, &target.root)
                }
            };
            // A removed export can still have explicit importers. A wildcard
            // importer alone cannot establish that a requested name existed.
            if export.is_none()
                && importers.is_empty()
                && !crate::codebase::dependencies::may_export(&symbols, &target.abs_file, name)
            {
                anyhow::bail!(
                    "{} exports no `{name}`",
                    rel_str(&target.abs_file, &target.root)
                );
            }
            Ok(DeadResult {
                name: name.clone(),
                referenced: !importers.is_empty(),
                importer_count: importers.len(),
                uncertain: export.is_none() && importers.is_empty(),
            })
        })
        .collect::<Result<_>>()?;

    let any_dead = results.iter().any(DeadResult::dead);
    let mut diagnostics = analysis.diagnostics;
    if symbols.incomplete_cjs_exports {
        diagnostics.record_incomplete_cjs_exports(&target.abs_file, &target.root);
    }
    Ok(DeadExportsReport {
        file: rel_str(&target.abs_file, &target.root),
        results,
        any_dead,
        diagnostics,
    })
}

impl Report for DeadExportsReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        writeln!(w, "{}", self.file)?;
        self.diagnostics.write_human(w)?;
        for result in &self.results {
            let line = if result.referenced {
                format!("  {}: referenced ({})", result.name, result.importer_count)
            } else if result.uncertain {
                format!(
                    "  {}: no known use, but one cannot be ruled out",
                    result.name
                )
            } else if self.diagnostics.is_partial() {
                format!("  {}: no known importers (partial analysis)", result.name)
            } else {
                format!("  {}: DEAD", result.name)
            };
            writeln!(w, "{line}")?;
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        for result in &self.results {
            if result.dead() {
                writeln!(w, "{}", result.name)?;
            }
        }
        Ok(())
    }
}

pub fn run(args: DeadExportsArgs) -> Result<ExitCode> {
    let report = compute(&args)?;
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    let stdout = io::stdout();
    let mut out = stdout.lock();
    render(&report, format, &mut out)?;
    Ok(report.exit_code())
}

pub fn run_json(args: DeadExportsArgs) -> Result<String> {
    to_json(&compute(&args)?)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
