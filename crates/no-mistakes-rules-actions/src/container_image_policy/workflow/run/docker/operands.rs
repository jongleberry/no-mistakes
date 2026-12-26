//! Image operands of `docker run`, `docker create`, and `docker pull`.

use super::super::env::resolve_shell;
use super::{inline_value, option_width, reference, unknown, DockerTarget, Fact, ImageUse};
use crate::docker_host_ports::flags::{long_arg, short_kind};
use crate::shell_commands::Word;
use rustc_hash::FxHashMap;

pub(super) fn run_fact(
    words: &[Word],
    start: usize,
    script: &str,
    env: &FxHashMap<String, String>,
    target: DockerTarget,
) -> Vec<Fact> {
    let (index, pull_always) = match scan_run_options(words, start, script, env) {
        Ok(parsed) => parsed,
        Err(index) => return vec![unknown(words, index, script)],
    };
    let Some(word) = words.get(index) else {
        return Vec::new();
    };
    vec![Fact::Use(ImageUse {
        kind: "docker run/create",
        reference: reference(script, word),
        pull_always,
        target,
    })]
}

fn scan_run_options(
    words: &[Word],
    mut index: usize,
    script: &str,
    env: &FxHashMap<String, String>,
) -> Result<(usize, bool), usize> {
    let mut pull_always = false;
    while let Some(word) = words.get(index) {
        let Some(scanned) = scan_word(word, script, env).map_err(|_| index)? else {
            break;
        };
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
            let name = raw.trim_start_matches('-');
            let Some(takes_value) = long_arg(name) else {
                return Err(index);
            };
            if name == "pull" {
                let value = if let Some(value) = inline {
                    value.to_owned()
                } else {
                    let value_word = words.get(index + 1).ok_or(index)?;
                    scan_word(value_word, script, env)
                        .map_err(|_| index + 1)?
                        .ok_or(index + 1)?
                };
                if value.contains("${{") {
                    return Err(index);
                }
                pull_always = value == "always";
            }
            let width = option_width(takes_value, inline.is_some()).ok_or(index)?;
            if width == 2 && words.get(index + 1).is_none() {
                return Err(index);
            }
            index += width;
        } else {
            let width = short_width(&text[1..]).ok_or(index)?;
            if width == 2 && words.get(index + 1).is_none() {
                return Err(index);
            }
            index += width;
        }
    }
    Ok((index, pull_always))
}

fn scan_word(
    word: &Word,
    script: &str,
    env: &FxHashMap<String, String>,
) -> Result<Option<String>, ()> {
    let text = word.value.restore_masked_github_expressions(script);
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

fn short_width(cluster: &str) -> Option<usize> {
    let chars: Vec<char> = cluster.chars().collect();
    for (index, &ch) in chars.iter().enumerate() {
        match short_kind(ch)? {
            false => {}
            true if index + 1 == chars.len() => return Some(2),
            true => return Some(1),
        }
    }
    Some(1)
}

pub(super) fn pull_fact(
    words: &[Word],
    start: usize,
    script: &str,
    env: &FxHashMap<String, String>,
    target: DockerTarget,
) -> Vec<Fact> {
    let index = match scan_pull_options(words, start, script, env) {
        Ok(index) => index,
        Err(index) => return vec![unknown(words, index, script)],
    };
    let Some(word) = words.get(index) else {
        return Vec::new();
    };
    vec![Fact::Use(ImageUse {
        kind: "docker pull",
        reference: reference(script, word),
        pull_always: true,
        target,
    })]
}

fn scan_pull_options(
    words: &[Word],
    mut index: usize,
    script: &str,
    env: &FxHashMap<String, String>,
) -> Result<usize, usize> {
    while let Some(word) = words.get(index) {
        let Some(scanned) = scan_word(word, script, env).map_err(|_| index)? else {
            break;
        };
        let text = scanned.as_str();
        if text == "--" {
            index += 1;
            break;
        }
        if !text.starts_with('-') || text == "-" {
            break;
        }
        let width = if text.starts_with("--") {
            pull_long_width(text).ok_or(index)?
        } else {
            pull_short_width(text).ok_or(index)?
        };
        if width == 2 && words.get(index + 1).is_none() {
            return Err(index);
        }
        index += width;
    }
    Ok(index)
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
