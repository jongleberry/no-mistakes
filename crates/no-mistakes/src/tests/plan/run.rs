use super::{generate_plan_and_request, PlanArgs};
use crate::tests::{PlanFormat, Warning};
use anyhow::Result;
use std::process::ExitCode;

/// Whether a report of paths or commands prints `warning` on stderr: it can mean
/// that the list lacks a test.
pub(crate) fn beside_paths(warning: &Warning) -> bool {
    let kind = warning.r#type.as_str();
    matches!(
        kind,
        "dotnet-msbuild-fallback" | "python-import-unresolved" | "unreadable-launch-folder"
    )
}

pub(crate) fn run(args: PlanArgs) -> Result<ExitCode> {
    let (plan, request) = generate_plan_and_request(&args)?;
    #[expect(
        clippy::mem_forget,
        reason = "the CLI exits after the output; freeing every fact one by one only delays it"
    )]
    std::mem::forget(request);
    let format = if args.json {
        PlanFormat::Json
    } else {
        args.format.unwrap_or(PlanFormat::Json)
    };
    let output = crate::perf_trace::trace("tests_plan.render", || {
        super::super::plan_output::render(&plan, format, "tests plan")
    })?;
    crate::invocation::commit_timeout()?;
    crate::perf_trace::trace("tests_plan.render", || {
        for warning in super::super::unresolved_config::stderr_diagnostics(&plan) {
            eprintln!("Warning: {warning}");
        }
        if matches!(format, PlanFormat::Commands | PlanFormat::Paths) {
            for warning in &plan.warnings {
                if beside_paths(warning) {
                    eprintln!("warning: {}: {}", warning.file, warning.message);
                }
            }
        }
        print!("{output}");
    });
    Ok(ExitCode::SUCCESS)
}
