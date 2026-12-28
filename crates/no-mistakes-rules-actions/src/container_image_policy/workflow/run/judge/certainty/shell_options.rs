//! Runtime shell-option writes applied in source order.

use super::{
    command_backgrounded, command_definitely_runs, command_start, shell_scope, Reachability,
    TerminationStates,
};
use crate::container_image_policy::workflow::run::binding_updates::builtin_target_index;
use crate::shell_commands::{Command, Word};
use rustc_hash::FxHashMap;

mod errexit;
mod noexec;
mod pipefail;
use errexit::{errexit_write, ErrexitShell};
pub(in crate::container_image_policy::workflow::run) use noexec::NoexecState;
use noexec::{
    active as noexec_active, definite_write, expire_path as expire_noexec_path, noexec_write,
    NoexecShell, NoexecWrite,
};
use pipefail::PipefailShell;

pub(in crate::container_image_policy::workflow::run) struct ShellOptionStates {
    errexit_disabled: Vec<bool>,
    pipefail: Vec<Option<bool>>,
    noexec: Vec<NoexecState>,
}

impl ShellOptionStates {
    pub(in crate::container_image_policy::workflow::run) fn new(
        commands: &[Command],
        termination: &TerminationStates,
        functions: &[crate::shell_commands::FunctionDefinition],
    ) -> Self {
        let mut states = Self {
            errexit_disabled: vec![false; commands.len()],
            pipefail: vec![None; commands.len()],
            noexec: vec![NoexecState::Executable; commands.len()],
        };
        let mut order: Vec<_> = (0..commands.len()).collect();
        order.sort_by_key(|&index| command_start(&commands[index]));
        let boundaries = shell_scope::boundary_owners(commands);
        let mut errexit_shells: FxHashMap<Option<usize>, ErrexitShell> = FxHashMap::default();
        let mut pipefail_shells: FxHashMap<Option<usize>, PipefailShell> = FxHashMap::default();
        let mut noexec_shells: FxHashMap<Option<usize>, NoexecShell> = FxHashMap::default();
        for index in order {
            let command = &commands[index];
            let boundary = boundaries[index];
            let position = command_start(command);
            let errexit_shell = errexit_shells.entry(boundary).or_default();
            errexit_shell.expire_before(position);
            let pipefail_shell = pipefail_shells.entry(boundary).or_default();
            pipefail_shell.expire_before(position);
            expire_noexec_path(commands, command, boundary, &mut noexec_shells, position);
            let reachability = termination.reachability_before(commands, index);
            states.errexit_disabled[index] = !errexit_shell.current();
            states.pipefail[index] = pipefail_shell.current();
            states.noexec[index] = noexec_active(commands, command, &noexec_shells);
            if reachability == Reachability::Unreachable {
                continue;
            }
            if let Some(enabled) = errexit_write(command) {
                let provable_enable = !enabled
                    || (command_definitely_runs(commands, command)
                        && reachability == Reachability::Reachable);
                if provable_enable && !isolated_option_write(commands, command) {
                    errexit_shell.write(command.subshell_scope, enabled);
                }
            }
            let mut write = noexec_write(command);
            if write != NoexecWrite::None
                && builtin_target_index(command) == Some(0)
                && functions
                    .iter()
                    .any(|f| f.name == "set" && f.end <= position)
            {
                write = NoexecWrite::Unknown;
            }
            if write != NoexecWrite::None
                && (command.subshell_scope.is_some() || !isolated_option_write(commands, command))
            {
                let noexec_shell = noexec_shells.entry(boundary).or_default();
                let before = noexec_shell.current();
                noexec_shell.write(
                    command.subshell_scope,
                    before.advance(
                        write,
                        definite_write(commands, command)
                            && reachability == Reachability::Reachable,
                    ),
                );
            }
            let Some(write) = pipefail_write(command) else {
                continue;
            };
            if write
                && (!command_definitely_runs(commands, command)
                    || reachability != Reachability::Reachable)
            {
                continue;
            }
            if isolated_option_write(commands, command) {
                continue;
            }
            pipefail_shell.write(command.subshell_scope, write);
        }
        states
    }

    pub(in crate::container_image_policy::workflow::run) fn disables_errexit_before(
        &self,
        command_index: usize,
    ) -> bool {
        self.errexit_disabled
            .get(command_index)
            .copied()
            .unwrap_or(true)
    }

    pub(in crate::container_image_policy::workflow::run) fn pipefail_before(
        &self,
        command_index: usize,
    ) -> Option<bool> {
        self.pipefail.get(command_index).copied().flatten()
    }

    pub(in crate::container_image_policy::workflow::run) fn noexec_before(
        &self,
        command_index: usize,
    ) -> NoexecState {
        self.noexec
            .get(command_index)
            .copied()
            .unwrap_or(NoexecState::Noexec)
    }
}

/// Pipeline stages, substitutions, and asynchronous commands write options in
/// a child shell whose state cannot be joined back into the analyzed shell.
fn isolated_option_write(commands: &[Command], command: &Command) -> bool {
    command.pipeline.is_some()
        || command.in_command_substitution
        || command.in_process_substitution
        || command_backgrounded(commands, command)
}

pub(super) fn set_words(command: &Command) -> Option<&[Word]> {
    let target = builtin_target_index(command)?;
    let words = command.words.get(target..)?;
    if !words
        .first()
        .is_some_and(|word| word.literal && word.text() == "set")
    {
        return None;
    }
    Some(&words[1..])
}

/// Whether this `set` command writes `pipefail`. An unreadable write removes
/// the proof because it may disable the option.
fn pipefail_write(command: &Command) -> Option<bool> {
    let words = set_words(command)?;
    let mut write = None;
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        if !word.literal {
            return Some(false);
        }
        let text = word.text();
        if text == "--" || text == "-" || !text.starts_with(['-', '+']) {
            break;
        }
        let Some(enable) = option_cluster_write(text) else {
            index += 1;
            continue;
        };
        let Some(value) = words.get(index + 1) else {
            break;
        };
        if !value.literal {
            return Some(false);
        }
        if value.text() == "pipefail" {
            write = Some(enable);
        }
        index += 2;
    }
    write
}

fn option_cluster_write(text: &str) -> Option<bool> {
    let (flags, enable) = if let Some(flags) = text.strip_prefix('-') {
        (flags, true)
    } else {
        let flags = text.strip_prefix('+')?;
        (flags, false)
    };
    (!flags.is_empty() && !flags.starts_with('-') && flags.contains('o')).then_some(enable)
}
