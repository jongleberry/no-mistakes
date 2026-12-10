use super::super::{names, possible_tables};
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
    if let Some(owner) = index_owner(state, name).filter(|key| {
        let relation = &state.relations[key];
        relation.kind == crate::schema_state::SchemaRelationKind::Table
            && unshadowed_index_name(state, name, &key.0)
            && relation.indexes.get(&name.name).is_some_and(|index| {
                index.proven && !index.name_uncertain && index.partition_of.is_none()
            })
    }) {
        resolve::mark_resolved_gap(
            state,
            owner,
            &[SchemaCoverageCategory::Indexes],
            reason,
            provenance,
        );
    } else {
        resolve::poison_all_defined(state, &SchemaCoverageCategory::ALL, reason, provenance);
    }
}

fn unshadowed_index_name(state: &SchemaState, name: &SqlQualifiedName, owner: &str) -> bool {
    name.schema.is_some()
        || resolve::effective_search_path(state)
            .iter()
            .take_while(|schema| schema.as_str() != owner)
            .all(|schema| {
                !matches!(schema.as_str(), "pg_catalog" | "information_schema")
                    && !possible_tables::may_have_untracked_binding(state, schema, &name.name)
                    && !resolve::schema_name_taken(state, schema, &name.name)
                    && !names::namespace_is_uncertain(state, schema)
                    && !names::possibly_occupied(state, schema, &name.name)
            })
}

#[cfg(test)]
mod tests;
