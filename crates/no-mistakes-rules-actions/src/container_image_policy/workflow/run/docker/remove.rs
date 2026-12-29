//! Image operands of `docker image rm` and `docker rmi`.

use super::super::env::resolve_shell;
use super::{inline_value, reference, unknown, DockerTarget, Fact, Reference};
use crate::shell_commands::{MaskedGitHubExpressions, Word};
use rustc_hash::FxHashMap;

mod prune;

pub(super) use prune::prune_fact;

pub(super) fn remove_fact(
    words: &[Word],
    start: usize,
    script: &MaskedGitHubExpressions<'_>,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    let (references, unreadable_at) = removal_references(&words[start..], script, env);
    let mut facts = Vec::new();
    if let Some(operand) = unreadable_at {
        facts.push(unknown(words, start + operand, script));
    }
    if references.is_empty() && unreadable_at.is_none() {
        return facts;
    }
    facts.push(Fact::Removed {
        references,
        target,
        unreadable: unreadable_at.is_some(),
    });
    facts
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

fn removal_references(
    words: &[Word],
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> (Vec<Reference>, Option<usize>) {
    let mut references = Vec::new();
    let mut unreadable = None;
    let mut options = true;
    for (index, word) in words.iter().enumerate() {
        let text = word.text();
        if options && text == "--" {
            options = false;
            continue;
        }
        if options && text.starts_with('-') && text != "-" {
            if matches!(text, "--help" | "-h") {
                return (Vec::new(), None);
            }
            let width = option_width(text).unwrap_or_else(|| {
                if text.starts_with("--") {
                    0
                } else {
                    short_width(text)
                }
            });
            if width != 1 {
                unreadable.get_or_insert(index);
                break;
            }
            continue;
        }
        if word.literal && !word.text().contains('$') {
            references.push(reference(script, word, env));
            continue;
        }
        match expand_operand(word, script, env) {
            Ok(expanded) => {
                for text in expanded {
                    references.push(Reference {
                        text,
                        identity: None,
                        offset: word.offset,
                    });
                }
            }
            Err(()) => {
                unreadable.get_or_insert(index);
            }
        }
    }
    (references, unreadable)
}

fn expand_operand(
    word: &Word,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<Vec<String>, ()> {
    let text = script.restore(&word.value);
    if text.contains("${{") {
        return Err(());
    }
    let resolved = resolve_shell(&text, env)?;
    if !word.may_split() {
        return Ok(vec![resolved]);
    }
    if resolved.contains(['*', '?', '[']) {
        return Err(());
    }
    Ok(resolved.split_whitespace().map(str::to_owned).collect())
}
