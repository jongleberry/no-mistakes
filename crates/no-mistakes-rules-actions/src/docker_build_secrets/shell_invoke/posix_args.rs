//! What `bash` and the other POSIX shells run for their arguments.

use super::super::shell_args::unquote;
use super::ShellInvocation;

pub(super) fn parse_posix_shell_args<'a>(
    args: &'a [(&'a str, usize)],
) -> Option<ShellInvocation<'a>> {
    let mut i = 0;
    let mut inline_cmd = false;
    let mut stop_opts = false;
    while i < args.len() {
        let (raw, row) = args[i];
        let word = unquote(raw);
        if !stop_opts && matches!(word, "--" | "-") {
            stop_opts = true;
            i += 1;
            continue;
        }
        if !stop_opts && matches!(word, "--rcfile" | "--init-file") {
            i += 2;
            continue;
        }
        if !stop_opts && word.starts_with("--") {
            i += 1;
            continue;
        }
        if !stop_opts && word.len() > 1 && (word.starts_with('-') || word.starts_with('+')) {
            let flags = &word[1..];
            if word.starts_with('-') && flags.contains('c') {
                inline_cmd = true;
            }
            i += if flags.ends_with('o') || flags.ends_with('O') {
                2
            } else {
                1
            };
            continue;
        }
        if inline_cmd {
            return Some(ShellInvocation::InlineCommand { source: word, row });
        }
        return Some(ShellInvocation::Script {
            token: word,
            index: i + 1,
            sourced: false,
        });
    }
    None
}
