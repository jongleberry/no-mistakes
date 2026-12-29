//! `return` reachability inside scripts evaluated by the calling shell.

use super::super::command_definitely_runs;
use super::{Reachability, ShellTermination};
use crate::container_image_policy::workflow::run::binding_updates::builtin_target_index;
use crate::container_image_policy::workflow::run::shell_env::{evaluates_in_caller, sources_file};
use crate::shell_commands::Command;
use rustc_hash::FxHashMap;

pub(super) fn before(
    commands: &[Command],
    command: &Command,
    position: usize,
    returned: &mut FxHashMap<usize, ShellTermination>,
) -> Reachability {
    let mut reachability = Reachability::default();
    each_evaluation_owner(commands, command, |owner| {
        let shell = returned.entry(owner).or_default();
        shell.expire_before(position);
        reachability = reachability.max(shell.current());
    });
    reachability
}

pub(super) fn apply(
    commands: &[Command],
    command: &Command,
    returned: &mut FxHashMap<usize, ShellTermination>,
    before: Reachability,
) {
    if !is_return(command) || isolated(commands, command) {
        return;
    }
    let reachability =
        if before == Reachability::Reachable && command_definitely_runs(commands, command) {
            Reachability::Unreachable
        } else {
            Reachability::Unknown
        };
    each_evaluation_owner(commands, command, |owner| {
        returned
            .entry(owner)
            .or_default()
            .write(command.subshell_scope, reachability);
    });
}

fn is_return(command: &Command) -> bool {
    builtin_target_index(command)
        .and_then(|index| command.words.get(index))
        .is_some_and(|word| word.literal && word.text() == "return")
}

fn isolated(commands: &[Command], command: &Command) -> bool {
    command.in_command_substitution
        || command.in_process_substitution
        || command.pipeline.is_some()
        || super::super::command_backgrounded(commands, command)
}

fn each_evaluation_owner(commands: &[Command], command: &Command, mut visit: impl FnMut(usize)) {
    let mut parent = command.parent;
    while let Some(index) = parent {
        let parent_command = &commands[index];
        if !evaluates_in_caller(parent_command) {
            return;
        }
        visit(index);
        if sources_file(parent_command) {
            return;
        }
        parent = parent_command.parent;
    }
}
