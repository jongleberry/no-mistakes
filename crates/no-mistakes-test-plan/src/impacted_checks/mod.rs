//! `no-mistakes impacted-checks <file...>` — the minimal local validation
//! commands to run for a set of changed files.
//!
//! Test commands are derived from the same configured-plan engine as
//! `tests plan`, with one shared file discovery and dependency graph across
//! frameworks so emitted runner invocations keep exact parity without repeated
//! repository analysis.
//! Generic checks (lint, typecheck, …) come from the `checks:` config block,
//! keyed by file globs.

use anyhow::Result;
use no_mistakes_core::cli::{resolve_format, Format};
use std::io::{IsTerminal, Write};
use std::process::ExitCode;

mod frameworks;
mod generate;
mod render;
mod types;
pub use generate::generate_impacted_checks;
pub use generate::generate_impacted_checks_with_timing;
pub use no_mistakes_core::tests::{timing, ImpactedChecksArgs};
use render::render;
pub use types::{
    CheckCommand, CheckKind, ImpactedChecksEmptyResult, ImpactedChecksReport, ImpactedChecksSkill,
    ImpactedChecksTiming,
};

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
        no_mistakes_core::invocation::check_timeout,
    )
    .map(|()| {
        if matches!(format, Format::Paths) {
            no_mistakes_core::tests::stderr_warnings::print(&report.warnings);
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

#[cfg(test)]
mod tests;
