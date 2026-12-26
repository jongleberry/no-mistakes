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
    if name == "check" {
        match boolean(inline) {
            Some(true) => scan.non_building = true,
            Some(false) => {}
            None => scan.exporters.uncertain(),
        }
    }
    if name == "call" {
        let value = inline.map(str::to_owned).or_else(|| {
            words
                .get(index + 1)
                .map(|word| expanded_word(word, script, env))
        });
        match value.as_deref() {
            Some("build") => scan.non_building = false,
            Some("check" | "outline" | "targets") => scan.non_building = true,
            _ => {
                scan.non_building = false;
                scan.exporters.uncertain();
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
            words
                .get(index + 1)
                .map(|word| expanded_word(word, script, env))
        };
        scan.exporters.output(value);
    }
    if matches!(name, "tag") {
        if let Some(value) = inline {
            scan.tags.push(Reference {
                text: value.to_owned(),
                offset: words[index].offset,
            });
        } else if let Some(word) = words.get(index + 1) {
            scan.tags.push(reference(script, word));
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
                words
                    .get(index + 1)
                    .map(|word| expanded_word(word, script, env))
            } else {
                Some(inline.trim_start_matches('=').to_owned())
            };
            scan.exporters.output(value);
        }
        if ch == 't' {
            if inline.is_empty() {
                if let Some(word) = words.get(index + 1) {
                    scan.tags.push(reference(script, word));
                }
            } else {
                scan.tags.push(Reference {
                    text: inline.trim_start_matches('=').to_owned(),
                    offset: words[index].offset,
                });
            }
        }
        return if inline.is_empty() { 2 } else { 1 };
    }
    1
}

pub(super) fn expanded_word(word: &Word, script: &str, env: &FxHashMap<String, String>) -> String {
    let text = word.value.restore_masked_github_expressions(script);
    let Ok(resolved) = resolve_shell(&text, env) else {
        return text;
    };
    if !word.may_split() {
        return resolved;
    }
    let trimmed = resolved.trim();
    if trimmed.is_empty()
        || trimmed.split_whitespace().count() != 1
        || trimmed.contains(['*', '?', '['])
    {
        return text;
    }
    trimmed.to_owned()
}
