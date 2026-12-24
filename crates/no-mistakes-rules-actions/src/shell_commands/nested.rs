//! Arguments that a command runs as shell. A launcher such as `sudo`, `retry`
//! or `docker exec` can precede the name, so it is looked for at any position.

use super::{Command, Word};

pub(super) fn is_shell(name: &str) -> bool {
    matches!(name, "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh")
}

/// Each script and the offset its own offsets start from.
pub(super) fn scripts(command: &Command) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    if command.prints_arguments() {
        return out;
    }
    let words = &command.words;
    for (index, word) in words.iter().enumerate() {
        let rest = &words[index + 1..];
        match word.base_name() {
            name if is_shell(name) => out.extend(shell_script(rest).map(quoted)),
            "eval" => out.extend(joined(rest)),
            "trap" => {
                let action = rest.iter().find(|word| word.text != "--");
                let action = action.filter(|word| !word.text.starts_with('-'));
                out.extend(action.map(quoted));
            }
            "su" | "runuser" | "flock" | "script" => out.extend(command_option(rest)),
            "ssh" => out.extend(joined(ssh_command(rest))),
            "submodule" => {
                if let Some(at) = rest.iter().position(|word| word.text == "foreach") {
                    let body = &rest[at + 1..];
                    let flags = body.iter().take_while(|word| word.text.starts_with('-'));
                    out.extend(joined(&body[flags.count()..]));
                }
            }
            _ => {}
        }
    }
    out
}

fn quoted(word: &Word) -> (String, usize) {
    (word.text.clone(), word.offset)
}

/// `eval` and `ssh` join their arguments with spaces and read the result.
fn joined(words: &[Word]) -> Option<(String, usize)> {
    let texts: Vec<_> = words.iter().map(|word| word.text.as_str()).collect();
    Some((texts.join(" "), words.first()?.offset))
}

/// The operand of `-c`, also in a cluster such as `-euo pipefail -c` or `-lc`.
pub(super) fn shell_script(args: &[Word]) -> Option<&Word> {
    let mut reads_string = false;
    let mut args = args.iter();
    while let Some(word) = args.next() {
        let text = word.text.as_str();
        if text == "--" {
            return args.next().filter(|_| reads_string);
        }
        if !text.starts_with(['-', '+']) || text.len() == 1 {
            return Some(word).filter(|_| reads_string);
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

pub(super) fn command_option(args: &[Word]) -> Option<(String, usize)> {
    for (index, word) in args.iter().enumerate() {
        if let Some(value) = word.text.strip_prefix("--command=") {
            return Some((value.to_owned(), word.offset));
        }
        let short = word.text.starts_with('-') && !word.text.starts_with("--");
        if word.text == "--command" || (short && word.text.ends_with('c')) {
            return args.get(index + 1).map(quoted);
        }
    }
    None
}

/// The words after the `ssh` options and host.
pub(super) fn ssh_command(args: &[Word]) -> &[Word] {
    let mut index = 0;
    while let Some(word) = args.get(index) {
        let Some(flags) = word.text.strip_prefix('-') else {
            break;
        };
        // A value written apart from its option takes the next word.
        let takes_value = flags.len() == 1 && "BbcDEeFIiJLlmOoPpQRSWw".contains(flags);
        index += 1 + usize::from(takes_value);
    }
    args.get(index + 1..).unwrap_or(&[])
}
