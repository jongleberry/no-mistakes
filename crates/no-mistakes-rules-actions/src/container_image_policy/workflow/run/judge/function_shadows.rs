//! Shell function definitions that may shadow the Docker executable.

use crate::shell_commands::FunctionDefinition;

pub(super) struct DockerShadowing {
    earliest_end: Option<usize>,
}

impl DockerShadowing {
    pub(super) fn new(functions: &[FunctionDefinition]) -> Self {
        Self {
            earliest_end: functions
                .iter()
                .filter(|function| function.name == "docker")
                .map(|function| function.end)
                .min(),
        }
    }

    pub(super) fn shadows(&self, command_start: usize) -> bool {
        self.earliest_end.is_some_and(|end| end <= command_start)
    }
}
