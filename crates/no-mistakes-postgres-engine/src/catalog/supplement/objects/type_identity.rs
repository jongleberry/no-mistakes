use no_mistakes_postgres_sql::{schema_state::is_catalog_builtin_type_name, SchemaState};

pub(super) fn object_type_identity(
    parts: &[String],
    state: &SchemaState,
    search_path: &[String],
) -> Option<(String, String)> {
    match parts {
        [name] => unqualified_type_identity(name, state, search_path),
        [schema, name] if schema != "pg_catalog" => {
            let key = (schema.clone(), name.clone());
            (state.enums.contains_key(&key) || state.relations.contains_key(&key)).then_some(key)
        }
        _ => None,
    }
}

fn unqualified_type_identity(
    name: &str,
    state: &SchemaState,
    search_path: &[String],
) -> Option<(String, String)> {
    let explicit_catalog = search_path.iter().any(|schema| schema == "pg_catalog");
    let mut catalog_checked = false;
    for candidate in search_path {
        if !explicit_catalog && !catalog_checked && candidate != "pg_temp" {
            catalog_checked = true;
            if is_catalog_builtin_type_name(name) {
                return None;
            }
        }
        if candidate == "pg_catalog" {
            catalog_checked = true;
            if is_catalog_builtin_type_name(name) {
                return None;
            }
            continue;
        }
        let key = (candidate.clone(), name.to_string());
        if state.enums.contains_key(&key) || state.relations.contains_key(&key) {
            return Some(key);
        }
    }
    None
}
