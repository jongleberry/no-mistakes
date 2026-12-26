//! Runtime shell-option writes applied in source order.

use super::{command_definitely_runs, command_start};
use crate::shell_commands::{invoked_shell_mode, Command};
use rustc_hash::FxHashMap;

pub(in crate::container_image_policy::workflow::run) struct ShellOptionStates {
    errexit_disabled: Vec<bool>,
    pipefail: Vec<Option<bool>>,
}

impl ShellOptionStates {
    pub(in crate::container_image_policy::workflow::run) fn new(commands: &[Command]) -> Self {
        let mut states = Self {
            errexit_disabled: vec![false; commands.len()],
            pipefail: vec![None; commands.len()],
        };
        let mut order: Vec<_> = (0..commands.len()).collect();
        order.sort_by_key(|&index| command_start(&commands[index]));
        let mut errexit_disabled = false;
        let mut pipefail_by_shell = FxHashMap::default();
        for index in order {
            let command = &commands[index];
            let owner = shell_owner(commands, command);
            states.errexit_disabled[index] = errexit_disabled;
            states.pipefail[index] = pipefail_by_shell.get(&owner).copied();
            if disables_errexit(command) {
                errexit_disabled = true;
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
}

fn shell_owner(commands: &[Command], command: &Command) -> Option<usize> {
    let mut parent = command.parent;
    while let Some(index) = parent {
        let parent_command = commands.get(index)?;
        if invoked_shell_mode(parent_command).is_some() {
            return Some(index);
        }
        parent = parent_command.parent;
    }
    None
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
