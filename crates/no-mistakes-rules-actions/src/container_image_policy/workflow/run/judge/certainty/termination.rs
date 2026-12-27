//! Shell termination reachability in execution order.

use super::{command_definitely_runs, command_start, shell_scope};
use exec::{shell_exit, ShellExit};

mod exec;
mod returning;
use crate::shell_commands::Command;
use rustc_hash::FxHashMap;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::container_image_policy::workflow::run) enum Reachability {
    #[default]
    Reachable,
    Unknown,
    Unreachable,
}

pub(in crate::container_image_policy::workflow::run) struct TerminationStates {
    reachability: Vec<Reachability>,
}

struct ShellTermination {
    base: Reachability,
    subshells: Vec<SubshellTermination>,
}

struct SubshellTermination {
    start: usize,
    end: usize,
    reachability: Reachability,
}

impl Default for ShellTermination {
    fn default() -> Self {
        Self {
            base: Reachability::Reachable,
            subshells: Vec::new(),
        }
    }
}

impl ShellTermination {
    fn expire_before(&mut self, position: usize) {
        while self
            .subshells
            .last()
            .is_some_and(|scope| scope.end <= position)
        {
            self.subshells.pop();
        }
    }

    fn current(&self) -> Reachability {
        self.subshells
            .last()
            .map_or(self.base, |scope| scope.reachability.max(self.base))
    }

    fn write(&mut self, subshell: Option<(usize, usize)>, reachability: Reachability) {
        let Some((start, end)) = subshell else {
            self.base = self.base.max(reachability);
            return;
        };
        let inherited = self.current().max(reachability);
        match self.subshells.last_mut() {
            Some(scope) if scope.start == start && scope.end == end => {
                scope.reachability = scope.reachability.max(inherited);
            }
            _ => self.subshells.push(SubshellTermination {
                start,
                end,
                reachability: inherited,
            }),
        }
    }
}

impl TerminationStates {
    pub(in crate::container_image_policy::workflow::run) fn new(commands: &[Command]) -> Self {
        let mut states = Self {
            reachability: vec![Reachability::Reachable; commands.len()],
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
            returning::apply(commands, command, &mut returned);
            let Some(reachability) = exit_reachability(commands, command) else {
                continue;
            };
            shell.write(command.subshell_scope, reachability);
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

    pub(in crate::container_image_policy::workflow::run) fn unreachable_before(
        &self,
        commands: &[Command],
        command_index: usize,
    ) -> bool {
        self.reachability_before(commands, command_index) == Reachability::Unreachable
    }
}

fn exit_reachability(commands: &[Command], command: &Command) -> Option<Reachability> {
    let shell_exit = shell_exit(command)?;
    if command.in_command_substitution
        || command.in_process_substitution
        || command.pipeline.is_some()
        || command.backgrounded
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
