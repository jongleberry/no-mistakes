//! Arguments that a command runs as shell. Command-running words are visible
//! at any position except one plainly passed as data. Verified positions
//! govern container entrypoint and launcher recursion.

use super::{Command, Text, Word};

pub(super) struct NestedScript {
    pub(super) text: Text,
    /// The caller expands some of the script before the nested shell reads it.
    pub(super) expanded_in_caller: bool,
}

fn nested_text(text: Text, words: &[Word]) -> NestedScript {
    NestedScript {
        text,
        expanded_in_caller: words.iter().any(|word| !word.literal),
    }
}

mod file_operand;
mod mode;
mod noexec;
mod positions;
mod scan;

pub use file_operand::shell_file_operand;
pub(in crate::shell_commands) use file_operand::shell_reads_input;
pub use mode::invoked_shell_mode;
pub use positions::{
    container_command_with_stdin, container_shape_is_read, executable, launcher_command,
    ContainerStdinCommand,
};
pub(in crate::shell_commands) use scan::plain_argument_positions;
pub(super) use scan::{command_option, joined, shell_script, ssh_command};
use scan::{scan_command_position, scan_executable};

pub(super) fn is_shell(name: &str) -> bool {
    matches!(name, "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh")
}

/// Each script among the arguments of `command`.
pub(super) fn scripts(command: &Command) -> Vec<NestedScript> {
    let mut out = Vec::new();
    if command.prints_arguments() {
        return out;
    }
    let mut seen = std::collections::HashSet::new();
    let mut nested = Vec::new();
    let executable = positions::executable(&command.words, 0);
    if let Some(executable) = executable {
        scan_executable(&command.words, executable, &mut nested);
    }
    let container = executable.filter(|index| {
        command
            .words
            .get(*index)
            .is_some_and(|word| matches!(word.base_name(), "docker" | "podman"))
    });
    let plain_arguments = plain_argument_positions(&command.words);
    for index in 0..command.words.len() {
        scan_command_position(
            &command.words,
            index,
            container,
            &mut nested,
            plain_arguments.contains(&index),
        );
    }
    for script in nested {
        let key = (
            script.text.offset(0),
            script.text.text.clone(),
            script.expanded_in_caller,
        );
        if seen.insert(key) {
            out.push(script);
        }
    }
    out
}

/// The range boundary before which container environment options end.
pub fn container_environment_position(command: &Command) -> Option<(usize, usize)> {
    let docker = positions::executable(&command.words, 0)?;
    let word = command.words.get(docker)?;
    if !matches!(word.base_name(), "docker" | "podman") {
        return None;
    }
    if let Some((start, _)) = positions::container_executable(&command.words, docker) {
        return Some((docker, start));
    }
    positions::container_run_image(&command.words, docker).map(|image| (docker, image))
}

/// The first word of an executable command inside this container command.
pub fn container_executable_position(command: &Command) -> Option<(usize, usize)> {
    let docker = positions::executable(&command.words, 0)?;
    let word = command.words.get(docker)?;
    if !matches!(word.base_name(), "docker" | "podman") {
        return None;
    }
    positions::container_executable(&command.words, docker)
}

/// Whether this command executes another command inside a container.
pub fn container_command_boundary(command: &Command) -> bool {
    let words = &command.words;
    positions::executable_positions(words)
        .into_iter()
        .any(|index| {
            words
                .get(index)
                .is_some_and(|word| matches!(word.base_name(), "docker" | "podman"))
                && (positions::container_nested(words, index).is_some()
                    || positions::compose_command(words, index).is_some())
        })
}
