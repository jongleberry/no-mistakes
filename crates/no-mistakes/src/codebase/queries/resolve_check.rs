use super::render::{render_compact, resolve_compact_format, to_json};
use crate::cli::CompactJsonFormat;
use anyhow::Result;
use is_terminal::IsTerminal;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

mod alias_fallthrough;
mod batch;
mod classification;
mod compact;
mod ignored;
mod module_urls;
mod report;
mod roles;

use batch::{batch_report, compute_many, compute_many_with_config};
pub use batch::{
    batch_report_from_prepared_facts, BatchResolveCheckReport, PreparedResolveCheckResolution,
};
use classification::{import_rows, Importer};
pub use compact::{
    run_compact_json, run_compact_json_batch, run_compact_json_batch_with_config,
    run_compact_json_with_config,
};
use module_urls::{module_url_rows, unresolved_glob_alias_rows};
use report::{ImportRow, Status};
pub use report::{ResolveCheckReport, ResolveCheckWarning};

/// `resolve-check`: do all imports in one or more files resolve?
#[derive(clap::Parser, Debug)]
pub struct ResolveCheckArgs {
    /// TS/JS files to check (relative to --root or absolute).
    #[arg(value_name = "FILE", required = true, num_args = 1..)]
    pub files: Vec<PathBuf>,
    /// Project root (default: current working directory).
    #[arg(long, value_name = "PATH")]
    pub root: Option<PathBuf>,
    /// Path to tsconfig.json for alias resolution.
    /// If omitted, selects the nearest tsconfig above the file.
    #[arg(long, value_name = "FILE")]
    pub tsconfig: Option<PathBuf>,
    /// Output format: json, compact-json, yml, md, paths, human.
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<CompactJsonFormat>,
    /// Shorthand for `--format json`.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

fn compute(args: &ResolveCheckArgs) -> Result<ResolveCheckReport> {
    compute_with_config(args, None)
}

fn compute_with_config(
    args: &ResolveCheckArgs,
    config: Option<&std::path::Path>,
) -> Result<ResolveCheckReport> {
    let mut reports = compute_many_with_config(args, config)?;
    anyhow::ensure!(
        reports.len() == 1,
        "single-file report requested for multiple files"
    );
    Ok(reports.remove(0))
}

pub fn run(args: ResolveCheckArgs) -> Result<ExitCode> {
    let format = resolve_compact_format(args.json, args.format, io::stdout().is_terminal());
    let stdout = io::stdout();
    let mut out = stdout.lock();
    if args.files.len() == 1 {
        let report = compute(&args)?;
        render_compact(&report, format, &mut out)?;
        Ok(report.exit_code())
    } else {
        let report = batch_report(compute_many(&args)?);
        render_compact(&report, format, &mut out)?;
        Ok(report.exit_code())
    }
}

pub fn run_json(args: ResolveCheckArgs) -> Result<String> {
    run_json_with_config(args, None)
}

pub fn run_json_with_config(
    args: ResolveCheckArgs,
    config: Option<&std::path::Path>,
) -> Result<String> {
    if args.files.len() == 1 {
        to_json(&compute_with_config(&args, config)?)
    } else {
        to_json(&batch_report(compute_many_with_config(&args, config)?))
    }
}

/// N-API `files` always returns the batch schema, even for one file.
pub fn run_json_batch(args: ResolveCheckArgs) -> Result<String> {
    run_json_batch_with_config(args, None)
}

pub fn run_json_batch_with_config(
    args: ResolveCheckArgs,
    config: Option<&std::path::Path>,
) -> Result<String> {
    to_json(&batch_report(compute_many_with_config(&args, config)?))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod batch_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod computed_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod custom_conditions_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod workspace_mixed_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod workspace_tests;
