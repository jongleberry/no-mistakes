//! Runtime shell-option writes applied in source order.

use super::{command_definitely_runs, command_start};
use crate::container_image_policy::workflow::run::shell_env::evaluates_in_caller;
use crate::shell_commands::Command;
use rustc_hash::FxHashMap;

mod noexec;
pub(in crate::container_image_policy::workflow::run) use noexec::NoexecState;
use noexec::{definite_write, noexec_write, NoexecWrite};

pub(in crate::container_image_policy::workflow::run) struct ShellOptionStates {
    errexit_disabled: Vec<bool>,
    pipefail: Vec<Option<bool>>,
    noexec: Vec<NoexecState>,
}

impl ShellOptionStates {
    pub(in crate::container_image_policy::workflow::run) fn new(commands: &[Command]) -> Self {
        let mut states = Self {
            errexit_disabled: vec![false; commands.len()],
            pipefail: vec![None; commands.len()],
            noexec: vec![NoexecState::Executable; commands.len()],
        };
        let mut order: Vec<_> = (0..commands.len()).collect();
        order.sort_by_key(|&index| command_start(&commands[index]));
        let mut errexit_disabled = false;
        let mut pipefail_by_shell = FxHashMap::default();
        let mut noexec_shells = FxHashMap::default();
        for index in order {
            let command = &commands[index];
            let owner = shell_owner(commands, command);
            states.errexit_disabled[index] = errexit_disabled;
            states.pipefail[index] = pipefail_by_shell.get(&owner).copied();
            states.noexec[index] = noexec_active(commands, command, &noexec_shells);
            if disables_errexit(command) {
                errexit_disabled = true;
            }
            let write = noexec_write(command);
            if write != NoexecWrite::None {
                let before = noexec_shells
                    .get(&owner)
                    .copied()
                    .unwrap_or(NoexecState::Executable);
                noexec_shells.insert(
                    owner,
                    before.advance(write, definite_write(commands, command)),
                );
            }
            let Some(write) = pipefail_write(command) else {
                continue;
            };
            if write && !command_definitely_runs(commands, command) {
                continue;
            }
            pipefail_by_shell.insert(owner, write);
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

fn noexec_active(
    commands: &[Command],
    command: &Command,
    noexec_shells: &FxHashMap<Option<usize>, NoexecState>,
) -> NoexecState {
    let mut state = noexec_shells
        .get(&None)
        .copied()
        .unwrap_or(NoexecState::Executable);
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(parent_command) = commands.get(index) else {
            return state.combine(NoexecState::Noexec);
        };
        if shell_boundary(parent_command) {
            state = state.combine(
                noexec_shells
                    .get(&Some(index))
                    .copied()
                    .unwrap_or(NoexecState::Executable),
            );
        }
        parent = parent_command.parent;
    }
    state
}

fn shell_owner(commands: &[Command], command: &Command) -> Option<usize> {
    let mut parent = command.parent;
    while let Some(index) = parent {
        let parent_command = commands.get(index)?;
        if shell_boundary(parent_command) {
            return Some(index);
        }
        parent = parent_command.parent;
    }
    None
}

fn shell_boundary(command: &Command) -> bool {
    !evaluates_in_caller(command)
}

fn disables_errexit(command: &Command) -> bool {
    if !command
        .words
        .first()
        .is_some_and(|word| word.literal && word.base_name() == "set")
    {
        return false;
    }
    let words = &command.words[1..];
    words
        .iter()
        .any(|word| word.literal && word.text().starts_with('+') && word.text()[1..].contains('e'))
        || words.windows(2).any(|pair| {
            pair[0].literal
                && pair[0].text() == "+o"
                && pair[1].literal
                && pair[1].text() == "errexit"
        })
}

/// Whether this `set` command writes `pipefail`. An unreadable write removes
/// the proof because it may disable the option.
fn pipefail_write(command: &Command) -> Option<bool> {
    if !command
        .words
        .first()
        .is_some_and(|word| word.literal && word.base_name() == "set")
    {
        return None;
    }
    let words = &command.words[1..];
    for (index, word) in words.iter().enumerate() {
        if !word.literal {
            return Some(false);
        }
        let text = word.text();
        if text == "--" {
            return None;
        }
        let Some(enable) = option_cluster_write(text) else {
            continue;
        };
        let value = words.get(index + 1)?;
        if !value.literal {
            return Some(false);
        }
        if value.text() == "pipefail" {
            return Some(enable);
        }
    }
    None
}

fn option_cluster_write(text: &str) -> Option<bool> {
    let (flags, enable) = if let Some(flags) = text.strip_prefix('-') {
        (flags, true)
    } else {
        let flags = text.strip_prefix('+')?;
        (flags, false)
    };
    (!flags.is_empty() && !flags.starts_with('-') && flags.ends_with('o')).then_some(enable)
}
