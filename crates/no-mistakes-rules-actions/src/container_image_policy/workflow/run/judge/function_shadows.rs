//! Shell function definitions that may shadow the Docker executable.

use crate::shell_commands::FunctionDefinition;

pub(super) fn docker_shadowed(functions: &[FunctionDefinition], command_start: usize) -> bool {
    functions
        .iter()
        .any(|function| function.name == "docker" && function.end <= command_start)
}
