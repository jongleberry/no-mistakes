use std::process::ExitCode;

#[cfg(test)]
use clap::Parser;
#[cfg(test)]
use no_mistakes::cli_entry::{invocation, run_command, Cli, Command};

fn main() -> ExitCode {
    no_mistakes::cli_entry::run_from_env()
}

#[cfg(all(test, unix))]
#[path = "main/invocation_tests.rs"]
mod invocation_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "main/diagnostics_args_tests.rs"]
mod diagnostics_args_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "main/diagnostics_args_tests/impacted_checks.rs"]
mod impacted_checks_args_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "main/help_text_tests.rs"]
mod help_text_tests;
