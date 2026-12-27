use crate::cli::Format;
use crate::codebase::dependencies::graph::{GraphFiles, TsFactLookup};
use crate::codebase::ts_source::facts::{
    collect_ts_facts_with_session_and_context, TsFactContext, TsFactPlan,
};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use anyhow::{Context, Result};
use is_terminal::IsTerminal;
use model::{import_usage, ImportUsageFile, ImportUsageWarning, ImportUsagesReport};
use rayon::prelude::*;
use std::io;
use std::path::{Path, PathBuf};
mod model;
mod output;
pub(crate) mod paths;

pub struct PreparedImportUsages {
    graph_files: GraphFiles,
    roots: Vec<String>,
    warnings: Vec<ImportUsageWarning>,
}

impl PreparedImportUsages {
    pub fn files(&self) -> &[PathBuf] {
        self.graph_files.all()
    }
}

#[derive(clap::Parser, Debug)]
pub struct ImportUsagesArgs {
    /// TS/JS files to inspect. If omitted, scans discovered source files.
    #[arg(value_name = "FILE")]
    pub files: Vec<PathBuf>,

    /// Project root directory (default: current working directory).
    #[arg(long, value_name = "PATH")]
    pub root: Option<PathBuf>,

    /// Additional root directories to scan, relative to --root or absolute.
    #[arg(long = "scan-root", value_name = "PATH")]
    pub scan_roots: Vec<PathBuf>,

    /// Only include source files matching this root-relative glob. Repeatable.
    #[arg(long = "filter", value_name = "GLOB")]
    pub filters: Vec<String>,

    /// Output format: json, md, yml, paths, human.
    #[arg(long, value_name = "FORMAT", conflicts_with = "json")]
    pub format: Option<Format>,

    /// Shorthand for `--format json`.
    #[arg(long, default_value_t = false, conflicts_with = "format")]
    pub json: bool,

    /// Legacy programmatic timing switch. CLI timing flags are root-global.
    #[arg(skip)]
    pub timings: bool,
}

pub fn run(args: ImportUsagesArgs) -> Result<()> {
    let _diagnostics = crate::diagnostics::LegacyDiagnosticsGuard::new(args.timings, false);
    let mut timings = crate::codebase::timing::PhaseTimings::start();
    let report = collect_with_timings(&args, Some(&mut timings))?;
    for warning in &report.warnings {
        if SourceStore::listed_reason(&warning.message) {
            continue;
        }
        crate::diagnostics::print_stderr(format_args!(
            "warning: {}: {}",
            warning.path, warning.message
        ));
    }
    let format = output::resolve_format(args.json, args.format, io::stdout().is_terminal());
    output::write_report(&report, format, &mut io::stdout().lock())?;
    timings.mark("output");
    if args.timings {
        timings.print_stderr();
    }
    Ok(())
}

pub fn run_json(args: ImportUsagesArgs) -> Result<String> {
    let report = collect(&args)?;
    serde_json::to_string(&report).context("import usages JSON output must be UTF-8")
}

pub fn collect(args: &ImportUsagesArgs) -> Result<ImportUsagesReport> {
    collect_with_timings(args, None)
}

pub fn prepare_file_universe(
    args: &ImportUsagesArgs,
    root: &Path,
    cwd: &Path,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Result<PreparedImportUsages> {
    let (files, warnings) = paths::resolve_files_with_session(session, args, root, cwd)?;
    Ok(PreparedImportUsages {
        graph_files: GraphFiles::from_files(files),
        roots: paths::roots_for_output(args, root),
        warnings,
    })
}

pub fn collect_with_facts(
    root: &Path,
    prepared: &PreparedImportUsages,
    facts: &dyn TsFactLookup,
) -> Result<ImportUsagesReport> {
    let mut report =
        collect_from_facts(root, prepared.roots.clone(), &prepared.graph_files, facts)?;
    report.warnings.extend_from_slice(&prepared.warnings);
    Ok(report)
}

fn collect_with_timings(
    args: &ImportUsagesArgs,
    mut timings: Option<&mut crate::codebase::timing::PhaseTimings>,
) -> Result<ImportUsagesReport> {
    let cwd = std::env::current_dir().context("reading current directory")?;
    let root = paths::normalize_root(args.root.as_deref(), &cwd);
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    session.prepare_source_config(&root, None)?;
    let prepared = prepare_file_universe(args, &root, &cwd, &session)?;
    if let Some(timings) = &mut timings {
        timings.mark("search");
    }

    let facts = collect_ts_facts_with_session_and_context(
        &session,
        prepared.files(),
        TsFactPlan::imports(),
        &TsFactContext::new(&root),
    );
    crate::invocation::check_timeout()?;
    if let Some(timings) = &mut timings {
        timings.mark("parse");
    }
    let report = collect_with_facts(&root, &prepared, &facts)?;
    if let Some(timings) = &mut timings {
        timings.mark("analysis");
    }
    Ok(report)
}

pub fn collect_from_facts(
    root: &Path,
    roots: Vec<String>,
    graph_files: &GraphFiles,
    facts: &dyn TsFactLookup,
) -> Result<ImportUsagesReport> {
    let (mut files, mut warnings): (Vec<_>, Vec<_>) = graph_files
        .indexable()
        .par_iter()
        .filter_map(|path| {
            let file_facts = facts.get_ts_facts(path)?;
            if let Some(message) = &file_facts.operational_error {
                return Some(Err(ImportUsageWarning {
                    path: relative_slash_path(root, path),
                    message: message.clone(),
                }));
            }
            let mut imports: Vec<_> = file_facts
                .imports_with_source()
                .chain(
                    file_facts
                        .namespaces
                        .import_equals
                        .iter()
                        .map(|i| (i, i.specifier.as_str())),
                )
                .filter(|(import, _)| !import.computed)
                .map(|(import, source)| import_usage(import, source))
                .collect();
            imports.sort_by(|a, b| {
                (a.line, a.kind, &a.specifier).cmp(&(b.line, b.kind, &b.specifier))
            });
            Some(Ok(ImportUsageFile {
                path: relative_slash_path(root, path),
                imports,
            }))
        })
        .partition_map(|result| match result {
            Ok(file) => rayon::iter::Either::Left(file),
            Err(warning) => rayon::iter::Either::Right(warning),
        });
    warnings.sort_by(|a, b| a.path.cmp(&b.path));
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(ImportUsagesReport {
        roots,
        files,
        warnings,
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod coverage_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
