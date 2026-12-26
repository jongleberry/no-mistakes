//! Shared reader for command wrappers (`env`, `sudo`, `nohup`, `exec`, `time`,
//! `command`, `builtin`, `noglob`).

mod env_effects;
mod step;

use super::{launcher, Launcher};
use env_effects::is_dynamic_text;
pub use env_effects::{env_assignment_name, env_split_string, EnvEffect};
pub use step::is_wrapper_or_shell_target;
use step::{
    can_assign_here, handle_env_split, handle_option, is_unread_dynamic, unread, wrapper_kind,
    StepResult,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderStep {
    Path(String),
    Unknown,
}

#[derive(Clone, Copy, Debug)]
pub struct WrapperWord<'a> {
    pub text: &'a str,
    pub dynamic: bool,
    pub may_split: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct WrappedCommand {
    pub command_index: usize,
    pub folders: Vec<FolderStep>,
    pub env_effects: Vec<EnvEffect>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct UnreadWrapper<'a> {
    pub wrapper: &'static str,
    pub token: &'a str,
    pub token_index: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum WrapperOutcome<'a> {
    Command(WrappedCommand),
    /// A lookup such as `command -v` runs no command.
    NoCommand,
    Unread(UnreadWrapper<'a>),
}

/// Skip recognized leading command wrappers, collecting directory changes and
/// environment mutations in execution order.
pub fn read_wrappers<'a>(words: &[WrapperWord<'a>]) -> WrapperOutcome<'a> {
    let mut index = 0;
    let mut folders = Vec::new();
    let mut env_effects = Vec::new();
    while let Some(head) = words.get(index) {
        if head.dynamic {
            break;
        }
        let raw = unquote(head.text);
        let Some((name, allow_assignments)) = wrapper_kind(raw, basename(raw)) else {
            break;
        };
        let Some(spec) = launcher(name) else {
            break;
        };
        match read_one_wrapper(
            name,
            allow_assignments,
            &spec,
            words,
            index,
            &mut env_effects,
        ) {
            Ok((next, folder)) => {
                folders.extend(folder);
                index = next;
            }
            Err(outcome) => return outcome,
        }
    }
    WrapperOutcome::Command(WrappedCommand {
        command_index: index,
        folders,
        env_effects,
    })
}

fn read_one_wrapper<'a>(
    name: &'static str,
    allow_assignments: bool,
    spec: &Launcher,
    words: &[WrapperWord<'a>],
    start: usize,
    env_effects: &mut Vec<EnvEffect>,
) -> Result<(usize, Option<FolderStep>), WrapperOutcome<'a>> {
    let (mut at, mut after_dd, mut opts_done) = (start + 1, false, false);
    let mut folder = None;
    while let Some(word) = words.get(at) {
        let text = unquote(word.text);
        if can_assign_here(name, allow_assignments, after_dd, opts_done) {
            let assigned = if name == "env" {
                env_key_value_name(text)
            } else {
                env_assignment_name(text)
            };
            if let Some(var_name) = assigned {
                opts_done |= name == "env";
                env_effects.push(EnvEffect::Set {
                    name: var_name.to_owned(),
                    word_index: Some(at),
                });
                at += 1;
                continue;
            }
        }
        if after_dd || opts_done {
            break;
        }
        if word.dynamic && !text.starts_with('-') {
            if is_unread_dynamic(text, words.get(at + 1).is_some()) {
                return Err(WrapperOutcome::Unread(unread(name, text, at)));
            }
            break;
        }
        if text == "--" {
            (after_dd, opts_done) = (true, true);
            at += 1;
            continue;
        }
        let step = if name == "env" && env_split_string(text).is_some() {
            handle_env_split(name, spec, words, at, text, env_effects)
        } else {
            handle_option(name, spec, words, at, word, text, env_effects)
        };
        match step {
            StepResult::Advance(next, new_folder) => {
                if new_folder.is_some() {
                    folder = new_folder;
                }
                at = next;
            }
            StepResult::Break(next) => {
                at = next;
                break;
            }
            StepResult::NoCommand => return Err(WrapperOutcome::NoCommand),
            StepResult::Unread(u) => return Err(WrapperOutcome::Unread(u)),
        }
    }
    Ok((at, folder))
}

/// The variable name of an `env` assignment word (including dotted or
/// hyphenated names such as `a.b=1` or `spring.profiles.active=ci`).
pub fn env_key_value_name(word: &str) -> Option<&str> {
    let (name, _) = word.split_once('=')?;
    let name = unquote(name);
    (!name.is_empty() && !name.starts_with('-') && !is_dynamic_text(name)).then_some(name)
}

pub fn unquote(word: &str) -> &str {
    word.strip_prefix('"')
        .and_then(|w| w.strip_suffix('"'))
        .or_else(|| word.strip_prefix('\'').and_then(|w| w.strip_suffix('\'')))
        .unwrap_or(word)
}

pub fn basename(word: &str) -> &str {
    word.rsplit(['/', '\\']).next().unwrap_or(word)
}

#[cfg(test)]
mod tests;
