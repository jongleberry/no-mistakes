//! Verified positions where a command or one of its launchers starts a program.

use super::super::{docker_run, Word};
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use crate::launchers::{launcher, timeout, Step};

/// The first word of the program reached through transparent command wrappers.
pub(crate) fn executable(words: &[Word], start: usize) -> Option<usize> {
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

/// The command inside `docker run`, if its options and image are known.
pub(crate) fn container_run(words: &[Word], docker: usize) -> Option<usize> {
    let image = container_run_image(words, docker)?;
    executable(words, image + 1)
}

/// The image operand of `docker run`, if its options are known.
pub(crate) fn container_run_image(words: &[Word], docker: usize) -> Option<usize> {
    let index = subcommand(words, docker, "run")?;
    let literal = |word: &Word| {
        if word.literal {
            Ok(Some(word.text().to_owned()))
        } else {
            Err(())
        }
    };
    docker_run::scan_options(words, index + 1, literal)
        .ok()
        .map(|(image, _)| image)
}

/// The command inside `docker exec` or `podman exec`, if its options are known.
pub(crate) fn container_exec(words: &[Word], docker: usize) -> Option<usize> {
    container_exec_details(words, docker).map(|(command, _)| command)
}

/// The command inside `docker exec -i`, which forwards standard input.
pub(crate) fn container_exec_with_stdin(words: &[Word], docker: usize) -> Option<usize> {
    container_exec_details(words, docker).and_then(|(command, stdin)| stdin.then_some(command))
}

fn container_exec_details(words: &[Word], docker: usize) -> Option<(usize, bool)> {
    let mut index = subcommand(words, docker, "exec")? + 1;
    let mut stdin = false;
    while let Some(word) = words.get(index) {
        let text = word.text();
        if !text.starts_with('-') || text == "-" {
            break;
        }
        stdin |= exec_opens_stdin(text);
        index += exec_option_width(text)?;
    }
    let command = index + 1;
    executable(words, command).map(|command| (command, stdin))
}

fn subcommand(words: &[Word], docker: usize, name: &str) -> Option<usize> {
    let mut index = docker + 1;
    while words
        .get(index)
        .is_some_and(|word| word.text().starts_with('-') && word.text() != "-")
    {
        index += docker_global_width(words.get(index)?.text())?;
    }
    if words
        .get(index)
        .is_some_and(|word| word.text() == "container")
    {
        index += 1;
    }
    if words.get(index).is_none_or(|word| word.text() != name) {
        return None;
    }
    Some(index)
}

fn docker_global_width(text: &str) -> Option<usize> {
    let (body, inline) = text
        .split_once('=')
        .map_or((text, None), |(name, value)| (name, Some(value)));
    if matches!(
        body,
        "-D" | "--debug" | "--help" | "-v" | "--version" | "--tls" | "--tlsverify"
    ) {
        return Some(1);
    }
    if matches!(
        body,
        "-H" | "--host"
            | "--config"
            | "--context"
            | "--log-level"
            | "--tlscacert"
            | "--tlscert"
            | "--tlskey"
    ) {
        return Some(if inline.is_some() { 1 } else { 2 });
    }
    None
}

fn exec_opens_stdin(text: &str) -> bool {
    let (body, inline) = text
        .split_once('=')
        .map_or((text, None), |(name, value)| (name, Some(value)));
    if body == "--interactive" {
        return !matches!(inline, Some("0" | "f" | "F" | "FALSE" | "false" | "False"));
    }
    let Some(cluster) = body.strip_prefix('-').filter(|rest| !rest.starts_with('-')) else {
        return false;
    };
    for flag in cluster.chars() {
        if flag == 'i' {
            return true;
        }
        if matches!(flag, 'e' | 'u' | 'w') {
            return false;
        }
    }
    false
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
pub(crate) fn launcher_command(words: &[Word], index: usize, name: &str) -> Option<usize> {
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
