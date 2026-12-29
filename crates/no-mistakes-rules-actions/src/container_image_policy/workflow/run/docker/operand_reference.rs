//! One Docker operand as written, plus its field-split argv text when readable.

use super::super::env::resolve_shell;
use super::Reference;
use crate::shell_commands::{MaskedGitHubExpressions, Word};
use rustc_hash::FxHashMap;

pub(super) fn reference(
    script: &MaskedGitHubExpressions<'_>,
    word: &Word,
    env: &FxHashMap<String, String>,
) -> Reference {
    let raw = script
        .original()
        .get(word.span.clone())
        .unwrap_or(word.text());
    let raw = strip_quotes(raw);
    let text = if raw.contains("${{") {
        raw
    } else {
        word.text()
    };
    Reference {
        text: text.to_owned(),
        identity: split_identity(script, word, env),
        offset: word.offset,
    }
}

fn split_identity(
    script: &MaskedGitHubExpressions<'_>,
    word: &Word,
    env: &FxHashMap<String, String>,
) -> Option<String> {
    if word.literal || !word.may_split() {
        return None;
    }
    let text = script.restore(&word.value);
    let resolved = resolve_shell(&text, env).ok()?;
    let trimmed = resolved.trim();
    (!trimmed.is_empty()
        && trimmed.split_whitespace().count() == 1
        && !trimmed.contains(['*', '?', '[']))
    .then(|| trimmed.to_owned())
}

fn strip_quotes(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'\'' | b'"') && bytes.last() == bytes.first() {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}
