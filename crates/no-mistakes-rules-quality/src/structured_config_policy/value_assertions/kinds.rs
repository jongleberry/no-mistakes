use super::super::keys::{listed_value, literal_value};
use super::super::{AssertionKind, ValueAssertion};
use globset::Glob;
use serde_yaml::Value;

pub(super) fn kind_violation(
    value: &Value,
    assertion: &ValueAssertion,
    kind: AssertionKind,
) -> Option<String> {
    match kind {
        AssertionKind::Boolean => {
            (!matches!(value, Value::Bool(_))).then(|| "must be a strict boolean".to_string())
        }
        AssertionKind::RecordOfBoolean => (!record_of_boolean(value))
            .then(|| "must be an object with strict boolean values".to_string()),
        AssertionKind::PositiveNumber => {
            (!positive_number(value)).then(|| "must be a positive number".to_string())
        }
        AssertionKind::StringArray => {
            (!string_array(value)).then(|| "must be an array of strings".to_string())
        }
        AssertionKind::StringPrefix => string_value(value)
            .filter(|text| text.starts_with(&assertion.prefix))
            .is_none()
            .then(|| format!("must be a string starting with `{}`", assertion.prefix)),
        AssertionKind::StringGlob => string_glob_violation(value, assertion),
        AssertionKind::NotSingleFile => string_value(value)
            .filter(|text| !single_file_entry(text))
            .is_none()
            .then(|| "must not be a single-file entry".to_string()),
        AssertionKind::Equals => assertion
            .value
            .as_ref()
            .filter(|expected| *expected != value)
            .map(|expected| format!("must equal {}, found {}", shown(expected), shown(value))),
        AssertionKind::EqualsFile | AssertionKind::AncestorOverrideSubset => None,
        AssertionKind::ObjectShape => object_shape_violation(value, assertion),
    }
}

/// A value as one line of JSON. A long value keeps its start.
fn shown(value: &Value) -> String {
    const LIMIT: usize = 80;
    let text =
        serde_json::to_string(value).unwrap_or_else(|_| "a value that JSON cannot show".into());
    match text.char_indices().nth(LIMIT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

fn string_glob_violation(value: &Value, assertion: &ValueAssertion) -> Option<String> {
    match Glob::new(&assertion.glob) {
        Ok(glob) => {
            let matcher = glob.compile_matcher();
            string_value(value)
                .filter(|text| matcher.is_match(text))
                .is_none()
                .then(|| format!("must match glob `{}`", assertion.glob))
        }
        Err(_) => Some(format!("uses invalid glob `{}`", assertion.glob)),
    }
}

fn positive_number(value: &Value) -> bool {
    value.as_f64().is_some_and(|number| number > 0.0)
}

fn string_array(value: &Value) -> bool {
    matches!(value, Value::Sequence(items) if items.iter().all(|item| matches!(item, Value::String(_))))
}

fn record_of_boolean(value: &Value) -> bool {
    matches!(value, Value::Mapping(items) if items.values().all(|item| matches!(item, Value::Bool(_))))
}

fn string_value(value: &Value) -> Option<&str> {
    match value {
        Value::String(text) => Some(text),
        _ => None,
    }
}

fn single_file_entry(value: &str) -> bool {
    let stripped = value.strip_prefix("**/").unwrap_or(value);
    !stripped
        .chars()
        .any(|ch| matches!(ch, '*' | '?' | '[' | ']' | '{' | '}'))
}

fn object_shape_violation(value: &Value, assertion: &ValueAssertion) -> Option<String> {
    if !matches!(value, Value::Mapping(_)) {
        return Some("must be an object".to_string());
    }
    let dotted = |key: &String| (key.clone(), listed_value(value, key));
    let literal = |keys: &[String]| (format!("{keys:?}"), literal_value(value, keys));
    let required = assertion.required_keys.iter().map(dotted);
    let required_paths = assertion.required_key_paths.iter();
    for (label, found) in required.chain(required_paths.map(|keys| literal(keys))) {
        if found.is_none() {
            return Some(format!("must contain object key `{label}`"));
        }
    }
    let forbidden = assertion.forbidden_keys.iter().map(dotted);
    let forbidden_paths = assertion.forbidden_key_paths.iter();
    for (label, found) in forbidden.chain(forbidden_paths.map(|keys| literal(keys))) {
        if found.is_some() {
            return Some(format!("must not contain object key `{label}`"));
        }
    }
    let values = assertion.required_values.iter();
    let values = values.map(|(key, expected)| (dotted(key), expected));
    let value_paths = assertion.required_value_paths.iter();
    let value_paths = value_paths.map(|path| (literal(&path.key_path), &path.value));
    for ((label, found), expected) in values.chain(value_paths) {
        match found {
            Some(actual) if actual == expected => {}
            Some(actual) => {
                return Some(format!(
                    "must contain `{label}` with the value {}, found {}",
                    shown(expected),
                    shown(actual)
                ))
            }
            None => return Some(format!("must contain object key `{label}`")),
        }
    }
    None
}
