//! Step helpers for [`super::read_wrappers`].

use super::super::{Launcher, Step};
use super::env_effects::{
    env_split_string, is_dynamic_text, parse_env_split, push_option_effects, EnvEffect,
};
use super::{unquote, FolderStep, UnreadWrapper, WrapperWord};

pub(super) enum StepResult<'a> {
    Advance(usize, Option<FolderStep>),
    Break(usize),
    NoCommand,
    Unread(UnreadWrapper<'a>),
}

/// Whether `base` names a container CLI, shell, or wrapper command that an
/// unread wrapper option might hide.
pub(crate) fn is_wrapper_or_shell_target(base: &str) -> bool {
    matches!(
        base,
        "docker"
            | "bash"
            | "sh"
            | "zsh"
            | "dash"
            | "ash"
            | "ksh"
            | "env"
            | "sudo"
            | "nohup"
            | "exec"
            | "time"
            | "command"
            | "builtin"
            | "noglob"
    )
}

pub(super) fn can_assign_here(name: &str, allow: bool, after_dd: bool, opts_done: bool) -> bool {
    allow
        && match name {
            "sudo" => !after_dd,
            "env" => true,
            _ => !after_dd && !opts_done,
        }
}

pub(super) fn is_unread_dynamic(text: &str, has_next: bool) -> bool {
    text.starts_with('-') || (has_next && !text.contains('/'))
}

pub(super) fn handle_env_split<'a>(
    name: &'static str,
    spec: &Launcher,
    words: &[WrapperWord<'a>],
    at: usize,
    text: &'a str,
    env_effects: &mut Vec<EnvEffect>,
) -> StepResult<'a> {
    let Some((clears, attached)) = env_split_string(text) else {
        return StepResult::Unread(unread(name, text, at));
    };
    if clears {
        env_effects.push(EnvEffect::Clear);
    }
    let (payload, dynamic, width) = match attached {
        Some(val) => (val, words[at].dynamic, 1),
        None => match words.get(at + 1) {
            Some(next) => (unquote(next.text), next.dynamic, 2),
            None => return StepResult::Break(at + 1),
        },
    };
    let Some((split_folder, split_effects)) = parse_env_split(spec, payload, dynamic) else {
        return StepResult::Unread(unread(name, text, at));
    };
    env_effects.extend(split_effects);
    StepResult::Advance(at + width, split_folder.map(FolderStep::Path))
}

pub(super) fn handle_option<'a>(
    name: &'static str,
    spec: &Launcher,
    words: &[WrapperWord<'a>],
    at: usize,
    word: &WrapperWord<'a>,
    text: &'a str,
    env_effects: &mut Vec<EnvEffect>,
) -> StepResult<'a> {
    match spec.step(text) {
        Step::Command => StepResult::Break(at),
        Step::Unknown => StepResult::Unread(unread(name, text, at)),
        Step::Option(width) => {
            if word.dynamic && width > 1 {
                return StepResult::Unread(unread(name, text, at));
            }
            if name == "command" && is_command_lookup(text) {
                return StepResult::NoCommand;
            }
            let next = words.get(at + 1).filter(|_| width > 1);
            let folder = spec.folder(text, next.map(|w| w.text)).map(|f| {
                if (width == 1 && word.dynamic)
                    || next.is_some_and(|w| w.dynamic)
                    || is_dynamic_text(f)
                {
                    FolderStep::Unknown
                } else {
                    FolderStep::Path(unquote(f).to_owned())
                }
            });
            if name == "env" && width > 1 && next.is_none() {
                return StepResult::Break(at + 1);
            }
            if !push_option_effects(name, word, next, env_effects) {
                return StepResult::Unread(unread(name, text, at));
            }
            StepResult::Advance((at + width).min(words.len()), folder)
        }
    }
}

pub(super) fn unread<'a>(
    wrapper: &'static str,
    token: &'a str,
    token_index: usize,
) -> UnreadWrapper<'a> {
    let wrapper = if wrapper == "bash-time" {
        "time"
    } else {
        wrapper
    };
    UnreadWrapper {
        wrapper,
        token,
        token_index,
    }
}

pub(super) fn wrapper_kind(raw: &str, base: &str) -> Option<(&'static str, bool)> {
    match base {
        "env" => Some(("env", true)),
        "sudo" => Some(("sudo", true)),
        "nohup" => Some(("nohup", false)),
        "time" if raw == "time" => Some(("bash-time", true)),
        "time" => Some(("time", false)),
        _ => match raw {
            "command" => Some(("command", false)),
            "builtin" => Some(("builtin", false)),
            "exec" => Some(("exec", false)),
            "noglob" => Some(("nohup", false)),
            _ => None,
        },
    }
}

fn is_command_lookup(text: &str) -> bool {
    text.strip_prefix('-')
        .is_some_and(|rest| !rest.starts_with('-') && rest.contains(['v', 'V']))
}
