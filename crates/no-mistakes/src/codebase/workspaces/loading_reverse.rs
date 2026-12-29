fn sorted_dependency_names(names: &std::collections::HashSet<String>) -> Vec<String> {
    let mut names = names.iter().cloned().collect::<Vec<_>>();
    names.sort();
    names
}

// Reverse symbol queries have a separate compatibility contract. Project
// unsupported targets as an unmatched object, so a later default still wins.
fn reverse_target(value: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| !matches!(key.as_str(), "node" | "module-sync" | "node-addons"))
                .map(|(key, value)| (key.clone(), reverse_target(value)))
                // The ordinary index tried broader patterns after a miss.
                // An exact key still shadows any matching wildcard.
                .filter(|(key, target)| !key.contains('*') || has_pattern_target(key, target))
                .collect(),
        ),
        Value::String(_) => value.clone(),
        _ => Value::Object(Default::default()),
    }
}
