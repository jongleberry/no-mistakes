//! Shell termination reachability in execution order.

use super::{command_definitely_runs, command_start, shell_scope};
use exec::{shell_exit, ShellExit};

mod exec;
mod returning;
mod state;
use crate::shell_commands::{Command, FunctionDefinition};
use rustc_hash::FxHashMap;
use state::ShellTermination;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::container_image_policy::workflow::run) enum Reachability {
    #[default]
    Reachable,
    Unknown,
    Unreachable,
}

pub(in crate::container_image_policy::workflow::run) struct TerminationStates {
    reachability: Vec<Reachability>,
    after: Vec<Reachability>,
}

impl TerminationStates {
    pub(in crate::container_image_policy::workflow::run) fn new(
        commands: &[Command],
        functions: &[FunctionDefinition],
    ) -> Self {
        let mut states = Self {
            reachability: vec![Reachability::Reachable; commands.len()],
            after: vec![Reachability::Reachable; commands.len()],
        };
        let mut order: Vec<_> = (0..commands.len()).collect();
        order.sort_by_key(|&index| command_start(&commands[index]));
        let boundaries = shell_scope::boundary_owners(commands);
        let mut terminated: FxHashMap<Option<usize>, ShellTermination> = FxHashMap::default();
        let mut returned: FxHashMap<usize, ShellTermination> = FxHashMap::default();
        for index in order {
            let command = &commands[index];
            let boundary = boundaries[index];
            let position = command_start(command);
            let shell = terminated.entry(boundary).or_default();
            shell.expire_before(position);
            states.reachability[index] = shell.current().max(returning::before(
                commands,
                command,
                position,
                &mut returned,
            ));
            let before = states.reachability[index];
            if before == Reachability::Unreachable {
                states.after[index] = before;
                continue;
            }
            returning::apply(commands, command, &mut returned, before);
            if let Some(reachability) = exit_reachability(commands, command, functions, position) {
                shell.write(
                    command.subshell_scope,
                    if before == Reachability::Unknown {
                        before
                    } else {
                        reachability
                    },
                );
            }
            states.after[index] = shell.current().max(returning::before(
                commands,
                command,
                position,
                &mut returned,
            ));
        }
        states
    }

    /// The reachability of this command or a shell invocation holding it in
    /// the shell that would run it.
    pub(in crate::container_image_policy::workflow::run) fn reachability_before(
        &self,
        commands: &[Command],
        command_index: usize,
    ) -> Reachability {
        let mut reachability = self
            .reachability
            .get(command_index)
            .copied()
            .unwrap_or(Reachability::Unreachable);
        let mut parent = commands
            .get(command_index)
            .and_then(|command| command.parent);
        while let Some(index) = parent {
            let Some(command) = commands.get(index) else {
                return Reachability::Unreachable;
            };
            reachability = reachability.max(
                self.reachability
                    .get(index)
                    .copied()
                    .unwrap_or(Reachability::Unreachable),
            );
            parent = command.parent;
        }
        reachability
    }

    // A trailing assignment in eval may follow a completed subshell. Its exit
    // only applies to assignments still inside that subshell.
    pub(in crate::container_image_policy::workflow::run) fn trailing(
        &self,
        commands: &[Command],
        indices: &[usize],
        offset: usize,
    ) -> Reachability {
        indices
            .iter()
            .rev()
            .copied()
            .find(|&i| {
                commands[i]
                    .subshell_scope
                    .is_none_or(|(_, end)| offset < end)
            })
            .map_or(Reachability::Reachable, |i| {
                self.reachability_after(commands, i)
            })
    }

    /// The reachability immediately after this command, including termination
    /// inherited from the shell invocations holding it.
    fn reachability_after(&self, commands: &[Command], command_index: usize) -> Reachability {
        let mut reachability = self
            .after
            .get(command_index)
            .copied()
            .unwrap_or(Reachability::Unreachable);
        let mut parent = commands
            .get(command_index)
            .and_then(|command| command.parent);
        while let Some(index) = parent {
            let Some(command) = commands.get(index) else {
                return Reachability::Unreachable;
            };
            reachability = reachability.max(
                self.after
                    .get(index)
                    .copied()
                    .unwrap_or(Reachability::Unreachable),
            );
            parent = command.parent;
        }
        reachability
    }

    pub(in crate::container_image_policy::workflow::run) fn unreachable_before(
        &self,
        commands: &[Command],
        command_index: usize,
    ) -> bool {
        self.reachability_before(commands, command_index) == Reachability::Unreachable
    }
}

fn exit_reachability(
    commands: &[Command],
    command: &Command,
    functions: &[FunctionDefinition],
    position: usize,
) -> Option<Reachability> {
    let shell_exit = shell_exit(command, functions, position)?;
    if command.in_command_substitution
        || command.in_process_substitution
        || command.pipeline.is_some()
        || super::command_backgrounded(commands, command)
    {
        return None;
    }
    Some(
        if shell_exit == ShellExit::Definite && command_definitely_runs(commands, command) {
            Reachability::Unreachable
        } else {
            Reachability::Unknown
        },
    )
}
