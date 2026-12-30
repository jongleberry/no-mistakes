//! Invalid shapes of the JSON Schema keywords this rule reads. Other invalid
//! declarations (unread keywords, `anyOf`, `$defs`) go to `schema::parse` and
//! follow `unanalyzable`.
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn invalid(value: &Value, path: &str, depth: usize) -> Option<String> {
    if value.is_boolean() || depth > 64 {
        return None;
    }
    let Some(object) = value.as_object() else {
        return Some(format!("{path}: schema must be an object"));
    };
    if object.get("type").is_some_and(|kind| !is_type(kind)) {
        return Some(format!("{path}: `type` is not a JSON Schema type"));
    }
    for key in ["title", "description", "$comment"] {
        if object.get(key).is_some_and(|value| !value.is_string()) {
            return Some(format!("{path}: annotation `{key}` must be a string"));
        }
    }
    if object.get("enum").is_some_and(|value| !value.is_array()) {
        return Some(format!("{path}: `enum` must be an array"));
    }
    if let Some(required) = object.get("required") {
        let mut names = BTreeSet::new();
        let unique_strings = required.as_array().is_some_and(|required| {
            required
                .iter()
                .all(|name| name.as_str().is_some_and(|name| names.insert(name)))
        });
        if !unique_strings {
            return Some(format!(
                "{path}: `required` must be an array of unique strings"
            ));
        }
    }
    if let Some(properties) = object.get("properties") {
        let Some(properties) = properties.as_object() else {
            return Some(format!("{path}: `properties` must be an object"));
        };
        for (name, child) in properties {
            let child_path = format!("{path}[{name:?}]");
            if let Some(reason) = invalid(child, &child_path, depth + 1) {
                return Some(reason);
            }
        }
    }
    if let Some(extra) = object.get("additionalProperties") {
        let extra_path = format!("{path}.additionalProperties");
        if let Some(reason) = invalid(extra, &extra_path, depth + 1) {
            return Some(reason);
        }
    }
    // Older drafts declare tuples as an array of item schemas.
    let items = object.get("items").map(|items| match items.as_array() {
        Some(tuple) => tuple.iter().collect(),
        None => vec![items],
    });
    items
        .into_iter()
        .flat_map(|items: Vec<&Value>| items)
        .find_map(|item| invalid(item, &format!("{path}[]"), depth + 1))
}

/// The type names of JSON Schema.
pub(super) const TYPES: [&str; 7] = [
    "object", "array", "string", "number", "integer", "boolean", "null",
];

fn is_type(kind: &Value) -> bool {
    let known = |kind: &Value| kind.as_str().is_some_and(|kind| TYPES.contains(&kind));
    match kind.as_array() {
        Some(kinds) => !kinds.is_empty() && kinds.iter().all(known),
        None => known(kind),
    }
}
