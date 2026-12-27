//! Option words of `docker build` and `docker buildx build`.

use super::super::super::env::resolve_shell;
use super::super::{inline_value, reference, Reference};
use super::exporter::{boolean, Exporters};
use super::names::{build_bool, build_value};
use crate::shell_commands::Word;
use rustc_hash::FxHashMap;

#[derive(Default)]
pub(super) struct ScanState {
    pub(super) exporters: Exporters,
    pub(super) tags: Vec<Reference>,
    pub(super) non_building: bool,
    pub(super) method_uncertain: bool,
    pub(super) help: bool,
}

pub(super) fn long_width(
    text: &str,
    words: &[Word],
    index: usize,
    script: &str,
    env: &FxHashMap<String, String>,
    scan: &mut ScanState,
) -> usize {
    let (raw, inline) = inline_value(text);
    let name = raw.trim_start_matches('-');
    if name == "help" && !matches!(inline, Some("0" | "f" | "F" | "FALSE" | "false" | "False")) {
        scan.help = true;
    }
    if name == "check" {
        match boolean(inline) {
            Some(true) => scan.non_building = true,
            Some(false) => {}
            None => scan.exporters.uncertain(),
        }
    }
    if name == "call" {
        let value = match inline {
            Some(value) => Some(value.to_owned()),
            None => match separate_value(words, index, script, env) {
                Ok(value) => Some(value),
                Err(()) => {
                    scan.exporters.uncertain();
                    None
                }
            },
        };
        match value.as_deref() {
            Some("build") => scan.non_building = false,
            Some("check" | "outline" | "targets") => scan.non_building = true,
            _ => {
                scan.non_building = false;
                scan.method_uncertain = true;
            }
        }
    }
    if name == "load" {
        scan.exporters.load(inline);
        return 1;
    }
    if name == "push" {
        scan.exporters.push(inline);
        return 1;
    }
    if name == "output" {
        let value = if let Some(value) = inline {
            Some(value.to_owned())
        } else {
            match separate_value(words, index, script, env) {
                Ok(value) => Some(value),
                Err(()) => {
                    scan.exporters.uncertain();
                    None
                }
            }
        };
        scan.exporters.output(value);
    }
    if matches!(name, "tag") {
        if let Some(value) = inline {
            scan.tags.push(Reference {
                text: value.to_owned(),
                identity: None,
                offset: words[index].offset,
            });
        } else if let Some(word) = words.get(index + 1) {
            scan.tags.push(reference(script, word, env));
            if separate_value(words, index, script, env).is_err() {
                scan.exporters.uncertain();
            }
        } else {
            return 0;
        }
    }
    if inline.is_some() || build_bool(name) {
        1
    } else if build_value(name) {
        2
    } else {
        0
    }
}

pub(super) fn short_width(
    text: &str,
    words: &[Word],
    index: usize,
    script: &str,
    env: &FxHashMap<String, String>,
    scan: &mut ScanState,
) -> usize {
    let cluster = text.strip_prefix('-').unwrap_or(text);
    let chars: Vec<char> = cluster.chars().collect();
    for (position, &ch) in chars.iter().enumerate() {
        if ch == 'q' {
            continue;
        }
        if !matches!(ch, 'f' | 'o' | 't') {
            return 0;
        }
        let inline: String = chars[position + 1..].iter().collect();
        if ch == 'o' {
            let value = if inline.is_empty() {
                match separate_value(words, index, script, env) {
                    Ok(value) => Some(value),
                    Err(()) => {
                        scan.exporters.uncertain();
                        None
                    }
                }
            } else {
                Some(inline.trim_start_matches('=').to_owned())
            };
            scan.exporters.output(value);
        }
        if ch == 't' {
            if inline.is_empty() {
                if let Some(word) = words.get(index + 1) {
                    scan.tags.push(reference(script, word, env));
                    if separate_value(words, index, script, env).is_err() {
                        scan.exporters.uncertain();
                    }
                } else {
                    return 0;
                }
            } else {
                scan.tags.push(Reference {
                    text: inline.trim_start_matches('=').to_owned(),
                    identity: None,
                    offset: words[index].offset,
                });
            }
        }
        return if inline.is_empty() { 2 } else { 1 };
    }
    1
}

fn separate_value(
    words: &[Word],
    index: usize,
    script: &str,
    env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    let word = words.get(index + 1).ok_or(())?;
    single_word(word, script, env)
}

fn single_word(word: &Word, script: &str, env: &FxHashMap<String, String>) -> Result<String, ()> {
    let text = word.value.restore_masked_github_expressions(script);
    if word.literal {
        return Ok(text);
    }
    let resolved = resolve_shell(&text, env).map_err(|_| ())?;
    if !word.may_split() {
        return Ok(resolved);
    }
    let trimmed = resolved.trim();
    if trimmed.is_empty()
        || trimmed.split_whitespace().count() != 1
        || trimmed.contains(['*', '?', '['])
    {
        return Err(());
    }
    Ok(trimmed.to_owned())
}

pub(super) fn expanded_word(
    word: &Word,
    script: &str,
    env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    single_word(word, script, env)
}
