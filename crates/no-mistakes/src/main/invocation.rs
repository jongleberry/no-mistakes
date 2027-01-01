use anyhow::{Context, Result};
use no_mistakes::cli::init_rayon_threads;
use no_mistakes::cli_entry::{run_command, Cli, Command};
use no_mistakes::diagnostics::{InvocationGuard, ProgressGuard, TimingKind};
use no_mistakes::invocation::{CliErrorOutput, InvocationGuard as ExecutionGuard};
use std::{process::ExitCode, sync::Arc};

/// Use validated command arguments, never values that only resemble output flags.
pub fn wants_json(matches: &clap::ArgMatches) -> bool {
    let json = matches.try_get_one::<bool>("json").ok().flatten() == Some(&true);
    let format = matches
        .try_get_raw("format")
        .ok()
        .flatten()
        .and_then(|mut values| values.next())
        .is_some_and(|format| format == "json" || format == "compact-json");
    json || format
        || matches
            .subcommand()
            .is_some_and(|(_, child)| wants_json(child))
}

/// Check `--root` once for every command, before any of them reads a file.
pub fn ensure_root(matches: &clap::ArgMatches) -> Result<()> {
    if let Some(mut roots) = matches.try_get_raw("root").ok().flatten() {
        if let Some(root) = roots.next() {
            no_mistakes::cli::ensure_root_directory(root.as_ref()).context("invalid --root")?;
        }
    }
    match matches.subcommand() {
        Some((_, child)) => ensure_root(child),
        None => Ok(()),
    }
}

/// Print the error, plus a JSON error object when JSON output was requested, and pick the exit code.
pub fn report_error(error: &anyhow::Error, output: &CliErrorOutput) -> ExitCode {
    let message = format!("error: {}\n", escape_error_log(&format!("{error:#}")));
    output.emit_stderr(error, || eprint!("{message}"));
    if let Some(report) = output.report_or_wait(error) {
        println!("{report}");
        output.complete();
    }
    ExitCode::from(no_mistakes::invocation::exit_code(error))
}

pub fn escape_error_log(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for line in value.split_inclusive('\n') {
        let (body, newline) = line
            .strip_suffix('\n')
            .map_or((line, false), |body| (body, true));
        no_mistakes::text::escape_workflow_log_line(body, &mut escaped);
        if newline {
            escaped.push('\n');
        }
    }
    escaped
}

pub fn run_with_output(cli: Cli, output: CliErrorOutput) -> Result<ExitCode> {
    run_with_options(cli, output, true)
}

pub fn run_with_options(cli: Cli, output: CliErrorOutput, own_process: bool) -> Result<ExitCode> {
    run_with_options_with_spawner(
        cli,
        output,
        own_process,
        no_mistakes_invocation::stack::spawn_analysis_thread,
    )
}

pub(crate) fn run_with_options_with_spawner(
    cli: Cli,
    output: CliErrorOutput,
    own_process: bool,
    spawn: impl FnOnce(
        usize,
        Box<dyn FnOnce() -> Result<ExitCode> + Send + '_>,
    ) -> std::io::Result<Result<ExitCode>>,
) -> Result<ExitCode> {
    no_mistakes_invocation::stack::run_with_analysis_stack_with(
        move || {
            let observer = cli.diagnostics.observer();
            let _diagnostics_guard = observer
                .as_ref()
                .map(|observer| InvocationGuard::install(Arc::clone(observer)));
            let progress_guard = observer
                .as_ref()
                .zip(cli.diagnostics.progress_interval())
                .map(|(observer, interval)| ProgressGuard::install(Arc::clone(observer), interval));
            let mut execution_guard = None;
            let result = (|| {
                let prepare = || {
                    if own_process {
                        ExecutionGuard::acquire_for_cli_with_output(
                            cli.invocation.options(),
                            output.clone(),
                        )
                    } else {
                        ExecutionGuard::acquire(cli.invocation.options())
                    }
                };
                // `lock status` must stay answerable while another invocation holds the lock, and
                // `skill` only prints text compiled into the binary, so it never waits for the lock.
                if !matches!(cli.command, Command::Lock(_) | Command::Skill(_)) {
                    execution_guard = Some(match &observer {
                        Some(observer) => {
                            observer.trace("invocation.prepare", TimingKind::Serial, prepare)
                        }
                        None => prepare(),
                    }?);
                }
                init_rayon_threads(cli.jobs)?;
                no_mistakes::invocation::check_timeout()?;
                let dispatch =
                    || no_mistakes::ast::with_request_parse_cache(|| run_command(cli.command));
                let result = match &observer {
                    Some(observer) => {
                        observer.trace("invocation.dispatch", TimingKind::Serial, dispatch)
                    }
                    None => dispatch(),
                };
                no_mistakes::invocation::check_timeout()?;
                result
            })();
            drop(progress_guard);
            if let Some(observer) = observer {
                match &result {
                    Ok(_) => observer.increment("output.renders", 1),
                    Err(_) => observer.increment("output.errors", 1),
                }
                observer.render_progress_stderr();
                observer.render_stderr();
            }
            drop(execution_guard);
            result
        },
        spawn,
    )
    .context("failed to start analysis worker thread")?
}
