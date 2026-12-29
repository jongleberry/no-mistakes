//! Image operands of `docker run`, `docker create`, and `docker pull`.

use super::super::env::resolve_shell;
use super::{inline_value, reference, unknown, DockerTarget, Fact, ImageUse};
use crate::shell_commands::{docker_run, MaskedGitHubExpressions, Word};
use rustc_hash::FxHashMap;

pub(super) fn run_fact(
    words: &[Word],
    start: usize,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
    target: DockerTarget,
) -> Vec<Fact> {
    let parsed = match scan_options(words, start, script, env) {
        Ok(parsed) => parsed,
        Err(index) => return vec![unknown(words, index, script)],
    };
    if parsed.help {
        return Vec::new();
    }
    let Some(word) = words.get(parsed.image) else {
        return Vec::new();
    };
    vec![Fact::Use(ImageUse {
        kind: "docker run/create",
        reference: reference(script, word, env),
        pull_always: parsed.pull_always,
        target,
    })]
}

fn scan_options(
    words: &[Word],
    start: usize,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<docker_run::RunOptions, usize> {
    docker_run::scan_options(words, start, |word| scan_word(word, script, env))
}

fn shape_word(
    word: &Word,
    index: usize,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<String, usize> {
    match scan_word(word, script, env) {
        Ok(Some(text)) => Ok(text),
        Ok(None) if !word.may_split() => Ok(script.restore(&word.value)),
        Ok(None) | Err(()) => Err(index),
    }
}

fn opaque_value(
    word: &Word,
    index: usize,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<(), usize> {
    match scan_word(word, script, env) {
        Ok(Some(_)) => Ok(()),
        Ok(None) if !word.may_split() => Ok(()),
        Ok(None) | Err(()) => Err(index),
    }
}

fn scan_word(
    word: &Word,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<Option<String>, ()> {
    let text = script.restore(&word.value);
    if word.literal {
        return Ok(Some(text));
    }
    let Ok(resolved) = resolve_shell(&text, env) else {
        return Ok(None);
    };
    if !word.may_split() {
        return Ok(Some(resolved));
    }
    let trimmed = resolved.trim();
    if trimmed.is_empty()
        || trimmed.split_whitespace().count() != 1
        || trimmed.contains(['*', '?', '['])
    {
        return Err(());
    }
    Ok(Some(trimmed.to_owned()))
}

pub(super) fn pull_fact(
    words: &[Word],
    start: usize,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
    target: DockerTarget,
) -> Vec<Fact> {
    let (index, help) = match scan_pull_options(words, start, script, env) {
        Ok(scan) => scan,
        Err(index) => return vec![unknown(words, index, script)],
    };
    if help {
        return Vec::new();
    }
    let Some(word) = words.get(index) else {
        return Vec::new();
    };
    vec![Fact::Use(ImageUse {
        kind: "docker pull",
        reference: reference(script, word, env),
        pull_always: true,
        target,
    })]
}

fn scan_pull_options(
    words: &[Word],
    mut index: usize,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<(usize, bool), usize> {
    let mut help = false;
    while let Some(word) = words.get(index) {
        let scanned = shape_word(word, index, script, env)?;
        let text = scanned.as_str();
        if text == "--" {
            index += 1;
            break;
        }
        if !text.starts_with('-') || text == "-" {
            break;
        }
        if text.starts_with("--") {
            let (raw, inline) = inline_value(text);
            if raw == "--help"
                && !matches!(inline, Some("0" | "f" | "F" | "FALSE" | "false" | "False"))
            {
                help = true;
            }
        }
        let width = if text.starts_with("--") {
            pull_long_width(text).ok_or(index)?
        } else {
            pull_short_width(text).ok_or(index)?
        };
        if width == 2 {
            opaque_value(words.get(index + 1).ok_or(index)?, index, script, env)?;
        }
        index += width;
    }
    Ok((index, help))
}

fn pull_long_width(text: &str) -> Option<usize> {
    let (raw, inline) = inline_value(text);
    let name = raw.trim_start_matches('-');
    if matches!(
        name,
        "all-tags" | "quiet" | "disable-content-trust" | "help"
    ) {
        return Some(1);
    }
    if name == "platform" {
        return Some(if inline.is_some() { 1 } else { 2 });
    }
    None
}

fn pull_short_width(text: &str) -> Option<usize> {
    let flags = text.strip_prefix('-').unwrap_or(text);
    flags.chars().all(|ch| matches!(ch, 'a' | 'q')).then_some(1)
}
