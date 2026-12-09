use super::resolve_names::{catalog_type_is_first, enum_reference};
use crate::idents::pg_quote_ident;
use crate::schema_state::{SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay::auxiliary) fn canonical_arguments(
    state: &SchemaState,
    arguments: &[String],
) -> Vec<String> {
    arguments
        .iter()
        .map(|data_type| {
            let resolved = enum_reference(state, data_type).or_else(|| {
                super::super::type_references::relation_type(data_type)
                    .and_then(|name| super::super::type_references::row_type_key(state, &name))
            });
            resolved.map_or_else(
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

pub(in crate::schema_state::replay::auxiliary) fn builtin_argument_display(
    data_type: &str,
) -> Option<&'static str> {
    match data_type {
        "bpchar" => Some("character"),
        "bpchar[]" => Some("character[]"),
        _ => None,
    }
}
