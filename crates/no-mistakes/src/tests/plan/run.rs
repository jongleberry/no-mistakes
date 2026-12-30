use super::generate_plan_and_request;
use crate::tests::PlanFormat;
use anyhow::Result;
use std::io;
use std::process::ExitCode;

pub(crate) fn run(command: crate::tests::PlanCommand) -> Result<ExitCode> {
    let args = command.args;
    let (mut plan, request) = generate_plan_and_request(
        &args,
        command.full_suite_threshold.unwrap_or_default(),
        Some(super::size::ReportSizePolicy::cli(
            command.report_size_limit.unwrap_or_default(),
        )),
    )?;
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
    use super::super::plan_output::{limited, prepare, Output};
    let output = crate::perf_trace::trace("tests_plan.render", || {
        limited(
            &mut plan,
            format,
            command.report_size_limit.unwrap_or_default(),
            args.warning_files(),
        )
    })
    .and_then(|text| match text {
        Some(text) => Ok(Output::Text(text)),
        None => prepare(&plan, format, "tests plan", args.warning_files()),
    });
    crate::invocation::commit_timeout()?;
    // Before a failed render: the warning can name the tests that made it fail.
    crate::perf_trace::trace("tests_plan.render", || {
        for warning in super::super::unresolved_config::stderr_diagnostics(&plan) {
            eprintln!("Warning: {warning}");
        }
        if matches!(format, PlanFormat::Commands | PlanFormat::Paths) {
            crate::tests::stderr_warnings::print(&plan.warnings);
        }
        output?.write(io::BufWriter::new(io::stdout().lock()))
    })?;
    Ok(ExitCode::SUCCESS)
}
