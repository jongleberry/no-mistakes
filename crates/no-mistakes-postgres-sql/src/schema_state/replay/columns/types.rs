use super::super::auxiliary::enum_key;
use crate::schema_state::{SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay) fn enum_binding(
    state: &SchemaState,
    name: Option<&SqlQualifiedName>,
) -> (Option<(String, String)>, Vec<String>) {
    let Some(name) = name else {
        return (None, Vec::new());
    };
    let Some(key) = enum_key(state, name) else {
        return (None, Vec::new());
    };
    if name.schema.is_some() {
        return (Some(key), Vec::new());
    }
    let mut possible: Vec<String> = state
        .search_path
        .iter()
        .take_while(|schema| **schema != key.0)
        // The replay inventory cannot exclude an unselected declaration in
        // any earlier application namespace.
        .filter(|schema| !matches!(schema.as_str(), "pg_catalog" | "pg_temp"))
        .cloned()
        .collect();
    if possible.is_empty() {
        return (Some(key), possible);
    }
    possible.push(key.0);
    (None, possible)
}
