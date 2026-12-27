//! Shell replacement through `exec`.

use crate::container_image_policy::workflow::run::binding_updates::builtin_target_index;
use crate::shell_commands::{Command, FunctionDefinition};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ShellExit {
    Definite,
    Possible,
}

pub(super) fn shell_exit(
    command: &Command,
    functions: &[FunctionDefinition],
    position: usize,
) -> Option<ShellExit> {
    let target = builtin_target_index(command)?;
    let word = command.words.get(target)?;
    if !matches!(word.text(), "exit" | "exec") {
        return None;
    }
    if target == 0
        && functions
            .iter()
            .any(|function| function.name == word.text() && function.end <= position)
    {
        return Some(ShellExit::Possible);
    }
    if word.text() == "exit" {
        return Some(ShellExit::Definite);
    }
    exec_shell_exit(command, target + 1)
}

fn exec_shell_exit(command: &Command, mut index: usize) -> Option<ShellExit> {
    while let Some(word) = command.words.get(index) {
        if !word.literal {
            return Some(ShellExit::Possible);
        }
        let text = word.text();
        if text == "--" {
            return match command.words.get(index + 1) {
                Some(next) if next.literal => Some(ShellExit::Definite),
                Some(_) => Some(ShellExit::Possible),
                None => None,
            };
        }
        if text == "-a" {
            index += 2;
            continue;
        }
        if is_exec_option(text) {
            index += 1;
            continue;
        }
        if text.starts_with('-') && text.len() > 1 {
            return Some(ShellExit::Possible);
        }
        return Some(ShellExit::Definite);
    }
    None
}

fn is_exec_option(text: &str) -> bool {
    let Some(cluster) = text.strip_prefix('-') else {
        return false;
    };
    !cluster.is_empty() && cluster.chars().all(|flag| matches!(flag, 'c' | 'l'))
}
