//! `no-mistakes impacted-checks <file...>` — the minimal local validation
//! commands to run for a set of changed files.
//!
//! Test commands are derived from the same configured-plan engine as
//! `tests plan`, with one shared file discovery and dependency graph across
//! frameworks so emitted runner invocations keep exact parity without repeated
//! repository analysis.
//! Generic checks (lint, typecheck, …) come from the `checks:` config block,
//! keyed by file globs.

use crate::cli::{resolve_format, Format};
use anyhow::Result;
use clap::Args;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

mod frameworks;
mod generate;
mod render;
pub mod timing;
mod types;
pub use generate::generate_impacted_checks;
pub use generate::generate_impacted_checks_with_timing;
use render::render;
pub use types::{
    CheckCommand, CheckKind, ImpactedChecksEmptyResult, ImpactedChecksReport, ImpactedChecksSkill,
    ImpactedChecksTiming,
};

#[derive(Args)]
pub struct ImpactedChecksArgs {
    /// Changed file path(s), relative to `--root` (or absolute).
    #[arg(value_name = "FILE")]
    pub files: Vec<PathBuf>,
    /// Project root directory.
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// Path to config file.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Path to tsconfig.json for alias resolution.
    #[arg(long)]
    pub tsconfig: Option<PathBuf>,
    /// Git base commit/branch to diff against.
    #[arg(long)]
    pub base: Option<String>,
    /// Git head commit/branch (defaults to HEAD).
    #[arg(long, requires = "base")]
    pub head: Option<String>,
    /// Specific changed file path. Can be repeated.
    #[arg(long = "changed-file")]
    pub changed_file: Vec<PathBuf>,
    /// Path to a file listing changed files (one per line).
    #[arg(long = "changed-files")]
    pub changed_files: Option<PathBuf>,
    /// Path to a unified diff file.
    #[arg(long, conflicts_with_all = ["diff_stdin", "diff_command"])]
    pub diff: Option<PathBuf>,
    /// Read unified diff from stdin.
    #[arg(long, default_value_t = false, conflicts_with_all = ["diff", "diff_command"])]
    pub diff_stdin: bool,
    /// Run a command and parse its stdout as a unified diff.
    #[arg(long = "diff-command", conflicts_with_all = ["diff", "diff_stdin"])]
    pub diff_command: Option<String>,
    /// Inline unified diff content (programmatic/N-API only).
    #[arg(skip)]
    pub diff_content: Option<String>,
    /// Output format: json, md, yml, paths, human.
    #[arg(long, value_enum, conflicts_with = "json")]
    pub format: Option<Format>,
    /// Shorthand for --format json.
    #[arg(long, default_value_t = false, conflicts_with = "format")]
    pub json: bool,
    /// Test plan environment name from config.
    #[arg(long, default_value = "pre-push")]
    pub environment: String,
    /// Return configured generic commands only; skip test-framework discovery and selection.
    #[arg(long, default_value_t = false)]
    pub generic_only: bool,
    /// Skip `always: true` commands from `checks.commands`.
    #[arg(long = "skip-always", default_value_t = false)]
    pub skip_always: bool,
    /// Legacy programmatic timing switch. CLI timing flags are root-global.
    #[arg(skip)]
    pub timings: bool,
    /// Explain a successful empty result on stderr.
    #[arg(long, default_value_t = false)]
    pub diagnose_empty: bool,
}

pub fn run(args: ImpactedChecksArgs) -> Result<ExitCode> {
    let format = resolve_format(args.json, args.format, std::io::stdout().is_terminal());
    let mut timings = timing::TimingTracker::new(args.timings, false);
    let report = match generate_impacted_checks_with_timing(&args, &mut timings) {
        Ok((report, _)) => report,
        Err(error) => {
            timings.fail_total();
            return Err(error);
        }
    };
    timings.finish_total();
    let stdout = std::io::stdout();
    publish_rendered_with_deadline_check(
        &report,
        format,
        &mut stdout.lock(),
        crate::invocation::check_timeout,
    )
    .map(|()| {
        if matches!(format, Format::Paths) {
            for warning in &report.warnings {
                let kind = warning.r#type.as_str();
                if matches!(
                    kind,
                    "dotnet-msbuild-fallback" | "unreadable-launch-folder" | "unreadable-markdown"
                ) {
                    eprintln!("warning: {}: {}", warning.file, warning.message);
                }
            }
        }
        if args.diagnose_empty {
            if let Some(empty_result) = &report.empty_result {
                eprintln!("note[{}]: {}", empty_result.code, empty_result.message);
            }
        }
        ExitCode::SUCCESS
    })
}

const _: fn(ImpactedChecksArgs) -> Result<ExitCode> = run;

fn publish_rendered_with_deadline_check(
    report: &ImpactedChecksReport,
    format: Format,
    output: &mut impl Write,
    mut check_deadline: impl FnMut() -> Result<()>,
) -> Result<()> {
    check_deadline()?;
    let rendered = render(report, format)?;
    check_deadline()?;
    output.write_all(rendered.as_bytes())?;
    Ok(())
}

pub use no_mistakes_impacted_checks::shell_quote;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
