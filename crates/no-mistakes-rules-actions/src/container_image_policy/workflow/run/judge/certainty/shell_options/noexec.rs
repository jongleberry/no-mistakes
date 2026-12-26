//! Runtime `set -n` state in one shell.

use super::super::super::super::execution_scope;
use super::super::{command_backgrounded, command_definitely_runs};
use crate::shell_commands::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::container_image_policy::workflow::run) enum NoexecState {
    Executable,
    Unknown,
    Noexec,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NoexecWrite {
    None,
    Enable,
    Unknown,
}

impl NoexecState {
    pub(super) fn advance(self, write: NoexecWrite, definite: bool) -> Self {
        match self {
            Self::Noexec => Self::Noexec,
            Self::Unknown if write == NoexecWrite::Enable && definite => Self::Noexec,
            Self::Unknown => Self::Unknown,
            Self::Executable => match write {
                NoexecWrite::None => Self::Executable,
                NoexecWrite::Enable if definite => Self::Noexec,
                NoexecWrite::Enable | NoexecWrite::Unknown => Self::Unknown,
            },
        }
    }

    pub(super) fn combine(self, other: Self) -> Self {
        if self == Self::Noexec || other == Self::Noexec {
            Self::Noexec
        } else if self == Self::Unknown || other == Self::Unknown {
            Self::Unknown
        } else {
            Self::Executable
        }
    }
}

pub(super) fn definite_write(commands: &[Command], command: &Command) -> bool {
    command_definitely_runs(commands, command)
        && command.pipeline.is_none()
        && !command_backgrounded(commands, command)
        && !command.in_command_substitution
        && !command.in_process_substitution
        && !command.in_subshell
        && !execution_scope::nested_under_trap(commands, command)
}

pub(super) fn noexec_write(command: &Command) -> NoexecWrite {
    if !command
        .words
        .first()
        .is_some_and(|word| word.literal && word.base_name() == "set")
    {
        return NoexecWrite::None;
    }
    let mut noexec = false;
    let mut index = 1;
    while let Some(word) = command.words.get(index) {
        if !word.literal {
            return NoexecWrite::Unknown;
        }
        let text = word.text();
        if text == "--" || text == "-" || !text.starts_with(['-', '+']) {
            break;
        }
        if !text.starts_with("--") {
            if text.starts_with('-') && text.contains('n') {
                noexec = true;
            } else if text.starts_with('+') && text.contains('n') {
                noexec = false;
            }
            if text.ends_with(['o', 'O']) {
                let Some(option) = command.words.get(index + 1) else {
                    index += 1;
                    continue;
                };
                if !option.literal {
                    return NoexecWrite::Unknown;
                }
                if option.text() == "noexec" {
                    noexec = text.starts_with('-');
                }
                index += 1;
            }
        }
        index += 1;
    }
    if noexec {
        NoexecWrite::Enable
    } else {
        NoexecWrite::None
    }
}
