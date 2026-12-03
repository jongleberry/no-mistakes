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
    let mut candidates = schemas(state, name);
    if name.schema.is_none() && builtin_catalog_type(&name.name) {
        let catalog = candidates
            .iter()
            .position(|schema| schema == "pg_catalog")
            .unwrap_or(0);
        candidates.truncate(catalog);
    }
    candidates
        .into_iter()
        .map(|schema| (schema, name.name.clone()))
        .find(|key| state.enums.contains_key(key))
}

fn builtin_catalog_type(name: &str) -> bool {
    matches!(
        name,
        "text"
            | "bool"
            | "boolean"
            | "bytea"
            | "bpchar"
            | "character"
            | "varchar"
            | "character varying"
            | "name"
            | "int2"
            | "int4"
            | "int8"
            | "smallint"
            | "integer"
            | "bigint"
            | "float4"
            | "float8"
            | "real"
            | "double precision"
            | "numeric"
            | "date"
            | "timestamp"
            | "timestamptz"
            | "time"
            | "timetz"
            | "interval"
            | "bit"
            | "varbit"
            | "uuid"
            | "json"
            | "jsonb"
            | "xml"
            | "oid"
            | "pg_lsn"
            | "regclass"
            | "regtype"
            | "inet"
            | "cidr"
            | "macaddr"
            | "macaddr8"
            | "tsvector"
            | "tsquery"
    )
}

pub(in crate::schema_state::replay) fn type_uses_search_path(data_type: &str) -> bool {
    let data_type = data_type.strip_suffix("[]").unwrap_or(data_type);
    let parts = crate::decoded_parts(data_type);
    matches!(parts.as_slice(), [name] if data_type.starts_with('"')
        || (!builtin_catalog_type(name) && !builtin_display_type(data_type)))
}

fn builtin_display_type(data_type: &str) -> bool {
    let Some((base, rest)) = data_type.split_once('(') else {
        return matches!(
            data_type,
            "timestamp without time zone" | "time without time zone"
        );
    };
    let Some((modifiers, suffix)) = rest.split_once(')') else {
        return false;
    };
    if !modifiers
        .chars()
        .all(|ch| ch.is_ascii_digit() || matches!(ch, ',' | '-'))
    {
        return false;
    }
    matches!(
        (base, suffix),
        ("timestamp" | "time", " without time zone")
            | ("numeric" | "character varying" | "bit", "")
    )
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
                .take_while(|(key, _)| key.schema == start.schema && key.name == start.name)
                .map(|(key, _)| key)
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

pub(in crate::schema_state::replay::auxiliary) fn canonical_arguments(
    state: &SchemaState,
    arguments: &[String],
) -> Vec<String> {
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
