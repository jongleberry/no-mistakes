use super::resolve;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay) fn record_create(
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
        .flat_map(|parent| bindings(state, parent))
        .collect();
    state
        .possible_tables
        .entry((schema, table.name.clone()))
        .or_default()
        .extend(parents);
    resolve::apply_scoped_opaque(state, &target, categories, reason, provenance);
    if let Some(parent) = partition_of {
        for (schema, name) in bindings(state, parent) {
            let target = SqlQualifiedName {
                schema: Some(schema),
                name,
            };
            resolve::apply_scoped_opaque(state, &target, &[Cat::Partitions], reason, provenance);
        }
    }
}

fn bindings(state: &SchemaState, parent: &SqlQualifiedName) -> Vec<(String, String)> {
    if let Some(schema) = &parent.schema {
        return vec![(schema.clone(), parent.name.clone())];
    }
    let mut candidates = Vec::new();
    for schema in resolve::effective_search_path(state) {
        let key = (schema, parent.name.clone());
        if state.relations.contains_key(&key) {
            candidates.push(key);
            break;
        }
        if state.possible_tables.contains_key(&key) {
            candidates.push(key);
        }
    }
    candidates
}
