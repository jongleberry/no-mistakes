//! Arguments that a command runs as shell. A launcher such as `sudo`, `retry`
//! or `docker exec` can precede the name, so it is looked for at any position.

use super::{Command, Text, Word};

pub(super) fn is_shell(name: &str) -> bool {
    matches!(name, "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh")
}

/// Each script among the arguments of `command`.
pub(super) fn scripts(command: &Command) -> Vec<Text> {
    let mut out = Vec::new();
    if command.prints_arguments() {
        return out;
    }
    let words = &command.words;
    for (index, word) in words.iter().enumerate() {
        let rest = &words[index + 1..];
        match word.base_name() {
            name if is_shell(name) => {
                out.extend(shell_script(rest).map(|(script, _)| quoted(script)));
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
            "ssh" if index > 0 && words[index - 1].base_name() == "vagrant" => {
                out.extend(command_option(rest));
            }
            "ssh" => out.extend(joined(ssh_command(rest))),
            "submodule" => {
                if let Some(at) = rest.iter().position(|word| word.text() == "foreach") {
                    let body = &rest[at + 1..];
                    let flags = body.iter().take_while(|word| word.text().starts_with('-'));
                    out.extend(joined(&body[flags.count()..]));
                }
            }
            _ => {}
        }
    }
    out
}

fn quoted(word: &Word) -> Text {
    word.value.clone()
}

pub(super) fn joined(words: &[Word]) -> Option<Text> {
    (!words.is_empty()).then(|| Text::join(words.iter().map(|word| &word.value)))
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

/// Index of the script file operand passed to a shell without `-c` or `-s`.
pub(super) fn shell_file_operand(args: &[Word]) -> Option<usize> {
    let mut reads_string = false;
    let mut reads_stdin = false;
    let mut no_exec = false;
    let mut index = 0;
    while let Some(word) = args.get(index) {
        let text = word.text();
        if text == "--" || text == "-" {
            return (!reads_string && !reads_stdin && !no_exec && index + 1 < args.len())
                .then_some(index + 1);
        }
        if !text.starts_with(['-', '+']) {
            return (!reads_string && !reads_stdin && !no_exec).then_some(index);
        }
        if matches!(text, "--rcfile" | "--init-file") {
            index += 2;
            continue;
        }
        if !text.starts_with("--") {
            if text.starts_with('-') {
                reads_string |= text.contains('c');
                reads_stdin |= text.contains('s');
                if text.contains('n') {
                    no_exec = true;
                }
            } else if text.contains('n') {
                no_exec = false;
            }
            if text.ends_with(['o', 'O']) {
                if args
                    .get(index + 1)
                    .is_some_and(|opt| opt.text() == "noexec")
                {
                    no_exec = text.starts_with('-');
                }
                index += 1;
            }
        }
        index += 1;
    }
    None
}

pub(super) fn command_option(args: &[Word]) -> Option<Text> {
    const LONG: &str = "--command=";
    for (index, word) in args.iter().enumerate() {
        if word.text().starts_with(LONG) {
            return Some(word.value.slice(LONG.len()..word.text().len()));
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
