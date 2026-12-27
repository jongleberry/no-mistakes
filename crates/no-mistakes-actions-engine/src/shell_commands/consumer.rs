//! Whether a command reads its standard input as a shell script or forwards it
//! as arguments via `xargs`.

mod xargs;

use super::nested::{command_option, is_shell, joined, ssh_command};
use super::{stdin, tree, Text, Word};
use crate::launchers::{launcher, Step};
use tree_sitter::Node;
pub(super) use xargs::{is_safe_xargs_flag, push_xargs, XargsTarget};

pub(super) enum Consumer {
    Shell,
    Xargs(XargsTarget),
}

pub(super) fn pipeline_consumer(source: &Text, later: &[Node<'_>]) -> Option<Consumer> {
    if later.iter().any(|stage| feeds_shell(source, *stage, 0)) {
        return Some(Consumer::Shell);
    }
    xargs::xargs_consumer(source, *later.first()?).map(Consumer::Xargs)
}

/// Whether a command under `node` does. `depth` counts `ssh` hosts.
pub(super) fn feeds_shell(source: &Text, node: Node<'_>, depth: usize) -> bool {
    if node.kind() == "heredoc_body" {
        return false;
    }
    if node.kind() == "command" {
        let words = stdin::words(source, node);
        return words.iter().enumerate().any(|(index, word)| {
            let rest = &words[index + 1..];
            match word.base_name() {
                name if is_shell(name) => shell_reads_input(rest),
                "su" | "runuser" => command_option(rest).is_none(),
                "sudo" => sudo_opens_shell(rest),
                "ssh" => ssh_reads_input(rest, depth),
                "stdin" => word.text() == "/dev/stdin",
                _ => false,
            }
        });
    }
    node.named_children(&mut node.walk())
        .any(|child| feeds_shell(source, child, depth))
}

/// A shell reads its input without `-c` and without a script file to run.
pub(super) fn shell_reads_input(args: &[Word]) -> bool {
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

/// `sudo -i` and `sudo -s` without a command start a shell.
fn sudo_opens_shell(args: &[Word]) -> bool {
    let mut shell = false;
    let mut args = args.iter();
    while let Some(word) = args.next() {
        let text = word.text();
        if matches!(text, "--login" | "--shell") {
            shell = true;
        } else if let Some(flags) = text.strip_prefix('-').filter(|f| !f.starts_with('-')) {
            // The first option that takes a value ends the cluster.
            let value = flags.find(|flag| "ughpCDrtURT".contains(flag));
            let switches = &flags[..value.unwrap_or(flags.len())];
            shell |= switches.contains(['i', 's']);
            if value.is_some_and(|at| at + 1 == flags.len()) {
                args.next();
            }
        } else if text.starts_with("--") {
            // `--user deploy`: the value is not the command that `sudo` starts.
            let step = launcher("sudo").map(|sudo| sudo.step(text));
            if matches!(step, Some(Step::Option(2))) {
                args.next();
            }
        } else if !text.contains('=') {
            return false;
        }
    }
    shell
}

fn ssh_reads_input(args: &[Word], depth: usize) -> bool {
    let remote = ssh_command(args);
    let host = args.len().checked_sub(remote.len() + 1).map(|at| &args[at]);
    // A word with a space is a command that the second reading below took for
    // the host.
    if host.is_some_and(|word| word.text().contains(' ')) {
        return false;
    }
    // In `ssh $OPTS -p 22 "$HOST"` the word taken as the host may hold options,
    // so the words after it are read as arguments of `ssh` too.
    let options = host.is_some_and(|word| word.splits) && ssh_reads_input(remote, depth);
    options || remote_reads_input(remote, depth)
}

/// Without a command the remote host starts a shell. With one, ask the same
/// question of each command in it.
fn remote_reads_input(remote: &[Word], depth: usize) -> bool {
    let Some(command) = joined(remote) else {
        return true;
    };
    let Some(tree) = tree(&command.text).filter(|_| depth < 4) else {
        return true;
    };
    feeds_shell(&command, tree.root_node(), depth + 1)
}
