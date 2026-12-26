//! Arguments that a command runs as shell. Only a word in a verified command
//! position, including one reached through a known launcher, can run them.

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

use noexec::shell_noexec;

pub(crate) use file_operand::shell_file_operand;
pub(crate) use mode::invoked_shell_mode;
pub(crate) use positions::{container_exec_with_stdin, executable, launcher_command};

pub(super) fn is_shell(name: &str) -> bool {
    matches!(name, "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh")
}

/// Each script among the arguments of `command`.
pub(super) fn scripts(command: &Command) -> Vec<NestedScript> {
    let mut out = Vec::new();
    if command.prints_arguments() {
        return out;
    }
    if let Some(index) = positions::executable(&command.words, 0) {
        scan_executable(&command.words, index, &mut out);
    }
    out
}

/// The range boundary before which container environment options end.
pub(crate) fn container_environment_position(command: &Command) -> Option<(usize, usize)> {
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
pub(crate) fn container_executable_position(command: &Command) -> Option<(usize, usize)> {
    let docker = positions::executable(&command.words, 0)?;
    let word = command.words.get(docker)?;
    if !matches!(word.base_name(), "docker" | "podman") {
        return None;
    }
    positions::container_executable(&command.words, docker)
}

/// Whether this command executes another command inside a container.
pub(crate) fn container_command_boundary(command: &Command) -> bool {
    container_environment_position(command).is_some()
}

fn scan_executable(words: &[Word], index: usize, out: &mut Vec<NestedScript>) {
    let Some(word) = words.get(index) else {
        return;
    };
    let rest = &words[index + 1..];
    match word.base_name() {
        name if is_shell(name) => {
            if !shell_noexec(rest) {
                out.extend(shell_script(rest).map(|(script, _)| quoted(script)));
            }
        }
        "eval" => {
            let rest = match rest.first() {
                Some(word) if word.text() == "--" => &rest[1..],
                _ => rest,
            };
            out.extend(joined(rest));
        }
        "trap" => {
            let action = rest.iter().find(|word| word.text() != "--");
            let action = action.filter(|word| !word.text().starts_with('-'));
            out.extend(action.map(quoted));
        }
        "su" | "runuser" | "flock" | "script" => out.extend(command_option(rest)),
        // `vagrant ssh -c` takes a command; for `ssh`, `-c` is a cipher.
        "vagrant" if rest.first().is_some_and(|word| word.base_name() == "ssh") => {
            out.extend(command_option(&rest[1..]));
        }
        "ssh" => out.extend(joined(ssh_command(rest))),
        "git" => git_foreach(rest, out),
        "docker" | "podman" => match positions::container_nested(words, index) {
            Some(positions::ContainerNested::Executable { executable, .. }) => {
                scan_executable(words, executable, out);
            }
            Some(positions::ContainerNested::ShellArguments { start }) => {
                out.extend(shell_script(&words[start..]).map(|(script, _)| quoted(script)));
            }
            None => {}
        },
        "timeout" | "gtimeout" | "xargs" => {
            if let Some(command) = positions::launcher_command(words, index, word.base_name()) {
                scan_executable(words, command, out);
            }
        }
        _ => {}
    }
}

fn git_foreach(args: &[Word], out: &mut Vec<NestedScript>) {
    if args.first().is_none_or(|word| word.text() != "submodule") {
        return;
    }
    let body = &args[1..];
    if let Some(at) = body.iter().position(|word| word.text() == "foreach") {
        let command = &body[at + 1..];
        let flags = command
            .iter()
            .take_while(|word| word.text().starts_with('-'));
        out.extend(joined(&command[flags.count()..]));
    }
}

fn quoted(word: &Word) -> NestedScript {
    nested_text(word.value.clone(), std::slice::from_ref(word))
}

pub(super) fn joined(words: &[Word]) -> Option<NestedScript> {
    (!words.is_empty())
        .then(|| nested_text(Text::join(words.iter().map(|word| &word.value)), words))
}

/// The operand of `-c` and whether positional arguments follow it, also in a
/// cluster such as `-euo pipefail -c` or `-lc`.
pub(super) fn shell_script(args: &[Word]) -> Option<(&Word, bool)> {
    let mut reads_string = false;
    let mut args = args.iter();
    while let Some(word) = args.next() {
        let text = word.text();
        if text == "--" {
            let script = args.next().filter(|_| reads_string)?;
            return Some((script, args.next().is_some()));
        }
        if !text.starts_with(['-', '+']) || text.len() == 1 {
            return reads_string.then(|| (word, args.next().is_some()));
        }
        if !text.starts_with("--") {
            reads_string |= text.starts_with('-') && text.contains('c');
            if text.ends_with(['o', 'O']) {
                args.next();
            }
        }
    }
    None
}

pub(super) fn command_option(args: &[Word]) -> Option<NestedScript> {
    const LONG: &str = "--command=";
    for (index, word) in args.iter().enumerate() {
        if word.text().starts_with(LONG) {
            return Some(nested_text(
                word.value.slice(LONG.len()..word.text().len()),
                std::slice::from_ref(word),
            ));
        }
        let short = word.text().starts_with('-') && !word.text().starts_with("--");
        if word.text() == "--command" || (short && word.text().ends_with('c')) {
            return args.get(index + 1).map(quoted);
        }
    }
    None
}

/// The words after the `ssh` options and host.
pub(super) fn ssh_command(args: &[Word]) -> &[Word] {
    let mut index = 0;
    while let Some(word) = args.get(index) {
        let Some(flags) = word.text().strip_prefix('-') else {
            break;
        };
        // In a cluster such as `-qi` the first letter that needs a value takes
        // the rest of the word, or the next word when it is the last letter.
        let value = flags.find(|flag| "BbcDEeFIiJLlmOoPpQRSWw".contains(flag));
        let takes_value = value.is_some_and(|at| at + 1 == flags.len());
        index += 1 + usize::from(takes_value);
    }
    args.get(index + 1..).unwrap_or(&[])
}
