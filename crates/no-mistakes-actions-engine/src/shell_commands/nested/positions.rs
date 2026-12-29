//! Verified positions where a command or one of its launchers starts a program.

use super::super::Word;
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use crate::launchers::{launcher, timeout, Step};

mod compose;
pub(super) use compose::compose_command;
mod docker;
mod docker_exec;
mod executables;

pub use docker::{
    container_command_with_stdin, container_executable, container_nested, container_run_image,
    container_run_suppresses_shell_position, container_shape_is_read, ContainerNested,
    ContainerStdinCommand,
};
pub(in crate::shell_commands) use executables::executable_positions;

/// The first word of the program reached through transparent command wrappers.
pub fn executable(words: &[Word], start: usize) -> Option<usize> {
    let slice = words.get(start..)?;
    let wrapper_words: Vec<_> = slice
        .iter()
        .map(|word| WrapperWord {
            text: word.text(),
            dynamic: !word.literal,
            may_split: false,
        })
        .collect();
    match read_wrappers(&wrapper_words) {
        WrapperOutcome::Command(wrapped) => Some(start + wrapped.command_index),
        WrapperOutcome::NoCommand | WrapperOutcome::Unread(_) => None,
    }
}

/// The command run by `timeout` or `xargs`, skipping the duration of `timeout`.
pub fn launcher_command(words: &[Word], index: usize, name: &str) -> Option<usize> {
    let spec = launcher(name).or_else(|| timeout(name))?;
    let mut at = index + 1;
    while let Some(word) = words.get(at) {
        match spec.step(word.text()) {
            Step::Option(width) => at += width,
            Step::Command => {
                let skip = usize::from(matches!(name, "timeout" | "gtimeout"));
                return executable(words, at + skip);
            }
            Step::Unknown => return None,
        }
    }
    None
}
