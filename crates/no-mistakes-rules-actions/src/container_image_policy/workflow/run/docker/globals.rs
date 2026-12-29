//! Docker global options that select the command and daemon.

use super::super::env::resolve_shell;
use super::super::target_env::docker_target_unknown;
use super::{inline_value, DockerTarget};
use crate::shell_commands::{MaskedGitHubExpressions, Word};
use rustc_hash::FxHashMap;
use std::borrow::Cow;

pub(super) struct GlobalOptions {
    pub(super) index: usize,
    pub(super) target: DockerTarget,
    pub(super) help: bool,
}

pub(super) fn target_from_environment(process_env: &FxHashMap<String, String>) -> DockerTarget {
    let mut target = DockerTarget::default();
    for (name, option) in [
        ("DOCKER_CONFIG", "--config"),
        ("DOCKER_HOST", "--host"),
        ("DOCKER_CONTEXT", "--context"),
    ] {
        if let Some(revision) = docker_target_unknown(process_env, name) {
            if revision.is_empty() {
                target.unknown(option);
            } else {
                target.unknown_environment(option, revision);
            }
        } else if let Some(value) = process_env.get(name).filter(|value| !value.is_empty()) {
            target = target.select_environment(option, Some(value));
        }
    }
    target
}

pub(super) fn scan(
    words: &[Word],
    mut index: usize,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
    process_env: &FxHashMap<String, String>,
) -> Result<GlobalOptions, usize> {
    let mut target = target_from_environment(process_env);
    let mut help = false;
    while let Some(word) = words.get(index) {
        let scanned = match scan_word(word, script, env).map_err(|_| index)? {
            Some(scanned) => scanned,
            None if !word.may_split() => Cow::Owned(script.restore(&word.value)),
            None => return Err(index),
        };
        let text = scanned.as_ref();
        if !text.starts_with('-') || text == "-" {
            break;
        }
        let (body, inline) = inline_value(text);
        let value = matches!(
            body,
            "-H" | "--host"
                | "--config"
                | "--context"
                | "--log-level"
                | "--tlscacert"
                | "--tlscert"
                | "--tlskey"
        );
        let boolean = matches!(
            body,
            "-D" | "--debug" | "--help" | "-v" | "--version" | "--tls" | "--tlsverify"
        );
        if boolean {
            help |= body == "--help"
                && !matches!(inline, Some("0" | "f" | "F" | "FALSE" | "false" | "False"));
            index += 1;
        } else if value {
            if matches!(body, "-H" | "--host" | "--config" | "--context") {
                target = target.select(
                    body,
                    selector_value(words, index, word, inline, script, env).as_deref(),
                );
            }
            index += if inline.is_some() { 1 } else { 2 };
        } else {
            return Err(index);
        }
    }
    Ok(GlobalOptions {
        index: index.min(words.len()),
        target,
        help,
    })
}

fn selector_value(
    words: &[Word],
    index: usize,
    word: &Word,
    inline: Option<&str>,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Option<String> {
    if inline.is_some() && scan_word(word, script, env).ok().flatten().is_none() {
        return None;
    }
    option_value(words, index, inline, script, env)
}

fn option_value(
    words: &[Word],
    index: usize,
    inline: Option<&str>,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Option<String> {
    if let Some(value) = inline {
        return Some(value.to_owned());
    }
    scan_word(words.get(index + 1)?, script, env)
        .ok()
        .flatten()
        .map(Cow::into_owned)
}

fn scan_word<'a>(
    word: &'a Word,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<Option<Cow<'a, str>>, ()> {
    let restored = script.restore(&word.value);
    if word.literal {
        return Ok(Some(Cow::Owned(restored)));
    }
    let Ok(resolved) = resolve_shell(&restored, env) else {
        return Ok(None);
    };
    if !word.may_split() {
        return Ok(Some(Cow::Owned(resolved)));
    }
    let trimmed = resolved.trim();
    if trimmed.is_empty() || trimmed.split_whitespace().count() != 1 {
        return Err(());
    }
    Ok(Some(Cow::Owned(trimmed.to_owned())))
}
