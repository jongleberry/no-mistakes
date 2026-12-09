use super::SchemaState;
use crate::schema_state::pg_type::is_catalog_builtin_type_name;

/// Resolve an application type spelling through an explicit PostgreSQL search path.
#[doc(hidden)]
pub fn object_type_identity(
    data_type: &str,
    state: &SchemaState,
    search_path: &[String],
) -> Option<(String, String)> {
    let bare = data_type.strip_suffix("[]").unwrap_or(data_type);
    object_type_identity_parts(&crate::decoded_parts(bare), state, search_path)
}

#[doc(hidden)]
pub fn object_type_identity_parts(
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
        if candidate == "pg_temp" {
            continue;
        }
        let key = (candidate.clone(), name.to_string());
        if state.enums.contains_key(&key) || state.relations.contains_key(&key) {
            return Some(key);
        }
    }
    None
}
