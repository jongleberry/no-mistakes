use super::{resolve, scope, steps};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
    SqlSchemaEventKind as Kind,
};
use std::collections::BTreeSet;

pub(super) fn record_create(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    inherits: &[SqlQualifiedName],
    partition_of: Option<&SqlQualifiedName>,
    categories: &[Cat],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let schema = resolve::creation_schema(state, table.schema.as_deref());
    let target = SqlQualifiedName {
        schema: Some(schema.clone()),
        name: table.name.clone(),
    };
    let parents: BTreeSet<_> = inherits
        .iter()
        .filter_map(|parent| resolve::relation_key(state, parent))
        .collect();
    state
        .possible_tables
        .entry((schema, table.name.clone()))
        .or_default()
        .extend(parents);
    resolve::apply_scoped_opaque(state, &target, categories, reason, provenance);
    if let Some(parent) = partition_of {
        resolve::apply_scoped_opaque(state, parent, &[Cat::Partitions], reason, provenance);
    }
}

/// A possible earlier table in the path can divert a later mutation from its known target.
pub(super) fn invalidate_shadowed_target(
    state: &mut SchemaState,
    event: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    let Some(name) = steps::unqualified_target_name(event) else {
        return false;
    };
    let mut possible = false;
    for schema in resolve::effective_search_path(state) {
        let key = (schema.clone(), name.to_owned());
        if state.relations.contains_key(&key) {
            if !possible {
                return false;
            }
            let target = SqlQualifiedName {
                schema: Some(schema),
                name: name.to_owned(),
            };
            let reason = "statement target may be shadowed by a conditionally created table";
            scope::mark_table_change(
                state,
                &target,
                false,
                &steps::affected_categories(event),
                reason,
                provenance,
            );
            if matches!(event, Kind::DropTable { .. })
                || matches!(event, Kind::AlterTable { mutation, .. } if mutation.may_change_incoming_foreign_keys())
            {
                super::dependencies::invalidate_referencing_constraints(
                    state,
                    Some(key),
                    reason,
                    provenance,
                );
            }
            return true;
        }
        possible |= state.possible_tables.contains_key(&key);
    }
    false
}
