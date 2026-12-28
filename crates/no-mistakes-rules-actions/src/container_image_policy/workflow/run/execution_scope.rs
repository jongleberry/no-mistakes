//! Execution boundaries that keep a Docker command out of the local daemon.

use super::docker;
use crate::shell_commands::{container_command_boundary, executable, Command};

pub(super) fn remote(commands: &[Command], command: &Command) -> bool {
    nested_under_ssh(commands, command) || nested_under_container_command(commands, command)
}

/// A command nested under `ssh` runs on the remote host. Marking its Docker
/// target unknown keeps its builds from exempting local uses, at the cost of
/// not matching two uses on the same remote host.
fn nested_under_ssh(commands: &[Command], command: &Command) -> bool {
    nested_under(commands, command, "ssh")
}

/// A command nested under a container command uses the container's
/// Docker daemon, not necessarily the daemon of the shell that started it.
fn nested_under_container_command(commands: &[Command], command: &Command) -> bool {
    nested_where(commands, command, container_command_boundary)
}

/// A command nested under `trap` is deferred until its signal or shell exit.
/// Treating it as uncertain keeps a later build from exempting an image use
/// that ran before the handler.
pub(super) fn nested_under_trap(commands: &[Command], command: &Command) -> bool {
    nested_under(commands, command, "trap")
}

fn nested_under(commands: &[Command], command: &Command, program: &str) -> bool {
    nested_where(commands, command, |parent_command| {
        executable(&parent_command.words, 0)
            .and_then(|index| parent_command.words.get(index))
            .is_some_and(|word| word.base_name() == program)
    })
}

fn nested_where(
    commands: &[Command],
    command: &Command,
    boundary: impl Fn(&Command) -> bool,
) -> bool {
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(parent_command) = commands.get(index) else {
            return false;
        };
        if boundary(parent_command) {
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
            unreadable,
        } => {
            target.unknown_execution();
            docker::Fact::Removed {
                references,
                target,
                unreadable,
            }
        }
        unknown => unknown,
    }
}
