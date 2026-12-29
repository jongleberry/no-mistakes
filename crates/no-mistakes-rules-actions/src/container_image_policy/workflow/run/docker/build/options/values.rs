//! Expansion of build option value words.

use super::super::super::super::env::resolve_shell;
use crate::shell_commands::{MaskedGitHubExpressions, Word};
use rustc_hash::FxHashMap;

pub(super) fn separate_value(
    words: &[Word],
    index: usize,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    let word = words.get(index + 1).ok_or(())?;
    single_word(word, script, env, false)
}

fn single_word(
    word: &Word,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
    opaque_unreadable: bool,
) -> Result<String, ()> {
    let text = script.restore(&word.value);
    if word.literal {
        return Ok(text);
    }
    let resolved = resolve_shell(&text, env);
    if !word.may_split() {
        return match resolved {
            Ok(resolved) => Ok(resolved),
            Err(()) if opaque_unreadable => Ok(text),
            Err(()) => Err(()),
        };
    }
    let resolved = resolved.map_err(|_| ())?;
    let trimmed = resolved.trim();
    if trimmed.is_empty()
        || trimmed.split_whitespace().count() != 1
        || trimmed.contains(['*', '?', '['])
    {
        return Err(());
    }
    Ok(trimmed.to_owned())
}

pub(in crate::container_image_policy::workflow::run) fn expanded_word(
    word: &Word,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    single_word(word, script, env, true)
}
