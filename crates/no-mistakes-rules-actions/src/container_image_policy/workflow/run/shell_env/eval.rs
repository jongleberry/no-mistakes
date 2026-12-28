//! Commands whose interpreted text runs in the calling shell.

use super::super::binding_updates::builtin_target_index;
use crate::shell_commands::Command;
pub(in crate::container_image_policy::workflow::run) fn evaluates_in_caller(
    command: &Command,
) -> bool {
    same_shell_builtin(command)
}

pub(super) fn evaluates_as_first_word(command: &Command) -> bool {
    same_shell_builtin(command)
}

pub(in crate::container_image_policy::workflow::run) fn sources_file(command: &Command) -> bool {
    builtin_target_index(command)
        .and_then(|index| command.words.get(index))
        .is_some_and(|word| matches!(word.text(), "source" | "."))
}

/// `command` and `builtin` run shell builtins in the calling shell; other
/// transparent wrappers start a process and cannot reach these builtins.
fn same_shell_builtin(command: &Command) -> bool {
    builtin_target_index(command)
        .and_then(|index| command.words.get(index))
        .is_some_and(|word| matches!(word.text(), "eval" | "source" | "."))
}
