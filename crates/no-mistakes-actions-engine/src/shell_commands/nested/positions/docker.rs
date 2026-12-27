//! Verified command positions inside Docker and Podman containers.

use super::super::noexec::shell_noexec;
use super::docker_exec::container_exec_details;
use super::executable;
use crate::shell_commands::{docker_run, Word};

pub enum ContainerNested {
    Executable { start: usize, executable: usize },
    ShellArguments { start: usize },
}

pub enum ContainerStdinCommand {
    Executable(usize),
    ShellEntrypoint,
}

/// The command inside `docker exec`/`podman exec` or `docker run`, if known.
pub fn container_nested(words: &[Word], docker: usize) -> Option<ContainerNested> {
    if let Some(exec) = container_exec_details(words, docker) {
        return Some(ContainerNested::Executable {
            start: exec.start,
            executable: exec.executable,
        });
    }
    container_run_nested(words, docker)
}

/// The first word and verified executable of a command inside a container.
pub fn container_executable(words: &[Word], docker: usize) -> Option<(usize, usize)> {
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
pub fn container_run_image(words: &[Word], docker: usize) -> Option<usize> {
    scan_run(words, docker).map(|scan| scan.image)
}

/// Whether a positional shell word is only an argument of a `docker run`
/// command whose entrypoint is verified not to be a shell. An unreadable
/// option shape does not suppress the word: main read that shell position.
pub fn container_run_suppresses_shell_position(
    words: &[Word],
    docker: usize,
    shell: usize,
) -> bool {
    if subcommand(words, docker, "run").is_none() {
        return false;
    }
    match scan_run_result(words, docker) {
        Err(_) => false,
        Ok(scan) => {
            shell > scan.image
                && scan.entrypoint.as_deref().is_some_and(|entrypoint| {
                    !entrypoint.is_empty() && !entrypoint_is_shell(entrypoint)
                })
        }
    }
}

fn scan_run(words: &[Word], docker: usize) -> Option<docker_run::RunOptions> {
    scan_run_result(words, docker).ok()
}

fn scan_run_result(words: &[Word], docker: usize) -> Result<docker_run::RunOptions, usize> {
    let index = subcommand(words, docker, "run").ok_or(docker)?;
    let shape = |word: &Word| {
        if word.literal || !word.may_split() {
            Ok(Some(word.text().to_owned()))
        } else {
            Err(())
        }
    };
    let scan = docker_run::scan_options(words, index + 1, shape)?;
    if scan.help {
        Err(index)
    } else {
        Ok(scan)
    }
}

/// The command inside `docker exec -i`, which forwards standard input.
pub fn container_exec_with_stdin(words: &[Word], docker: usize) -> Option<usize> {
    container_exec_details(words, docker).and_then(|exec| exec.stdin.then_some(exec.executable))
}

/// The command inside an interactive container execution or run.
pub fn container_command_with_stdin(
    words: &[Word],
    docker: usize,
) -> Option<ContainerStdinCommand> {
    if let Some(executable) = container_exec_with_stdin(words, docker) {
        return Some(ContainerStdinCommand::Executable(executable));
    }
    let scan = scan_run(words, docker)?;
    if !scan.stdin {
        return None;
    }
    match container_run_nested(words, docker)? {
        ContainerNested::Executable { executable, .. } => {
            Some(ContainerStdinCommand::Executable(executable))
        }
        ContainerNested::ShellArguments { start }
            if shell_entrypoint_reads_stdin(&words[start..]) =>
        {
            Some(ContainerStdinCommand::ShellEntrypoint)
        }
        ContainerNested::ShellArguments { .. } => None,
    }
}

fn shell_entrypoint_reads_stdin(args: &[Word]) -> bool {
    !shell_noexec(args) && crate::shell_commands::nested::shell_reads_input(args)
}

/// Whether a `run` or `exec` command's option shape is read well enough for
/// Docker's own execution and standard-input rules to decide positional words.
pub fn container_shape_is_read(words: &[Word], docker: usize) -> bool {
    container_exec_details(words, docker).is_some() || scan_run_result(words, docker).is_ok()
}

pub(super) fn subcommand(words: &[Word], docker: usize, name: &str) -> Option<usize> {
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
