//! Docker command invocation after wrappers and global options.

use super::super::env::command_environment;
use super::globals;
use super::target::DockerTarget;
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use crate::shell_commands::{launcher_command, Command};
use rustc_hash::FxHashMap;

pub(super) enum Invocation {
    None,
    Unknown(usize),
    Docker {
        index: usize,
        docker_index: usize,
        target: DockerTarget,
    },
}

pub(super) fn parse(
    command: &Command,
    script: &str,
    env: &FxHashMap<String, String>,
) -> Invocation {
    if command.prints_arguments() || command.array_literal {
        return Invocation::None;
    }
    let words = &command.words;
    let wrapper_words: Vec<_> = words
        .iter()
        .map(|word| WrapperWord {
            text: word.text(),
            dynamic: !word.literal,
            may_split: false,
        })
        .collect();
    let mut index = match read_wrappers(&wrapper_words) {
        WrapperOutcome::Command(wrapped) => wrapped.command_index,
        WrapperOutcome::NoCommand => return Invocation::None,
        WrapperOutcome::Unread(unread) => {
            let hides_docker = words
                .iter()
                .skip(unread.token_index + 1)
                .any(|word| word.literal && word.base_name() == "docker");
            return if hides_docker {
                Invocation::Unknown(unread.token_index)
            } else {
                Invocation::None
            };
        }
    };
    for _ in 0..4 {
        let Some(word) = words.get(index) else {
            return Invocation::None;
        };
        if !word.literal || !matches!(word.base_name(), "timeout" | "gtimeout") {
            break;
        }
        match launcher_command(words, index, word.base_name()) {
            Some(next) if next != index => index = next,
            _ => {
                let hides_docker = words
                    .iter()
                    .skip(index + 1)
                    .any(|word| word.literal && word.base_name() == "docker");
                return if hides_docker {
                    Invocation::Unknown(index)
                } else {
                    Invocation::None
                };
            }
        }
    }
    if !words
        .get(index)
        .is_some_and(|word| word.literal && word.base_name() == "docker")
    {
        return Invocation::None;
    }
    let docker_index = index;
    index += 1;
    let process_env = command_environment(env, command, script);
    match globals::scan(words, index, script, env, &process_env) {
        Ok(globals) => {
            if globals.help {
                return Invocation::None;
            }
            Invocation::Docker {
                index: globals.index,
                docker_index,
                target: globals.target,
            }
        }
        Err(index) => Invocation::Unknown(index),
    }
}

/// Whether this command may change the persistent default Docker context.
pub(in crate::container_image_policy::workflow::run) fn context_use(
    command: &Command,
    script: &str,
    env: &FxHashMap<String, String>,
) -> bool {
    let Invocation::Docker { index, .. } = parse(command, script, env) else {
        return false;
    };
    command
        .words
        .get(index)
        .is_some_and(|word| word.literal && word.text() == "context")
        && command
            .words
            .get(index + 1)
            .is_some_and(|word| word.literal && word.text() == "use")
}
