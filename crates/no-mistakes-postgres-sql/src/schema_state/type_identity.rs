use super::SchemaState;
use super::{may_name_generated_array, SqlQualifiedName};
use crate::{idents::pg_quote_ident, schema_state::pg_type::is_catalog_builtin_type_name};
use std::collections::BTreeSet;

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
        [name] => qualified_type_identity(state, None, name, search_path),
        [schema, name] => qualified_type_identity(state, Some(schema), name, search_path),
        _ => None,
    }
}

pub(super) fn qualified_type_identity(
    state: &SchemaState,
    schema: Option<&str>,
    name: &str,
    search_path: &[String],
) -> Option<(String, String)> {
    match schema {
        None => unqualified_type_identity(name, state, search_path),
        Some("pg_catalog") => None,
        Some(schema) => {
            let key = (schema.to_owned(), name.to_owned());
            application_type_exists(state, &key).then_some(key)
        }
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
        if application_type_exists(state, &key) {
            return Some(key);
        }
    }
    None
}

fn application_type_exists(state: &SchemaState, key: &(String, String)) -> bool {
    state.enums.contains_key(key)
        || state.domains.contains_key(key)
        || state.relations.contains_key(key)
}

pub(super) fn generated_array_may_precede(
    state: &SchemaState,
    name: &SqlQualifiedName,
    selected_schema: &str,
) -> bool {
    if name.schema.is_some() || !name.name.starts_with('_') {
        return false;
    }
    let earlier: BTreeSet<_> = state
        .search_path
        .iter()
        .take_while(|schema| *schema != selected_schema)
        .collect();
    state
        .enums
        .keys()
        .chain(state.domains.keys())
        .chain(state.relations.keys())
        .any(|(owner, element)| {
            earlier.contains(owner) && may_name_generated_array(&name.name, element)
        })
}

pub(super) fn canonical_type_name((schema, name): &(String, String), data_type: &str) -> String {
    let array = if data_type.ends_with("[]") { "[]" } else { "" };
    format!("{}.{}{array}", pg_quote_ident(schema), pg_quote_ident(name))
}
