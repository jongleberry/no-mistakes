//! Whether a shell command reads its standard input.

use super::super::nested::{
    container_shape_is_read, is_shell, plain_argument_positions, shell_reads_input,
};
use super::super::Word;

/// Unknown launchers pass their standard input through to the shell they run.
/// Docker arguments belong to Docker, while `kubectl exec` forwards input only
/// in interactive mode.
pub(super) fn positional_shell_feeds_input(words: &[Word], executable: Option<usize>) -> bool {
    let executable_name = executable
        .and_then(|index| words.get(index))
        .map(|word| word.base_name());
    if executable_name == Some("xargs") {
        return false;
    }
    let engine_command = executable.is_some_and(|index| {
        words
            .get(index)
            .is_some_and(|word| matches!(word.base_name(), "docker" | "podman"))
            && container_shape_is_read(words, index)
    });
    if engine_command {
        return false;
    }
    let kubectl = executable_name == Some("kubectl");
    let plain_arguments = plain_argument_positions(words);
    words.iter().enumerate().any(|(index, word)| {
        !plain_arguments.contains(&index)
            && is_shell(word.base_name())
            && shell_reads_input(&words[index + 1..])
            && (!kubectl || kubectl_exec_opens_stdin(&words[..index]))
    })
}

fn kubectl_exec_opens_stdin(before_shell: &[Word]) -> bool {
    let Some(exec) = before_shell.iter().position(|word| word.text() == "exec") else {
        return false;
    };
    before_shell[exec + 1..].iter().any(|word| {
        let text = word.text();
        if text == "--stdin" {
            return true;
        }
        if let Some(value) = text.strip_prefix("--stdin=") {
            return !matches!(value, "0" | "f" | "F" | "FALSE" | "false" | "False");
        }
        let Some(cluster) = text.strip_prefix('-').filter(|rest| !rest.starts_with('-')) else {
            return false;
        };
        for flag in cluster.chars() {
            if flag == 'i' {
                return true;
            }
            if matches!(flag, 'c' | 'f' | 'n' | 's') {
                return false;
            }
        }
        false
    })
}
