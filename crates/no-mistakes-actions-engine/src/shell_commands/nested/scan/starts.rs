//! Positions where a launcher in the same simple command starts another command.

use std::collections::HashSet;

use super::super::super::Word;
use super::super::positions;
use super::git::submodule_index_after_git;

/// Command positions established by launchers whose shape is readable. Word
/// zero is the command position of the simple command itself.
pub(in crate::shell_commands) fn command_start_positions(words: &[Word]) -> HashSet<usize> {
    let mut out = HashSet::new();
    let mut pending = (!words.is_empty())
        .then_some(0)
        .into_iter()
        .collect::<Vec<_>>();
    while let Some(start) = pending.pop() {
        if start >= words.len() || !out.insert(start) {
            continue;
        }
        if positions::executable(words, start).is_some_and(|executable| executable != start) {
            if let Some(executable) = positions::executable(words, start) {
                pending.push(executable);
            }
        }
        let Some(word) = words.get(start) else {
            continue;
        };
        match word.base_name() {
            "retry" => pending.extend(retry_command(words, start)),
            "sshpass" => pending.extend(sshpass_command(words, start)),
            "find" => pending.extend(find_exec_commands(words, start)),
            "kubectl" => pending.extend(kubectl_exec_command(words, start)),
            "git" => pending.extend(git_submodule_position(words, start)),
            "docker" | "podman" => {
                if let Some(positions::ContainerNested::Executable { executable, .. }) =
                    positions::container_nested(words, start)
                {
                    pending.push(executable);
                }
                pending.extend(compose_exec_command(words, start));
            }
            "timeout" | "gtimeout" | "xargs" => {
                pending.extend(positions::launcher_command(words, start, word.base_name()));
            }
            _ => {}
        }
    }
    out
}

fn retry_command(words: &[Word], start: usize) -> Option<usize> {
    let mut at = start + 1;
    while let Some(word) = words.get(at) {
        let text = word.text();
        if text == "--" {
            return Some(at + 1).filter(|command| *command < words.len());
        }
        if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Some(at + 1).filter(|command| *command < words.len());
        }
        match text {
            "-t" | "--times" | "-d" | "--delay" => at += 2,
            "-v" | "--verbose" => at += 1,
            _ => return None,
        }
    }
    None
}

fn sshpass_command(words: &[Word], start: usize) -> Option<usize> {
    let mut at = start + 1;
    while let Some(word) = words.get(at) {
        let text = word.text();
        if text == "--" {
            at += 1;
            break;
        }
        match text {
            "-e" | "-v" => at += 1,
            "-p" | "-f" | "-d" | "-P" => at += 2,
            text if attached_sshpass_value(text) => at += 1,
            text if text.starts_with('-') => return None,
            _ => break,
        }
    }
    (at < words.len()).then_some(at)
}

fn attached_sshpass_value(text: &str) -> bool {
    ["-p", "-f", "-d", "-P"]
        .into_iter()
        .any(|flag| text.starts_with(flag) && text.len() > flag.len())
}

fn find_exec_commands(words: &[Word], start: usize) -> Vec<usize> {
    words[start + 1..]
        .iter()
        .enumerate()
        .filter_map(|(at, word)| {
            matches!(word.text(), "-exec" | "-execdir").then_some(start + at + 2)
        })
        .filter(|command| *command < words.len())
        .collect()
}

fn kubectl_exec_command(words: &[Word], start: usize) -> Option<usize> {
    if words
        .get(start + 1)
        .is_none_or(|word| word.text() != "exec")
    {
        return None;
    }
    words[start + 2..]
        .iter()
        .position(|word| word.text() == "--")
        .map(|at| start + at + 3)
        .filter(|command| *command < words.len())
}

fn compose_exec_command(words: &[Word], docker: usize) -> Option<usize> {
    if words
        .get(docker + 1)
        .is_none_or(|word| word.text() != "compose")
    {
        return None;
    }
    let mut at = docker + 2;
    while let Some(word) = words.get(at) {
        if word.text() == "exec" {
            break;
        }
        at += compose_global_width(word.text())?;
    }
    if words.get(at).is_none_or(|word| word.text() != "exec") {
        return None;
    }
    at += 1;
    while let Some(word) = words.get(at) {
        if word.text() == "--" {
            at += 1;
            break;
        }
        if !word.text().starts_with('-') {
            break;
        }
        at += compose_exec_width(word.text())?;
    }
    let service = at;
    (service + 1 < words.len()).then_some(service + 1)
}

fn compose_global_width(text: &str) -> Option<usize> {
    let (body, inline) = text
        .split_once('=')
        .map_or((text, None), |(name, value)| (name, Some(value)));
    if matches!(
        body,
        "--ansi" | "--no-ansi" | "--compatibility" | "--dry-run"
    ) {
        return Some(1);
    }
    if matches!(
        body,
        "-f" | "--file" | "-p" | "--project-name" | "--profile" | "--env-file"
    ) {
        return Some(if inline.is_some() { 1 } else { 2 });
    }
    None
}

fn compose_exec_width(text: &str) -> Option<usize> {
    let (body, inline) = text
        .split_once('=')
        .map_or((text, None), |(name, value)| (name, Some(value)));
    if matches!(
        body,
        "-d" | "--detach"
            | "-i"
            | "--interactive"
            | "-t"
            | "--tty"
            | "-T"
            | "--no-TTY"
            | "--privileged"
    ) {
        return Some(1);
    }
    if matches!(
        body,
        "-e" | "--env" | "--env-file" | "-u" | "--user" | "-w" | "--workdir" | "--index"
    ) {
        return Some(if inline.is_some() { 1 } else { 2 });
    }
    None
}

fn git_submodule_position(words: &[Word], git: usize) -> Option<usize> {
    submodule_index_after_git(&words[git + 1..]).map(|at| git + at + 1)
}
