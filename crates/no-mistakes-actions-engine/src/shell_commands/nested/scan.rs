use super::super::{Text, Word};
use super::noexec::shell_noexec;
use super::{is_shell, nested_text, positions, NestedScript};

pub(super) fn scan_shell_position(
    words: &[Word],
    index: usize,
    container: Option<usize>,
    out: &mut Vec<NestedScript>,
) {
    let Some(word) = words.get(index) else {
        return;
    };
    if !is_shell(word.base_name())
        || container.is_some_and(|docker| {
            positions::container_run_suppresses_shell_position(words, docker, index)
        })
    {
        return;
    }
    let rest = &words[index + 1..];
    if !shell_noexec(rest) {
        out.extend(shell_script(rest).map(|(script, _)| quoted(script)));
    }
}

pub(super) fn scan_executable(words: &[Word], index: usize, out: &mut Vec<NestedScript>) {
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
        "submodule" => submodule_foreach(rest, out),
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
    let mut at = 0;
    while let Some(word) = args.get(at) {
        match word.text() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env" => at += 2,
            "--no-pager"
            | "--paginate"
            | "-p"
            | "-P"
            | "--bare"
            | "--no-replace-objects"
            | "--literal-pathspecs"
            | "--glob-pathspecs"
            | "--noglob-pathspecs"
            | "--icase-pathspecs"
            | "--no-optional-locks"
            | "--no-lazy-fetch"
            | "--no-advice" => at += 1,
            text if git_takes_equals(text) => at += 1,
            _ => break,
        }
    }
    if args.get(at).is_none_or(|word| word.text() != "submodule") {
        return;
    }
    submodule_foreach(&args[at + 1..], out);
}

fn git_takes_equals(text: &str) -> bool {
    text.split_once('=').is_some_and(|(name, _)| {
        matches!(
            name,
            "--git-dir"
                | "--work-tree"
                | "--namespace"
                | "--config-env"
                | "--exec-path"
                | "--attr-source"
        )
    })
}

fn submodule_foreach(args: &[Word], out: &mut Vec<NestedScript>) {
    if let Some(at) = args.iter().position(|word| word.text() == "foreach") {
        let command = &args[at + 1..];
        let flags = command
            .iter()
            .take_while(|word| word.text().starts_with('-'));
        out.extend(joined(&command[flags.count()..]));
    }
}

fn quoted(word: &Word) -> NestedScript {
    nested_text(word.value.clone(), std::slice::from_ref(word))
}

pub(in crate::shell_commands) fn joined(words: &[Word]) -> Option<NestedScript> {
    (!words.is_empty())
        .then(|| nested_text(Text::join(words.iter().map(|word| &word.value)), words))
}

/// The operand of `-c` and whether positional arguments follow it, also in a
/// cluster such as `-euo pipefail -c` or `-lc`.
pub(in crate::shell_commands) fn shell_script(args: &[Word]) -> Option<(&Word, bool)> {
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

pub(in crate::shell_commands) fn command_option(args: &[Word]) -> Option<NestedScript> {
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
pub(in crate::shell_commands) fn ssh_command(args: &[Word]) -> &[Word] {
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
