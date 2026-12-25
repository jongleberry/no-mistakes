use std::process::ExitCode;

#[cfg(test)]
use clap::Parser;
#[cfg(test)]
use no_mistakes::cli_entry::{invocation, run_command, Cli, Command};

fn main() -> ExitCode {
    no_mistakes::cli_entry::run_from_env()
}

#[cfg(all(test, unix))]
#[path = "main"]
mod invocation_tests {
    #[expect(
        unused_imports,
        reason = "invocation test submodules import these via super::*"
    )]
    use super::invocation::{escape_error_log, report_error, run, run_with_output, wants_json};
    #[expect(
        unused_imports,
        reason = "invocation test submodules import these via super::*"
    )]
    use super::{run_command, Cli, Command, ExitCode};
    use no_mistakes::diagnostics::{InvocationGuard, TimingKind};
    use no_mistakes::invocation::{CliErrorOutput, InvocationGuard as ExecutionGuard};
    use std::sync::Arc;

    #[path = "invocation/tests.rs"]
    mod tests;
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
