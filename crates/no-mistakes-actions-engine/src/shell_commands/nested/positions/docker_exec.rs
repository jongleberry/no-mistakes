//! Option parsing for the command run by `docker exec`.

use super::docker::subcommand;
use super::executable;
use crate::shell_commands::Word;

pub(super) struct ContainerExec {
    pub(super) start: usize,
    pub(super) executable: usize,
    pub(super) stdin: bool,
}

pub(super) fn container_exec_details(words: &[Word], docker: usize) -> Option<ContainerExec> {
    let mut index = subcommand(words, docker, "exec")? + 1;
    let mut stdin = false;
    while let Some(word) = words.get(index) {
        let text = word.text();
        if !text.starts_with('-') || text == "-" {
            break;
        }
        if text == "--" {
            index += 1;
            break;
        }
        if text == "--help" {
            return None;
        }
        stdin |= exec_opens_stdin(text);
        index += exec_option_width(text)?;
    }
    let start = index + 1;
    executable(words, start).map(|executable| ContainerExec {
        start,
        executable,
        stdin,
    })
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
