//! Image operands of `docker image rm` and `docker rmi`.

use super::{inline_value, reference, unknown, DockerTarget, Fact, Reference};
use crate::shell_commands::Word;

pub(super) fn remove_fact(
    words: &[Word],
    start: usize,
    script: &str,
    target: DockerTarget,
) -> Vec<Fact> {
    let mut index = start;
    while let Some(word) = words.get(index) {
        let text = word.text();
        if text == "--" {
            index += 1;
            break;
        }
        if !text.starts_with('-') || text == "-" {
            break;
        }
        if matches!(text, "--help" | "-h") {
            return Vec::new();
        }
        let width = option_width(text).unwrap_or_else(|| {
            if text.starts_with("--") {
                0
            } else {
                short_width(text)
            }
        });
        if width == 0 {
            return vec![unknown(words, index, script)];
        }
        index += width;
    }
    let references: Vec<Reference> = words[index..]
        .iter()
        .take_while(|word| !word.text().starts_with('-'))
        .map(|word| reference(script, word))
        .collect();
    if references.is_empty() {
        return Vec::new();
    }
    vec![Fact::Removed { references, target }]
}

fn option_width(text: &str) -> Option<usize> {
    if matches!(text, "-f" | "--force" | "--no-prune") {
        return Some(1);
    }
    let (raw, inline) = inline_value(text);
    if inline.is_some() && matches!(raw, "--force" | "--no-prune") {
        return Some(1);
    }
    None
}

fn short_width(text: &str) -> usize {
    let flags = text.strip_prefix('-').unwrap_or(text);
    usize::from(!flags.is_empty() && flags.chars().all(|flag| flag == 'f'))
}
