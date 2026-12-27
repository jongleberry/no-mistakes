//! Shell-consuming commands found behind launchers their shape does not verify.

use super::super::nested::plain_argument_positions;
use super::super::Word;
use super::{command_option, ssh_reads_input, sudo_opens_shell};

/// Unknown launchers pass input to the shell-consuming command they run.
pub(super) fn positional_command_feeds_input(
    words: &[Word],
    executable: Option<usize>,
    depth: usize,
) -> bool {
    let plain_arguments = plain_argument_positions(words);
    words.iter().enumerate().any(|(index, word)| {
        if executable == Some(index) || plain_arguments.contains(&index) {
            return false;
        }
        let rest = &words[index + 1..];
        match word.base_name() {
            "su" | "runuser" => command_option(rest).is_none(),
            "sudo" => sudo_opens_shell(rest),
            "ssh" => ssh_reads_input(rest, depth),
            "vagrant" if rest.first().is_some_and(|word| word.base_name() == "ssh") => {
                ssh_reads_input(&rest[1..], depth)
            }
            "." | "source" => rest.first().is_some_and(|word| word.text() == "/dev/stdin"),
            _ => false,
        }
    })
}
