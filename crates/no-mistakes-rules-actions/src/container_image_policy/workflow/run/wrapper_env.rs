//! Environment mutation effects of recognized command wrappers.

use super::env::resolve_shell;
use super::target_env::{insert_value, invalidate};
use crate::launchers::wrappers::{read_wrappers, EnvEffect, WrapperOutcome, WrapperWord};
use crate::shell_commands::{container_executable_position, Command, Word};
use rustc_hash::FxHashMap;

pub(super) fn apply(
    env: &mut FxHashMap<String, String>,
    expansion_env: &FxHashMap<String, String>,
    command: &Command,
    original: &str,
) {
    apply_from(env, expansion_env, command, 0, original);
}

/// Apply wrappers between a container command's operand and its executable.
pub(super) fn apply_container(
    env: &mut FxHashMap<String, String>,
    expansion_env: &FxHashMap<String, String>,
    command: &Command,
    original: &str,
) {
    let Some((start, _)) = container_executable_position(command) else {
        return;
    };
    apply_from(env, expansion_env, command, start, original);
}

/// Apply wrappers that start at `start` inside the command's word list.
pub(super) fn apply_from(
    env: &mut FxHashMap<String, String>,
    expansion_env: &FxHashMap<String, String>,
    command: &Command,
    start: usize,
    original: &str,
) {
    let words: Vec<_> = command
        .words
        .iter()
        .skip(start)
        .map(|word| WrapperWord {
            text: word.text(),
            dynamic: !word.literal,
            may_split: word.may_split(),
        })
        .collect();
    let WrapperOutcome::Command(wrapped) = read_wrappers(&words) else {
        apply_unknown(env);
        return;
    };
    for effect in wrapped.env_effects {
        match effect {
            EnvEffect::Clear => env.clear(),
            EnvEffect::Unset(name) => invalidate(env, &name),
            EnvEffect::Unknown => apply_unknown(env),
            EnvEffect::Set { name, word_index } => {
                let word_index = word_index.map(|index| index + start);
                apply_set(env, expansion_env, &name, word_index, command, original);
            }
        }
    }
}

fn apply_unknown(env: &mut FxHashMap<String, String>) {
    env.clear();
    for name in ["DOCKER_CONFIG", "DOCKER_CONTEXT", "DOCKER_HOST"] {
        invalidate(env, name);
    }
}

pub(super) fn apply_set(
    env: &mut FxHashMap<String, String>,
    expansion_env: &FxHashMap<String, String>,
    name: &str,
    word_index: Option<usize>,
    command: &Command,
    original: &str,
) {
    let Some(word) = word_index.and_then(|index| command.words.get(index)) else {
        invalidate(env, name);
        return;
    };
    let text = word.text();
    let Some(equals) = text.find('=') else {
        invalidate(env, name);
        return;
    };
    let decoded = &text[equals + 1..];
    if word.may_split() || decoded.contains("$_") {
        invalidate(env, name);
        return;
    }
    if let Some(raw) = original_value(original, word) {
        if raw.contains("${{") {
            insert_value(env, name, raw);
            return;
        }
    }
    if word.literal {
        insert_value(env, name, decoded);
        return;
    }
    match resolve_shell(decoded, expansion_env) {
        Ok(value) => insert_value(env, name, &value),
        Err(()) => invalidate(env, name),
    }
}

fn original_value<'a>(original: &'a str, word: &Word) -> Option<&'a str> {
    let raw = strip_quotes(original.get(word.span.clone())?);
    let equals = raw.find('=')?;
    Some(strip_quotes(&raw[equals + 1..]))
}

fn strip_quotes(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'\'' | b'"') && bytes.last() == bytes.first() {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}
