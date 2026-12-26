//! Whether a command runs whenever its enclosing run step runs.

use crate::shell_commands::{invoked_shell_mode, Command};

mod pipefail;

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

pub(super) fn command_backgrounded(commands: &[Command], command: &Command) -> bool {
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
) -> (bool, bool) {
    let (owner, mut mode) = explicit_shell_mode(commands, command, step_mode);
    if let Some(pipefail) = pipefail::pipefail_before(commands, command, owner) {
        mode.1 = pipefail;
    }
    mode
}

fn explicit_shell_mode(
    commands: &[Command],
    command: &Command,
    step_mode: (bool, bool),
) -> (Option<usize>, (bool, bool)) {
    let mut parent = command.parent;
    while let Some(index) = parent {
        let Some(parent_command) = commands.get(index) else {
            return (None, step_mode);
        };
        if let Some(mode) = invoked_shell_mode(parent_command) {
            return (Some(index), mode);
        }
        parent = parent_command.parent;
    }
    (None, step_mode)
}

/// Whether a `set +e` command before this one disabled the step shell's
/// failure stop. Ordering within nested shell text is approximate; treating a
/// conditional or nested `set` as effective is conservative for this check.
pub(super) fn disables_errexit_before(commands: &[Command], command: &Command) -> bool {
    set_before(commands, command, |set| {
        let words = &set.words[1..];
        words.iter().any(|word| {
            word.literal && word.text().starts_with('+') && word.text()[1..].contains('e')
        }) || words.windows(2).any(|pair| {
            pair[0].literal
                && pair[0].text() == "+o"
                && pair[1].literal
                && pair[1].text() == "errexit"
        })
    })
}

fn set_before(
    commands: &[Command],
    command: &Command,
    matches_options: impl Fn(&Command) -> bool,
) -> bool {
    let start = command_start(command);
    commands.iter().any(|candidate| {
        candidate
            .words
            .first()
            .is_some_and(|word| word.literal && word.base_name() == "set")
            && command_start(candidate) < start
            && matches_options(candidate)
    })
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
