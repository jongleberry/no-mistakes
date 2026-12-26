//! Verified positions where a command or one of its launchers starts a program.

use super::super::Word;
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use crate::launchers::{launcher, timeout, Step};

/// The first word of the program reached through transparent command wrappers.
pub(super) fn executable(words: &[Word], start: usize) -> Option<usize> {
    let slice = words.get(start..)?;
    let wrapper_words: Vec<_> = slice
        .iter()
        .map(|word| WrapperWord {
            text: word.text(),
            dynamic: !word.literal,
            may_split: false,
        })
        .collect();
    match read_wrappers(&wrapper_words) {
        WrapperOutcome::Command(wrapped) => Some(start + wrapped.command_index),
        WrapperOutcome::NoCommand | WrapperOutcome::Unread(_) => None,
    }
}

/// The command inside `docker exec` or `podman exec`, if its options are known.
pub(super) fn container_exec(words: &[Word], docker: usize) -> Option<usize> {
    let mut index = docker + 1;
    if words
        .get(index)
        .is_some_and(|word| word.text() == "container")
    {
        index += 1;
    }
    if words.get(index).is_none_or(|word| word.text() != "exec") {
        return None;
    }
    index += 1;
    while let Some(word) = words.get(index) {
        let text = word.text();
        if !text.starts_with('-') || text == "-" {
            break;
        }
        index += exec_option_width(text)?;
    }
    let command = index + 1;
    executable(words, command)
}

fn exec_option_width(text: &str) -> Option<usize> {
    let (body, inline) = text
        .split_once('=')
        .map_or((text, None), |(name, value)| (name, Some(value)));
    if matches!(
        body,
        "-d" | "--detach" | "-i" | "--interactive" | "--privileged" | "-t" | "--tty"
    ) {
        return Some(1);
    }
    if matches!(
        body,
        "--detach-keys" | "-e" | "--env" | "--env-file" | "-u" | "--user" | "-w" | "--workdir"
    ) {
        return Some(if inline.is_some() { 1 } else { 2 });
    }
    let cluster = body
        .strip_prefix('-')
        .filter(|rest| !rest.starts_with('-'))?;
    let mut width = 1;
    for (at, flag) in cluster.char_indices() {
        if matches!(flag, 'd' | 'i' | 't') {
            continue;
        }
        if matches!(flag, 'e' | 'u' | 'w') {
            let attached = at + flag.len_utf8() < cluster.len();
            width = if attached || inline.is_some() { 1 } else { 2 };
            break;
        }
        return None;
    }
    Some(width)
}

/// The command run by `timeout` or `xargs`, skipping the duration of `timeout`.
pub(super) fn launcher_command(words: &[Word], index: usize, name: &str) -> Option<usize> {
    let spec = launcher(name).or_else(|| timeout(name))?;
    let mut at = index + 1;
    while let Some(word) = words.get(at) {
        match spec.step(word.text()) {
            Step::Option(width) => at += width,
            Step::Command => {
                let skip = usize::from(matches!(name, "timeout" | "gtimeout"));
                return executable(words, at + skip);
            }
            Step::Unknown => return None,
        }
    }
    None
}
