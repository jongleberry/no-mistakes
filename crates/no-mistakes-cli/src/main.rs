use clap::CommandFactory;
use no_mistakes::cli_entry::Cli;
#[cfg(test)]
use no_mistakes::cli_entry::{run_command, Command};
use std::process::ExitCode;

#[cfg(not(test))]
use no_mistakes::cli_entry::invocation;
#[cfg(test)]
#[path = "../../no-mistakes/src/main/invocation.rs"]
mod invocation;

pub(crate) fn cli_command() -> clap::Command {
    Cli::command()
}

fn main() -> ExitCode {
    let matches = cli_command().get_matches();
    let output = no_mistakes::invocation::CliErrorOutput::new(invocation::wants_json(&matches));
    let cli = <Cli as clap::FromArgMatches>::from_arg_matches(&matches)
        .unwrap_or_else(|error| error.exit());
    let result = invocation::ensure_root(&matches)
        .and_then(|()| invocation::run_with_output(cli, output.clone()));
    match result {
        Ok(code) => code,
        Err(error) => invocation::report_error(&error, &output),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "main/diagnostics_args_tests.rs"]
mod diagnostics_args_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "main/diagnostics_args_tests/impacted_checks.rs"]
mod impacted_checks_args_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "main/help_text_tests.rs"]
mod help_text_tests;
