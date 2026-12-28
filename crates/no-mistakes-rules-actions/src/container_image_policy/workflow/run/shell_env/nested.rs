//! Entry environments for commands with nested shell content.

use super::evaluates_in_caller;
use crate::shell_commands::{executable, Command};
use rustc_hash::FxHashMap;

pub(super) fn entry(
    command: &Command,
    shell: &FxHashMap<String, String>,
    child: &FxHashMap<String, String>,
    original: &str,
) -> FxHashMap<String, String> {
    if evaluates_in_caller(command) {
        let mut entry = shell.clone();
        for assignment in &command.environment {
            super::super::env::apply_assignment(&mut entry, assignment, original);
        }
        return entry;
    }
    if starts_ssh(command) {
        return FxHashMap::default();
    }
    if let Some(mut container) = super::super::container_env::environment(command, shell, original)
    {
        super::super::wrapper_env::apply_container(&mut container, shell, command, original);
        return container;
    }
    super::super::env::command_environment_expanding(child, shell, command, original)
}

fn starts_ssh(command: &Command) -> bool {
    executable(&command.words, 0)
        .and_then(|index| command.words.get(index))
        .is_some_and(|word| word.base_name() == "ssh")
}
