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
