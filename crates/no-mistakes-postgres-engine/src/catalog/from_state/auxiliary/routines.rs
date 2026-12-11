use super::super::{objects, quote::format_relation_key};
use crate::catalog::snapshot::SnapshotFunction;
use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaFunction, SchemaState};
use std::collections::BTreeMap;

pub(in crate::catalog::from_state) fn functions(
    state: &SchemaState,
    schema: Option<&str>,
) -> (BTreeMap<String, SnapshotFunction>, bool) {
    let mut all_proven = true;
    let functions = state
        .functions
        .iter()
        .filter(|(key, _)| schema.is_none_or(|schema| schema == key.schema))
        .filter_map(|(key, function)| {
            if !function.has_proven_definition() {
                all_proven = false;
                return None;
            }
            Some((
                function_key(key, function, schema),
                SnapshotFunction {
                    definition: function.definition.clone(),
                    returns_set: Some(function.returns_set),
                },
            ))
        })
        .collect();
    (functions, all_proven)
}

pub(in crate::catalog) fn function_key(
    key: &no_mistakes_postgres_sql::SchemaFunctionKey,
    function: &no_mistakes_postgres_sql::SchemaFunction,
    schema: Option<&str>,
) -> String {
    let name = format_relation_key(&key.schema, &key.name, schema);
    let arguments = format_function_arguments(function, schema);
    format!("{name}({arguments})")
}

pub(in crate::catalog) fn format_function_arguments(
    function: &SchemaFunction,
    schema: Option<&str>,
) -> String {
    function
        .arguments
        .iter()
        .enumerate()
        .map(|(position, arg)| {
            let mut rendered = Vec::new();
            rendered.extend(arg.mode.iter().cloned());
            rendered.extend(arg.name.as_deref().map(pg_quote_ident));
            let object_type = function
                .signature_type_identities()
                .get(position)
                .cloned()
                .flatten();
            rendered.push(objects::format_signature_data_type(
                &arg.data_type,
                arg.enum_type.as_ref(),
                object_type.as_ref(),
                schema,
            ));
            rendered.join(" ")
        })
        .collect::<Vec<_>>()
        .join(", ")
}
