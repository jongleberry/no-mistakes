use super::super::super::Word;
use super::super::noexec::shell_noexec;
use super::super::{is_shell, positions, NestedScript};
use super::git::submodule_index_after_git;
use super::{command_option, joined, quoted, shell_script, ssh_command};

/// Command-running words keep their established any-position reach; verified
/// recursion scans container entrypoints and executable positions.
pub(in crate::shell_commands) fn scan_command_position(
    words: &[Word],
    index: usize,
    container: Option<usize>,
    out: &mut Vec<NestedScript>,
    plain_argument: bool,
) {
    let Some(word) = words.get(index) else {
        return;
    };
    let rest = &words[index + 1..];
    if plain_argument {
        return;
    }
    match word.base_name() {
        name if is_shell(name) => {
            if container.is_some_and(|docker| {
                positions::container_run_suppresses_shell_position(words, docker, index)
            }) {
                return;
            }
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
        "submodule" => submodule_foreach(rest, out),
        _ => {}
    }
}

pub(in crate::shell_commands) fn scan_executable(
    words: &[Word],
    index: usize,
    out: &mut Vec<NestedScript>,
) {
    scan_command_position(words, index, None, out, false);
    let Some(word) = words.get(index) else {
        return;
    };
    match word.base_name() {
        "git" => git_foreach(&words[index + 1..], out),
        "docker" | "podman" => match positions::container_nested(words, index) {
            Some(positions::ContainerNested::Executable { executable, .. }) => {
                scan_executable(words, executable, out);
            }
            Some(positions::ContainerNested::ShellArguments { start })
                if !shell_noexec(&words[start..]) =>
            {
                out.extend(shell_script(&words[start..]).map(|(script, _)| quoted(script)));
            }
            Some(positions::ContainerNested::ShellArguments { .. }) => {}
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
    let Some(at) = submodule_index_after_git(args) else {
        return;
    };
    submodule_foreach(&args[at + 1..], out);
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
