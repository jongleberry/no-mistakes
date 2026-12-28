//! Positions verified as executables through the command's known launchers.

use super::docker::container_nested;
use super::docker_exec::container_exec_details;
use super::{executable, launcher_command, ContainerNested};
use crate::shell_commands::Word;
use rustc_hash::FxHashSet;

/// Every word position reached as a program through transparent wrappers and
/// recognized launchers. Unknown launcher shapes contribute no positions.
pub(in crate::shell_commands) fn executable_positions(words: &[Word]) -> FxHashSet<usize> {
    let mut positions = FxHashSet::default();
    if let Some(start) = executable(words, 0) {
        visit(words, start, &mut positions, 0);
    }
    positions
}

fn visit(words: &[Word], index: usize, positions: &mut FxHashSet<usize>, depth: usize) {
    if depth > 8 || !positions.insert(index) {
        return;
    }
    let Some(word) = words.get(index) else {
        return;
    };
    match word.base_name() {
        "docker" | "podman" => {
            if let Some(executable) = container_command(words, index) {
                visit(words, executable, positions, depth + 1);
            }
        }
        "find" => {
            for executable in find_exec_commands(words, index) {
                visit(words, executable, positions, depth + 1);
            }
        }
        "retry" => {
            if let Some(command) = retry_command(words, index) {
                visit(words, command, positions, depth + 1);
            }
        }
        name => {
            if let Some(command) = launcher_command(words, index, name) {
                visit(words, command, positions, depth + 1);
            }
        }
    }
}

fn container_command(words: &[Word], docker: usize) -> Option<usize> {
    if let Some(executable) = super::compose::compose_command(words, docker) {
        return Some(executable);
    }
    if let Some(exec) = container_exec_details(words, docker) {
        return Some(exec.executable);
    }
    match container_nested(words, docker) {
        Some(ContainerNested::Executable { executable, .. }) => Some(executable),
        _ => None,
    }
}

fn find_exec_commands(words: &[Word], find: usize) -> Vec<usize> {
    let mut commands = Vec::new();
    for index in find + 1..words.len() {
        if matches!(words[index].text(), "-exec" | "-execdir") {
            if let Some(command) = executable(words, index + 1) {
                commands.push(command);
            }
        }
    }
    commands
}

fn retry_command(words: &[Word], retry: usize) -> Option<usize> {
    let mut at = retry + 1;
    if words
        .get(at)
        .is_some_and(|word| word.text().starts_with('-'))
    {
        return None;
    }
    if words
        .get(at)
        .is_some_and(|word| word.literal && word.text().chars().all(|ch| ch.is_ascii_digit()))
    {
        at += 1;
    }
    executable(words, at)
}
