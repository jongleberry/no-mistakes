//! Best-effort `file:line` of a named entry, used only to word a duplicate-name error.

use super::fragment_validation::parse_document;
use super::ConfigDocument;
use crate::config::source_locations::{ConfigLocations, ConfigPath};
use serde_yaml::Value;
use std::path::Path;

/// `file:line` of the `nth` (0-based) entry named `name` in the sequence at `key`
/// (a merged-config key such as `/rules`) of the document at `path`. Falls back
/// to the bare file when the line cannot be determined.
pub(super) fn locate(
    documents: &[ConfigDocument],
    path: &Path,
    key: &str,
    name: &str,
    nth: usize,
) -> String {
    let line = documents
        .iter()
        .find(|document| document.path == path)
        .and_then(|document| {
            let value = parse_document(document).ok()?;
            let mut segments: Vec<&str> = key.split('/').filter(|part| !part.is_empty()).collect();
            if document.section.is_some() {
                // A fragment holds one section, so its own value starts below that key.
                segments.remove(0);
            }
            let local = find(&value, &segments, name, nth, ConfigPath::default())?;
            ConfigLocations::parse(&document.source, path)?.line(&local)
        });
    match line {
        Some(line) => format!("{}:{line}", path.display()),
        None => path.display().to_string(),
    }
}

fn find(
    value: &Value,
    segments: &[&str],
    name: &str,
    nth: usize,
    at: ConfigPath,
) -> Option<ConfigPath> {
    match (segments.split_first(), value) {
        (Some((first, rest)), Value::Mapping(map)) => {
            let child = map.get(*first)?;
            find(child, rest, name, nth, at.key(*first))
        }
        (None, Value::Sequence(items)) => items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.as_mapping()
                    .and_then(|map| map.get("name"))
                    .and_then(Value::as_str)
                    == Some(name)
            })
            .nth(nth)
            .map(|(index, _)| at.index(index)),
        _ => None,
    }
}
