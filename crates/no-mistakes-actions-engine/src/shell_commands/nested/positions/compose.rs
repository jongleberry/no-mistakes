//! Command positions in `docker compose exec` and `docker compose run`.

use super::executable;
use crate::shell_commands::Word;

pub(in crate::shell_commands::nested) fn compose_command(
    words: &[Word],
    docker: usize,
) -> Option<usize> {
    let mut index = docker + 1;
    while words
        .get(index)
        .is_some_and(|word| word.text().starts_with('-') && word.text() != "-")
    {
        index += compose_width(words.get(index)?.text(), docker_global_width)?;
    }
    if words.get(index)?.text() != "compose" {
        return None;
    }
    index += 1;
    while words
        .get(index)
        .is_some_and(|word| word.text().starts_with('-') && word.text() != "-")
    {
        index += compose_width(words.get(index)?.text(), compose_global_width)?;
    }
    let run = match words.get(index).map(Word::text) {
        Some("exec") => false,
        Some("run") => true,
        _ => return None,
    };
    index += 1;
    let mut overridden_entrypoint = false;
    while words
        .get(index)
        .is_some_and(|word| word.text().starts_with('-') && word.text() != "-")
    {
        let text = words.get(index)?.text();
        if text.split('=').next() == Some("--entrypoint") {
            overridden_entrypoint = run;
        }
        index += compose_width(text, |text| compose_command_width(text, run))?;
    }
    if overridden_entrypoint {
        return None;
    }
    executable(words, index + 1)
}

fn compose_width(text: &str, width: impl Fn(&str) -> Option<usize>) -> Option<usize> {
    width(text.split('=').next().unwrap_or(text)).map(|width| {
        if width == 2 && text.contains('=') {
            1
        } else {
            width
        }
    })
}

fn docker_global_width(text: &str) -> Option<usize> {
    match text {
        "-D" | "--debug" | "--help" | "-v" | "--version" | "--tls" | "--tlsverify" => Some(1),
        "-H" | "--host" | "--config" | "--context" | "--log-level" | "--tlscacert"
        | "--tlscert" | "--tlskey" => Some(2),
        _ => None,
    }
}

fn compose_global_width(text: &str) -> Option<usize> {
    match text {
        "--compatibility" | "--dry-run" | "--no-ansi" => Some(1),
        "--ansi"
        | "--env-file"
        | "-f"
        | "--file"
        | "--parallel"
        | "--profile"
        | "--progress"
        | "--project-directory"
        | "-p"
        | "--project-name" => Some(2),
        _ => None,
    }
}

fn compose_command_width(text: &str, run: bool) -> Option<usize> {
    let value = if run {
        matches!(
            text,
            "--entrypoint"
                | "-e"
                | "--env"
                | "--env-file"
                | "--label"
                | "--name"
                | "--network"
                | "--pull"
                | "-p"
                | "--publish"
                | "-u"
                | "--user"
                | "-v"
                | "--volume"
                | "-w"
                | "--workdir"
        )
    } else {
        matches!(
            text,
            "-e" | "--env" | "--env-file" | "--index" | "-u" | "--user" | "-w" | "--workdir"
        )
    };
    if value {
        return Some(2);
    }
    let flag = if run {
        matches!(
            text,
            "--build"
                | "-d"
                | "--detach"
                | "-i"
                | "--interactive"
                | "--no-deps"
                | "--no-TTY"
                | "-T"
                | "--quiet-pull"
                | "--remove-orphans"
                | "--rm"
                | "--service-ports"
                | "-t"
                | "--tty"
                | "--use-aliases"
                | "--dry-run"
        )
    } else {
        matches!(
            text,
            "-d" | "--detach"
                | "--dry-run"
                | "-i"
                | "--interactive"
                | "--no-TTY"
                | "-T"
                | "--privileged"
                | "-t"
                | "--tty"
        )
    };
    flag.then_some(1)
}
