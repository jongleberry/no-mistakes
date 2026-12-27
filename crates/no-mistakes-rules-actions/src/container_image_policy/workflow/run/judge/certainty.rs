//! Whether a command runs whenever its enclosing run step runs.

use crate::shell_commands::{executable, invoked_shell_mode, Command};

mod shell_options;
mod shell_scope;
mod termination;

pub(super) use shell_options::{NoexecState, ShellOptionStates};
pub(in crate::container_image_policy::workflow::run) use termination::{
    Reachability, TerminationStates,
};

pub(super) fn command_definitely_runs(commands: &[Command], command: &Command) -> bool {
    if !command.definitely_runs {
        return false;
    }
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(command) = commands.get(index) else {
            return false;
        };
        if !command.definitely_runs {
            return false;
        }
        parent = command.parent;
    }
    true
}

pub(super) fn command_failure_may_be_tolerated(commands: &[Command], command: &Command) -> bool {
    if command.failure_may_be_tolerated {
        return true;
    }
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(command) = commands.get(index) else {
            return false;
        };
        if command.failure_may_be_tolerated {
            return true;
        }
        parent = command.parent;
    }
    false
}

pub(in crate::container_image_policy::workflow::run) fn command_backgrounded(
    commands: &[Command],
    command: &Command,
) -> bool {
    if command.backgrounded {
        return true;
    }
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(command) = commands.get(index) else {
            return false;
        };
        if command.backgrounded {
            return true;
        }
        parent = command.parent;
    }
    false
}

/// The shell failure mode for the innermost explicit shell invocation that
/// holds this command. `eval` and other same-shell constructs keep walking to
/// the enclosing shell; an explicit `sh`/`bash` invocation starts over without
/// inherited `-e` or `pipefail`.
pub(super) fn shell_mode(
    commands: &[Command],
    command: &Command,
    step_mode: (bool, bool),
    pipefail_before: Option<bool>,
) -> (bool, bool) {
    let mut mode = explicit_shell_mode(commands, command, step_mode);
    if let Some(pipefail) = pipefail_before {
        mode.1 = pipefail;
    }
    mode
}

fn explicit_shell_mode(
    commands: &[Command],
    command: &Command,
    step_mode: (bool, bool),
) -> (bool, bool) {
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(parent_command) = commands.get(index) else {
            return step_mode;
        };
        if let Some(mode) = invoked_shell_mode(parent_command) {
            return mode;
        }
        parent = parent_command.parent;
    }
    step_mode
}

/// Whether a `timeout` launcher may stop this command before it finishes.
pub(super) fn command_timeout_wrapped(commands: &[Command], command: &Command) -> bool {
    if starts_timeout(command) {
        return true;
    }
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(command) = commands.get(index) else {
            return false;
        };
        if starts_timeout(command) {
            return true;
        }
        parent = command.parent;
    }
    false
}

fn starts_timeout(command: &Command) -> bool {
    executable(&command.words, 0)
        .and_then(|index| command.words.get(index))
        .is_some_and(|word| matches!(word.base_name(), "timeout" | "gtimeout"))
}

pub(super) fn command_start(command: &Command) -> usize {
    command.range.as_ref().map_or_else(
        || command.words.first().map_or(usize::MAX, |word| word.offset),
        |range| range.start,
    )
}

/// Whether this command is the last pipeline stage, so its own failure is the
/// pipeline's failure even without `pipefail`.
pub(super) fn final_pipeline_command(command: &Command) -> bool {
    let Some(pipeline) = command.pipeline else {
        return false;
    };
    command
        .range
        .as_ref()
        .is_some_and(|range| range.end == pipeline.end)
}
