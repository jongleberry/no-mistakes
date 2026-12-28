//! Runtime `set -n` state in one shell.

use super::super::super::super::execution_scope;
use super::super::{command_backgrounded, command_definitely_runs, shell_scope};
use crate::shell_commands::Command;
use rustc_hash::FxHashMap;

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

pub(super) struct NoexecShell {
    base: NoexecState,
    scopes: Vec<NoexecScope>,
}

struct NoexecScope {
    start: usize,
    end: usize,
    state: NoexecState,
}

impl Default for NoexecShell {
    fn default() -> Self {
        Self {
            base: NoexecState::Executable,
            scopes: Vec::new(),
        }
    }
}

impl NoexecShell {
    pub(super) fn expire_before(&mut self, position: usize) {
        while self
            .scopes
            .last()
            .is_some_and(|scope| scope.end <= position)
        {
            self.scopes.pop();
        }
    }

    pub(super) fn current(&self) -> NoexecState {
        self.scopes
            .last()
            .map(|scope| scope.state)
            .unwrap_or(self.base)
    }

    pub(super) fn write(&mut self, subshell: Option<(usize, usize)>, state: NoexecState) {
        let Some((start, end)) = subshell else {
            self.base = state;
            return;
        };
        match self.scopes.last_mut() {
            Some(scope) if scope.start == start && scope.end == end => scope.state = state,
            _ => self.scopes.push(NoexecScope { start, end, state }),
        }
    }
}

pub(super) fn expire_path(
    commands: &[Command],
    command: &Command,
    boundary: Option<usize>,
    shells: &mut FxHashMap<Option<usize>, NoexecShell>,
    position: usize,
) {
    if let Some(shell) = shells.get_mut(&boundary) {
        shell.expire_before(position);
    }
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(parent_command) = commands.get(index) else {
            return;
        };
        if shell_scope::shell_boundary(parent_command) {
            if let Some(shell) = shells.get_mut(&Some(index)) {
                shell.expire_before(position);
            }
        }
        parent = parent_command.parent;
    }
}

pub(super) fn active(
    commands: &[Command],
    command: &Command,
    shells: &FxHashMap<Option<usize>, NoexecShell>,
) -> NoexecState {
    let mut state = shells
        .get(&None)
        .map_or(NoexecState::Executable, NoexecShell::current);
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(parent_command) = commands.get(index) else {
            return state.combine(NoexecState::Noexec);
        };
        if shell_scope::shell_boundary(parent_command) {
            state = state.combine(
                shells
                    .get(&Some(index))
                    .map_or(NoexecState::Executable, NoexecShell::current),
            );
        }
        parent = parent_command.parent;
    }
    state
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
        && !execution_scope::nested_under_trap(commands, command)
}

pub(super) fn noexec_write(command: &Command) -> NoexecWrite {
    let Some(words) = super::set_words(command) else {
        return NoexecWrite::None;
    };
    let mut noexec = false;
    let mut index = 0;
    while let Some(word) = words.get(index) {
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
                let Some(option) = words.get(index + 1) else {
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
