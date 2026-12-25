//! The last gate before an `unused` verdict: does the variable's name appear
//! anywhere in the text of its scope? Recognising every way a value can be read
//! is open-ended, so a mention with no recognized reader is unproven.

use serde_yaml::{Mapping, Value};
use std::sync::Arc;

/// The first place in the scope that says `name`, other than its own `env` entry.
pub(crate) fn mention(name: &str, owner: &Mapping, files: &[(String, Arc<str>)]) -> Option<String> {
    for (key, value) in owner {
        let found = match (key.as_str(), value) {
            (Some("env"), Value::Mapping(env)) => env
                .iter()
                .filter(|(key, _)| key.as_str() != Some(name))
                .find_map(|(key, value)| in_entry(name, "env", key, value)),
            _ => in_entry(name, "", key, value),
        };
        if found.is_some() {
            return found;
        }
    }
    files.iter().find_map(|(path, source)| {
        let line = source.lines().position(|line| says(line, name))?;
        Some(format!("`{path}` line {}", line + 1))
    })
}

fn in_entry(name: &str, parent: &str, key: &Value, value: &Value) -> Option<String> {
    let label = scalar(key).unwrap_or_default();
    let place = if parent.is_empty() {
        label.clone()
    } else {
        format!("{parent}.{label}")
    };
    if says(&label, name) {
        return Some(format!("`{place}`"));
    }
    in_value(name, &place, value)
}

fn in_value(name: &str, place: &str, value: &Value) -> Option<String> {
    match value {
        Value::Mapping(mapping) => mapping
            .iter()
            .find_map(|(key, value)| in_entry(name, place, key, value)),
        Value::Sequence(items) => items
            .iter()
            .enumerate()
            .find_map(|(index, item)| in_value(name, &format!("{place}[{index}]"), item)),
        Value::Tagged(tagged) => in_value(name, place, &tagged.value),
        _ => says(&scalar(value)?, name).then(|| format!("`{place}`")),
    }
}

fn scalar(value: &Value) -> Option<String> {
    crate::env_policy::scalar_text(value)
}

/// Whole-word, case-insensitive; `_` and `-` are word characters.
fn says(text: &str, name: &str) -> bool {
    text.split(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '-'))
        .any(|word| word.eq_ignore_ascii_case(name))
}
