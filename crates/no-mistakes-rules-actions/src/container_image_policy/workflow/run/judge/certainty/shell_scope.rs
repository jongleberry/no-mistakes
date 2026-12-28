//! Static identity of the shell a parsed command runs in.

use crate::container_image_policy::workflow::run::shell_env::evaluates_in_caller;
use crate::shell_commands::Command;

/// The explicit shell invocation holding each command. `eval` and other
/// same-shell constructs keep walking to the enclosing shell.
pub(super) fn boundary_owners(commands: &[Command]) -> Vec<Option<usize>> {
    let mut owners = vec![None; commands.len()];
    for (index, command) in commands.iter().enumerate() {
        owners[index] = command.parent.and_then(|parent| {
            let parent_command = commands.get(parent)?;
            if shell_boundary(parent_command) {
                Some(parent)
            } else if parent < index {
                owners.get(parent).copied().flatten()
            } else {
                boundary_owner_walk(commands, parent)
            }
        });
    }
    owners
}

fn boundary_owner_walk(commands: &[Command], mut parent: usize) -> Option<usize> {
    loop {
        let command = commands.get(parent)?;
        if shell_boundary(command) {
            return Some(parent);
        }
        parent = command.parent?;
    }
}

pub(super) fn shell_boundary(command: &Command) -> bool {
    !evaluates_in_caller(command)
}
