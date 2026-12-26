//! Runtime `pipefail` writes within one shell scope.

use super::{command_definitely_runs, command_start};
use crate::shell_commands::{invoked_shell_mode, Command};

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

/// The latest literal pipefail write in the same shell before this command.
/// An unreadable write removes the proof because it may disable `pipefail`.
pub(super) fn pipefail_before(
    commands: &[Command],
    command: &Command,
    owner: Option<usize>,
) -> Option<bool> {
    let start = command_start(command);
    let mut latest: Option<(usize, bool)> = None;
    for candidate in commands {
        let candidate_start = command_start(candidate);
        if candidate_start >= start || shell_owner(commands, candidate) != owner {
            continue;
        }
        let Some(write) = pipefail_write(candidate) else {
            continue;
        };
        if write && !command_definitely_runs(commands, candidate) {
            continue;
        }
        if latest.is_none_or(|(at, _)| candidate_start > at) {
            latest = Some((candidate_start, write));
        }
    }
    latest.map(|(_, enabled)| enabled)
}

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
