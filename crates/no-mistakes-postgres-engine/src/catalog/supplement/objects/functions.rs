use super::super::table::Comparison;
use super::super::CatalogConflict;
use super::{function_definition::FunctionDefinition, ObjectOverlay};
use crate::catalog::from_state::{format_data_type, format_relation_key};
use crate::catalog::snapshot::Snapshot;
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaFunction, SchemaFunctionKey, SchemaState,
};

pub(super) fn reconcile(
    state: &SchemaState,
    scope: Option<&str>,
    sql: &mut Snapshot,
    source: &mut Snapshot,
    conflicts: &mut Vec<CatalogConflict>,
    skipped_objects: &mut super::super::skip::SkippedObjects,
    overlay: &mut ObjectOverlay,
) {
    for (key, function) in &state.functions {
        if sql
            .schema
            .as_deref()
            .is_some_and(|selected| key.schema != selected)
            || scope.is_some_and(|selected| key.schema != selected)
        {
            continue;
        }
        let snapshot_key = snapshot_key(key, function, sql.schema.as_deref());
        let Some(baseline) = sql.functions.get_mut(&snapshot_key) else {
            continue;
        };
        let observed_key = identity_key(key, scope, true);
        let candidate = source.functions.remove(&observed_key);
        let relation_name = identity_key(key, None, false);
        let start = conflicts.len();
        let mut context = Comparison::new(relation_name, conflicts);
        context.record(
            ("function", None),
            None,
            &function.provenance,
            "presence",
            &true,
            &candidate.is_some(),
        );
        if let Some(candidate) = candidate.as_ref() {
            context.record(
                ("function", None),
                None,
                &function.provenance,
                "definition",
                &FunctionDefinition(&baseline.definition, &key.schema),
                &FunctionDefinition(&candidate.definition, &key.schema),
            );
            context.record(
                ("function", None),
                None,
                &function.provenance,
                "returnsSet",
                &baseline.returns_set,
                &candidate.returns_set,
            );
        }
        if start != context.conflicts_len() {
            skipped_objects.record_object("functions", &snapshot_key);
            overlay.functions.insert(snapshot_key.clone(), candidate);
        }
    }
}

fn identity_key(key: &SchemaFunctionKey, schema: Option<&str>, strip_schema: bool) -> String {
    let name = format_relation_key(&key.schema, &key.name, schema);
    let arguments = key
        .argument_types
        .iter()
        .map(|argument| {
            if strip_schema {
                schema
                    .filter(|schema| *schema == key.schema)
                    .map(|schema| strip_type_schema(argument, schema))
                    .unwrap_or_else(|| argument.clone())
            } else {
                argument.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{name}({arguments})")
}

fn strip_type_schema(argument: &str, schema: &str) -> String {
    let prefix = format!("{}.", pg_quote_ident(schema));
    argument
        .strip_prefix(&prefix)
        .map(str::to_owned)
        .unwrap_or_else(|| argument.to_string())
}

fn snapshot_key(
    key: &SchemaFunctionKey,
    function: &SchemaFunction,
    schema: Option<&str>,
) -> String {
    let name = format_relation_key(&key.schema, &key.name, schema);
    let arguments = function
        .arguments
        .iter()
        .map(|argument| {
            let mut rendered = Vec::new();
            rendered.extend(argument.mode.iter().cloned());
            rendered.extend(argument.name.as_deref().map(pg_quote_ident));
            rendered.push(format_data_type(
                &argument.data_type,
                argument.enum_type.as_ref(),
                schema,
            ));
            rendered.join(" ")
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{name}({arguments})")
}
