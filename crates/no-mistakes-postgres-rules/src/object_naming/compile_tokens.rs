use anyhow::{bail, Result};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn compile_spelling(
    spelling: &BTreeMap<String, String>,
) -> Result<Vec<(String, String, String)>> {
    let mut seen = BTreeSet::new();
    let mut compiled = Vec::new();
    for (key, value) in spelling {
        if key.trim().is_empty() {
            bail!("postgres-object-naming option spelling: empty key");
        }
        if !super::policy::is_single_word(key) {
            bail!("postgres-object-naming option spelling: key \"{key}\" must be a single word");
        }
        if value.trim().is_empty() {
            bail!("postgres-object-naming option spelling: empty value");
        }
        if key.eq_ignore_ascii_case(value) {
            bail!("postgres-object-naming option spelling: key \"{key}\" equals its value");
        }
        if !seen.insert(key.to_ascii_lowercase()) {
            bail!("postgres-object-naming option spelling: duplicate key {key}");
        }
        if spelling
            .keys()
            .any(|other| other.eq_ignore_ascii_case(value))
        {
            bail!("postgres-object-naming option spelling: value \"{value}\" is also a key");
        }
        compiled.push((key.to_ascii_lowercase(), key.clone(), value.clone()));
    }
    Ok(compiled)
}

pub(super) fn compile_denied(tokens: &[super::DeniedToken]) -> Result<Vec<(String, String)>> {
    let mut seen = BTreeSet::new();
    let mut compiled = Vec::new();
    for token in tokens {
        if token.token.trim().is_empty() {
            bail!("postgres-object-naming option deniedTokens: empty token");
        }
        if token.replacement.trim().is_empty() {
            bail!("postgres-object-naming option deniedTokens: empty replacement");
        }
        let word = &token.token;
        if !super::policy::is_single_word(word) {
            bail!("postgres-object-naming option deniedTokens: token \"{word}\" must be a single word");
        }
        if word.eq_ignore_ascii_case(&token.replacement) {
            bail!("postgres-object-naming option deniedTokens: token \"{word}\" equals its replacement");
        }
        if !seen.insert(word.to_ascii_lowercase()) {
            bail!("postgres-object-naming option deniedTokens: duplicate token {word}");
        }
        compiled.push((token.token.clone(), token.replacement.clone()));
    }
    if let Some(replacement) = compiled.iter().find_map(|(_, replacement)| {
        seen.contains(&replacement.to_ascii_lowercase())
            .then_some(replacement.as_str())
    }) {
        bail!("postgres-object-naming option deniedTokens: replacement \"{replacement}\" is also a token");
    }
    Ok(compiled)
}
