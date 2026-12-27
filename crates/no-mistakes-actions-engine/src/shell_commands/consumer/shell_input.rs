//! Whether a shell command reads its standard input.

use super::super::nested::{container_shape_is_read, is_shell};
use super::super::Word;

/// A shell reads its input without `-c` and without a script file to run.
pub(in crate::shell_commands) fn shell_reads_input(args: &[Word]) -> bool {
    let mut from_input = false;
    let mut args = args.iter();
    while let Some(word) = args.next() {
        let text = word.text();
        if text == "-" || text == "--" {
            return args
                .next()
                .is_none_or(|file| from_input || !names_file(file));
        }
        if !text.starts_with(['-', '+']) {
            return from_input || !names_file(word);
        }
        if matches!(text, "--rcfile" | "--init-file") {
            args.next();
        } else if !text.starts_with("--") {
            if text.starts_with('-') && text.contains('c') {
                return false;
            }
            from_input |= text.contains('s');
            if text.ends_with(['o', 'O']) {
                args.next();
            }
        }
    }
    true
}

/// An operand that may expand to options is not known to be a file.
fn names_file(word: &Word) -> bool {
    word.text() != "/dev/stdin" && (word.literal || !word.text().starts_with('$'))
}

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
    words.iter().enumerate().any(|(index, word)| {
        is_shell(word.base_name())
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
