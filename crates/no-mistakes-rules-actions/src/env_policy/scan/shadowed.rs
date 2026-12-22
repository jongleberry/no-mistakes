use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;

pub(super) fn nested_env_names(owner: &Mapping) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (key, value) in owner {
        if key.as_str() != Some("env") {
            collect(value, &mut names);
        }
    }
    names
}

fn collect(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::Mapping(mapping) => {
            if let Some(env) = mapping.get("env").and_then(Value::as_mapping) {
                names.extend(env.keys().filter_map(Value::as_str).map(str::to_string));
            }
            for child in mapping.values() {
                collect(child, names);
            }
        }
        Value::Sequence(items) => {
            for item in items {
                collect(item, names);
            }
        }
        _ => {}
    }
}
