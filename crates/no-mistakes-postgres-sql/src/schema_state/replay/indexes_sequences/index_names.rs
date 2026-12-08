use super::{resolve, SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay) fn index_owner(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> Option<(String, String)> {
    name.schema
        .as_ref()
        .map_or_else(
            || resolve::effective_search_path(state),
            |schema| vec![schema.clone()],
        )
        .iter()
        .find_map(|schema| {
            state
                .relations
                .iter()
                .find(|((s, _), relation)| s == schema && relation.indexes.contains_key(&name.name))
                .map(|(key, _)| key.clone())
        })
}

pub(in crate::schema_state::replay) fn opaque_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let owner = index_owner(state, name).map(|(schema, name)| SqlQualifiedName {
        schema: Some(schema),
        name,
    });
    resolve::apply_opaque(
        state,
        owner.as_ref(),
        &[SchemaCoverageCategory::Indexes],
        reason,
        provenance,
    );
}

#[cfg(test)]
mod tests;

pub(in crate::schema_state::replay) fn mark_partition_indexes_unknown(
    state: &mut SchemaState,
    key: &(String, String),
    reason: &str,
    provenance: &SchemaProvenance,
) {
    if state.relations[key].kind != crate::schema_state::model::SchemaRelationKind::PartitionedTable
    {
        return;
    }
    for partition in resolve::descendant_closure(state, key.clone(), false)
        .into_iter()
        .skip(1)
    {
        if let Some(relation) = state.relations.get_mut(&partition) {
            relation
                .coverage
                .mark_unknown(SchemaCoverageCategory::Indexes, reason, provenance);
        }
    }
}
