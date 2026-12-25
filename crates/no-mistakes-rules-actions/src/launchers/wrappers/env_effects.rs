//! Environment-mutation helpers for [`super::read_wrappers`].

use super::super::{Launcher, Step};
use super::{env_key_value_name, unquote, WrapperWord};
use crate::command_lex::words::{split_quoted_words, Whitespace};

/// An environment change applied by a wrapper before starting the command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EnvEffect {
    Clear,
    Unset(String),
    Unknown,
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
) -> Option<(Option<String>, Vec<EnvEffect>)> {
    if dynamic || payload.contains(['$', '`']) || payload.contains("${{") {
        return None;
    }
    let split = split_quoted_words(payload, Whitespace::Ascii)?;
    let mut folder = None;
    let mut effects = Vec::new();
    let mut at = 0;
    while let Some(word) = split.get(at) {
        if let Some(var_name) = env_key_value_name(word) {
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
                if let Some(dir) = spec.folder(word, next.map(String::as_str)) {
                    folder = Some(dir.to_owned());
                }
                let word_val = WrapperWord {
                    text: word.as_str(),
                    dynamic: false,
                    may_split: false,
                };
                let next_word = next.map(|text| WrapperWord {
                    text: text.as_str(),
                    dynamic: false,
                    may_split: false,
                });
                if !push_option_effects("env", &word_val, next_word.as_ref(), &mut effects) {
                    return None;
                }
                at += width;
            }
            Step::Command | Step::Unknown => return None,
        }
    }
    Some((folder, effects))
}

/// Record environment clear/unset effects for a recognized wrapper option.
/// Returns `false` when an `env -u` target may split or contain `${{ }}`.
pub(super) fn push_option_effects(
    wrapper: &str,
    word: &WrapperWord<'_>,
    next: Option<&WrapperWord<'_>>,
    effects: &mut Vec<EnvEffect>,
) -> bool {
    let text = unquote(word.text);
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
        return push_unset_value(value, word.may_split, effects);
    }
    if let Some(attached) = short_value_arg(text, 'u', &['C', 'a']) {
        return match attached {
            Some(value) => push_unset_value(value, word.may_split, effects),
            None => match next {
                Some(w) => push_unset_value(unquote(w.text), w.may_split, effects),
                None => false,
            },
        };
    }
    true
}

fn push_unset_value(value: &str, may_split: bool, effects: &mut Vec<EnvEffect>) -> bool {
    if !is_dynamic_text(value) {
        effects.push(EnvEffect::Unset(unquote(value).to_owned()));
        return true;
    }
    if may_split || value.contains("${{") {
        return false;
    }
    effects.push(EnvEffect::Unknown);
    true
}

pub(super) fn is_dynamic_text(text: &str) -> bool {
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
