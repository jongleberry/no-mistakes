//! Execution boundaries that keep a Docker command out of the local daemon.

use super::docker;
use crate::shell_commands::Command;

/// A command nested under `ssh` runs on the remote host. Marking its Docker
/// target unknown keeps its builds from exempting local uses, at the cost of
/// not matching two uses on the same remote host.
pub(super) fn nested_under_ssh(commands: &[Command], command: &Command) -> bool {
    nested_under(commands, command, "ssh")
}

/// A command nested under `trap` is deferred until its signal or shell exit.
/// Treating it as uncertain keeps a later build from exempting an image use
/// that ran before the handler.
pub(super) fn nested_under_trap(commands: &[Command], command: &Command) -> bool {
    nested_under(commands, command, "trap")
}

fn nested_under(commands: &[Command], command: &Command, program: &str) -> bool {
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(parent_command) = commands.get(index) else {
            return false;
        };
        if parent_command
            .words
            .iter()
            .any(|word| word.base_name() == program)
        {
            return true;
        }
        parent = parent_command.parent;
    }
    false
}

/// Return `fact` with a target that cannot prove a local-image exemption.
pub(super) fn fact_with_unknown_target(fact: docker::Fact) -> docker::Fact {
    match fact {
        docker::Fact::Use(mut image) => {
            image.target.unknown_execution();
            docker::Fact::Use(image)
        }
        docker::Fact::Built {
            tags,
            mut target,
            uncertain_output,
        } => {
            target.unknown_execution();
            docker::Fact::Built {
                tags,
                target,
                uncertain_output,
            }
        }
        docker::Fact::Removed {
            references,
            mut target,
        } => {
            target.unknown_execution();
            docker::Fact::Removed { references, target }
        }
        unknown => unknown,
    }
}
