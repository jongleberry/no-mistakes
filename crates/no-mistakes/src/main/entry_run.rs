use super::{invocation, Cli};
use clap::{CommandFactory, FromArgMatches};
use std::process::ExitCode;

pub fn run_from_args(args: Vec<String>) -> u8 {
    run_from_args_with_options(args, false)
}

pub fn run_from_args_with_options(args: Vec<String>, own_process: bool) -> u8 {
    run_from_args_with_spawner(
        args,
        own_process,
        no_mistakes_invocation::stack::spawn_analysis_thread,
    )
}

pub(super) fn run_from_args_with_spawner(
    args: Vec<String>,
    own_process: bool,
    spawn: impl FnOnce(usize, Box<dyn FnOnce() -> ExitCode + Send + '_>) -> std::io::Result<ExitCode>,
) -> u8 {
    let matches = match Cli::command().try_get_matches_from(&args) {
        Ok(matches) => matches,
        Err(error) => {
            let _ = error.print();
            return u8::try_from(error.exit_code()).unwrap_or(1);
        }
    };
    let output = crate::invocation::CliErrorOutput::new(invocation::wants_json(&matches));
    let cli = Cli::from_arg_matches(&matches).expect("clap matches parsed from Cli::command()");
    let code = no_mistakes_invocation::stack::run_with_analysis_stack_with(
        || {
            no_mistakes_invocation::with_cli_args(&args, || {
                let result = invocation::ensure_root(&matches)
                    .and_then(|()| invocation::run_with_options(cli, output.clone(), own_process));
                match result {
                    Ok(code) => code,
                    Err(e) => invocation::report_error(&e, &output),
                }
            })
        },
        spawn,
    )
    .unwrap_or_else(|e| {
        invocation::report_error(
            &anyhow::Error::from(e).context("failed to start analysis worker thread"),
            &output,
        )
    });
    let code = (0u8..=255)
        .find(|&c| code == ExitCode::from(c))
        .unwrap_or(1);
    let stdout_failed = std::io::Write::flush(&mut std::io::stdout()).is_err();
    let _ = std::io::Write::flush(&mut std::io::stderr());
    if stdout_failed && code == 0 {
        1
    } else {
        code
    }
}
