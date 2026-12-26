//! Whether a command runs whenever its enclosing run step runs.

use crate::shell_commands::Command;

pub(super) fn command_definitely_runs(commands: &[Command], command: &Command) -> bool {
    if !command.definitely_runs {
        return false;
    }
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(command) = commands.get(index) else {
            return false;
        };
        if !command.definitely_runs {
            return false;
        }
        parent = command.parent;
    }
    true
}
