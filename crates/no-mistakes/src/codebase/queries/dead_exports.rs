use super::render::{render, resolve_format, to_json};
use super::reverse::{
    build_reverse_analysis, direct_importer_paths, export_importer_paths, find_export,
};
use super::shared::{rel_str, resolve_target_with_config};
use crate::cli::Format;
use crate::codebase::ts_symbols::Export;
use anyhow::{Context, Result};
use is_terminal::IsTerminal;
use serde::Serialize;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

mod language;
mod next;
mod render;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    generated: bool,
}

impl DeadResult {
    /// An uncertain export is reported, but it is not a finding.
    fn dead(&self) -> bool {
        !self.referenced && !self.uncertain && self.reason.is_none()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeadExportsReport {
    file: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    generated: bool,
    results: Vec<DeadResult>,
    any_dead: bool,
    #[serde(flatten)]
    diagnostics: super::diagnostics::QueryDiagnostics,
}

fn compute_with_config(
    args: &DeadExportsArgs,
    config: Option<&std::path::Path>,
) -> Result<DeadExportsReport> {
    if let Some(rows) =
        super::lang_refs::language_dead_rows(&args.file, &args.names, args.root.as_deref(), config)?
    {
        return Ok(language::language_dead_report(rows));
    }
    let target = resolve_target_with_config(
        &args.file,
        args.root.as_deref(),
        args.tsconfig.as_deref(),
        config,
    )?;
    let v2_config = target.config(target.explicit_config.as_deref())?;
    let source = target
        .sources
        .read_source_path(&target.abs_file)
        .with_context(|| format!("reading {}", target.abs_file.display()))?;
    let generated = crate::codebase::generated_sources::is_generated_file(
        &target.root,
        &target.abs_file,
        Some(&source),
        &v2_config.generated_sources,
    );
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
    let contract = next::contract(&target);
    let mut results: Vec<DeadResult> = entries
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
                reason: contract.filter(|_| export.is_some_and(next::is_default_value)),
                name: name.clone(),
                referenced: !importers.is_empty(),
                importer_count: importers.len(),
                uncertain: export.is_none() && importers.is_empty(),
                generated,
            })
        })
        .collect::<Result<_>>()?;

    if analysis.diagnostics.has_versioned_reader() {
        for row in &mut results {
            row.uncertain |= row.dead();
        }
    }
    let any_dead = results.iter().any(DeadResult::dead);
    let mut diagnostics = analysis.diagnostics;
    if symbols.incomplete_cjs_exports {
        diagnostics.record_incomplete_cjs_exports(&target.abs_file, &target.root);
    }
    Ok(DeadExportsReport {
        file: rel_str(&target.abs_file, &target.root),
        generated,
        results,
        any_dead,
        diagnostics,
    })
}

pub fn run(args: DeadExportsArgs) -> Result<ExitCode> {
    let report = compute_with_config(&args, None)?;
    report.diagnostics.warn_source_skips();
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    let stdout = io::stdout();
    let mut out = stdout.lock();
    render(&report, format, &mut out)?;
    Ok(report.exit_code())
}

pub fn run_json(args: DeadExportsArgs) -> Result<String> {
    run_json_with_config(args, None)
}

pub fn run_json_with_config(
    args: DeadExportsArgs,
    config: Option<&std::path::Path>,
) -> Result<String> {
    to_json(&compute_with_config(&args, config)?)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
