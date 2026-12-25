//! Environment-mutation helpers for [`super::read_wrappers`].

use super::super::{Launcher, Step};
use super::{unquote, WrapperWord};
use crate::command_lex::words::{split_quoted_words, Whitespace};

/// An environment change applied by a wrapper before starting the command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EnvEffect {
    Clear,
    Unset(String),
    Set {
        name: String,
        word_index: Option<usize>,
    },
}

/// The variable name of a `NAME=value` assignment word.
pub(crate) fn env_assignment_name(word: &str) -> Option<&str> {
    let (name, _) = word.split_once('=')?;
    let name = unquote(name);
    let mut bytes = name.bytes();
    let valid = bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_');
    valid.then_some(name)
}

/// Recognize an `env` split-string option (`-S`, `-vS`, `-iS`, `-SVAL`,
/// `--split-string`, `--split-string=VAL`). Returns `(clears_env, attached)`.
pub(crate) fn env_split_string(word: &str) -> Option<(bool, Option<&str>)> {
    if word == "--split-string" {
        return Some((false, None));
    }
    if let Some(value) = word.strip_prefix("--split-string=") {
        return Some((false, Some(value)));
    }
    let cluster = word.strip_prefix('-').filter(|r| !r.starts_with('-'))?;
    let mut clears = false;
    for (at, ch) in cluster.char_indices() {
        match ch {
            'S' => {
                let rest = &cluster[at + ch.len_utf8()..];
                return Some((clears, (!rest.is_empty()).then_some(rest)));
            }
            'i' => clears = true,
            'u' | 'C' | 'a' => return None,
            '0' | 'v' => {}
            _ => return None,
        }
    }
    None
}

/// Parse an `env -S` payload strictly as `env` options and literal assignments.
pub(super) fn parse_env_split(
    spec: &Launcher,
    payload: &str,
    dynamic: bool,
) -> Option<(Vec<String>, Vec<EnvEffect>)> {
    if dynamic || payload.contains(['$', '`']) || payload.contains("${{") {
        return None;
    }
    let split = split_quoted_words(payload, Whitespace::Ascii)?;
    let mut folders = Vec::new();
    let mut effects = Vec::new();
    let mut at = 0;
    while let Some(word) = split.get(at) {
        if let Some(var_name) = env_assignment_name(word) {
            effects.push(EnvEffect::Set {
                name: var_name.to_owned(),
                word_index: None,
            });
            at += 1;
            continue;
        }
        if env_split_string(word).is_some() {
            return None;
        }
        match spec.step(word) {
            Step::Option(width) => {
                let next = split.get(at + 1).filter(|_| width > 1);
                if width > 1 && next.is_none() {
                    return None;
                }
                if let Some(folder) = spec.folder(word, next.map(String::as_str)) {
                    folders.push(folder.to_owned());
                }
                let next_word = next.map(|text| WrapperWord {
                    text: text.as_str(),
                    dynamic: false,
                });
                if !push_option_effects("env", word, next_word.as_ref(), &mut effects) {
                    return None;
                }
                at += width;
            }
            Step::Command | Step::Unknown => return None,
        }
    }
    Some((folders, effects))
}

/// Record environment clear/unset effects for a recognized wrapper option.
/// Returns `false` when an `env -u` target is dynamic.
pub(super) fn push_option_effects(
    wrapper: &str,
    text: &str,
    next: Option<&WrapperWord<'_>>,
    effects: &mut Vec<EnvEffect>,
) -> bool {
    if wrapper == "exec" {
        if cluster_has_flag(text, 'c', &['a']) {
            effects.push(EnvEffect::Clear);
        }
        return true;
    }
    if wrapper != "env" {
        return true;
    }
    if matches!(text, "-" | "--ignore-environment") || cluster_has_flag(text, 'i', &['u', 'C', 'a'])
    {
        effects.push(EnvEffect::Clear);
    }
    if let Some(value) = text.strip_prefix("--unset=") {
        if is_dynamic_text(value) {
            return false;
        }
        effects.push(EnvEffect::Unset(unquote(value).to_owned()));
        return true;
    }
    if let Some(attached) = short_value_arg(text, 'u', &['C', 'a']) {
        let target = match attached {
            Some(value) => {
                if is_dynamic_text(value) {
                    return false;
                }
                value
            }
            None => match next {
                Some(word) if !word.dynamic && !is_dynamic_text(word.text) => word.text,
                _ => return false,
            },
        };
        effects.push(EnvEffect::Unset(unquote(target).to_owned()));
    }
    true
}

fn is_dynamic_text(text: &str) -> bool {
    text.contains('$') || text.contains('`') || text.contains("${{")
}

fn cluster_has_flag(text: &str, needle: char, value_flags: &[char]) -> bool {
    let Some(cluster) = text.strip_prefix('-').filter(|r| !r.starts_with('-')) else {
        return false;
    };
    for ch in cluster.chars() {
        if ch == needle {
            return true;
        }
        if value_flags.contains(&ch) {
            return false;
        }
    }
    false
}

fn short_value_arg<'a>(
    text: &'a str,
    target: char,
    other_values: &[char],
) -> Option<Option<&'a str>> {
    if text == "--unset" && target == 'u' {
        return Some(None);
    }
    let cluster = text.strip_prefix('-').filter(|r| !r.starts_with('-'))?;
    for (at, ch) in cluster.char_indices() {
        if ch == target {
            let rest = &cluster[at + ch.len_utf8()..];
            return Some((!rest.is_empty()).then_some(rest));
        }
        if other_values.contains(&ch) {
            return None;
        }
    }
    None
}
