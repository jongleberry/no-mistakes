//! Docker command invocation after wrappers and global options.

use super::super::env::command_environment;
use super::globals;
use super::target::DockerTarget;
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use crate::shell_commands::{launcher_command, Command, MaskedGitHubExpressions, Word};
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
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Invocation {
    if command.prints_arguments() || command.array_literal {
        return Invocation::None;
    }
    let words = &command.words;
    // Resolve only a single executable word. Do not reinterpret an expansion
    // containing arguments as shell syntax.
    let docker = words
        .first()
        .filter(|word| !word.literal)
        .is_some_and(|word| {
            super::super::env::resolve_shell(word.text(), env).is_ok_and(|value| value == "docker")
        });
    let wrapper_words: Vec<_> = words
        .iter()
        .enumerate()
        .map(|(i, word)| WrapperWord {
            text: if i == 0 && docker {
                "docker"
            } else {
                word.text()
            },
            dynamic: !word.literal && !(i == 0 && docker),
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
    if !(docker && index == 0)
        && !words
            .get(index)
            .is_some_and(|word| word.literal && word.base_name() == "docker")
    {
        return Invocation::None;
    }
    let docker_index = index;
    index += 1;
    let process_env = command_environment(env, command, script.original());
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
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> bool {
    match parse(command, script, env) {
        Invocation::Docker { index, .. } => possible_context_use(&command.words, index),
        Invocation::Unknown(index) => unknown_context_use(&command.words, index),
        Invocation::None => false,
    }
}

fn unknown_context_use(words: &[Word], index: usize) -> bool {
    words.get(index..).is_some_and(|rest| {
        rest.iter().enumerate().any(|(at, word)| {
            let next = rest.get(at + 1);
            if !word.literal {
                return word.may_split()
                    || next.is_some_and(|next| !next.literal || next.text() == "use");
            }
            word.text() == "context"
                && next.is_some_and(|next| !next.literal || next.text() == "use")
        })
    })
}

fn possible_context_use(words: &[Word], index: usize) -> bool {
    let Some(first) = words.get(index) else {
        return false;
    };
    if !first.literal {
        return first.may_split()
            || words
                .get(index + 1)
                .is_some_and(|second| !second.literal || second.text() == "use");
    }
    if first.text() != "context" {
        return false;
    }
    let Some(second) = words.get(index + 1) else {
        return false;
    };
    !second.literal || second.text() == "use"
}
