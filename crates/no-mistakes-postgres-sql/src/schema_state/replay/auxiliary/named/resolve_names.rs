use crate::schema_state::{SchemaFunctionKey, SchemaState, SqlQualifiedName};

mod catalog_types;
pub(in crate::schema_state::replay::auxiliary) use catalog_types::catalog_type_is_first;
use catalog_types::{builtin_catalog_type, catalog_type_exists};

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

pub(in crate::schema_state::replay) fn enum_key(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> Option<(String, String)> {
    let mut candidates = schemas(state, name);
    if name.schema.is_none() && catalog_type_exists(&name.name) {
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

pub(in crate::schema_state::replay) fn type_uses_search_path(data_type: &str) -> bool {
    let data_type = data_type.strip_suffix("[]").unwrap_or(data_type);
    let parts = crate::decoded_parts(data_type);
    matches!(parts.as_slice(), [name] if data_type.starts_with('"')
        || name == "bpchar"
        || (!builtin_catalog_type(name) && !builtin_display_type(data_type)))
}

fn builtin_display_type(data_type: &str) -> bool {
    let Some((base, rest)) = data_type.split_once('(') else {
        return matches!(
            data_type,
            "boolean"
                | "smallint"
                | "integer"
                | "bigint"
                | "real"
                | "double precision"
                | "numeric"
                | "character"
                | "character varying"
                | "bit"
                | "bit varying"
                | "json"
                | "interval"
                | "timestamp with time zone"
                | "timestamp without time zone"
                | "time with time zone"
                | "time without time zone"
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
        (
            "timestamp" | "time",
            " without time zone" | " with time zone"
        ) | (
            "numeric" | "character" | "character varying" | "bit" | "bit varying",
            ""
        )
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

pub(in crate::schema_state::replay::auxiliary) fn canonical_arguments(
    state: &SchemaState,
    arguments: &[String],
) -> Vec<String> {
    arguments
        .iter()
        .map(|data_type| {
            if let Some(builtin) = explicit_builtin_display(data_type) {
                return builtin.to_owned();
            }
            crate::schema_state::object_type_identity(data_type, state, &state.search_path)
                .map_or_else(
                    || {
                        let builtin = builtin_argument_display(data_type).filter(|_| {
                            catalog_type_is_first(
                                state,
                                &SqlQualifiedName {
                                    schema: None,
                                    name: "bpchar".into(),
                                },
                            )
                        });
                        builtin.map_or_else(|| data_type.clone(), str::to_string)
                    },
                    |identity| {
                        crate::schema_state::type_identity::canonical_type_name(
                            &identity, data_type,
                        )
                    },
                )
        })
        .collect()
}

pub(in crate::schema_state::replay::auxiliary) fn explicit_builtin_display(
    data_type: &str,
) -> Option<&str> {
    let display = data_type.strip_prefix("pg_catalog.")?;
    let scalar = display.trim_end_matches("[]");
    (catalog_type_exists(scalar) || builtin_display_type(scalar) || scalar == r#""char""#)
        .then_some(display)
}

pub(in crate::schema_state::replay::auxiliary) fn builtin_argument_display(
    data_type: &str,
) -> Option<&'static str> {
    match data_type {
        "bpchar" => Some("character"),
        "bpchar[]" => Some("character[]"),
        _ => None,
    }
}
