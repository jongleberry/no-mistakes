use super::super::table::Comparison;
use super::super::CatalogConflict;
use super::{function_definition::FunctionDefinition, ObjectOverlay};
use crate::catalog::from_state::{format_data_type, format_relation_key};
use crate::catalog::function::function_from_definition;
use crate::catalog::snapshot::{Snapshot, SnapshotFunction};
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
    let parsed_keys = std::sync::OnceLock::new();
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
        let observed_key = migration_identity_key(key, scope);
        let candidate = take_candidate(source, &observed_key, scope, state, &parsed_keys);
        let relation_name = identity_key(key, None);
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
                &FunctionDefinition::migration(&baseline.definition, &key.schema, function, state),
                &FunctionDefinition::observed(&candidate.definition, &key.schema, state),
            );
            context.record(
                ("function", None),
                None,
                &function.provenance,
                "returnsSet",
                &resolved_returns_set(&snapshot_key, baseline, scope),
                &resolved_returns_set(&observed_key, candidate, scope),
            );
        }
        if start != context.conflicts_len() {
            skipped_objects.record_object("functions", &snapshot_key);
            overlay.functions.insert(snapshot_key.clone(), candidate);
        }
    }
}

mod identity;

use identity::{identity_key, migration_identity_key, take_candidate};

fn resolved_returns_set(
    key: &str,
    function: &SnapshotFunction,
    schema: Option<&str>,
) -> Option<bool> {
    let parsed = function_from_definition(key, &function.definition);
    function.returns_set.or_else(|| {
        crate::catalog::function_cardinality::resolve(
            None,
            &function.definition,
            &parsed.name,
            &parsed.return_contract,
            schema,
        )
    })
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
