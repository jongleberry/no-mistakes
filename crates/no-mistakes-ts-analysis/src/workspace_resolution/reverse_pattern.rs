/// Keep a reverse pattern if either runtime load can select it. Only
/// package imports may redirect to a bare package specifier.
pub fn has_pattern_target(key: &str, value: &serde_json::Value) -> bool {
    [WorkspaceLoadKind::Import, WorkspaceLoadKind::Require]
        .into_iter()
        .any(|load| {
            entry_for_load(value, load, key.starts_with('#'), None)
                .is_some_and(|target| supported_pattern(&target))
        }) || value.as_object().is_some_and(|map| {
            map.values().any(|nested| has_pattern_target(key, nested))
        })
}
