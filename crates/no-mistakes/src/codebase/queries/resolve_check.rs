use super::render::{render_compact, resolve_compact_format, to_json, Report};
use crate::cli::CompactJsonFormat;
use anyhow::Result;
use is_terminal::IsTerminal;
use serde::Serialize;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

mod batch;
mod compact;
pub use batch::BatchResolveCheckReport;
use batch::{batch_report, compute_many};
pub use batch::{batch_report_from_prepared_facts, PreparedResolveCheckResolution};
pub use compact::{run_compact_json, run_compact_json_batch};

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

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Status {
    Resolved,
    Unresolved,
    External,
    /// A missing URL target or a type import with an unknown compiler version.
    Unknown,
    /// An exported local alias may require code or disappear during emit.
    #[serde(rename = "unknown")]
    UnknownAlias,
    /// The target is a file that Git ignores.
    Ignored,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(super) struct ImportRow {
    specifier: String,
    kind: &'static str,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    resolved: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    compiler_target: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    runtime_target: Option<String>,
    computed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    ignored_by: Option<IgnoredBy>,
    /// For an unresolved row, the files that Git might be hiding.
    #[serde(skip)]
    candidates: Vec<PathBuf>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ResolveCheckReport {
    file: String,
    all_resolve: bool,
    imports: Vec<ImportRow>,
    /// Specifiers that should have resolved but did not.
    unresolved: Vec<String>,
}

impl ResolveCheckReport {
    fn unknown_version_imports(&self) -> impl Iterator<Item = &ImportRow> {
        self.imports
            .iter()
            .filter(|row| matches!(row.kind, "type" | "require") && row.status == Status::Unknown)
    }

    fn warn_versioned_imports(&self) {
        for row in self.unknown_version_imports() {
            eprintln!("warning: {}: The installed TypeScript version is unknown. typesVersions or types@ conditions for '{}' may select different declarations.", self.file, row.specifier);
        }
    }

    fn exit_code(&self) -> ExitCode {
        if self.all_resolve {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

mod alias_fallthrough;
mod classification;
mod ignored;
use ignored::IgnoredBy;
mod module_urls;
mod roles;
use classification::{import_rows, Importer};
use module_urls::{module_url_rows, unresolved_glob_alias_rows};

fn compute(args: &ResolveCheckArgs) -> Result<ResolveCheckReport> {
    let mut reports = compute_many(args)?;
    anyhow::ensure!(
        reports.len() == 1,
        "single-file report requested for multiple files"
    );
    Ok(reports.remove(0))
}

impl Report for ResolveCheckReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        writeln!(w, "{}", self.file)?;
        for row in &self.imports {
            match (row.status, &row.resolved) {
                (Status::Resolved, Some(target)) => {
                    writeln!(w, "  ok       {} -> {}", row.specifier, target)?;
                }
                (Status::Unresolved, _) => writeln!(w, "  MISSING  {}", row.specifier)?,
                (Status::Unknown | Status::UnknownAlias, _) => {
                    writeln!(w, "  unknown  {}", row.specifier)?;
                }
                (Status::Ignored, _) => {
                    if let Some(by) = &row.ignored_by {
                        writeln!(
                            w,
                            "  ignored  {} -> {} ({}:{}: {})",
                            row.specifier, by.path, by.source, by.line, by.pattern
                        )?;
                    }
                }
                _ => writeln!(w, "  external {}", row.specifier)?,
            }
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        self.warn_versioned_imports();
        for row in &self.imports {
            if let Some(target) = &row.resolved {
                writeln!(w, "{target}")?;
            }
        }
        Ok(())
    }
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
    if args.files.len() == 1 {
        to_json(&compute(&args)?)
    } else {
        to_json(&batch_report(compute_many(&args)?))
    }
}

/// N-API's `files` option always requests the batch schema, including for a
/// one-element list. The CLI has no such wrapper distinction: one positional
/// file retains its original response shape.
pub fn run_json_batch(args: ResolveCheckArgs) -> Result<String> {
    to_json(&batch_report(compute_many(&args)?))
}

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
