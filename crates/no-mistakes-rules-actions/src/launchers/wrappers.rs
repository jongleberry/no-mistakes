//! Shared reader for command wrappers (`env`, `sudo`, `nohup`, `exec`, `time`,
//! `command`, `builtin`, `noglob`).

mod env_effects;

use super::{launcher, Step};
pub(crate) use env_effects::{env_assignment_name, env_split_string, EnvEffect};
use env_effects::{parse_env_split, push_option_effects};

#[derive(Clone, Copy, Debug)]
pub(crate) struct WrapperWord<'a> {
    pub(crate) text: &'a str,
    pub(crate) dynamic: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WrappedCommand {
    pub(crate) command_index: usize,
    pub(crate) folders: Vec<String>,
    pub(crate) env_effects: Vec<EnvEffect>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UnreadWrapper<'a> {
    pub(crate) wrapper: &'static str,
    pub(crate) token: &'a str,
    pub(crate) token_index: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WrapperOutcome<'a> {
    Command(WrappedCommand),
    /// A lookup such as `command -v` runs no command.
    NoCommand,
    Unread(UnreadWrapper<'a>),
}

/// Skip recognized leading command wrappers, collecting directory changes and
/// environment mutations in execution order.
pub(crate) fn read_wrappers<'a>(words: &[WrapperWord<'a>]) -> WrapperOutcome<'a> {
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
        let (mut at, mut after_double_dash, mut options_done) = (index + 1, false, false);
        while let Some(word) = words.get(at) {
            let text = unquote(word.text);
            let can_assign = allow_assignments
                && match name {
                    "sudo" => !after_double_dash,
                    "env" => true,
                    _ => !after_double_dash && !options_done,
                };
            if can_assign {
                if let Some(var_name) = env_assignment_name(text) {
                    options_done |= name == "env";
                    env_effects.push(EnvEffect::Set {
                        name: var_name.to_owned(),
                        word_index: Some(at),
                    });
                    at += 1;
                    continue;
                }
            }
            if after_double_dash || options_done {
                break;
            }
            if word.dynamic {
                if text.starts_with('-') || (words.get(at + 1).is_some() && !text.contains('/')) {
                    return unread(name, text, at);
                }
                break;
            }
            if text == "--" {
                (after_double_dash, options_done) = (true, true);
                at += 1;
                continue;
            }
            if name == "env" {
                if let Some((clears, attached)) = env_split_string(text) {
                    if clears {
                        env_effects.push(EnvEffect::Clear);
                    }
                    let (payload, dynamic, width) = match attached {
                        Some(val) => (val, false, 1),
                        None => match words.get(at + 1) {
                            Some(next) => (unquote(next.text), next.dynamic, 2),
                            None => {
                                at += 1;
                                break;
                            }
                        },
                    };
                    let Some((split_folders, split_effects)) =
                        parse_env_split(&spec, payload, dynamic)
                    else {
                        return unread(name, text, at);
                    };
                    folders.extend(split_folders);
                    env_effects.extend(split_effects);
                    at += width;
                    continue;
                }
            }
            match spec.step(text) {
                Step::Command => break,
                Step::Unknown => return unread(name, text, at),
                Step::Option(width) => {
                    if name == "command" && is_command_lookup(text) {
                        return WrapperOutcome::NoCommand;
                    }
                    let next = words.get(at + 1).filter(|_| width > 1);
                    if let Some(folder) = spec.folder(text, next.map(|w| w.text)) {
                        folders.push(unquote(folder).to_owned());
                    }
                    if name == "env" && width > 1 && next.is_none() {
                        at += 1;
                        break;
                    }
                    if !push_option_effects(name, text, next, &mut env_effects) {
                        return unread(name, text, at);
                    }
                    at = (at + width).min(words.len());
                }
            }
        }
        index = at;
    }
    WrapperOutcome::Command(WrappedCommand {
        command_index: index,
        folders,
        env_effects,
    })
}

fn unread<'a>(wrapper: &'static str, token: &'a str, token_index: usize) -> WrapperOutcome<'a> {
    WrapperOutcome::Unread(UnreadWrapper {
        wrapper,
        token,
        token_index,
    })
}

fn wrapper_kind(raw: &str, base: &str) -> Option<(&'static str, bool)> {
    match base {
        "env" => Some(("env", true)),
        "sudo" => Some(("sudo", true)),
        "nohup" => Some(("nohup", false)),
        "time" => Some(("time", raw == "time")),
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

pub(crate) fn unquote(word: &str) -> &str {
    word.strip_prefix('"')
        .and_then(|w| w.strip_suffix('"'))
        .or_else(|| word.strip_prefix('\'').and_then(|w| w.strip_suffix('\'')))
        .unwrap_or(word)
}

pub(crate) fn basename(word: &str) -> &str {
    word.rsplit(['/', '\\']).next().unwrap_or(word)
}

#[cfg(test)]
mod tests;
