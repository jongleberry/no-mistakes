//! Verified command positions inside Docker and Podman containers.

use super::executable;
use crate::shell_commands::{docker_run, Word};

pub(crate) enum ContainerNested {
    Executable { start: usize, executable: usize },
    ShellArguments { start: usize },
}

struct ContainerExec {
    start: usize,
    executable: usize,
    stdin: bool,
}

/// The command inside `docker exec`/`podman exec` or `docker run`, if known.
pub(crate) fn container_nested(words: &[Word], docker: usize) -> Option<ContainerNested> {
    if let Some(exec) = container_exec_details(words, docker) {
        return Some(ContainerNested::Executable {
            start: exec.start,
            executable: exec.executable,
        });
    }
    container_run_nested(words, docker)
}

/// The first word and verified executable of a command inside a container.
pub(crate) fn container_executable(words: &[Word], docker: usize) -> Option<(usize, usize)> {
    match container_nested(words, docker) {
        Some(ContainerNested::Executable { start, executable }) => Some((start, executable)),
        _ => None,
    }
}

fn container_run_nested(words: &[Word], docker: usize) -> Option<ContainerNested> {
    let scan = scan_run(words, docker)?;
    let start = scan.image + 1;
    match scan.entrypoint.as_deref() {
        None | Some("") => executable(words, start)
            .map(|executable| ContainerNested::Executable { start, executable }),
        Some(entrypoint) if entrypoint_is_shell(entrypoint) => {
            Some(ContainerNested::ShellArguments { start })
        }
        Some(_) => None,
    }
}

fn entrypoint_is_shell(entrypoint: &str) -> bool {
    let base = entrypoint.rsplit('/').next().unwrap_or(entrypoint);
    super::super::is_shell(base)
}

/// The image operand of `docker run`, if its options are known.
pub(crate) fn container_run_image(words: &[Word], docker: usize) -> Option<usize> {
    scan_run(words, docker).map(|scan| scan.image)
}

fn scan_run(words: &[Word], docker: usize) -> Option<docker_run::RunOptions> {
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
        .filter(|scan| !scan.help)
}

/// The command inside `docker exec -i`, which forwards standard input.
pub(crate) fn container_exec_with_stdin(words: &[Word], docker: usize) -> Option<usize> {
    container_exec_details(words, docker).and_then(|exec| exec.stdin.then_some(exec.executable))
}

fn container_exec_details(words: &[Word], docker: usize) -> Option<ContainerExec> {
    let mut index = subcommand(words, docker, "exec")? + 1;
    let mut stdin = false;
    while let Some(word) = words.get(index) {
        let text = word.text();
        if !text.starts_with('-') || text == "-" {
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
