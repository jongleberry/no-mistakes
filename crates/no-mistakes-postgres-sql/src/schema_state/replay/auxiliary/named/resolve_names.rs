use crate::idents::pg_quote_ident;
use crate::schema_state::{SchemaFunctionKey, SchemaState, SqlQualifiedName};
use std::collections::BTreeSet;
fn schemas(state: &SchemaState, name: &SqlQualifiedName) -> Vec<String> {
    match &name.schema {
        Some(schema) => vec![schema.clone()],
        None => state
            .search_path
            .iter()
            .filter(|schema| *schema != "pg_temp")
            .cloned()
            .collect(),
    }
}

pub(in crate::schema_state::replay::auxiliary) fn enum_key(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> Option<(String, String)> {
    schemas(state, name)
        .into_iter()
        .map(|schema| (schema, name.name.clone()))
        .find(|key| state.enums.contains_key(key))
}

pub(in crate::schema_state::replay::auxiliary) fn function_keys(
    state: &SchemaState,
    name: &SqlQualifiedName,
    signature: Option<&[String]>,
) -> Vec<SchemaFunctionKey> {
    let schemas = schemas(state, name);
    let signature = signature.map(|types| canonical_arguments(state, types));
    let mut signatures = std::collections::BTreeSet::new();
    let mut keys = Vec::new();
    for schema in schemas {
        let start = SchemaFunctionKey {
            schema,
            name: name.name.clone(),
            argument_types: Vec::new(),
        };
        keys.extend(
            state
                .functions
                .range(start.clone()..)
                .map(|(key, _)| key)
                .take_while(|key| key.schema == start.schema && key.name == start.name)
                .filter(|key| {
                    signature
                        .as_ref()
                        .is_none_or(|args| key.argument_types == *args)
                        && signatures.insert(key.argument_types.clone())
                })
                .cloned(),
        );
    }
    keys
}

pub(in crate::schema_state::replay) fn enum_reference(
    state: &SchemaState,
    data_type: &str,
) -> Option<(String, String)> {
    let bare = data_type.strip_suffix("[]").unwrap_or(data_type);
    let parts = crate::decoded_parts(bare);
    let qualified = match parts.as_slice() {
        [name] => SqlQualifiedName {
            schema: None,
            name: name.clone(),
        },
        [schema, name] => SqlQualifiedName {
            schema: Some(schema.clone()),
            name: name.clone(),
        },
        _ => return None,
    };
    enum_key(state, &qualified)
}

pub(super) fn canonical_arguments(state: &SchemaState, arguments: &[String]) -> Vec<String> {
    arguments
        .iter()
        .map(|data_type| {
            enum_reference(state, data_type).map_or_else(
                || data_type.clone(),
                |(schema, name)| {
                    let array = if data_type.ends_with("[]") { "[]" } else { "" };
                    format!(
                        "{}.{}{array}",
                        pg_quote_ident(&schema),
                        pg_quote_ident(&name)
                    )
                },
            )
        })
        .collect()
}

pub(super) fn known_type_dependencies(
    state: &SchemaState,
    types: impl IntoIterator<Item = impl AsRef<str>>,
) -> BTreeSet<(String, String)> {
    types
        .into_iter()
        .filter_map(|ty| enum_reference(state, ty.as_ref()))
        .collect()
}
