//! Commands whose interpreted text runs in the calling shell.

use crate::shell_commands::Command;
pub(in crate::container_image_policy::workflow::run) fn evaluates_in_caller(
    command: &Command,
) -> bool {
    same_shell_builtin(command)
}

pub(super) fn evaluates_as_first_word(command: &Command) -> bool {
    same_shell_builtin(command)
}

/// `command` and `builtin` run shell builtins in the calling shell; other
/// transparent wrappers start a process and cannot reach these builtins.
fn same_shell_builtin(command: &Command) -> bool {
    let mut index = 0;
    while let Some(word) = command.words.get(index) {
        match word.base_name() {
            "command" | "builtin" => index += 1,
            _ => break,
        }
        while command
            .words
            .get(index)
            .is_some_and(|word| word.text().starts_with('-'))
        {
            if matches!(command.words[index].text(), "-v" | "-V") {
                return false;
            }
            index += 1;
        }
    }
    command
        .words
        .get(index)
        .is_some_and(|word| matches!(word.base_name(), "eval" | "source" | "."))
}
