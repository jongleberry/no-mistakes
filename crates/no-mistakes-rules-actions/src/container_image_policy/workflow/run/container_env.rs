//! Environment overrides passed to a command inside a container.

use super::binding_updates::shell_identifier;
use super::env::resolve_shell;
use super::target_env::{insert_value, invalidate};
use crate::shell_commands::{container_environment_position, Command, Word};
use rustc_hash::FxHashMap;

/// The environment a verified container command starts. The container's
/// own environment is unknown to the workflow shell, so only readable `-e`
/// overrides are known; unreadable inputs conservatively hide every override.
pub(super) fn environment(
    command: &Command,
    expansion_env: &FxHashMap<String, String>,
    original: &str,
) -> Option<FxHashMap<String, String>> {
    let (docker, end) = container_environment_position(command)?;
    let mut env = FxHashMap::default();
    let mut unknown = false;
    let mut index = docker + 1;
    while index < end {
        let word = &command.words[index];
        let text = word.text();
        if matches!(text, "-e" | "--env") {
            index += 1;
            let Some(assignment_index) = (index < end).then_some(index) else {
                unknown = true;
                break;
            };
            apply_assignment(
                &mut env,
                expansion_env,
                command,
                assignment_index,
                command.words[assignment_index].text(),
                original,
                &mut unknown,
            );
        } else if let Some(inline) = attached_env(text) {
            if let Some(inline) = inline {
                apply_assignment(
                    &mut env,
                    expansion_env,
                    command,
                    index,
                    inline,
                    original,
                    &mut unknown,
                );
            } else {
                index += 1;
                let Some(assignment_index) = (index < end).then_some(index) else {
                    unknown = true;
                    break;
                };
                apply_assignment(
                    &mut env,
                    expansion_env,
                    command,
                    assignment_index,
                    command.words[assignment_index].text(),
                    original,
                    &mut unknown,
                );
            }
        } else if text == "--env-file" || text.starts_with("--env-file=") {
            unknown = true;
            if text == "--env-file" {
                index += 1;
            }
        }
        index += 1;
    }
    if unknown {
        env.clear();
    }
    Some(env)
}

fn attached_env(text: &str) -> Option<Option<&str>> {
    if let Some(value) = text.strip_prefix("--env=") {
        return Some(Some(value));
    }
    let cluster = text
        .strip_prefix('-')
        .filter(|rest| !rest.starts_with('-'))?;
    let at = cluster.find('e')?;
    let inline = &cluster[at + 1..];
    if inline.is_empty() {
        Some(None)
    } else {
        Some(Some(inline))
    }
}

fn apply_assignment(
    env: &mut FxHashMap<String, String>,
    expansion_env: &FxHashMap<String, String>,
    command: &Command,
    word_index: usize,
    decoded: &str,
    original: &str,
    unknown: &mut bool,
) {
    let Some((name, value)) = decoded.split_once('=') else {
        if shell_identifier(decoded) {
            invalidate(env, decoded);
        } else {
            *unknown = true;
        }
        return;
    };
    if !shell_identifier(name) {
        *unknown = true;
        return;
    }
    let word = &command.words[word_index];
    if word.may_split() || value.contains("$_") {
        invalidate(env, name);
        return;
    }
    if let Some(raw) = original_value(original, word, name) {
        if raw.contains("${{") {
            insert_value(env, name, raw);
            return;
        }
    }
    if word.literal {
        insert_value(env, name, value);
        return;
    }
    match resolve_shell(value, expansion_env) {
        Ok(value) => insert_value(env, name, &value),
        Err(()) => invalidate(env, name),
    }
}

fn original_value<'a>(original: &'a str, word: &Word, name: &str) -> Option<&'a str> {
    let raw = strip_quotes(original.get(word.span.clone())?);
    let assignment = raw.find(name)?;
    let value = raw[assignment + name.len()..].strip_prefix('=')?;
    Some(strip_quotes(value))
}

fn strip_quotes(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'\'' | b'"') && bytes.last() == bytes.first() {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}
